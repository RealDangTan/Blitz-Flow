//! Finding a newer version on the project's release page and fetching it. Nothing about the user is sent.
use crate::tr;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

const LIST: &str = "https://api.github.com/repos/RealDangTan/Blitz-Flow/releases?per_page=10";
const FILES: &str = "https://github.com/RealDangTan/Blitz-Flow/releases/download/";
const LARGEST: u64 = 400 << 20;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub version: String,
    /// The page with this version, for systems where the user installs it by hand.
    pub page: String,
    pub url: String,
    pub size: u64,
    /// Lower-case hex, as GitHub computed it when the file was uploaded.
    pub sha256: String,
}

fn parts(v: &str) -> Option<[u32; 3]> {
    let mut n = v.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let r = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(r)
}

/// The newest version above `now` that has a complete, checkable file ending in `suffix`, from a place we trust.
pub fn pick(list: &Value, now: &str, suffix: &str, from: &str) -> Option<Found> {
    let now = parts(now)?;
    list.as_array()?.iter().filter(|r| r["draft"] != true).filter_map(|r| {
        let v = parts(r["tag_name"].as_str()?).filter(|v| *v > now)?;
        let a = r["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(suffix)) && a["state"] == "uploaded")?;
        let sha256 = a["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
        let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(from))?.to_string();
        let size = a["size"].as_u64().filter(|s| (1..=LARGEST).contains(s))?;
        (sha256.len() == 64).then(|| (v, Found { version: v.map(|n| n.to_string()).join("."), page: format!("https://github.com/RealDangTan/Blitz-Flow/releases/tag/v{}.{}.{}", v[0], v[1], v[2]), url, size, sha256 }))
    }).max_by_key(|(v, _)| *v).map(|(_, f)| f)
}

fn agent(total: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(15))).timeout_global(Some(total)).user_agent("BlitzFlow").build().into()
}

/// `test` replaces GitHub with a local server.
pub fn check(now: &str, suffix: &str, test: Option<&str>) -> Result<Option<Found>, String> {
    let mut r = agent(Duration::from_secs(30)).get(test.unwrap_or(LIST)).call().map_err(|e| match e {
        ureq::Error::StatusCode(403 | 429) => tr("GitHub is busy. Try again in an hour.", "GitHub đang bận. Thử lại sau một giờ."),
        _ => tr("Could not check for a new version. Check your connection.", "Không kiểm tra được bản mới. Xem lại mạng."),
    })?;
    let v: Value = r.body_mut().read_json().map_err(|_| tr("GitHub sent something unexpected. Try again later.", "GitHub trả về dữ liệu lạ. Thử lại sau."))?;
    Ok(pick(&v, now, suffix, test.and_then(|t| t.rsplit_once('/')).map_or(FILES, |t| t.0)))
}

/// Downloads to `to`. The file only appears there once all of it has arrived and matches its hash.
pub fn fetch(f: &Found, to: &Path, mut tell: impl FnMut(u8)) -> Result<(), String> {
    let part = to.with_extension("part");
    let r = (|| {
        let lost = |_| tr("The connection was lost during the download. Try again.", "Mất mạng khi đang tải. Thử lại.");
        let disk = |e: std::io::Error| tr!("Could not save the file ({e}).", "Không lưu được file ({e}).");
        std::fs::create_dir_all(to.parent().ok_or("")?).map_err(disk)?;
        let mut res = agent(Duration::from_secs(1800)).get(&f.url).call().map_err(|_| tr("Could not download. Check your connection.", "Không tải được. Xem lại mạng."))?;
        let mut from = res.body_mut().as_reader().take(f.size + 1);
        let (mut out, mut hash, mut got, mut b, mut pc) = (std::fs::File::create(&part).map_err(disk)?, Sha256::new(), 0u64, vec![0u8; 1 << 16], 255);
        loop {
            let n = from.read(&mut b).map_err(lost)?;
            if n == 0 {
                break;
            }
            hash.update(&b[..n]);
            out.write_all(&b[..n]).map_err(disk)?;
            got += n as u64;
            let p = (got * 100 / f.size).min(100) as u8;
            if p != pc {
                pc = p;
                tell(p);
            }
        }
        out.sync_all().map_err(disk)?;
        drop(out);
        if got != f.size || hash.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() != f.sha256 {
            return Err(tr("The download was damaged and has been thrown away. Try again.", "File tải về không khớp nên đã bỏ. Thử lại.").into());
        }
        std::fs::rename(&part, to).map_err(disk)
    })();
    if r.is_err() {
        std::fs::remove_file(&part).ok();
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn rel(tag: &str, name: &str, x: Value) -> Value {
        let mut a = json!({"name": name, "state": "uploaded", "size": 3, "digest": format!("sha256:{}", "a".repeat(64)), "browser_download_url": format!("{FILES}{tag}/{name}")});
        a.as_object_mut().unwrap().extend(x.as_object().unwrap().clone());
        json!({"tag_name": tag, "draft": false, "prerelease": true, "assets": [a]})
    }
    #[test]
    fn takes_the_newest_complete_version() {
        let s = "_x64-setup.exe";
        let go = |l: Value, now: &str| pick(&l, now, s, FILES).map(|f| f.version);
        let l = json!([rel("v0.9.0", "B_x64-setup.exe", json!({})), rel("v0.10.0", "B_x64-setup.exe", json!({})), rel("v0.2.0", "B_x64-setup.exe", json!({}))]);
        assert_eq!(go(l.clone(), "0.1.0").as_deref(), Some("0.10.0"));
        assert_eq!(go(l.clone(), "0.10.0"), None);
        assert_eq!(go(l, "1.0.0"), None);
        // not for this system, not finished, no hash, from elsewhere, odd names, absurd size
        for (tag, name, x) in [("v2.0.0", "B.dmg", json!({})), ("v2.0.0", "B_x64-setup.exe", json!({"state": "starter"})), ("v2.0.0", "B_x64-setup.exe", json!({"digest": null})), ("v2.0.0", "B_x64-setup.exe", json!({"browser_download_url": "https://example.com/B_x64-setup.exe"})), ("nightly", "B_x64-setup.exe", json!({})), ("v2.0.0-rc1", "B_x64-setup.exe", json!({})), ("v2.0.0", "B_x64-setup.exe", json!({"size": 1u64 << 40}))] {
            assert_eq!(go(json!([rel(tag, name, x.clone())]), "0.1.0"), None, "{tag} {name} {x}");
        }
        assert_eq!(go(json!({"message": "rate limit"}), "0.1.0"), None);
    }
    #[test]
    fn keeps_only_a_file_that_matches() {
        let serve = |body: &'static [u8]| {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let a = format!("http://{}/f", l.local_addr().unwrap());
            std::thread::spawn(move || {
                let (mut s, _) = l.accept().unwrap();
                let _ = s.read(&mut [0; 8192]);
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let _ = s.write_all(body);
            });
            a
        };
        let d = std::env::temp_dir().join(format!("blitz-update-{}", std::process::id()));
        let to = d.join("setup.exe");
        let f = |url| Found { version: "1.0.0".into(), page: String::new(), url, size: 3, sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into() };
        for bad in [&b"abd"[..], b"ab", b"abcd"] {
            assert!(fetch(&f(serve(bad)), &to, |_| {}).is_err());
            assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        }
        let mut last = 0;
        fetch(&f(serve(b"abc")), &to, |p| last = p).unwrap();
        assert_eq!((std::fs::read(&to).unwrap().as_slice(), last), (&b"abc"[..], 100));
        std::fs::remove_dir_all(d).ok();
    }
}
