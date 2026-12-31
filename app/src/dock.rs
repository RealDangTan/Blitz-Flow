//! The small button on the edge of the screen: its window, when it is out, and dragging it.
use crate::{flow::{Core, lock}, os};
use blitz_core::dock::{Reveal, Screen, Rect, place, screen, snap};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

struct Ui {
    /// As the page measured it, before screen scaling.
    size: (f64, f64),
    /// How much larger the page draws than the screen's scaling says: the "Text size" setting of Windows.
    zoom: f64,
    hold: Option<Instant>,
    /// Where on the button it was grabbed.
    drag: Option<(f64, f64)>,
    dropped: bool,
    /// Something changed; put the window where it belongs.
    moved: bool,
}
static UI: Mutex<Ui> = Mutex::new(Ui { size: (78.0, 60.0), zoom: 1.0, hold: None, drag: None, dropped: false, moved: false });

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
pub fn size(w: f64, h: f64, zoom: f64) {
    let mut u = lock(&UI);
    u.size = (w.clamp(20.0, 480.0), h.clamp(20.0, 480.0));
    u.zoom = if zoom.is_finite() { zoom.clamp(0.5, 4.0) } else { 1.0 };
    u.moved = true;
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

pub fn begin(app: &AppHandle, core: &Arc<Core>) {
    let b = os::browser(tauri::WebviewWindowBuilder::new(app, "dock", tauri::WebviewUrl::App("dock.html".into())))
        .title("BlitzFlow")
        .inner_size(78.0, 60.0)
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
        loop {
            std::thread::sleep(Duration::from_millis(if lock(&UI).drag.is_some() { 12 } else { 45 }));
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
            let (size, hold, grab, moved) = { let mut u = lock(&UI); ((u.size.0 * u.zoom, u.size.1 * u.zoom), u.hold.is_some_and(|t| t > Instant::now()), u.drag.map(|d| (d.0 * u.zoom, d.1 * u.zoom)), std::mem::take(&mut u.moved)) };
            let px = (size.0 * s.scale, size.1 * s.scale);
            if let Some(g) = grab {
                let over = all.iter().find(|s| s.area.has(cur.0, cur.1)).unwrap_or(s);
                let (w, h) = (size.0 * over.scale, size.1 * over.scale);
                let (x, y) = (cur.0 - g.0 * over.scale, cur.1 - g.1 * over.scale);
                if lock(&UI).dropped || cfg!(windows) && !os::button_down() {
                    lock(&UI).drag = None;
                    if let Some(n) = snap(x + w / 2.0, y + h / 2.0, &all) {
                        app.emit_to("dock", "dock", json!({"out": true, "edge": n.edge})).ok();
                        let mut st = core.store();
                        st.settings.dock = n;
                        st.save_settings().ok();
                    }
                    lock(&UI).moved = true;
                } else {
                    os::float(&win, Some((x, y, w, h)), true);
                }
                continue;
            }
            // with the button turned off it still comes out to show that it is listening
            let near = if always || r.shown { cur } else { (f64::MIN, f64::MIN) };
            let want = r.update(&d, s, px, near, hold, start.elapsed().as_millis() as u64);
            if want && (!out || moved) {
                let (x, y) = place(&d, s.area, px.0, px.1);
                if !out {
                    app.emit_to("dock", "dock", json!({"out": true, "edge": d.edge})).ok();
                }
                os::float(&win, Some((x, y, px.0, px.1)), true);
                out = true;
            } else if !want && out {
                app.emit_to("dock", "dock", json!({"out": false, "edge": d.edge})).ok();
                std::thread::sleep(Duration::from_millis(200));
                os::float(&win, None, false);
                out = false;
            }
        }
    });
}
