//! The parts every system does its own way: who has the cursor, typing into it, global keys, keeping a secret.
#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "android")]
pub use android::*;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use unix::*;
#[cfg(windows)]
pub use windows::*;

/// The app that had the cursor.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct Target {
    pub app: String,
    pub win: isize,
    /// It is BlitzFlow itself.
    pub own: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Paste {
    Done,
    /// Another app is in front now.
    Moved,
    /// Nothing there takes text.
    Nowhere,
    /// The app runs as administrator and refuses input from ours.
    Locked,
}

/// Lets the tests look inside the real windows. Every window must be given the same arguments.
#[cfg(desktop)]
pub fn browser<'a, M: tauri::Manager<tauri::Wry>>(b: tauri::WebviewWindowBuilder<'a, tauri::Wry, M>) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, M> {
    #[cfg(windows)]
    if let Some(port) = std::env::var("BLITZFLOW_TEST_PORT").ok().and_then(|p| p.parse::<u16>().ok()) {
        return b.additional_browser_args(&format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}"));
    }
    b
}
