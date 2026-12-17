// pymobiledevice3 is a pinned, isolated local adapter to Apple's CoreDevice services.
// Keep pairing records in this application's directory. No usbmux discovery/fallback.
use crate::lang::tr;
use crate::{config, Context, Event, Result};
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

pub fn python() -> Result<PathBuf> {
    if let Some(p) = env::var_os("IPHONE_DESK_PYTHON") {
        return Ok(p.into());
    }
    for base in env::current_exe()?.ancestors().skip(1).take(4) {
        let path = base.join(".venv/bin/python");
        if path.is_file() {
            return Ok(path);
        }
    }
    Err(tr(
        "Wireless adapter missing. Run setup.sh first.",
        "缺少无线适配器，请先运行 setup.sh",
    )
    .into())
}
fn record() -> Result<String> {
    let folder = config::state_dir()?.join("pymobiledevice3");
    let mut found = vec![];
    if let Ok(entries) = fs::read_dir(folder) {
        for e in entries.flatten() {
            let name = e.file_name();
            if let Some(id) = name
                .to_str()
                .and_then(|s| s.strip_prefix("remote_"))
                .and_then(|s| s.strip_suffix(".plist"))
            {
                if !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                    found.push((e.metadata()?.modified()?, id.to_owned()))
                }
            }
        }
    }
    found.sort();
    found.pop().map(|(_, id)| id).ok_or_else(|| {
        tr(
            "Select Pair over Wi-Fi first.",
            "尚未配对，请先选择「无线配对」",
        )
        .into()
    })
}
pub fn paired() -> bool {
    record().is_ok()
}

