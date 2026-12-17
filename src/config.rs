use crate::lang::tr;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Read},
    net::Ipv4Addr,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::PathBuf,
    process::Command,
};

pub fn state_dir() -> io::Result<PathBuf> {
    let dir = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
        .ok_or_else(|| io::Error::other(tr("Home directory not found.", "找不到用户目录")))?
        .join("iphone-desk");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    Ok(dir)
}

pub fn secret() -> io::Result<String> {
    let mut bytes = [0; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn camera_key(renew: bool) -> io::Result<String> {
    let path = state_dir()?.join("camera.key");
    if !renew && path.exists() {
        let s = fs::read_to_string(&path)?;
        if s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(s);
        }
        return Err(io::Error::other(tr(
            "Invalid camera key. Reset the key.",
            "密钥文件损坏，请重置密钥",
        )));
    }
    let key = secret()?;
    let temp = path.with_extension("new");
    fs::write(&temp, &key)?;
    fs::set_permissions(&temp, fs::Permissions::from_mode(0o600))?;
    fs::rename(&temp, &path)?;
    Ok(key)
}

pub fn addresses() -> Vec<Ipv4Addr> {
    let mut found = vec![];
    if let Ok(out) = Command::new("ip")
        .args(["-j", "-4", "addr", "show", "up"])
        .output()
    {
        let data: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap_or_default();
        for dev in data {
            let name = dev["ifname"].as_str().unwrap_or_default();
            if !(name.starts_with("wl")
                || name.starts_with("en")
                || name.starts_with("eth")
                || std::path::Path::new("/sys/class/net")
                    .join(name)
                    .join("wireless")
                    .exists())
            {
                continue;
            }
            for item in dev["addr_info"].as_array().into_iter().flatten() {
                if let Some(ip) = item["local"]
                    .as_str()
                    .and_then(|s| s.parse::<Ipv4Addr>().ok())
                    .filter(|a| a.is_private())
                {
                    found.push((!name.starts_with("wl"), ip));
                }
            }
        }
    }
    found.sort();
    found.into_iter().map(|(_, ip)| ip).collect()
}

pub const PORT: u16 = 9710;
pub fn camera_url(addr: Ipv4Addr, key: &str) -> String {
    format!("srt://{addr}:{PORT}?passphrase={key}&pbkeylen=16")
}
pub fn deep_link(url: &str) -> String {
    let settings = json!({
        "streams": [{
            "name":"iPhone Desk", "url":url,
            "video":{"codec":"H.264/AVC", "resolution":"1280x720", "fps":30, "bitrate":3500000}
        }]
    })
    .to_string();
    format!(
        "moblin://?{}",
        utf8_percent_encode(&settings, NON_ALPHANUMERIC)
    )
}

pub fn qr(link: &str) -> slint::Image {
    use qrcode::{Color, QrCode};
    let Ok(code) = QrCode::new(link) else {
        return Default::default();
    };
    let n = code.width() + 8;
    let mut img = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(n as u32, n as u32);
    img.make_mut_bytes().fill(255);
    for (i, rgb) in img
        .make_mut_bytes()
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (x, y) = (i % n, i / n);
        if x >= 4 && y >= 4 && x < n - 4 && y < n - 4 && code[(x - 4, y - 4)] == Color::Dark {
            rgb.fill(10)
        }
    }
    slint::Image::from_rgb8(img)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qr_import_roundtrip() {
        let url = camera_url([192, 168, 0, 2].into(), &secret().unwrap());
        let data = deep_link(&url);
        let s = percent_encoding::percent_decode_str(data.strip_prefix("moblin://?").unwrap())
            .decode_utf8()
            .unwrap();
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["streams"][0]["url"], url);
        assert!(qrcode::QrCode::new(data).is_ok());
    }
}
