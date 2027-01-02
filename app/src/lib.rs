mod cmd;
#[cfg(desktop)]
mod dock;
mod flow;
mod meet;
mod mic;
mod os;
#[cfg(desktop)]
mod play;
mod update;
mod langs;

use tauri::Emitter;
#[cfg(desktop)]
use tauri::Manager;

/// The main window, before screen scaling. The page knows these numbers too (`fit` in app.js).
#[cfg(desktop)]
const WIDE: f64 = 420.0;
#[cfg(desktop)]
const TALL: f64 = 720.0;

/// The page has its right size and something to show.
#[cfg(desktop)]
static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Brings the main window to the front.
#[cfg(desktop)]
pub fn ready(w: &tauri::WebviewWindow) {
    READY.store(true, std::sync::atomic::Ordering::SeqCst);
    w.unminimize().ok();
    w.show().ok();
    w.set_focus().ok();
}

/// Turns the sound files the user chose or dropped into text.
#[cfg(desktop)]
pub fn take(files: Vec<std::path::PathBuf>) -> Result<(), String> {
    use blitz_core::tr;
    let c = flow::get().ok_or("")?;
    let name = |p: &std::path::Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut open = vec![];
    for p in files {
        match std::fs::File::open(&p) {
            Ok(f) => open.push((f, name(&p))),
            Err(e) => c.say("oops", serde_json::json!(tr!("{}: could not open it ({e}).", "{}: không mở được ({e}).", name(&p)))),
        }
    }
    c.bring(open)
}

/// Opens the main window, or brings it forward. It is thrown away on close, which frees most of the memory.
/// A new one stays hidden until its page asks for it (`ready`), or everybody would see it empty and in the wrong size first.
#[cfg(desktop)]
pub fn open_main(app: &tauri::AppHandle) {
    use std::sync::atomic::Ordering::SeqCst;
    if let Some(w) = app.get_webview_window("main") {
        if READY.load(SeqCst) {
            ready(&w);
        }
        return;
    }
    READY.store(false, SeqCst);
    let app = app.clone();
    // building a window inside an event handler can lock up on Windows
    std::thread::spawn(move || {
        *flow::lock(&ZOOM) = 1.0;
        let r = os::browser(tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::App("index.html".into())))
            .title("BlitzFlow")
            .inner_size(WIDE, TALL)
            .resizable(false)
            .maximizable(false)
            .fullscreen(false)
            .decorations(false)
            .shadow(true)
            .center()
            .visible(false)
            .background_color(tauri::window::Color(11, 74, 61, 255))
            .build();
        match r {
            Err(e) => eprintln!("window: {e}"),
            Ok(w) => {
                w.on_window_event(|e| if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = e {
                    let paths = paths.clone();
                    std::thread::spawn(move || if let (Err(e), Some(c)) = (take(paths), flow::get()) { c.say("oops", serde_json::json!(e)) });
                });
                // whatever keeps the page from asking, a window has to appear
                std::thread::sleep(std::time::Duration::from_secs(4));
                if !READY.load(SeqCst) {
                    ready(&w);
                }
            }
        }
    });
}

/// How far the main page is zoomed out to fit a small screen.
#[cfg(desktop)]
static ZOOM: std::sync::Mutex<f64> = std::sync::Mutex::new(1.0);

/// Makes the window as large as the page draws. Windows enlarges pages by its "Text size" setting but leaves windows alone.
#[cfg(desktop)]
pub fn fit(w: &tauri::WebviewWindow, dpr: f64) {
    let mut zoom = flow::lock(&ZOOM);
    let real = (dpr / *zoom).clamp(0.5, 8.0);
    let room = w.current_monitor().ok().flatten().map_or((f64::MAX, f64::MAX), |m| (m.work_area().size.width as f64, m.work_area().size.height as f64));
    let z = (room.0 / (WIDE * real)).min(room.1 / (TALL * real)).min(1.0);
    if (z - *zoom).abs() > 0.004 {
        w.set_zoom(z).ok();
        *zoom = z;
    }
    w.set_size(tauri::PhysicalSize::new((WIDE * real * z).round() as u32, (TALL * real * z).round() as u32)).ok();
    w.center().ok();
}

/// The menu of the icon by the clock, in the language of the screens.
#[cfg(desktop)]
pub fn menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use blitz_core::tr;
    use tauri::menu::{Menu, MenuItem};
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    Menu::with_items(app, &[&item("open", tr("Open BlitzFlow", "Mở BlitzFlow"))?, &item("quit", tr("Quit", "Thoát"))?])
}

