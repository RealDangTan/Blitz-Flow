//! What the pages can ask for.
use crate::{flow, meet, os};
use blitz_core::{cloud, hotkey::{Binds, Kind}, llm, meeting::Todo, store::{Item, Settings}, text::{self, Pair}, tr};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use tauri::{AppHandle, ipc::Response};

type R<T = ()> = Result<T, String>;

fn core() -> R<Arc<flow::Core>> {
    flow::get().ok_or(tr("BlitzFlow is not ready yet.", "App chưa sẵn sàng.").into())
}
fn say<E: std::fmt::Display>(e: E) -> String {
    tr!("Could not save ({e}).", "Không lưu được ({e}).")
}
fn light(i: &Item) -> Value {
    json!({"id": i.id, "app": i.app, "text": i.text, "secs": i.secs, "ai": i.ai, "loose": i.loose, "waiting": i.waiting, "audio": i.audio})
}

#[tauri::command]
fn boot() -> R<Value> {
    let c = core()?;
    let s = c.store();
    let missing = if s.settings.no_local { vec![] } else { c.engine.missing() };
    #[cfg(target_os = "android")]
    let (perms, early) = (os::perms(), crate::early());
    #[cfg(not(target_os = "android"))]
    let (perms, early) = (Value::Null, Value::Null);
    Ok(json!({"settings": s.settings, "keys": c.keyed(), "dict": s.data.dict, "snips": s.data.snips, "notes": s.data.notes, "today": s.today(),
        "os": std::env::consts::OS, "version": env!("CARGO_PKG_VERSION"), "missing": missing, "perms": perms, "early": early, "loose": s.history.iter().rev().take(1).find(|i| i.loose).map(light)}))
}

/// Merges the given fields into the settings and applies them at once.
#[tauri::command]
fn set(app: AppHandle, patch: Value) -> R<Settings> {
    let c = core()?;
    let mut s = c.store();
    let mut v = serde_json::to_value(&s.settings).map_err(say)?;
    let o = v.as_object_mut().ok_or("")?;
    for (k, x) in patch.as_object().ok_or("")? {
        o.insert(k.clone(), x.clone());
    }
    let mut n: Settings = serde_json::from_value(v).map_err(say)?;
    for b in [&n.binds.hold, &n.binds.hands_free, &n.binds.command, &n.binds.paste_last] {
        Binds::check(b)?;
    }
    if n.api != s.settings.api {
        n.api = llm::address(&n.api)?;
        if n.api != s.settings.api && patch.get("model").is_none() {
            // a model belongs to the service it was chosen from
            (n.model, n.think_off) = (String::new(), false);
        }
    }
    n.speak();
    let (old, now) = (std::mem::replace(&mut s.settings, n.clone()), blitz_core::store::now());
    s.save_settings().map_err(say)?;
    if (old.audio_days, old.text_days) != (n.audio_days, n.text_days) {
        s.purge(now).map_err(say)?;
    }
    drop(s);
    if old.lang != n.lang && n.lang != blitz_core::asr::AUTO {
        c.engine.keep_only(std::slice::from_ref(&n.lang));
    }
    if old.cloud != n.cloud {
        if n.cloud {
            // a hundred megabytes nobody uses now
            c.engine.keep_only(&[]);
        } else {
            let c = c.clone();
            std::thread::spawn(move || c.warm());
        }
    }
    if old.ui != n.ui {
        crate::update::forget(&c);
        #[cfg(desktop)]
        if let (Some(t), Ok(m)) = (app.tray_by_id("tray"), crate::menu(&app)) {
            t.set_menu(Some(m)).ok();
        }
    }
    #[cfg(windows)]
    os::rebind(n.binds.clone(), n.templates.len().min(9) as u8);
    #[cfg(desktop)]
    if old.autostart != n.autostart {
        use tauri_plugin_autostart::ManagerExt;
        let a = app.autolaunch();
        if n.autostart { a.enable() } else { a.disable() }.map_err(|e| tr!("Could not change whether BlitzFlow starts with the computer ({e}).", "Không đổi được mục mở cùng máy ({e})."))?;
    }
    let _ = app;
    c.say("settings", json!(n));
    Ok(n)
}

