//! Android: the Kotlin side (Native.kt) owns the microphone, the button and the text field; this only talks to it.
use super::{Paste, Target};
use blitz_core::{i18n, tr};
use jni::objects::{GlobalRef, JClass, JObject, JShortArray, JString, JValue};
use jni::sys::{jboolean, jint, jlong};
use jni::{JNIEnv, JavaVM};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

struct Java {
    vm: JavaVM,
    /// Threads made by Rust cannot look the class up by name, so it is kept.
    class: GlobalRef,
    dirs: (PathBuf, PathBuf),
}
static JAVA: OnceLock<Java> = OnceLock::new();
static SINK: Mutex<Option<crate::mic::Sink>> = Mutex::new(None);

pub fn dirs() -> (PathBuf, PathBuf) {
    JAVA.get().map(|j| j.dirs.clone()).unwrap_or_default()
}

/// Calls one static function of Native with text arguments.
fn call<T>(name: &str, sig: &str, args: &[&str], read: impl FnOnce(&mut JNIEnv, jni::objects::JValueOwned) -> Option<T>) -> Option<T> {
    let j = JAVA.get()?;
    let mut e = j.vm.attach_current_thread().ok()?;
    let r = e.with_local_frame(16, |e| -> jni::errors::Result<Option<T>> {
        let own: Vec<JObject> = args.iter().map(|a| e.new_string(a).map(JObject::from)).collect::<Result<_, _>>()?;
        let v: Vec<JValue> = own.iter().map(JValue::Object).collect();
        let class: &JClass = j.class.as_obj().into();
        let r = e.call_static_method(class, name, sig, &v)?;
        Ok(read(e, r))
    });
    if e.exception_check().unwrap_or(false) {
        e.exception_describe().ok();
        e.exception_clear().ok();
    }
    r.ok().flatten()
}
fn text(e: &mut JNIEnv, v: jni::objects::JValueOwned) -> Option<String> {
    let s: JString = v.l().ok()?.into();
    e.get_string(&s).ok().map(Into::into)
}
fn say(name: &str, args: &[&str]) {
    let sig = format!("({})V", "Ljava/lang/String;".repeat(args.len()));
    call(name, &sig, args, |_, _| Some(()));
}
fn ask(name: &str) -> String {
    call(name, "()Ljava/lang/String;", &[], text).unwrap_or_default()
}

/// The language of our screens, for the button.
#[unsafe(no_mangle)]
extern "system" fn Java_vn_blitz_flow_Native_vietnamese(_: JNIEnv, _: JObject) -> jboolean {
    i18n::vi().into()
}

