//! Adding and removing languages, and TinyASR as a whole. One download at a time.
use crate::flow::{Core, lock};
use blitz_core::{asr::AUTO, packs, store::Settings, tr};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

struct Now {
    /// A language, or [`ALL`].
    code: String,
    pct: u8,
    error: String,
}
/// Everything TinyASR needs, after the user had deleted it.
const ALL: &str = "*";
static NOW: Mutex<Now> = Mutex::new(Now { code: String::new(), pct: 0, error: String::new() });

/// `all`: every language, how much it still has to download, and whether the user has it on.
/// `local`: what TinyASR takes on disk. `back`: what it would take to download it again.
pub fn state(c: &Core) -> Value {
    let (on, gone) = { let s = c.store(); (s.settings.langs.clone(), s.settings.no_local) };
    let all: Vec<Value> = packs::PACKS.iter().flat_map(|p| p.langs.iter().map(move |l| (p, l))).map(|(p, l)| {
        json!({"code": l, "size": if gone || c.engine.has(l) { 0 } else { p.size }, "on": on.iter().any(|x| x == l)})
    }).collect();
    let back: u64 = absent(c, &on).iter().map(|f| f.1).sum();
    let n = lock(&NOW);
    json!({"all": all, "loading": n.code, "pct": n.pct, "error": n.error, "local": c.engine.size(), "back": back})
}
/// The files TinyASR lacks for these languages: name, size of the download, hash.
fn absent(c: &Core, langs: &[String]) -> Vec<(String, u64, &'static str)> {
    let mine = packs::PACKS.iter().filter(|p| p.file == packs::BASE || langs.iter().any(|l| p.langs.contains(&l.as_str())));
    packs::SHARED.into_iter().map(|s| (s.0.to_string(), s.1, s.2)).chain(mine.map(|p| (p.name(), p.size, p.sha256))).filter(|f| c.engine.path(&f.0).is_none()).collect()
}
fn tell(c: &Core) {
    c.say("langs", state(c));
}

/// Changes the settings, saves them, and tells the screens.
fn change(c: &Core, f: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    let n = {
        let mut s = c.store();
        f(&mut s.settings);
        s.save_settings().map_err(|e| tr!("Could not save ({e}).", "Không lưu được ({e})."))?;
        s.settings.clone()
    };
    c.say("settings", json!(n));
    Ok(n)
}
fn enable(c: &Core, code: &str) -> Result<(), String> {
    change(c, |s| if !s.langs.iter().any(|l| l == code) { s.langs.push(code.into()) }).map(|_| ())
}

/// Runs a download on the side, if no other one is running. `work` gets a way to tell how far it is.
fn load(c: &Arc<Core>, code: &str, work: impl FnOnce(&Core, &mut dyn FnMut(u8)) -> Result<(), String> + Send + 'static) -> Result<(), String> {
    {
        let mut n = lock(&NOW);
        if !n.code.is_empty() {
            return Err(tr("Another download is still running. Wait for it to finish.", "Đang tải một thứ khác. Đợi xong đã.").into());
        }
        *n = Now { code: code.into(), pct: 0, error: String::new() };
    }
    let c = c.clone();
    std::thread::spawn(move || {
        let r = work(&c, &mut |pct| {
            lock(&NOW).pct = pct;
            tell(&c);
        });
        *lock(&NOW) = Now { code: String::new(), pct: 0, error: r.err().unwrap_or_default() };
        tell(&c);
        // ready before the next sentence
        c.warm();
    });
    Ok(())
}

pub fn add(c: &Arc<Core>, code: &str) -> Result<(), String> {
    let p = packs::of(code).ok_or(tr("There is no such language.", "Không có ngôn ngữ này."))?;
    // without TinyASR a language is only a hint for the model on OpenRouter
    if c.engine.has(code) || c.store().settings.no_local {
        return enable(c, code);
    }
    let lang = code.to_string();
    load(c, code, move |c, tell| packs::fetch(&p.name(), p.size, p.sha256, c.engine.more(), tell).and_then(|_| enable(c, &lang)))
}

pub fn drop(c: &Core, code: &str) -> Result<(), String> {
    if c.store().settings.langs.len() < 2 {
        return Err(tr("Keep at least one language.", "Cần giữ ít nhất một ngôn ngữ.").into());
    }
    let left = change(c, |s| {
        s.langs.retain(|l| l != code);
        if s.lang == code {
            s.lang = AUTO.into();
        }
    })?;
    c.engine.drop_unused(&left.langs);
    Ok(())
}

/// Deletes TinyASR. Only while OpenRouter can do its work.
pub fn forget(c: &Core) -> Result<(), String> {
    if c.far().is_none() {
        return Err(tr("Switch to OpenRouter first.", "Chuyển sang OpenRouter trước đã.").into());
    }
    if !lock(&NOW).code.is_empty() {
        return Err(tr("A download is still running. Wait for it to finish.", "Đang tải dở. Đợi xong đã.").into());
    }
    change(c, |s| s.no_local = true)?;
    c.engine.forget()
}

/// Downloads TinyASR again, then goes back to it.
pub fn restore(c: &Arc<Core>) -> Result<(), String> {
    load(c, ALL, |c, tell| {
        let langs = c.store().settings.langs.clone();
        let files = absent(c, &langs);
        let (all, mut done) = (files.iter().map(|f| f.1).sum::<u64>().max(1), 0);
        for (name, size, hash) in files {
            packs::fetch(&name, size, hash, c.engine.more(), |p| tell(((done + size * p as u64 / 100) * 100 / all) as u8))?;
            done += size;
        }
        change(c, |s| (s.cloud, s.no_local) = (false, false)).map(|_| ())
    })
}

/// The OpenRouter key is about to go, so speech has to be recognized here again.
pub fn home(c: &Arc<Core>) -> Result<(), String> {
    let (cloud, gone) = { let s = c.store(); (s.settings.cloud, s.settings.no_local) };
    match (cloud, gone) {
        (false, _) => Ok(()),
        (_, true) if lock(&NOW).code == ALL => Ok(()),
        (_, true) => restore(c),
        _ => change(c, |s| s.cloud = false).map(|_| ()),
    }
}

/// Words spoken while the user's language is still on its way would come out as nonsense in another one.
pub fn wait(want: &str) -> Result<(), String> {
    let n = lock(&NOW);
    if n.code == ALL {
        Err(tr!("TinyASR is downloading, {}%. Wait a moment, then try again.", "Đang tải TinyASR, {}%. Đợi chút rồi nói lại.", n.pct))
    } else if n.code.is_empty() || (want != AUTO && want != n.code) {
        Ok(())
    } else {
        Err(tr!("The language is downloading, {}%. Wait a moment, then try again.", "Đang tải ngôn ngữ, {}%. Đợi chút rồi nói lại.", n.pct))
    }
}

/// Up to 0.1.2 Vietnamese came with the app. Whoever used it then keeps it: from the old file, or fetched once more.
pub fn begin(c: &Arc<Core>) {
    let (old, vi) = {
        let mut s = c.store();
        if !s.settings.langs.is_empty() {
            return;
        }
        s.settings.langs = vec!["en".into()];
        let old = s.settings.welcomed && s.settings.lang != "en";
        if !old && s.settings.lang != "en" {
            s.settings.lang = AUTO.into();
        }
        s.save_settings().ok();
        (old, c.engine.has("vi"))
    };
    if old || vi {
        add(c, "vi").ok();
    }
}
