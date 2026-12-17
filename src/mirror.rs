// Local transport for the pinned adapter. H.265 is decoded in GStreamer;
// the screen, coordinate conversion and input controls belong to the Rust UI.
use crate::lang::tr;
use crate::{media::Video, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use gst::prelude::*;
use serde_json::{json, Value};
use std::{
    io::Read,
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

pub enum Input {
    Touch(&'static str, f32, f32),
    Button(&'static str),
    Language,
    Key(u8),
    ShiftKey(u8),
}

pub fn ascii_key(text: &str) -> Option<Input> {
    let [key] = *text.as_bytes() else { return None };
    match key {
        b'a'..=b'z' => Some(Input::Key(key - b'a' + 4)),
        b'A'..=b'Z' => Some(Input::ShiftKey(key - b'A' + 4)),
        b'1'..=b'9' => Some(Input::Key(key - b'1' + 30)),
        b'0' => Some(Input::Key(39)),
        b' ' => Some(Input::Key(44)),
        _ => {
            const PLAIN: &[u8] = br#"-=[]\;'`,./"#;
            const SHIFT: &[u8] = br#"_+{}|:"~<>?"#;
            let codes = [45, 46, 47, 48, 49, 51, 52, 53, 54, 55, 56];
            if let Some(i) = PLAIN.iter().position(|k| *k == key) {
                return Some(Input::Key(codes[i]));
            }
            if let Some(i) = SHIFT.iter().position(|k| *k == key) {
                return Some(Input::ShiftKey(codes[i]));
            }
            b"!@#$%^&*()"
                .iter()
                .position(|k| *k == key)
                .map(|i| Input::ShiftKey(30 + i as u8))
        }
    }
}
fn coords(x: f32, y: f32, rotation: i32) -> (u16, u16) {
    let (x, y) = match rotation.rem_euclid(360) {
        90 => (y, 1. - x),
        180 => (1. - x, 1. - y),
        270 => (1. - y, x),
        _ => (x, y),
    };
    let hid = |v: f32| (v.clamp(0., 1.) * 65535.).round() as u16;
    (hid(x), hid(y))
}
#[derive(Clone)]
struct Api {
    base: String,
    auth: String,
    agent: ureq::Agent,
}
impl Api {
    fn new(port: u16, password: &str) -> Self {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(2)))
            .timeout_recv_response(Some(Duration::from_secs(15)))
            .build()
            .new_agent();
        Self {
            base: format!("http://127.0.0.1:{port}"),
            auth: format!("Basic {}", STANDARD.encode(format!("desk:{password}"))),
            agent,
        }
    }
    fn post(&self, path: &str, body: Value) -> Result<()> {
        self.agent
            .post(format!("{}/{}", self.base, path))
            .header("Authorization", &self.auth)
            .config()
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .send_json(&body)?
            .body_mut()
            .read_to_vec()?;
        Ok(())
    }
    fn input(&self, input: Input, rotation: i32) -> Result<()> {
        let keys = |usages: &[u8]| -> Result<()> {
            self.post("key", json!({"usages":usages}))?;
            thread::sleep(Duration::from_millis(30));
            self.post("key", json!({"usages":[]}))
        };
        match input {
            Input::Button(name) => self.post("button", json!({"name":name,"state":"press"})),
            Input::Touch(kind, x, y) => {
                let (x, y) = coords(x, y, rotation);
                self.post("touch", json!({"type":kind,"x":x,"y":y}))
            }
            Input::Language => keys(&[0xe0, 44]),
            Input::Key(code) => keys(&[code]),
            Input::ShiftKey(code) => keys(&[0xe1, code]),
        }
    }
    fn get(&self, path: &str) -> Result<ureq::Body> {
        Ok(self
            .agent
            .get(format!("{}/{}", self.base, path))
            .header("Authorization", &self.auth)
            .call()?
            .into_body())
    }
}
fn configure(src: &gst_app::AppSrc, config: &Value) -> Result<()> {
    let description = config["description"].as_str().ok_or(tr(
        "Missing HEVC parameters from iPhone.",
        "手机未提供 HEVC 解码参数",
    ))?;
    let bytes = STANDARD.decode(description)?;
    if bytes.len() < 23 || bytes[0] != 1 {
        return Err(tr("Invalid HEVC parameters.", "无效的 HEVC 解码参数").into());
    }
    let caps = gst::Caps::builder("video/x-h265")
        .field("stream-format", "hvc1")
        .field("alignment", "au")
        .field("codec_data", gst::Buffer::from_mut_slice(bytes))
        .build();
    src.set_caps(Some(&caps));
    Ok(())
}
fn packet(stream: &mut impl Read) -> Result<(u8, Vec<u8>)> {
    let mut header = [0; 5];
    stream.read_exact(&mut header)?;
    let len = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
    if !(2..=16 * 1024 * 1024).contains(&len) {
        return Err(tr("Invalid video frame length.", "视频帧长度无效").into());
    }
    let mut payload = vec![0; len - 1];
    stream.read_exact(&mut payload)?;
    Ok((header[4], payload))
}
fn receive(api: Api, src: gst_app::AppSrc, events: mpsc::Sender<i32>) -> Result<()> {
    let config: Value = api.get("codec")?.read_json()?;
    configure(&src, &config)?;
    let rotation = |v: &Value| v["rotation"].as_i64().unwrap_or(0) as i32;
    events.send(rotation(&config["display"]))?;
    let mut stream = api.get("stream.bin")?.into_reader();
    loop {
        let (kind, body) = packet(&mut stream)?;
        match kind {
            0..=2 => {
                let mut buf = gst::Buffer::from_mut_slice(body);
                if kind == 2 {
                    buf.get_mut().unwrap().set_flags(gst::BufferFlags::DISCONT)
                }
                src.push_buffer(buf)?;
            }
            3 => {
                let config: Value = serde_json::from_slice(&body)?;
                configure(&src, &config)?;
                events.send(rotation(&config["display"]))?;
            }
            4 => events.send(rotation(&serde_json::from_slice(&body)?))?,
            5 => {
                let info: Value = serde_json::from_slice(&body)?;
                if info["disconnected"] == true {
                    return Err(tr("iPhone connection lost.", "手机连接已断开").into());
                }
            }
            _ => {}
        }
    }
}
pub fn view(
    ctx: &Context,
    inputs: Receiver<Input>,
    port: u16,
    password: &str,
    mut exited: impl FnMut() -> Result<bool>,
) -> Result<()> {
    let api = Api::new(port, password);
    let (player, src) = Video::screen()?;
    let turn = player.pipeline.by_name("turn").unwrap();
    let (tx, rx) = mpsc::channel();
    let video_api = api.clone();
    let recv = thread::spawn(move || receive(video_api, src, tx));
    let mut rotation = 0;
    let mut connected = false;
    let start = std::time::Instant::now();
    while !ctx.stopped() {
        if exited()? {
            return Err(tr("iPhone disconnected.", "手机已断开").into());
        }
        if recv.is_finished() {
            return recv
                .join()
                .map_err(|_| tr("Video stream interrupted.", "视频连接线程异常"))?;
        }
        for r in rx.try_iter() {
            rotation = r.rem_euclid(360);
            turn.set_property_from_str(
                "video-direction",
                match rotation {
                    90 => "90r",
                    180 => "180",
                    270 => "90l",
                    _ => "identity",
                },
            );
        }
        if let Some(frame) = player.frame()? {
            if !connected {
                connected = true;
                ctx.status(tr(
                    "Connected. Click or drag to control your iPhone.",
                    "已连接 · 点击或拖动手机画面即可操作",
                ));
            }
            ctx.present(frame);
        }
        if !connected && start.elapsed() > Duration::from_secs(25) {
            return Err(tr(
                "No video received. Unlock your iPhone and retry.",
                "没有收到可解码的画面，请解锁手机并重试",
            )
            .into());
        }
        for command in inputs.try_iter().take(16) {
            if ctx.stopped() {
                break;
            }
            api.input(command, rotation).map_err(|_| {
                tr(
                    "Could not send input. Disconnected.",
                    "发送操作失败，连接已停止",
                )
            })?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotate_touch() {
        assert_eq!(coords(0., 1., 0), (0, 65535));
        assert_eq!(coords(0., 0., 90), (0, 65535));
        assert_eq!(coords(0., 0., -90), (65535, 0));
        assert_eq!(coords(0.5, 2., 180), (32768, 0));
    }
    #[test]
    fn packet_bounds() {
        assert_eq!(
            packet(&mut &[0, 0, 0, 3, 1, 7, 8][..]).unwrap(),
            (1, vec![7, 8])
        );
        for mut b in [
            &[0, 0, 0, 0, 0][..],
            &[0xff, 0xff, 0xff, 0xff, 1],
            &[0, 0, 0, 3, 0, 1],
        ] {
            assert!(packet(&mut b).is_err());
        }
    }
}