pub fn target() -> Target {
    let a = ask("front");
    if a.is_empty() { Target { app: "BlitzFlow".into(), win: 1, own: true } } else { Target { app: a, win: 1, own: false } }
}
pub fn paste(s: &str, to: &Target) -> Paste {
    match call("paste", "(Ljava/lang/String;Ljava/lang/String;)I", &[s, &to.app], |_, v| v.i().ok()) {
        Some(0) => Paste::Done,
        Some(1) => Paste::Moved,
        _ => Paste::Nowhere,
    }
}
pub fn copy(s: &str) {
    say("copy", &[s]);
}
pub fn setup(what: &str) {
    say("setup", &[what]);
}
pub fn hand(what: &str, s: &str) {
    say("hand", &[what, s]);
}
pub fn perms() -> Value {
    serde_json::from_str(&ask("permsJson")).unwrap_or_default()
}
pub fn tell(name: &str, v: &Value) {
    if matches!(name, "state" | "level") {
        say("tell", &[name, &v.to_string()]);
    }
}
pub fn mic_start(sink: crate::mic::Sink) -> Result<(), String> {
    *crate::flow::lock(&SINK) = Some(sink);
    let e = call("micStart", "()Ljava/lang/String;", &[], text).unwrap_or(tr("Could not open the microphone.", "Không mở được micro.").into());
    if e.is_empty() { Ok(()) } else { Err(e) }
}
pub fn mic_stop() {
    say("micStop", &[]);
    *crate::flow::lock(&SINK) = None;
}
/// Plays a file from a second on.
pub fn play(p: &std::path::Path, from: f64) -> Result<(), String> {
    let e = call("play", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;", &[&p.to_string_lossy(), &((from * 1000.0) as i64).to_string()], text).unwrap_or(tr("Could not play the sound.", "Không phát được tiếng.").into());
    if e.is_empty() { Ok(()) } else { Err(e) }
}
/// The second it is at; nothing once it is over.
pub fn played() -> Option<f64> {
    call("played", "()I", &[], |_, v| v.i().ok()).filter(|ms| *ms >= 0).map(|ms| ms as f64 / 1000.0)
}
pub fn play_stop() {
    say("playStop", &[]);
}
pub fn selection(_: &Target) -> Option<String> {
    None
}
pub fn undo() {}
pub fn listening(_: bool) {}
pub fn ask_keys() -> Option<Vec<String>> {
    None
}
/// The folder is private to the app.
pub fn seal(s: &str) -> Result<Vec<u8>, String> {
    Ok(s.as_bytes().to_vec())
}
pub fn unseal(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap_or_default()
}

fn string(e: &mut JNIEnv, s: &JString) -> String {
    e.get_string(s).map(Into::into).unwrap_or_default()
}

#[unsafe(no_mangle)]
extern "system" fn Java_vn_blitz_flow_Native_init(mut e: JNIEnv, this: JObject, data: JString, models: JString) {
    let dirs = (PathBuf::from(string(&mut e, &data)), PathBuf::from(string(&mut e, &models)));
    let class = e.get_object_class(&this).and_then(|c| e.new_global_ref(c));
    if let (Ok(vm), Ok(class)) = (e.get_java_vm(), class) {
        let _ = JAVA.set(Java { vm, class, dirs: dirs.clone() });
    }
    let core = crate::flow::core(&dirs.0, &dirs.1);
    // the button works without the app window ever having been opened
    let _ = core.emit.set(Box::new(|name, v| {
        tell(name, &v);
        crate::forward(name, v);
    }));
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| crate::update::begin(&core, || false));
}
#[unsafe(no_mangle)]
extern "system" fn Java_vn_blitz_flow_Native_talk(mut e: JNIEnv, _: JObject, what: JString) {
    let w = string(&mut e, &what);
    let Some(c) = crate::flow::get() else { return };
    // never hold up the screen's thread
    std::thread::spawn(move || match w.as_str() {
        "free" => c.start(blitz_core::hotkey::Kind::Dictate, true),
        "stop" => c.stop(),
        _ => c.cancel(),
    });
}
#[unsafe(no_mangle)]
extern "system" fn Java_vn_blitz_flow_Native_push(e: JNIEnv, _: JObject, pcm: JShortArray, n: jint) {
    let mut b = vec![0i16; n.max(0) as usize];
    if e.get_short_array_region(&pcm, 0, &mut b).is_ok() && let Some(f) = &mut *crate::flow::lock(&SINK) {
        f(&b.iter().map(|v| *v as f32 / 32768.0).collect::<Vec<_>>());
    }
}
#[unsafe(no_mangle)]
extern "system" fn Java_vn_blitz_flow_Native_perms(mut e: JNIEnv, _: JObject, json: JString) {
    let v: Value = serde_json::from_str(&string(&mut e, &json)).unwrap_or_default();
    crate::forward("perms", v);
}
/// Sound files the user picked, as [[file descriptor, name], …]. Each descriptor is ours to close.
#[unsafe(no_mangle)]
extern "system" fn Java_vn_blitz_flow_Native_picked(mut e: JNIEnv, _: JObject, json: JString) {
    use std::os::fd::FromRawFd;
    let v: Vec<(i32, String)> = serde_json::from_str(&string(&mut e, &json)).unwrap_or_default();
    // SAFETY: Kotlin detached them, so nobody else closes or uses them
    let files = v.into_iter().map(|(fd, name)| (unsafe { std::fs::File::from_raw_fd(fd) }, name)).collect();
    if let Some(c) = crate::flow::get() && let Err(e) = c.bring(files) {
        c.say("oops", e.into());
    }
}
#[unsafe(no_mangle)]
extern "system" fn Java_vn_blitz_flow_Native_missed(mut e: JNIEnv, _: JObject, why: JString) {
    let w = string(&mut e, &why);
    crate::forward("oops", w.into());
}
#[unsafe(no_mangle)]
extern "system" fn Java_vn_blitz_flow_Native_copied(_: JNIEnv, _: JObject, item: jlong) {
    if let Some(c) = crate::flow::get() {
        std::thread::spawn(move || {
            c.store().edit(item as u64, |i| i.loose = false).ok();
            c.say("history", Value::Null);
        });
    }
}

pub fn idle() -> u64 {
    0
}
/// Android asks the user; what they answer comes back through `Native.installed`.
pub fn install(apk: &std::path::Path, _: bool) -> Result<(), String> {
    let e = call("install", "(Ljava/lang/String;)Ljava/lang/String;", &[&apk.to_string_lossy()], text).unwrap_or(tr("Could not open the installer.", "Không mở được bộ cài.").into());
    if e.is_empty() { Ok(()) } else { Err(e) }
}
pub fn browse(_: &str) -> Result<(), String> {
    Ok(())
}
#[unsafe(no_mangle)]
extern "system" fn Java_vn_blitz_flow_Native_installed(mut e: JNIEnv, _: JObject, why: JString) {
    let w = string(&mut e, &why);
    if let Some(c) = crate::flow::get() {
        crate::update::failed(&c, w);
    }
}