/// Replaces one list: "dict", "snips" or "notes".
#[tauri::command]
fn put(what: &str, list: Value) -> R {
    let c = core()?;
    let mut s = c.store();
    match what {
        "dict" => s.data.dict = serde_json::from_value(list).map_err(say)?,
        "snips" => s.data.snips = serde_json::from_value(list).map_err(say)?,
        _ => s.data.notes = serde_json::from_value(list).map_err(say)?,
    }
    s.save_data().map_err(say)
}

#[tauri::command]
fn history(q: String, skip: usize, n: usize) -> R<Value> {
    let c = core()?;
    let s = c.store();
    Ok(json!({"items": s.find(&q, skip, n.min(200)).into_iter().map(light).collect::<Vec<_>>(), "today": s.today()}))
}
#[tauri::command]
async fn item(id: u64) -> R<Value> {
    let c = core()?;
    let (i, p) = { let s = c.store(); (s.history.iter().find(|i| i.id == id).cloned().ok_or(tr("This text is no longer here.", "Không còn câu này."))?, s.audio(id)) };
    let bars: Vec<f32> = blitz_core::wav::read(&p).map(|x| x.chunks(x.len().div_ceil(30).max(1)).map(|c| c.iter().fold(0f32, |a, v| a.max(v.abs()))).collect()).unwrap_or_default();
    let top = bars.iter().fold(0.05f32, |a, v| a.max(*v));
    let mut v = light(&i);
    v["words"] = json!(i.words);
    v["lang"] = json!(i.lang);
    v["bars"] = bars.iter().map(|b| b / top).collect();
    Ok(v)
}
#[tauri::command]
async fn audio(id: u64) -> R<Response> {
    let p = core()?.store().audio(id);
    std::fs::read(p).map(Response::new).map_err(|_| tr("The recording is no longer here.", "Bản ghi âm không còn.").into())
}
#[tauri::command]
fn copy(text: String, id: Option<u64>) -> R {
    os::copy(&text);
    if let Some(id) = id {
        let c = core()?;
        c.store().edit(id, |i| i.loose = false).map_err(say)?;
        c.say("history", Value::Null);
    }
    Ok(())
}
#[tauri::command]
fn paste(id: u64) -> R {
    core()?.paste_again(Some(id));
    Ok(())
}
#[tauri::command]
async fn undo() -> R {
    os::undo();
    Ok(())
}
#[tauri::command]
async fn retry(id: u64) -> R {
    core()?.retry(id)
}
#[tauri::command]
fn remove(id: u64) -> R {
    let c = core()?;
    c.store().remove(id).map_err(say)?;
    c.say("history", Value::Null);
    Ok(())
}
/// Corrects a kept text and offers what the correction could teach the dictionary.
#[tauri::command]
fn edit(id: u64, text: String) -> R<Option<Pair>> {
    let c = core()?;
    let mut s = c.store();
    let mut old = String::new();
    s.edit(id, |i| old = std::mem::replace(&mut i.text, text.clone())).map_err(say)?;
    let p = text::learn(&old, &text).filter(|p| !s.data.dict.iter().any(|d| d.from == p.from));
    drop(s);
    c.say("history", Value::Null);
    Ok(p)
}

