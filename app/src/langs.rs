//! Adding and removing languages. One download at a time.
use crate::flow::{Core, lock};
use blitz_core::{asr::AUTO, packs, tr};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

struct Now {
    code: String,
    pct: u8,
    error: String,
}
static NOW: Mutex<Now> = Mutex::new(Now { code: String::new(), pct: 0, error: String::new() });

/// `all`: every language, how much it still has to download, and whether the user has it on.
pub fn state(c: &Core) -> Value {
    let on = c.store().settings.langs.clone();
    let all: Vec<Value> = packs::PACKS.iter().flat_map(|p| p.langs.iter().map(move |l| (p, l))).map(|(p, l)| {
        json!({"code": l, "size": if c.engine.has(l) { 0 } else { p.size }, "on": on.iter().any(|x| x == l)})
    }).collect();
    let n = lock(&NOW);
    json!({"all": all, "loading": n.code, "pct": n.pct, "error": n.error})
}
fn tell(c: &Core) {
    c.say("langs", state(c));
}

fn enable(c: &Core, code: &str) -> Result<(), String> {
    let mut s = c.store();
    if !s.settings.langs.iter().any(|l| l == code) {
        s.settings.langs.push(code.into());
        s.save_settings().map_err(|e| tr!("Could not save ({e}).", "Không lưu được ({e})."))?;
    }
    let n = json!(s.settings);
    std::mem::drop(s);
    c.say("settings", n);
    Ok(())
}

pub fn add(c: &Arc<Core>, code: &str) -> Result<(), String> {
    let p = packs::of(code).ok_or(tr("There is no such language.", "Không có ngôn ngữ này."))?;
    if c.engine.has(code) {
        return enable(c, code);
    }
    {
        let mut n = lock(&NOW);
        if !n.code.is_empty() {
            return Err(tr("Another language is still downloading. Wait for it to finish.", "Đang tải một ngôn ngữ khác. Đợi xong đã.").into());
        }
        *n = Now { code: code.into(), pct: 0, error: String::new() };
    }
    let (c, code) = (c.clone(), code.to_string());
    std::thread::spawn(move || {
        let r = packs::fetch(p, c.engine.more(), |pct| {
            lock(&NOW).pct = pct;
            tell(&c);
        })
        .and_then(|_| enable(&c, &code));
        *lock(&NOW) = Now { code: String::new(), pct: 0, error: r.err().unwrap_or_default() };
        tell(&c);
        // ready before the next sentence
        c.engine.models(&c.first()).ok();
    });
    Ok(())
}

pub fn drop(c: &Core, code: &str) -> Result<(), String> {
    let left = {
        let mut s = c.store();
        if s.settings.langs.len() < 2 {
            return Err(tr("Keep at least one language.", "Cần giữ ít nhất một ngôn ngữ.").into());
        }
        s.settings.langs.retain(|l| l != code);
        if s.settings.lang == code {
            s.settings.lang = AUTO.into();
        }
        s.save_settings().map_err(|e| tr!("Could not save ({e}).", "Không lưu được ({e})."))?;
        s.settings.clone()
    };
    c.engine.drop_unused(&left.langs);
    c.say("settings", json!(left));
    Ok(())
}

/// Words spoken while the user's language is still on its way would come out as nonsense in another one.
pub fn wait(want: &str) -> Result<(), String> {
    let n = lock(&NOW);
    if n.code.is_empty() || (want != AUTO && want != n.code) { Ok(()) } else { Err(tr!("The language is downloading, {}%. Wait a moment, then try again.", "Đang tải ngôn ngữ, {}%. Đợi chút rồi nói lại.", n.pct)) }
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
