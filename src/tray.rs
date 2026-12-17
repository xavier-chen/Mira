use crate::lang::tr;
use ksni::blocking::TrayMethods;
use std::{io, os::unix::net::UnixDatagram, path::PathBuf, sync::mpsc::Sender};
pub struct Tray(Sender<&'static str>);
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "mira-iphone".into()
    }
    fn title(&self) -> String {
        tr("Mira", "映屿 · Mira").into()
    }
    fn icon_name(&self) -> String {
        "phone-symbolic".into()
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.0.send("show");
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let item = |name: &str, cmd: &'static str| {
            StandardItem {
                label: name.to_owned(),
                activate: Box::new(move |t: &mut Self| {
                    let _ = t.0.send(cmd);
                }),
                ..Default::default()
            }
            .into()
        };
        vec![
            item(tr("Show Mira", "显示映屿"), "show"),
            item(tr("Hide to tray", "收起到托盘"), "hide"),
            MenuItem::Separator,
            item(tr("Connect iPhone", "连接 iPhone"), "connect"),
            item(tr("Wireless webcam", "无线摄像头"), "camera"),
            item(tr("Disconnect", "断开连接"), "stop"),
            MenuItem::Separator,
            item(tr("Settings", "设置"), "settings"),
            item(tr("Quit Mira", "退出映屿"), "quit"),
        ]
    }
}
pub fn start(commands: Sender<&'static str>) -> Option<ksni::blocking::Handle<Tray>> {
    if std::env::var_os("MIRA_NO_TRAY").is_some() {
        return None;
    }
    Tray(commands).spawn().ok()
}
// A second launcher click should bring back a hidden phone, not create another connection.
pub struct Instance(UnixDatagram, PathBuf);
impl Instance {
    pub fn open(camera: bool) -> io::Result<Option<Self>> {
        let path = crate::config::state_dir()?.join("instance.sock");
        if path.exists() {
            let client = UnixDatagram::unbound()?;
            let cmd: &[u8] = if camera { b"camera" } else { b"show" };
            match client.send_to(cmd, &path) {
                Ok(_) => return Ok(None),
                Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                    std::fs::remove_file(&path)?
                }
                Err(e) => return Err(e),
            }
        }
        let sock = UnixDatagram::bind(&path)?;
        sock.set_nonblocking(true)?;
        Ok(Some(Self(sock, path)))
    }
    pub fn command(&self) -> Option<&'static str> {
        let mut buf = [0; 16];
        let len = self.0.recv(&mut buf).ok()?;
        Some(if &buf[..len] == b"camera" {
            "camera"
        } else {
            "show"
        })
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.1);
    }
}
