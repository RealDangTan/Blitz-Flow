mod cmd;
#[cfg(desktop)]
mod dock;
mod flow;
mod meet;
mod mic;
mod os;
mod update;
mod langs;

use tauri::Emitter;
#[cfg(desktop)]
use tauri::Manager;

/// Opens the main window, or brings it forward. It is thrown away on close, which frees most of the memory.
#[cfg(desktop)]
pub fn open_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        w.unminimize().ok();
        w.show().ok();
        w.set_focus().ok();
        return;
    }
    let app = app.clone();
    // building a window inside an event handler can lock up on Windows
    std::thread::spawn(move || {
        let r = os::browser(tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::App("index.html".into())))
            .title("BlitzFlow")
            .inner_size(360.0, 640.0)
            .resizable(false)
            .maximizable(false)
            .fullscreen(false)
            .decorations(false)
            .shadow(true)
            .center()
            .background_color(tauri::window::Color(11, 74, 61, 255))
            .build();
        if let Err(e) = r {
            eprintln!("window: {e}");
        }
    });
}

#[cfg(desktop)]
fn act(app: &tauri::AppHandle, a: blitz_core::hotkey::Action) {
    use blitz_core::hotkey::Action::*;
    let Some(c) = flow::get() else { return };
    let _ = app;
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
    use blitz_core::hotkey::{Action, Kind};
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let Some(c) = flow::get() else { return };
    let binds = c.store().settings.binds.clone();
    for (keys, a) in os::fixed(&binds) {
        let s = keys.iter().map(|k| if k == "Win" { "Super" } else { k }).collect::<Vec<_>>().join("+");
        let c = c.clone();
        let r = app.global_shortcut().on_shortcut(s.as_str(), move |app, _, e| match (&a, e.state()) {
            (Action::HandsFree, ShortcutState::Pressed) => if c.listening() { c.stop() } else { c.start(Kind::Dictate, true) },
            (Action::Start(k), ShortcutState::Pressed) => c.start(*k, false),
            (Action::Start(_), ShortcutState::Released) => c.stop(),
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
#[cfg(target_os = "android")]
pub fn forward(name: &str, v: serde_json::Value) {
    if let Some(h) = &*flow::lock(&WINDOW) {
        h.emit(name, v).ok();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let b = tauri::Builder::default();
    #[cfg(desktop)]
    let b = b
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
                use tauri::{menu::{Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}};
                #[cfg(windows)]
                {
                    let (h, s) = (app.handle().clone(), core.store().settings.clone());
                    os::keys(s.binds, s.templates.len().min(9) as u8, move |a| act(&h, a));
                }
                #[cfg(not(windows))]
                shortcuts(app.handle());
                let menu = Menu::with_items(app, &[&MenuItem::with_id(app, "open", "Mở BlitzFlow", true, None::<&str>)?, &MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?])?;
                let mut t = TrayIconBuilder::with_id("tray").tooltip("BlitzFlow").menu(&menu).show_menu_on_left_click(false).on_menu_event(|app, e| if e.id() == "quit" { app.exit(0) } else { open_main(app) }).on_tray_icon_event(|t, e| {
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
