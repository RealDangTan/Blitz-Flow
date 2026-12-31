//! The small button on the edge of the screen: its window, when it is out, and dragging it.
//! The window is larger than anything it shows and keeps its size: a window that follows every change of its page is
//! always a moment behind it, and that looks like jumping. The page moves and grows freely inside; the rest is not there
//! for the eye or the mouse.
use crate::{flow::{Core, lock}, os};
use blitz_core::dock::{Dock, Edge, Reveal, Screen, Rect, place, screen, snap};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, WebviewWindow};

/// The window, before screen scaling. The largest panel is about 330 by 310.
const STAGE: (f64, f64) = (440.0, 360.0);
/// How long the page takes to leave, and to fade when it is let go somewhere else.
const LEAVE: Duration = Duration::from_millis(240);
const FADE: Duration = Duration::from_millis(140);

struct Ui {
    /// Where in the window the page draws, as it measured it, before screen scaling: left, top, width, height.
    part: (f64, f64, f64, f64),
    /// How much larger the page draws than the screen's scaling says: the "Text size" setting of Windows.
    zoom: f64,
    hold: Option<Instant>,
    /// Where on the button it was grabbed.
    drag: Option<(f64, f64)>,
    dropped: bool,
    /// Something changed; put the window where it belongs.
    moved: bool,
}
static UI: Mutex<Ui> = Mutex::new(Ui { part: (181.0, 300.0, 78.0, 60.0), zoom: 1.0, hold: None, drag: None, dropped: false, moved: false });

pub fn state(v: &Value) {
    let secs = match v["phase"].as_str().unwrap_or("") {
        "listening" | "writing" => 3600.0,
        // spoken into BlitzFlow's own window, which shows the result itself
        _ if v["own"] == true => 0.0,
        "done" => 4.0,
        "error" => 5.0,
        "loose" => 14.0,
        _ => 0.0,
    };
    lock(&UI).hold = Some(Instant::now() + Duration::from_secs_f64(secs));
}
/// `dpr` is how many real pixels one of the page's is.
pub fn size(win: &WebviewWindow, (x, y, w, h): (f64, f64, f64, f64), dpr: f64) {
    let zoom = dpr / win.scale_factor().unwrap_or(1.0);
    if ![x, y, w, h, zoom].iter().all(|v| v.is_finite()) {
        return;
    }
    let part = (x.clamp(0.0, STAGE.0), y.clamp(0.0, STAGE.1), w.clamp(20.0, STAGE.0), h.clamp(20.0, STAGE.1));
    // on its way to a screen with another scaling the window gets resized once more by the system
    let wrong = win.inner_size().is_ok_and(|s| (s.width as f64 - STAGE.0 * dpr).abs() > 2.0 || (s.height as f64 - STAGE.1 * dpr).abs() > 2.0);
    let mut u = lock(&UI);
    let zoom = zoom.clamp(0.5, 4.0);
    u.moved |= wrong || zoom != u.zoom;
    (u.part, u.zoom) = (part, zoom);
    drop(u);
    // at once: what the page is about to show would be cut off
    os::shape(win, scaled(part, dpr));
}
fn scaled(p: (f64, f64, f64, f64), k: f64) -> (f64, f64, f64, f64) {
    (p.0 * k, p.1 * k, p.2 * k, p.3 * k)
}
pub fn refresh() {
    lock(&UI).moved = true;
}
/// The page closed its panel.
pub fn release() {
    lock(&UI).hold = None;
}
pub fn drag(at: Option<(f64, f64)>) {
    let mut u = lock(&UI);
    (u.drag, u.dropped) = (at, false);
}
pub fn drop_here() {
    lock(&UI).dropped = true;
}

fn screens(app: &AppHandle) -> Vec<Screen> {
    let main = app.primary_monitor().ok().flatten().and_then(|m| m.name().cloned());
    app.available_monitors().unwrap_or_default().iter().enumerate().map(|(i, m)| {
        let a = m.work_area();
        let name = m.name().cloned().unwrap_or_else(|| i.to_string());
        Screen { primary: main.as_ref().map_or(i == 0, |p| *p == name), name, area: Rect { x: a.position.x as f64, y: a.position.y as f64, w: a.size.width as f64, h: a.size.height as f64 }, scale: m.scale_factor() }
    }).collect()
}

fn cursor(app: &AppHandle) -> Option<(f64, f64)> {
    #[cfg(windows)]
    let c = { let _ = app; os::cursor() };
    #[cfg(not(windows))]
    let c = app.cursor_position().ok().map(|p| (p.x, p.y));
    c
}