struct Adapter {
    child: Child,
    lines: Receiver<String>,
    problem: Option<&'static str>,
}
impl Drop for Adapter {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            return;
        }
        // Signal the specific unreaped child so it releases the phone's capture session.
        unsafe {
            libc::kill(self.child.id() as i32, libc::SIGTERM);
        }
        for _ in 0..60 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Adapter {
    fn start(args: &[&str], password: Option<&str>) -> Result<Self> {
        let root = config::state_dir()?;
        let mut cmd = Command::new(python()?);
        cmd.env("HOME", &root)
            .env("XDG_DATA_HOME", &root)
            .env_remove("SUDO_USER")
            .env("NO_COLOR", "1")
            .env("TERM", "dumb")
            .args(["-I", "-u"]);
        for (key, _) in env::vars_os() {
            if key.to_string_lossy().starts_with("PYMOBILEDEVICE3_") {
                cmd.env_remove(key);
            }
        }
        // Local HTTP proxies can drop Apple's TSS POST. Keep the user's
        // proxy for downloads. Scope the exception to the mounter subprocess.
        if args.first() == Some(&"mounter") {
            let mut hosts = Vec::new();
            for var in ["no_proxy", "NO_PROXY"] {
                if let Ok(val) = env::var(var) {
                    hosts.extend(
                        val.split(',')
                            .map(str::trim)
                            .filter(|h| !h.is_empty())
                            .map(str::to_owned),
                    );
                }
            }
            hosts.push("gs.apple.com".into());
            let hosts = hosts.join(",");
            cmd.env("no_proxy", &hosts).env("NO_PROXY", &hosts);
        }
        if password.is_some() {
            // Avoid exposing the temporary API secret via process arguments.
            cmd.args(["-c","import sys; from pymobiledevice3.__main__ import main; sys.argv += ['--password',sys.stdin.readline().strip()]; sys.exit(main())"]);
        } else {
            cmd.args(["-m", "pymobiledevice3"]);
        }
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Only async-signal-safe operations in the post-fork child.
        unsafe {
            cmd.pre_exec(|| {
                libc::umask(0o077);
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        let (tx, lines) = mpsc::channel();
        let mut adapter = Self {
            child,
            lines,
            problem: None,
        };
        let mut stdin = adapter.child.stdin.take().unwrap();
        if let Some(pass) = password {
            writeln!(stdin, "{pass}")?;
        }
        let out = adapter.child.stdout.take().unwrap();
        let err = adapter.child.stderr.take().unwrap();
        for input in [
            Box::new(out) as Box<dyn std::io::Read + Send>,
            Box::new(err),
        ] {
            let tx = tx.clone();
            thread::spawn(move || {
                for line in BufReader::new(input).lines().map_while(|r| r.ok()) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            });
        }
        Ok(adapter)
    }
    fn poll(&mut self, ctx: &Context) -> Result<bool> {
        let exit = self.child.try_wait()?;
        for line in self.lines.try_iter() {
            if let Some(pin) = pair_pin(&line) {
                let _ = ctx.tx.send(Event::Pin(pin.into()));
            }
            let lower = line.to_lowercase();
            for (key, message) in [
                (
                    "timed out",
                    tr(
                        "Timed out. Unlock your iPhone and check Wi-Fi.",
                        "连接超时，请确认手机已解锁并处于同一无线网络",
                    ),
                ),
                (
                    "did not answer",
                    tr(
                        "iPhone not found. Unlock it and check Wi-Fi and network isolation.",
                        "未发现已配对的 iPhone，请解锁并检查同一 Wi-Fi 和局域网隔离",
                    ),
                ),
                (
                    "camera or microphone",
                    tr(
                        "Close iPhone apps using the camera or microphone.",
                        "请先退出手机上使用相机或麦克风的应用",
                    ),
                ),
                (
                    "failed to query",
                    tr(
                        "Developer image download failed. Check your internet connection.",
                        "无法下载开发者映像，请检查互联网连接",
                    ),
                ),
                (
                    "developer mode is disabled",
                    tr(
                        "Enable Developer Mode on your iPhone.",
                        "请先在 iPhone 开启开发者模式",
                    ),
                ),
                (
                    "proxyerror",
                    tr(
                        "Cannot reach the signing service. Check proxy settings.",
                        "无法通过代理访问签名服务，请检查网络",
                    ),
                ),
                (
                    "tss refused",
                    tr(
                        "Apple rejected the developer image. Check iOS compatibility.",
                        "Apple 未批准开发者映像，请确认 iOS 版本兼容",
                    ),
                ),
                (
                    "signing server (tss) refused",
                    tr(
                        "Apple rejected the developer image. Check iOS compatibility.",
                        "Apple 未批准开发者映像，请确认 iOS 版本兼容",
                    ),
                ),
                (
                    "no such option",
                    tr(
                        "Incompatible adapter. Run setup.sh.",
                        "适配器版本不兼容，请运行 setup.sh",
                    ),
                ),
                (
                    "no module named",
                    tr(
                        "Adapter installation incomplete. Run setup.sh.",
                        "无线适配器安装不完整，请运行 setup.sh",
                    ),
                ),
                (
                    "lockederror",
                    tr("Unlock your iPhone and retry.", "请在 iPhone 上解锁后重试"),
                ),
            ] {
                if lower.contains(key) {
                    self.problem = Some(message);
                }
            }
        }
        match exit {
            None => Ok(false),
            Some(status) if status.success() => Ok(true),
            Some(_) => Err(self
                .problem
                .unwrap_or(tr(
                    "Connection failed. Check Developer Mode, Wi-Fi and lock status.",
                    "无线连接失败，请检查开发者模式、手机解锁状态和网络后重试",
                ))
                .into()),
        }
    }
    fn run(mut self, ctx: &Context, timeout: u64) -> Result<()> {
        let start = Instant::now();
        while !ctx.stopped() {
            if self.poll(ctx)? {
                return Ok(());
            }
            if start.elapsed() > Duration::from_secs(timeout) {
                return Err(tr(
                    "Timed out. Check your network and retry.",
                    "操作超时，请检查网络后重试",
                )
                .into());
            }
            thread::sleep(Duration::from_millis(100))
        }
        Ok(())
    }
}
fn pair_pin(line: &str) -> Option<&str> {
    let code = line.split_once("Enter this code on your device:")?.1.trim();
    (code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit())).then_some(code)
}
pub fn pair(ctx: &Context) -> Result<()> {
    ctx.status(tr(
        "Select Mira on your iPhone.",
        "准备无线配对 · 请在 iPhone 上选中 Mira",
    ));
    Adapter::start(
        &["remote", "pair-host", "--name", "Mira", "--timeout", "180"],
        None,
    )?
    .run(ctx, 200)?;
    if !ctx.stopped() {
        record()?;
        ctx.status(tr(
            "Paired. Click Connect iPhone to start mirroring.",
            "配对成功 · 点击「连接手机」开始镜像",
        ));
    }
    Ok(())
}

pub fn mirror(ctx: &Context, inputs: Receiver<crate::mirror::Input>) -> Result<()> {
    let id = record()?;
    ctx.status(tr(
        "Looking for your iPhone and preparing the developer image…",
        "通过 Wi-Fi 查找手机，准备开发者映像…",
    ));
    Adapter::start(
        &["mounter", "auto-mount", "--remotepairing", "--udid", &id],
        None,
    )?
    .run(ctx, 240)?;
    if ctx.stopped() {
        return Ok(());
    }
    ctx.status(tr(
        "Connected. Waiting for video…",
        "已连接开发者服务，等待手机画面…",
    ));
    let socket = TcpListener::bind(("127.0.0.1", 0))?;
    let port = socket.local_addr()?.port();
    let password = config::secret()?;
    drop(socket);
    let mut adapter = Adapter::start(
        &[
            "developer",
            "core-device",
            "display",
            "serve-web",
            "--remotepairing",
            "--udid",
            &id,
            "--bind",
            "127.0.0.1",
            "--http-port",
            &port.to_string(),
            "--no-audio",
        ],
        Some(&password),
    )?;
    let start = Instant::now();
    while !ctx.stopped() {
        if adapter.poll(ctx)? {
            return Err(tr("Device disconnected.", "设备已断开").into());
        }
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        if start.elapsed() > Duration::from_secs(55) {
            return Err(tr(
                "No video. Unlock your iPhone and close Camera.",
                "设备未返回画面，请解锁并关闭相机后重试",
            )
            .into());
        }
        thread::sleep(Duration::from_millis(150));
    }
    if ctx.stopped() {
        return Ok(());
    }
    crate::mirror::view(ctx, inputs, port, &password, || adapter.poll(ctx))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pins() {
        assert_eq!(
            pair_pin("  Enter this code on your device: 035429 "),
            Some("035429")
        );
        assert_eq!(pair_pin("identifier=123456"), None);
        assert_eq!(pair_pin("Enter this code on your device: 1234567"), None);
    }
}
