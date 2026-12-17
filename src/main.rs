mod config;
mod device;
mod lang;
mod media;
mod mirror;
mod safari;
mod swipe;
mod tray;
use crate::lang::tr;
use media::{Frame, Source};
use mirror::Input;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
slint::include_modules!();
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
enum Event {
    Status(String),
    Pin(String),
    Done(Option<String>),
}
#[derive(Clone)]
struct Context {
    stop: Arc<AtomicBool>,
    frame: Arc<Mutex<Option<Frame>>>,
    tx: Sender<Event>,
}
impl Context {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    fn status(&self, s: &str) {
        let _ = self.tx.send(Event::Status(s.into()));
    }
    fn present(&self, f: Frame) {
        *self.frame.lock().unwrap() = Some(f)
    }
}
use std::{cell::RefCell, net::Ipv4Addr, rc::Rc};
struct Session {
    ctx: Context,
    commands: Sender<Input>,
    worker: Option<thread::JoinHandle<()>>,
    switch: bool,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.ctx.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[derive(Default)]
struct State {
    session: Option<Session>,
    ip: Option<Ipv4Addr>,
    last_move: Option<Instant>,
    swipe: swipe::Swipe,
    connect_after_stop: bool,
}
impl State {
    fn refresh(&mut self, ui: &Desk) {
        let addrs = config::addresses();
        let pos = addrs
            .iter()
            .position(|a| Some(*a) == self.ip)
            .map_or(0, |i| (i + 1) % addrs.len());
        self.ip = addrs.get(pos).copied();
        ui.set_multiple(addrs.len() > 1);
        ui.set_ip(self.ip.map_or(
            tr("No local address", "未发现局域网地址").into(),
            |ip| ip.to_string().into(),
        ));
    }
    fn send(&self, input: Input) {
        if let Some(s) = self.session.as_ref().filter(|s| !s.ctx.stopped()) {
            let _ = s.commands.send(input);
        }
    }
    fn end_swipe(&mut self) {
        if let Some(release) = self.swipe.finish() {
            self.send(release);
        }
    }
    fn action(&mut self, ui: &Desk, tx: &Sender<Event>, action: &str) -> Result<()> {
        match action {
            "language" => self.send(Input::Language),
            "home" => self.send(Input::Button("home")),
            "volume-up" => self.send(Input::Button("volume-up")),
            "volume-down" => self.send(Input::Button("volume-down")),
            "backspace" => self.send(Input::Key(42)),
            "enter" => self.send(Input::Key(40)),
            "right" => self.send(Input::Key(79)),
            "left" => self.send(Input::Key(80)),
            "down" => self.send(Input::Key(81)),
            "up" => self.send(Input::Key(82)),
            "switch" | "stop" => {
                if let Some(s) = &mut self.session {
                    s.switch = action == "switch";
                    s.ctx.stop.store(true, Ordering::Release);
                    ui.set_status(tr("Disconnecting…", "正在释放连接…").into());
                    ui.set_pin("".into());
                } else if action == "switch" {
                    ui.set_camera(!ui.get_camera());
                    idle(ui);
                }
            }
            _ if self.session.is_some() => {}
            "refresh" => {
                self.refresh(ui);
                idle(ui);
            }
            "reset" => {
                config::camera_key(true)?;
                ui.set_failed(false);
                ui.set_status(
                    tr(
                        "Key updated. Scan again next time.",
                        "已更新密钥，下次使用请重新扫码",
                    )
                    .into(),
                );
            }
            "pair" | "mirror" | "demo" | "receive" | "safari" => {
                let ctx = Context {
                    tx: tx.clone(),
                    stop: Arc::new(AtomicBool::new(false)),
                    frame: Arc::new(Mutex::new(None)),
                };
                let (commands, rx) = mpsc::channel();
                let ip = self.ip.unwrap_or(Ipv4Addr::LOCALHOST);
                let mut key = String::new();
                if action == "safari" {
                    if !ip.is_private() {
                        return Err(tr(
                            "Join Wi-Fi and refresh your network address.",
                            "请连接 Wi-Fi 并刷新地址",
                        )
                        .into());
                    }
                    key = config::secret()?;
                    let host = format!("https://{ip}:{}", safari::PORT);
                    ui.set_code(config::qr(&format!("{host}/#{key}")));
                    ui.set_stream_url(host.into());
                } else if action == "receive" {
                    if !ip.is_private() {
                        return Err(tr(
                            "Join Wi-Fi and refresh your network address.",
                            "请连接 Wi-Fi 并刷新地址",
                        )
                        .into());
                    }
                    key = config::camera_key(false)?;
                    let url = config::camera_url(ip, &key);
                    ui.set_code(config::qr(&config::deep_link(&url)));
                    ui.set_stream_url(url.into());
                }
                ui.set_busy(true);
                ui.set_failed(false);
                ui.set_pairing(action == "pair");
                ui.set_demo(action == "demo");
                ui.set_status(tr("Starting…", "正在启动…").into());
                let job = ctx.clone();
                let name = action.to_owned();
                let worker = thread::spawn(move || {
                    let result =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            match name.as_str() {
                                "pair" => device::pair(&job),
                                "mirror" => device::mirror(&job, rx),
                                "safari" => media::camera(&job, ip, &key, Source::Safari),
                                "demo" => media::camera(&job, ip, &key, Source::TestPattern),
                                _ => media::camera(&job, ip, &key, Source::Moblin),
                            }
                        }))
                        .unwrap_or_else(|_| {
                            Err(tr("The connection stopped unexpectedly.", "连接意外停止").into())
                        });
                    let _ = job
                        .tx
                        .send(Event::Done(result.err().map(|e| e.to_string())));
                });
                self.session = Some(Session {
                    ctx,
                    commands,
                    worker: Some(worker),
                    switch: false,
                });
            }
            _ => {}
        }
        Ok(())
    }
    fn event(&mut self, ui: &Desk, event: Event) {
        match event {
            Event::Done(error) => {
                self.swipe = swipe::Swipe::default();
                let Some(session) = self.session.take() else {
                    return;
                };
                let stopped = session.ctx.stopped();
                if session.switch {
                    ui.set_camera(!ui.get_camera())
                }
                drop(session);
                ui.set_paired(device::paired());
                ui.set_busy(false);
                ui.set_pairing(false);
                ui.set_live(false);
                ui.set_demo(false);
                ui.set_code(Default::default());
                ui.set_screen(Default::default());
                ui.set_stream_url("".into());
                ui.set_pin("".into());
                if stopped {
                    idle(ui)
                } else if let Some(e) = error {
                    fail(ui, &e)
                }
            }
            _ if self.session.as_ref().is_none_or(|s| s.ctx.stopped()) => {}
            Event::Status(s) => ui.set_status(s.into()),
            Event::Pin(s) => {
                ui.set_pin(s.into());
                ui.set_status(
                    tr(
                        "Confirm on your iPhone. Keep the code private.",
                        "请在手机上确认，切勿分享配对码",
                    )
                    .into(),
                );
            }
        }
    }
}
fn fail(ui: &Desk, err: &str) {
    ui.set_status(err.into());
    ui.set_failed(true);
}
fn idle(ui: &Desk) {
    ui.set_failed(false);
    ui.set_status(
        if ui.get_camera() {
            tr(
                "Ready to receive video on your local network.",
                "等待开启 · 视频仅在局域网传输",
            )
        } else if ui.get_paired() {
            tr("iPhone paired and ready to connect.", "已保存配对 · 待连接")
        } else {
            tr(
                "To pair, join the same Wi-Fi network.",
                "尚未配对 · 手机与电脑需要在同一网络",
            )
        }
        .into(),
    );
}
fn main() -> Result<()> {
    gst::init()?;
    if std::env::args().nth(1).as_deref() == Some("--self-test") {
        return media::self_test();
    }
    let camera = std::env::args().any(|arg| arg == "--camera");
    let Some(instance) = tray::Instance::open(camera)? else {
        return Ok(());
    };
    let ui = Desk::new().map_err(|e| e.to_string())?;
    ui.set_chinese(lang::chinese());
    ui.set_camera(camera);
    // Allow a restarted session to reopen at the same preset size.
    match std::env::var("MIRA_ZOOM").as_deref() {
        Ok("85") => ui.set_zoom(0.85),
        Ok("115") => ui.set_zoom(1.15),
        _ => {}
    }
    let (commands, menu) = mpsc::channel();
    let tray = tray::start(commands.clone());
    ui.set_has_tray(tray.is_some());
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_has_tray() {
                let _ = slint::quit_event_loop();
            }
        }
        slint::CloseRequestResponse::HideWindow
    });
    let (tx, events) = mpsc::channel();
    let state = Rc::new(RefCell::new(State::default()));
    state.borrow_mut().refresh(&ui);
    ui.set_paired(device::paired());
    idle(&ui);
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_action(move |action| {
        if let Some(ui) = weak.upgrade() {
            st.borrow_mut().end_swipe();
            if action == "quit" {
                let _ = slint::quit_event_loop();
                return;
            }
            if action == "hide" {
                if ui.get_has_tray() {
                    let _ = ui.hide();
                } else {
                    ui.window().set_minimized(true)
                }
                return;
            }
            if let Err(e) = st.borrow_mut().action(&ui, &tx, &action) {
                fail(&ui, &e.to_string());
            }
        }
    });
    let st = state.clone();
    ui.on_scroll(move |x, y, dx, dy, width, height| {
        let mut state = st.borrow_mut();
        if let Some(start) = state
            .swipe
            .push([x, y], [dx, dy], [width, height], Instant::now())
        {
            state.send(start);
        }
    });
    let st = state.clone();
    ui.on_touch(move |kind, x, y| {
        let mut state = st.borrow_mut();
        if kind == "contact" {
            state.end_swipe();
        }
        if kind == "move"
            && state
                .last_move
                .is_some_and(|v| v.elapsed() < Duration::from_millis(16))
        {
            return;
        }
        state.last_move = Some(Instant::now());
        state.send(Input::Touch(
            if kind == "release" {
                "release"
            } else {
                "contact"
            },
            x,
            y,
        ));
    });
    let st = state.clone();
    ui.on_type_key(move |s| {
        if let Some(command) = mirror::ascii_key(&s) {
            st.borrow().send(command);
        }
    });
    let timer = slint::Timer::default();
    let (weak, st) = (ui.as_weak(), state.clone());
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(25),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            for cmd in menu.try_iter().chain(instance.command()) {
                if !matches!(cmd, "quit" | "stop" | "hide") {
                    if ui.window().is_visible() && !ui.window().is_minimized() {
                        let _ = ui.hide();
                    }
                    let _ = ui.show();
                    ui.window().set_minimized(false);
                }
                match cmd {
                    "settings" => ui.set_settings(true),
                    "connect" => {
                        ui.set_settings(false);
                        if ui.get_camera() {
                            ui.invoke_action("switch".into());
                        }
                        if ui.get_busy() && ui.get_camera() {
                            st.borrow_mut().connect_after_stop = true;
                        } else if !ui.get_busy() {
                            ui.invoke_action(
                                if ui.get_paired() { "mirror" } else { "pair" }.into(),
                            );
                        }
                    }
                    "camera" => {
                        ui.set_settings(false);
                        if !ui.get_camera() {
                            ui.invoke_action("switch".into());
                        }
                    }
                    "show" => {}
                    other => ui.invoke_action(other.into()),
                }
            }
            let mut state = st.borrow_mut();
            for event in events.try_iter() {
                state.event(&ui, event)
            }
            if ui.get_settings() {
                state.end_swipe();
            } else if let Some(touch) = state.swipe.tick(Instant::now()) {
                state.send(touch);
            }
            if state.connect_after_stop && state.session.is_none() {
                state.connect_after_stop = false;
                let _ = commands.send("connect");
            }
            if let Some(session) = &state.session {
                let next = session.ctx.frame.lock().unwrap().take();
                if let Some(f) = next {
                    ui.set_ratio(f.width as f32 / f.height as f32);
                    let pixels = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
                        &f.pixels, f.width, f.height,
                    );
                    ui.set_screen(slint::Image::from_rgb8(pixels));
                    ui.set_live(true);
                }
            }
        },
    );
    ui.show().map_err(|e| e.to_string())?;
    if std::env::args().any(|a| a == "--connect") && ui.get_paired() && !camera {
        ui.invoke_action("mirror".into());
    }
    slint::run_event_loop_until_quit().map_err(|e| e.to_string())?;
    state.borrow_mut().session.take();
    Ok(())
}