/// Where the window stands and what the page has to know: how far along the edge the middle of the button is, in its own pixels.
fn stand(d: &Dock, s: &Screen, k: f64) -> ((f64, f64), Value) {
    let (x, y) = place(d, s.area, STAGE.0 * k, STAGE.1 * k);
    let mid = if matches!(d.edge, Edge::Left | Edge::Right) { s.area.y + s.area.h * d.at - y } else { s.area.x + s.area.w * d.at - x };
    ((x, y), json!({"out": true, "edge": d.edge, "mid": mid / k}))
}

pub fn begin(app: &AppHandle, core: &Arc<Core>) {
    let b = os::browser(tauri::WebviewWindowBuilder::new(app, "dock", tauri::WebviewUrl::App("dock.html".into())))
        .title("BlitzFlow")
        .inner_size(STAGE.0, STAGE.1)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .accept_first_mouse(true)
        .visible(false);
    let win = match b.build() {
        Ok(w) => w,
        Err(e) => return eprintln!("dock: {e}"),
    };
    let (app, core) = (app.clone(), core.clone());
    std::thread::spawn(move || {
        let start = Instant::now();
        let (mut r, mut all, mut seen, mut out) = (Reveal::default(), vec![], None::<Instant>, false);
        let tell = |v: Value| { app.emit_to("dock", "dock", v).ok(); };
        // Windows cuts the window to shape; elsewhere it lets the mouse through while the pointer is beside the button
        let mut through = None;
        loop {
            std::thread::sleep(Duration::from_millis(if lock(&UI).drag.is_some() { 8 } else if out && !cfg!(windows) { 16 } else { 45 }));
            if seen.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                let new = screens(&app);
                if !new.is_empty() {
                    all = new;
                }
                seen = Some(Instant::now());
            }
            let Some(cur) = cursor(&app) else { continue };
            let (d, always) = { let s = core.store(); (s.settings.dock.clone(), s.settings.show_dock) };
            let Some(s) = screen(&d, &all) else { continue };
            let (part, zoom, hold, grab, moved) = { let mut u = lock(&UI); (u.part, u.zoom, u.hold.is_some_and(|t| t > Instant::now()), u.drag, std::mem::take(&mut u.moved)) };
            let k = s.scale * zoom;
            if let Some(g) = grab {
                let k = all.iter().find(|s| s.area.has(cur.0, cur.1)).unwrap_or(s).scale * zoom;
                let (x, y) = (cur.0 - g.0 * k, cur.1 - g.1 * k);
                if !lock(&UI).dropped && (!cfg!(windows) || os::button_down()) {
                    os::float(&win, Some((x, y, STAGE.0 * k, STAGE.1 * k)), true);
                    continue;
                }
                lock(&UI).drag = None;
                if let Some(n) = snap(x + (part.0 + part.2 / 2.0) * k, y + (part.1 + part.3 / 2.0) * k, &all) {
                    let mut st = core.store();
                    st.settings.dock = n;
                    st.save_settings().ok();
                }
                // it fades where it was let go and comes out of its new edge, long enough to be seen there
                tell(json!({"out": false, "fade": true}));
                std::thread::sleep(FADE);
                let mut u = lock(&UI);
                u.hold = u.hold.max(Some(Instant::now() + Duration::from_millis(1200)));
                out = false;
                continue;
            }
            // with the button turned off it still comes out to show that it is listening
            let near = if always || r.shown { cur } else { (f64::MIN, f64::MIN) };
            let want = r.update(&d, s, (part.2 * k, part.3 * k), near, hold, start.elapsed().as_millis() as u64);
            if want && (!out || moved) {
                let ((x, y), v) = stand(&d, s, k);
                if !out {
                    os::shape(&win, scaled(part, k));
                }
                // on the screen first, so that the page's way out is seen from its beginning
                os::float(&win, Some((x, y, STAGE.0 * k, STAGE.1 * k)), true);
                tell(v);
                out = true;
            } else if !want && out {
                tell(json!({"out": false}));
                std::thread::sleep(LEAVE);
                os::float(&win, None, false);
                out = false;
            }
            if out && !cfg!(windows) {
                let ((x, y), _) = stand(&d, s, k);
                let beside = !Rect { x: x + part.0 * k, y: y + part.1 * k, w: part.2 * k, h: part.3 * k }.has(cur.0, cur.1);
                if through != Some(beside) {
                    win.set_ignore_cursor_events(beside).ok();
                    through = Some(beside);
                }
            }
        }
    });
}