#[tauri::command]
fn talk(what: &str) -> R {
    let c = core()?;
    match what {
        "start" => c.start(Kind::Dictate, false),
        "free" => {
            if c.listening() { c.hands_free() } else { c.start(Kind::Dictate, true) }
            // so the key ends it
            os::listening(true);
        }
        "stop" => c.stop(),
        _ => {
            c.cancel();
            os::listening(false);
        }
    }
    Ok(())
}
#[tauri::command]
fn watch(on: bool) -> R {
    core()?.watched.store(on, SeqCst);
    Ok(())
}
#[tauri::command]
async fn mics() -> Vec<String> {
    crate::mic::list()
}
#[tauri::command]
async fn ask_keys() -> R<Vec<String>> {
    let k = os::ask_keys().ok_or(tr("No key was pressed.", "Chưa bấm phím nào."))?;
    Binds::check(&k)?;
    Ok(k)
}
/// Keeps the key of `api`, else of the address in use, or forgets it when empty. Gives back the addresses that have one.
#[tauri::command]
fn ai_key(key: String, api: Option<String>) -> R<Vec<String>> {
    let c = core()?;
    let api = api.unwrap_or_else(|| c.store().settings.api.clone());
    if key.trim().is_empty() && api == llm::OPENROUTER {
        crate::langs::home(&c)?;
    }
    c.set_key(api, &key)
}
#[tauri::command]
async fn ai_models() -> R<Vec<llm::Model>> {
    let c = core()?;
    let api = c.store().settings.api.clone();
    llm::models(&api, &c.key(&api))
}
/// Whether the Claude or ChatGPT plan of this computer can be used, and with which models.
#[tauri::command]
async fn ai_plan(who: llm::Source) -> R<Value> {
    core()?.plan(who)
}
#[tauri::command]
async fn speech_models() -> R<Vec<cloud::Voice>> {
    cloud::voices()
}
/// Runs the chosen model once, so a wrong key shows up here and not in the middle of work.
#[tauri::command]
async fn ai_try(text: String) -> R<String> {
    let t = llm::Task::Tidy { tone: llm::Tone::Normal, strong: false };
    core()?.ask_ai(&t, &text, &[], std::time::Duration::from_secs(20), None)
}
/// What the AI cost, as counted here.
#[tauri::command]
fn ai_bill() -> R<Value> {
    let c = core()?;
    let s = c.store();
    Ok(json!(s.bill(blitz_core::store::today())))
}
/// The same as counted by OpenRouter, for everything done with the key.
#[tauri::command]
async fn ai_account() -> R<llm::Account> {
    core()?.account()
}
#[tauri::command]
fn stats() -> R<Value> {
    let c = core()?;
    let s = c.store();
    Ok(json!(s.stats(blitz_core::store::today())))
}

#[tauri::command]
fn meetings() -> R<Value> {
    let c = core()?;
    let rec = flow::lock(&c.meeting).as_ref().map(|r: &meet::Running| json!({"secs": r.start.elapsed().as_secs(), "alone": r.alone, "room": r.room, "id": r.id}));
    let (writing, sorting) = (flow::lock(&c.writing).clone(), flow::lock(&c.sorting).clone());
    let s = c.store();
    Ok(json!({"rec": rec, "writing": writing, "sorting": sorting, "list": s.data.meetings}))
}
#[tauri::command]
async fn meet(what: String, id: u64, text: String) -> R<String> {
    let c = core()?;
    match what.as_str() {
        "start" => c.meet_start()?,
        "stop" => c.meet_stop()?,
        "sum" => c.meet_sum(id)?,
        "who" => c.meet_who(id)?,
        "ask" => return c.meet_ask(id, &text),
        "delete" => c.meet_delete(id)?,
        "title" => c.meet_edit(id, |m| m.title = text.trim().chars().take(60).collect()),
        _ => {
            c.meet_edit(id, |m| (m.busy, m.error) = (true, String::new()));
            c.meet_write(id);
        }
    }
    Ok(String::new())
}

/// What the user changed by hand in a recording: its to-dos, the names of the speakers, or whose line one is.
#[tauri::command]
fn fix(id: u64, todos: Option<Vec<Todo>>, names: Option<Vec<String>>, line: Option<(usize, u8)>) -> R {
    core()?.meet_edit(id, |m| {
        if let Some(t) = todos {
            m.todos = t;
        }
        if let Some(n) = names.filter(|n| n.len() == m.names.len()) {
            m.names = n.iter().map(|n| n.trim().chars().take(40).collect()).collect();
        }
        if let Some((n, by)) = line && by as usize <= m.names.len() && let Some(l) = m.lines.get_mut(n) {
            l.by = by;
        }
    });
    Ok(())
}

