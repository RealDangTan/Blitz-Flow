//! Keeping the app current: looks at the release page now and then, and on Windows installs while nobody is using the app.
use crate::{flow::{Core, lock}, os};
use blitz_core::{store, tr, update::{self, Found}};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const NOW: &str = env!("CARGO_PKG_VERSION");
const EVERY: u64 = 12 * 3600 * 1000;
#[cfg(windows)]
const FILE: &str = "_x64-setup.exe";
#[cfg(target_os = "android")]
const FILE: &str = "-android-arm64.apk";
#[cfg(target_os = "macos")]
const FILE: &str = "_universal.dmg";
#[cfg(target_os = "linux")]
const FILE: &str = ".AppImage";
/// Elsewhere the user gets the release page.
const INSTALLS: bool = cfg!(any(windows, target_os = "android"));

struct Up {
    phase: &'static str,
    pct: u8,
    text: String,
    found: Option<Found>,
}
static UP: Mutex<Up> = Mutex::new(Up { phase: "idle", pct: 0, text: String::new(), found: None });
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn state(c: &Core) -> Value {
    let u = lock(&UP);
    json!({"phase": u.phase, "pct": u.pct, "text": u.text, "version": u.found.as_ref().map(|f| &f.version), "installs": INSTALLS, "checked": c.store().settings.checked})
}
fn tell(c: &Core, phase: &'static str, pct: u8, text: String) {
    {
        let mut u = lock(&UP);
        (u.phase, u.pct, u.text) = (phase, pct, text);
    }
    c.say("update", state(c));
}
/// An old failure is still in the language it happened in.
pub fn forget(c: &Core) {
    if lock(&UP).phase == "error" {
        let phase = if lock(&UP).found.is_some() { "found" } else { "idle" };
        tell(c, phase, 0, String::new());
    }
}
/// For tests: a local server in place of GitHub. On Android a finished check then also presses the button.
fn test(c: &Core) -> Option<String> {
    let f = c.store().dir().join("test.update");
    // on Android only root or the app itself can put a file here
    if cfg!(target_os = "android") { std::fs::read_to_string(f).ok().map(|s| s.trim().into()) } else { std::env::var("BLITZFLOW_TEST_UPDATE").ok() }
}
fn file(c: &Core) -> PathBuf {
    c.store().dir().join("update").join(if cfg!(target_os = "android") { "BlitzFlow.apk" } else { "BlitzFlow-setup.exe" })
}
fn one<T>(f: impl FnOnce() -> T) -> Option<T> {
    if BUSY.swap(true, SeqCst) {
        return None;
    }
    let r = f();
    BUSY.store(false, SeqCst);
    Some(r)
}

pub fn check(c: &Core) {
    one(|| {
        tell(c, "checking", 0, String::new());
        match update::check(NOW, FILE, test(c).as_deref()) {
            Ok(f) => {
                {
                    let mut s = c.store();
                    s.settings.checked = store::now();
                    s.save_settings().ok();
                }
                let phase = if f.is_some() { "found" } else { "latest" };
                lock(&UP).found = f;
                tell(c, phase, 0, String::new());
            }
            Err(e) => tell(c, "error", 0, e),
        }
    });
}

fn fetch(c: &Core) -> bool {
    let Some(f) = lock(&UP).found.clone() else { return false };
    tell(c, "loading", 0, String::new());
    match update::fetch(&f, &file(c), |p| tell(c, "loading", p, String::new())) {
        Ok(()) => tell(c, "ready", 100, String::new()),
        Err(e) => tell(c, "error", 0, e),
    }
    lock(&UP).phase == "ready"
}
fn free(c: &Core) -> bool {
    !c.listening() && lock(&c.meeting).is_none()
}
fn install(c: &Core, quiet: bool) {
    tell(c, "installing", 100, String::new());
    // on success Windows ends this process here, and Android replaces the app
    if let Err(e) = os::install(&file(c), quiet) {
        tell(c, "error", 0, e);
    }
}

/// Android said no, or the user did: the file is still here for another try.
#[cfg(target_os = "android")]
pub fn failed(c: &Core, why: String) {
    tell(c, if why.is_empty() { "ready" } else { "error" }, 100, why);
}

/// The user pressed the button.
pub fn go(c: &Core) -> Result<(), String> {
    if !INSTALLS {
        let page = lock(&UP).found.as_ref().map(|f| f.page.clone()).ok_or(tr("There is no new version yet.", "Chưa có bản mới."))?;
        return os::browse(&page);
    }
    one(|| {
        if lock(&UP).phase != "ready" && !fetch(c) {
            return Ok(());
        }
        if !free(c) {
            return Err(tr("BlitzFlow is recording. Stop first, then update.", "Đang ghi âm. Dừng lại rồi hãy cập nhật.").into());
        }
        install(c, false);
        Ok(())
    })
    .unwrap_or(Ok(()))
}

pub fn begin(c: &Arc<Core>, open: impl Fn() -> bool + Send + 'static) {
    let c = c.clone();
    std::thread::spawn(move || {
        std::fs::remove_dir_all(c.store().dir().join("update")).ok();
        let fast = test(&c).is_some();
        let nap = Duration::from_secs(if fast { 2 } else { 60 });
        let mut last = 0;
        loop {
            std::thread::sleep(nap);
            let s = c.store().settings.clone();
            if !s.auto_update {
                continue;
            }
            let (now, phase) = (store::now(), lock(&UP).phase);
            // after a failure, or while offline, try again in an hour
            if !matches!(phase, "ready" | "loading" | "installing") && now.saturating_sub(last) > if phase == "error" { EVERY / 12 } else { EVERY } {
                last = now;
                check(&c);
            }
            if cfg!(target_os = "android") && fast && lock(&UP).phase == "found" {
                go(&c).ok();
            }
            if !cfg!(windows) {
                continue;
            }
            let Some(v) = lock(&UP).found.as_ref().map(|f| f.version.clone()).filter(|v| *v != s.tried) else { continue };
            if lock(&UP).phase == "found" {
                one(|| fetch(&c));
            }
            let away = os::idle() > if fast { 1 } else { 180 };
            if lock(&UP).phase == "ready" && away && !open() && free(&c) && lock(&c.writing).is_empty() {
                one(|| {
                    {
                        let mut s = c.store();
                        s.settings.tried = v;
                        s.save_settings().ok();
                    }
                    install(&c, true);
                });
            }
        }
    });
}
