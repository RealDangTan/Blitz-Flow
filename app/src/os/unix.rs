//! macOS and Linux (X11). Shortcuts come from the system's own shortcut service, so the hold key is a combination.
use super::{Paste, Target};
use blitz_core::{hotkey::{Action, Binds, Kind}, tr};
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use std::time::Duration;

#[cfg(target_os = "macos")]
const MAIN: Key = Key::Meta;
#[cfg(target_os = "linux")]
const MAIN: Key = Key::Control;

fn run(cmd: &str, a: &[&str]) -> Option<String> {
    let o = std::process::Command::new(cmd).args(a).output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (o.status.success() && !s.is_empty()).then_some(s)
}

/// The first of the user's languages, as in ("vi-VN", "en-VN").
#[cfg(target_os = "macos")]
pub fn vietnamese() -> bool {
    run("defaults", &["read", "-g", "AppleLanguages"]).is_some_and(|s| s.trim_start_matches(|c: char| !c.is_alphabetic()).starts_with("vi"))
}
#[cfg(target_os = "linux")]
pub fn vietnamese() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).is_some_and(|v| v.starts_with("vi"))
}

#[cfg(target_os = "macos")]
pub fn target() -> Target {
    let s = run("lsappinfo", &["front"]).and_then(|a| run("lsappinfo", &["info", "-only", "name", "-only", "pid", &a])).unwrap_or_default();
    let get = |k: &str| s.lines().find(|l| l.contains(k)).and_then(|l| l.split_once('=')).map_or(String::new(), |x| x.1.trim_matches(['"', ' ']).to_string());
    let p = get("pid").parse().unwrap_or(0);
    Target { app: get("LSDisplayName"), win: p, own: p == std::process::id() as isize }
}
#[cfg(target_os = "linux")]
pub fn target() -> Target {
    let win = run("xdotool", &["getactivewindow"]).and_then(|s| s.parse().ok()).unwrap_or(0);
    let id = win.to_string();
    let p = run("xdotool", &["getwindowpid", &id]).and_then(|s| s.parse::<u32>().ok());
    let c = run("xdotool", &["getwindowclassname", &id]).unwrap_or_default();
    Target { app: c, win, own: p == Some(std::process::id()) }
}

fn combo(c: char) -> bool {
    let go = || -> Option<()> {
        let mut e = Enigo::new(&Settings::default()).ok()?;
        e.key(MAIN, Direction::Press).ok()?;
        let r = e.key(Key::Unicode(c), Direction::Click);
        e.key(MAIN, Direction::Release).ok()?;
        r.ok()
    };
    // fingers may still be on the shortcut
    std::thread::sleep(Duration::from_millis(120));
    go().is_some()
}

pub fn copy(s: &str) {
    let s = s.to_string();
    // on X11 the text lives only as long as its owner, so someone has to stay
    std::thread::spawn(move || {
        if let Ok(mut c) = arboard::Clipboard::new() {
            #[cfg(target_os = "linux")]
            {
                use arboard::SetExtLinux;
                c.set().wait().text(s).ok();
            }
            #[cfg(not(target_os = "linux"))]
            c.set_text(s).ok();
        }
    });
}

pub fn paste(text: &str, to: &Target) -> Paste {
    let now = target();
    if to.win != 0 && now.win != 0 && now.win != to.win {
        return Paste::Moved;
    }
    let old = arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok());
    copy(text);
    std::thread::sleep(Duration::from_millis(60));
    if !combo('v') {
        return Paste::Nowhere;
    }
    std::thread::sleep(Duration::from_millis(350));
    if let Some(o) = old {
        copy(&o);
    }
    Paste::Done
}
pub fn selection(to: &Target) -> Option<String> {
    if to.own {
        return None;
    }
    let get = || arboard::Clipboard::new().ok()?.get_text().ok();
    let old = get();
    copy("");
    std::thread::sleep(Duration::from_millis(60));
    combo('c');
    std::thread::sleep(Duration::from_millis(250));
    let s = get();
    copy(&old.unwrap_or_default());
    s.filter(|s| !s.is_empty())
}
pub fn undo() {
    combo('z');
}

/// Linux desktops already open the window menu with Alt+Space.
#[cfg(target_os = "linux")]
const HOLD: &[&str] = &["F9"];
#[cfg(target_os = "macos")]
const HOLD: &[&str] = &["Alt", "Space"];

/// The combinations used here; Caps Lock cannot be held on these systems.
pub fn fixed(b: &Binds) -> [(Vec<String>, Action); 4] {
    let v = |k: &[&str]| k.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let or = |b: &Vec<String>, d: &[&str]| if b.len() < 2 || b.iter().all(|k| matches!(k.as_str(), "Ctrl" | "Alt" | "Shift" | "Win")) { v(d) } else { b.clone() };
    [
        (or(&b.hold, HOLD), Action::Start(Kind::Dictate)),
        (or(&b.hands_free, &["Ctrl", "Alt", "Space"]), Action::HandsFree),
        (or(&b.command, &["Alt", "Shift", "Space"]), Action::Start(Kind::Command)),
        (or(&b.paste_last, &["Alt", "Shift", "Z"]), Action::PasteLast),
    ]
}
pub fn ask_keys() -> Option<Vec<String>> {
    None
}
pub fn listening(_: bool) {}

pub fn button_down() -> bool {
    false
}
pub fn float(win: &tauri::WebviewWindow, at: Option<(f64, f64, f64, f64)>, show: bool) {
    if !show {
        win.hide().ok();
        return;
    }
    if let Some((x, y, w, h)) = at {
        win.set_size(tauri::PhysicalSize::new(w as u32, h as u32)).ok();
        win.set_position(tauri::PhysicalPosition::new(x as i32, y as i32)).ok();
    }
    win.show().ok();
}
/// The file itself is private to the user (mode 0600).
pub fn seal(s: &str) -> Result<Vec<u8>, String> {
    Ok(s.as_bytes().to_vec())
}
pub fn unseal(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap_or_default()
}

pub fn idle() -> u64 {
    0
}
pub fn install(_: &std::path::Path, _: bool) -> Result<(), String> {
    Err(tr("Download the new version from the release page.", "Hãy tải bản mới từ trang phát hành.").into())
}
pub fn browse(url: &str) -> Result<(), String> {
    let cmd = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(cmd).arg(url).spawn().map(|_| ()).map_err(|e| tr!("Could not open the browser ({e}).", "Không mở được trình duyệt ({e})."))
}