#[cfg(desktop)]
fn act(app: &tauri::AppHandle, a: blitz_core::hotkey::Action) {
    use blitz_core::hotkey::Action::*;
    let Some(c) = flow::get() else { return };
    let _ = app;
    if std::env::var_os("BLITZFLOW_TEST_PORT").is_some() {
        eprintln!("key: {a:?}, listening {}", c.listening());
    }
    match a {
        Start(k) => c.start(k, false),
        Stop => c.stop(),
        Cancel => c.cancel(),
        HandsFree => c.hands_free(),
        PasteLast => c.paste_again(None),
        Template(n) => c.template(n as usize - 1),
        Tap(_) => {}
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn shortcuts(app: &tauri::AppHandle) {
    use blitz_core::hotkey::{Action, Binds, Kind, Machine};
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let Some(c) = flow::get() else { return };
    let binds = c.store().settings.binds.clone();
    let begin = std::time::Instant::now();
    for (keys, a) in os::fixed(&binds) {
        let s = keys.iter().map(|k| if k == "Win" { "Super" } else { k }).collect::<Vec<_>>().join("+");
        let c = c.clone();
        // the whole shortcut counts as one key, held or pressed twice
        let one = |on| if on { vec!["key".to_string()] } else { vec!["-".to_string()] };
        let command = a == Action::Start(Kind::Command);
        let m = std::sync::Mutex::new(Machine::new(Binds { hold: one(!command), command: one(command), hands_free: one(false), paste_last: one(false) }));
        let r = app.global_shortcut().on_shortcut(s.as_str(), move |app, _, e| match (&a, e.state()) {
            (Action::HandsFree, ShortcutState::Pressed) => if c.listening() { c.stop() } else { c.start(Kind::Dictate, true) },
            (Action::Start(_), s) => {
                let mut m = flow::lock(&m);
                m.follow(c.listening());
                let (todo, _) = m.key("key", s == ShortcutState::Pressed, begin.elapsed().as_millis() as u64);
                drop(m);
                todo.into_iter().for_each(|a| act(app, a));
            }
            (Action::PasteLast, ShortcutState::Pressed) => act(app, Action::PasteLast),
            _ => {}
        });
        if let Err(e) = r {
            eprintln!("shortcut {s}: {e}");
        }
    }
}

/// Android's button lives without the window, so events go to the window only when there is one.
#[cfg(target_os = "android")]
static WINDOW: std::sync::Mutex<Option<tauri::AppHandle>> = std::sync::Mutex::new(None);
/// What the page has to know but could not hear yet: a shared file is here long before the screens are. Nothing once it listens.
#[cfg(target_os = "android")]
static EARLY: std::sync::Mutex<Option<Vec<(String, serde_json::Value)>>> = std::sync::Mutex::new(Some(vec![]));
#[cfg(target_os = "android")]
pub fn early() -> Vec<(String, serde_json::Value)> {
    flow::lock(&EARLY).take().unwrap_or_default()
}
#[cfg(target_os = "android")]
pub fn forward(name: &str, v: serde_json::Value) {
    if matches!(name, "brought" | "oops") && let Some(l) = &mut *flow::lock(&EARLY) {
        l.push((name.into(), v));
        return;
    }
    if let Some(h) = &*flow::lock(&WINDOW) {
        h.emit(name, v).ok();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let b = tauri::Builder::default();
    // the window library otherwise takes raw key input while our window is in front, and Windows then skips our keyboard hook
    #[cfg(windows)]
    let b = b.device_event_filter(tauri::DeviceEventFilter::Always);
    #[cfg(desktop)]
    let b = b
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _, _| open_main(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])));
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let b = b.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    b.invoke_handler(cmd::handler())
        .setup(|app| {
            #[cfg(desktop)]
            let (data, models) = {
                let d = std::env::var("BLITZFLOW_DATA").map(Into::into).or_else(|_| app.path().app_local_data_dir())?;
                let near = app.path().resource_dir()?.join("models");
                (d, std::env::var("BLITZFLOW_MODELS").map_or(near, Into::into))
            };
            #[cfg(mobile)]
            let (data, models) = os::dirs();
            let core = flow::core(&data, &models);
            let h = app.handle().clone();
            #[cfg(desktop)]
            dock::begin(&h, &core);
            #[cfg(desktop)]
            let _ = core.emit.set(Box::new(move |name, v| {
                if name == "state" {
                    dock::state(&v);
                }
                h.emit(name, v).ok();
            }));
            #[cfg(target_os = "android")]
            {
                *flow::lock(&WINDOW) = Some(h);
                let _ = &core;
            }
            #[cfg(desktop)]
            {
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
                #[cfg(windows)]
                {
                    let (h, s) = (app.handle().clone(), core.store().settings.clone());
                    os::keys(s.binds, s.templates.len().min(9) as u8, move |a| act(&h, a));
                }
                #[cfg(not(windows))]
                shortcuts(app.handle());
                let mut t = TrayIconBuilder::with_id("tray").tooltip("BlitzFlow").menu(&menu(app.handle())?).show_menu_on_left_click(false).on_menu_event(|app, e| if e.id() == "quit" { app.exit(0) } else { open_main(app) }).on_tray_icon_event(|t, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        open_main(t.app_handle());
                    }
                });
                if let Some(i) = app.default_window_icon() {
                    t = t.icon(i.clone());
                }
                if let Err(e) = t.build(app) {
                    eprintln!("tray: {e}");
                }
                let h = app.handle().clone();
                update::begin(&core, move || h.get_webview_window("main").is_some());
                if !std::env::args().any(|a| a == "--hidden") {
                    open_main(app.handle());
                }
            }
            #[cfg(mobile)]
            tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into())).build()?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("BlitzFlow could not start")
        .run(|_app, _e| {
            // closing the window leaves the app in the tray
            #[cfg(desktop)]
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = _e {
                api.prevent_exit();
            }
        });
}