#[cfg(desktop)]
mod desk {
    use super::*;
    use tauri::Manager;
    /// Asks for sound files to turn into text.
    #[tauri::command]
    pub async fn bring(win: tauri::WebviewWindow) -> R {
        use tauri_plugin_dialog::DialogExt;
        // no test can press the keys of the system's own window
        if let Some(p) = std::env::var_os("BLITZFLOW_TEST_FILE") {
            return crate::take(vec![p.into()]);
        }
        let ask = win.dialog().file().set_parent(&win).set_title(tr("Choose recordings", "Chọn file ghi âm")).add_filter(tr("Sound and video", "Âm thanh và video"), &blitz_core::sound::KINDS);
        crate::take(ask.blocking_pick_files().unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).collect())
    }
    #[tauri::command]
    pub fn window(app: AppHandle, what: &str, dpr: Option<f64>) {
        let w = app.get_webview_window("main");
        match (what, w) {
            ("min", Some(w)) => { w.minimize().ok(); }
            ("close", Some(w)) => {
                if let Ok(c) = core() {
                    c.watched.store(false, SeqCst);
                }
                crate::play::stop();
                w.destroy().ok();
            }
            ("open", _) => crate::open_main(&app),
            ("fit", Some(w)) => crate::fit(&w, dpr.unwrap_or(1.0)),
            ("ready", Some(w)) => crate::ready(&w),
            _ => {}
        }
    }
    /// Plays a recording, or stops with none given.
    #[tauri::command]
    pub async fn play(id: Option<u64>) -> R<u64> {
        let c = core()?;
        match id {
            Some(id) => crate::play::play(&c, id),
            None => {
                crate::play::stop();
                Ok(0)
            }
        }
    }
    /// Only a phone hands text to other apps.
    #[tauri::command]
    pub fn hand() {}
    #[tauri::command]
    pub fn dock(win: tauri::WebviewWindow, what: &str, x: f64, y: f64, w: Option<f64>, h: Option<f64>, dpr: Option<f64>) {
        use crate::dock::*;
        match what {
            "size" => size(&win, (x, y, w.unwrap_or(0.0), h.unwrap_or(0.0)), dpr.unwrap_or(1.0)),
            "drag" => drag(Some((x, y))),
            "drop" => drop_here(),
            "close" => release(),
            _ => refresh(),
        }
    }
}
#[cfg(mobile)]
mod desk {
    use super::*;
    /// Android's own list of files opens; what the user picks comes back through `Native.picked`.
    #[tauri::command]
    pub fn bring() {
        os::setup("files");
    }
    #[tauri::command]
    pub fn window(app: AppHandle, what: &str) {
        let _ = (app, what);
    }
    #[tauri::command]
    pub fn dock(what: &str, x: f64, y: f64) {
        let _ = (x, y);
        os::setup(what);
    }
    /// Gives text to another app: "share" asks which one, "plan" opens the calendar with a new entry.
    #[tauri::command]
    pub fn hand(what: &str, text: &str) {
        os::hand(what, text);
    }
    /// The page plays it itself here.
    #[tauri::command]
    pub fn play() {}
}

/// "state", "add" or "drop" a language, "forget" or "restore" TinyASR.
#[tauri::command]
fn langs(what: &str, code: &str) -> R<Value> {
    let c = core()?;
    match what {
        "add" => crate::langs::add(&c, code)?,
        "drop" => crate::langs::drop(&c, code)?,
        "forget" => crate::langs::forget(&c)?,
        "restore" => crate::langs::restore(&c)?,
        _ => {}
    }
    Ok(crate::langs::state(&c))
}

/// "state", "check" or "go".
#[tauri::command]
fn update(what: String) -> R<Value> {
    let c = core()?;
    let d = c.clone();
    match what.as_str() {
        "check" => { std::thread::spawn(move || crate::update::check(&d)); }
        "go" => {
            std::thread::spawn(move || {
                if let Err(e) = crate::update::go(&d) {
                    d.say("oops", json!(e));
                }
            });
        }
        _ => {}
    }
    Ok(crate::update::state(&c))
}

pub fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![boot, set, put, history, item, audio, copy, paste, undo, retry, remove, edit, talk, watch, mics, ask_keys, ai_key, ai_models, ai_plan, speech_models, ai_try, ai_bill, ai_account, stats, meetings, meet, fix, update, langs, desk::window, desk::dock, desk::play, desk::bring, desk::hand]
}
