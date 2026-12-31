use super::{Paste, Target};
use blitz_core::{hotkey::{Action, Binds, Machine}, tr};
use std::cell::RefCell;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PWSTR, w};

/// Marks key presses we send, so our own hook lets them through.
const OURS: usize = 0x424C_4954;
const TEXT: u32 = 13; // CF_UNICODETEXT


// ---- which app ----

fn exe(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        CloseHandle(h).ok();
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}

/// The name a program gives itself ("Visual Studio Code"), else its file name.
fn nice(path: &str) -> String {
    let stem = std::path::Path::new(path).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
    let named = || unsafe {
        let p = HSTRING::from(path);
        let n = GetFileVersionInfoSizeW(&p, None);
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr().cast()).ok()?;
        let (mut v, mut l) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr().cast(), w!("\\VarFileInfo\\Translation"), &mut v, &mut l).as_bool() || l < 4 {
            return None;
        }
        let t = std::slice::from_raw_parts(v as *const u16, 2);
        let q = HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr().cast(), &q, &mut v, &mut l).as_bool() || l < 2 {
            return None;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(v as *const u16, l as usize - 1));
        let s = s.trim_matches(['\0', ' ']).to_string();
        (!s.is_empty() && s.chars().count() <= 28).then_some(s)
    };
    named().unwrap_or_else(|| {
        let mut c = stem.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
    })
}

fn title(h: HWND) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}

/// Sites worth telling apart inside a browser.
const SITES: [&str; 12] = ["Gmail", "Slack", "Google Docs", "Notion", "Messenger", "Facebook", "Zalo", "ChatGPT", "Claude", "Gemini", "GitHub", "Outlook"];

fn desktop(c: &str) -> bool {
    matches!(c, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland")
}

pub fn target() -> Target {
    let h = unsafe { GetForegroundWindow() };
    if h.is_invalid() || desktop(&class(h)) {
        return Target::default();
    }
    let p = pid(h);
    if p == std::process::id() {
        return Target { app: "BlitzFlow".into(), win: h.0 as isize, own: true };
    }
    let path = exe(p).unwrap_or_default();
    let file = path.rsplit('\\').next().unwrap_or("").to_lowercase();
    let mut app = nice(&path);
    if matches!(file.as_str(), "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "coccoc.exe" | "browser.exe" | "opera.exe" | "vivaldi.exe" | "arc.exe") {
        let t = title(h);
        if let Some(s) = SITES.iter().find(|s| t.contains(*s)) {
            app = s.to_string();
        }
    }
    Target { app, win: h.0 as isize, own: false }
}

fn elevated(p: HANDLE) -> Option<bool> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(p, TOKEN_QUERY, &mut t).ok()?;
        let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0);
        let r = GetTokenInformation(t, TokenElevation, Some((&raw mut e).cast()), size_of::<TOKEN_ELEVATION>() as u32, &mut n);
        CloseHandle(t).ok();
        r.ok().map(|_| e.TokenIsElevated != 0)
    }
}
/// Windows silently drops input from a normal program to an administrator's.
fn locked(h: HWND) -> bool {
    unsafe {
        if elevated(GetCurrentProcess()) == Some(true) {
            return false;
        }
        match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid(h)) {
            Ok(p) => {
                let e = elevated(p).unwrap_or(true);
                CloseHandle(p).ok();
                e
            }
            Err(_) => false,
        }
    }
}

/// True when the focused thing certainly takes no text. Anything unsure is tried.
fn no_field() -> bool {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let check = || -> windows::core::Result<bool> {
            let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let e = a.GetFocusedElement()?;
            let k = e.CurrentControlType()?;
            if [UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId, UIA_RadioButtonControlTypeId, UIA_HyperlinkControlTypeId, UIA_ImageControlTypeId, UIA_ListItemControlTypeId, UIA_TreeItemControlTypeId, UIA_TabItemControlTypeId, UIA_MenuItemControlTypeId, UIA_SliderControlTypeId].contains(&k) {
                return Ok(true);
            }
            // a web page itself, rather than a field on it
            let web = matches!(e.CurrentFrameworkId()?.to_string().as_str(), "Chrome" | "Gecko");
            if web && k == UIA_DocumentControlTypeId {
                let v: IUIAutomationValuePattern = e.GetCurrentPatternAs(UIA_ValuePatternId)?;
                return Ok(v.CurrentIsReadOnly()?.as_bool());
            }
            Ok(false)
        };
        tx.send(check().unwrap_or(false)).ok();
        if com {
            CoUninitialize();
        }
    });
    rx.recv_timeout(Duration::from_millis(350)).unwrap_or(false)
}

// ---- typing ----

fn press(keys: &[(VIRTUAL_KEY, bool)]) {
    let i: Vec<INPUT> = keys
        .iter()
        .map(|(k, up)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: *k, wScan: unsafe { MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_VSC) } as u16, dwFlags: if *up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: OURS } },
        })
        .collect();
    unsafe { SendInput(&i, size_of::<INPUT>() as i32) };
}

fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) as u16 & 0x8000 != 0 }
}

/// Ctrl plus a letter, once the user's own fingers are off Ctrl, Alt, Shift and Win.
fn ctrl(k: VIRTUAL_KEY) {
    const MODS: [VIRTUAL_KEY; 8] = [VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN];
    let t = Instant::now();
    while MODS.iter().any(|m| held(*m)) && t.elapsed() < Duration::from_millis(1200) {
        std::thread::sleep(Duration::from_millis(15));
    }
    let up: Vec<_> = MODS.iter().filter(|m| held(**m)).map(|m| (*m, true)).collect();
    if !up.is_empty() {
        press(&up);
    }
    press(&[(VK_CONTROL, false), (k, false), (k, true), (VK_CONTROL, true)]);
}

// ---- clipboard ----

struct Clip;
impl Clip {
    fn open(w: Option<HWND>) -> Option<Clip> {
        for _ in 0..25 {
            if unsafe { OpenClipboard(w) }.is_ok() {
                return Some(Clip);
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        None
    }
}
impl Drop for Clip {
    fn drop(&mut self) {
        unsafe { CloseClipboard() }.ok();
    }
}

fn bytes(f: u32) -> Option<Vec<u8>> {
    unsafe {
        let h = HGLOBAL(GetClipboardData(f).ok()?.0);
        let n = GlobalSize(h);
        let p = GlobalLock(h);
        if p.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(p as *const u8, n).to_vec();
        GlobalUnlock(h).ok();
        Some(v)
    }
}
fn put(f: u32, b: &[u8]) {
    unsafe {
        let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, b.len().max(1)) else { return };
        let p = GlobalLock(h);
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len());
            GlobalUnlock(h).ok();
            SetClipboardData(f, Some(HANDLE(h.0))).ok();
        }
    }
}
fn wide(s: &str) -> Vec<u8> {
    s.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

type Saved = Vec<(u32, Vec<u8>)>;

/// Copies what the user had on the clipboard. Picture handles are skipped; Windows makes them again from CF_DIB.
fn backup() -> Saved {
    let Some(_c) = Clip::open(None) else { return vec![] };
    let (mut v, mut f, mut total) = (vec![], 0, 0);
    loop {
        f = unsafe { EnumClipboardFormats(f) };
        if f == 0 {
            return v;
        }
        if matches!(f, 2 | 3 | 9 | 14 | 0x80..=0x8E | 0x300..=0x3FF) {
            continue;
        }
        if let Some(b) = bytes(f) {
            total += b.len();
            if total > 80 << 20 {
                return v;
            }
            v.push((f, b));
        }
    }
}
fn restore(s: &Saved) {
    if let Some(_c) = Clip::open(None) {
        unsafe { EmptyClipboard() }.ok();
        for (f, b) in s {
            put(*f, b);
        }
    }
}

/// Puts text on the clipboard for the user to keep.
pub fn copy(s: &str) {
    if let Some(_c) = Clip::open(None) {
        unsafe { EmptyClipboard() }.ok();
        put(TEXT, &wide(s));
    }
}

#[derive(Default)]
struct Offer {
    data: Vec<u8>,
    taken: bool,
    /// The programs that count as "the app took it".
    want: Vec<u32>,
}
thread_local!(static OFFER: RefCell<Offer> = RefCell::default());

unsafe extern "system" fn offer_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_RENDERFORMAT && wp.0 as u32 == TEXT {
        let by = unsafe { GetOpenClipboardWindow() }.ok().map(pid);
        let data = OFFER.with_borrow_mut(|o| {
            // a clipboard manager peeking is not the app pasting
            if by.is_none_or(|p| p == 0 || o.want.contains(&p)) {
                o.taken = true;
            }
            o.data.clone()
        });
        put(TEXT, &data);
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

fn pump(until: impl Fn() -> bool, most: Duration) -> bool {
    let t = Instant::now();
    loop {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
        if until() {
            return true;
        }
        if t.elapsed() > most {
            return false;
        }
        unsafe { MsgWaitForMultipleObjects(None, false, 10, QS_ALLINPUT) };
    }
}

/// Offers the text without handing it over. Only an app that really pastes asks for it, so we know whether it landed.
fn offer(text: &str, want: Vec<u32>) -> bool {
    unsafe {
        let Ok(inst) = GetModuleHandleW(None) else { return false };
        let c = WNDCLASSW { lpfnWndProc: Some(offer_proc), hInstance: inst.into(), lpszClassName: w!("BlitzFlowClip"), ..Default::default() };
        RegisterClassW(&c);
        let Ok(win) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("BlitzFlowClip"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst.into()), None) else { return false };
        let old = backup();
        OFFER.set(Offer { data: wide(text), taken: false, want });
        let mut ok = false;
        if let Some(c) = Clip::open(Some(win)) {
            EmptyClipboard().ok();
            // keep dictation out of the Win+V history and cloud clipboard
            put(RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")), &[0; 4]);
            put(RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")), &[0; 4]);
            put(RegisterClipboardFormatW(w!("CanUploadToCloudClipboard")), &[0; 4]);
            SetClipboardData(TEXT, None).ok();
            drop(c);
            let seq = GetClipboardSequenceNumber();
            ctrl(VK_V);
            ok = pump(|| OFFER.with_borrow(|o| o.taken), Duration::from_millis(900));
            // some apps read twice
            pump(|| false, Duration::from_millis(if ok { 250 } else { 0 }));
            // unless somebody copied something meanwhile, give the user's clipboard back
            if GetClipboardSequenceNumber() == seq || GetClipboardOwner().is_ok_and(|o| o == win) {
                restore(&old);
            }
        }
        DestroyWindow(win).ok();
        ok
    }
}

pub fn paste(text: &str, to: &Target) -> Paste {
    let h = unsafe { GetForegroundWindow() };
    if h.is_invalid() || desktop(&class(h)) {
        return Paste::Nowhere;
    }
    // begun on the desktop and then clicked into a field: that field is what was meant
    if to.win != 0 && pid(h) != pid(HWND(to.win as *mut _)) {
        return Paste::Moved;
    }
    if locked(h) {
        return Paste::Locked;
    }
    if pid(h) == std::process::id() || no_field() {
        return Paste::Nowhere;
    }
    let mut want = vec![pid(h)];
    unsafe {
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut g).is_ok() && !g.hwndFocus.is_invalid() {
            want.push(pid(g.hwndFocus));
        }
        // store apps sit inside another program's window
        if class(h) == "ApplicationFrameWindow" {
            unsafe extern "system" fn each(c: HWND, l: LPARAM) -> BOOL {
                unsafe { (*(l.0 as *mut Vec<u32>)).push(pid(c)) };
                true.into()
            }
            let _ = EnumChildWindows(Some(h), Some(each), LPARAM((&raw mut want) as isize));
        }
    }
    if offer(text, want) { Paste::Done } else { Paste::Nowhere }
}

/// The selected text, read with Ctrl+C and with the clipboard put back.
pub fn selection(to: &Target) -> Option<String> {
    let h = unsafe { GetForegroundWindow() };
    if to.own || h.is_invalid() || desktop(&class(h)) || locked(h) {
        return None;
    }
    let old = backup();
    let seq = unsafe { GetClipboardSequenceNumber() };
    ctrl(VK_C);
    let t = Instant::now();
    while unsafe { GetClipboardSequenceNumber() } == seq {
        if t.elapsed() > Duration::from_millis(700) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    std::thread::sleep(Duration::from_millis(60));
    let b = Clip::open(None).and_then(|_c| bytes(TEXT));
    restore(&old);
    let u: Vec<u16> = b?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&u).replace("\r\n", "\n"))
}

pub fn undo() {
    ctrl(VK_Z);
}

// ---- global keys ----

fn name(vk: u32) -> Option<String> {
    Some(match VIRTUAL_KEY(vk as u16) {
        VK_CAPITAL => "CapsLock".into(),
        VK_LCONTROL | VK_RCONTROL | VK_CONTROL => "Ctrl".into(),
        VK_LMENU | VK_RMENU | VK_MENU => "Alt".into(),
        VK_LSHIFT | VK_RSHIFT | VK_SHIFT => "Shift".into(),
        VK_LWIN | VK_RWIN => "Win".into(),
        VK_SPACE => "Space".into(),
        VK_ESCAPE => "Esc".into(),
        VK_PAUSE => "Pause".into(),
        VK_SCROLL => "ScrollLock".into(),
        VK_INSERT => "Insert".into(),
        _ => match vk {
            0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
            0x70..=0x87 => format!("F{}", vk - 0x6F),
            _ => return None,
        },
    })
}
fn code(k: &str) -> Option<VIRTUAL_KEY> {
    (0x13..=0x91).find(|v| name(*v).as_deref() == Some(k)).map(|v| VIRTUAL_KEY(v as u16))
}
fn down(k: &str) -> bool {
    match k {
        "Ctrl" => held(VK_CONTROL),
        "Alt" => held(VK_MENU),
        "Shift" => held(VK_SHIFT),
        "Win" => held(VK_LWIN) || held(VK_RWIN),
        _ => code(k).is_some_and(held),
    }
}

static KEYS: Mutex<Option<Machine>> = Mutex::new(None);
/// While the settings page waits for a new shortcut, keys go there.
static ASK: Mutex<Option<(Vec<String>, mpsc::Sender<Vec<String>>)>> = Mutex::new(None);
static OUT: Mutex<Option<mpsc::Sender<Action>>> = Mutex::new(None);

unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        if k.dwExtraInfo != OURS && let Some(n) = name(k.vkCode) {
            let press = matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let mut ask = crate::flow::lock(&ASK);
            if let Some((got, _)) = &mut *ask {
                if press {
                    if !got.contains(&n) {
                        got.push(n);
                    }
                } else if !got.is_empty() && let Some((g, tx)) = ask.take() {
                    tx.send(g).ok();
                }
                return LRESULT(1);
            }
            drop(ask);
            if let Some(m) = &mut *crate::flow::lock(&KEYS) {
                if press {
                    m.sync(|x| x == n || down(x));
                }
                let (acts, eat) = m.key(&n, press, k.time as u64);
                if !acts.is_empty() && let Some(tx) = &*crate::flow::lock(&OUT) {
                    acts.into_iter().for_each(|a| { tx.send(a).ok(); });
                }
                if eat {
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

pub fn keys(binds: Binds, templates: u8, act: impl Fn(Action) + Send + 'static) {
    let mut m = Machine::new(binds);
    m.templates = templates;
    *crate::flow::lock(&KEYS) = Some(m);
    let (tx, rx) = mpsc::channel();
    *crate::flow::lock(&OUT) = Some(tx);
    std::thread::spawn(move || {
        for a in rx {
            if let Action::Tap(k) = &a {
                if let Some(k) = code(k) {
                    press(&[(k, false), (k, true)]);
                }
            } else {
                // an unused key, so letting go of Win or Alt does not open a menu
                if held(VK_LWIN) || held(VK_RWIN) || held(VK_MENU) {
                    press(&[(VIRTUAL_KEY(0xE8), false), (VIRTUAL_KEY(0xE8), true)]);
                }
                act(a);
            }
        }
    });
    std::thread::spawn(|| unsafe {
        let _hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(None).ok().map(Into::into), 0);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
    });
}
pub fn rebind(binds: Binds, templates: u8) {
    if let Some(m) = &mut *crate::flow::lock(&KEYS) {
        m.binds = binds;
        m.templates = templates;
    }
}
/// Waits for the user to press the shortcut they want.
pub fn ask_keys() -> Option<Vec<String>> {
    let (tx, rx) = mpsc::channel();
    *crate::flow::lock(&ASK) = Some((vec![], tx));
    let r = rx.recv_timeout(Duration::from_secs(8)).ok();
    *crate::flow::lock(&ASK) = None;
    r
}
pub fn listening(on: bool) {
    if let Some(m) = &mut *crate::flow::lock(&KEYS) {
        m.set_listening(on);
    }
}

// ---- windows and secrets ----

pub fn cursor() -> Option<(f64, f64)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some((p.x as f64, p.y as f64))
}
pub fn button_down() -> bool {
    held(VK_LBUTTON)
}
/// Shows and moves the small button without ever taking the cursor from the app in use.
pub fn float(win: &tauri::WebviewWindow, at: Option<(f64, f64, f64, f64)>, show: bool) {
    let Ok(h) = win.hwnd() else { return };
    let h = HWND(h.0);
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let want = ex | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW).0 as isize;
        if ex != want {
            SetWindowLongPtrW(h, GWL_EXSTYLE, want);
        }
        if !show {
            let _ = ShowWindow(h, SW_HIDE);
            return;
        }
        let (x, y, w, hh, f) = at.map_or((0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE), |(x, y, w, h)| (x.round() as i32, y.round() as i32, w.round() as i32, h.round() as i32, SET_WINDOW_POS_FLAGS(0)));
        SetWindowPos(h, Some(HWND_TOPMOST), x, y, w, hh, f | SWP_NOACTIVATE | SWP_SHOWWINDOW).ok();
    }
}

/// Only this part of the small button's window can be seen and clicked: left, top, width, height. Beside it the mouse
/// reaches the app underneath.
pub fn shape(win: &tauri::WebviewWindow, (x, y, w, h): (f64, f64, f64, f64)) {
    let Ok(win) = win.hwnd() else { return };
    unsafe {
        let r = CreateRectRgn(x.floor() as i32, y.floor() as i32, (x + w).ceil() as i32, (y + h).ceil() as i32);
        // from here on it belongs to Windows
        SetWindowRgn(HWND(win.0), Some(r), false);
    }
}

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
}
fn take(o: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(o.pbData.cast())));
        v
    }
}
/// Encrypted so that only this Windows account can read it.
pub fn seal(s: &str) -> Result<Vec<u8>, String> {
    let mut o = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&blob(s.as_bytes()), None, None, None, None, 0, &mut o) }.map_err(|e| e.to_string())?;
    Ok(take(o))
}
pub fn unseal(b: &[u8]) -> String {
    let mut o = CRYPT_INTEGER_BLOB::default();
    if b.is_empty() || unsafe { CryptUnprotectData(&blob(b), None, None, None, None, 0, &mut o) }.is_err() {
        return String::new();
    }
    String::from_utf8(take(o)).unwrap_or_default()
}

/// Seconds since the user last touched the keyboard or mouse.
pub fn idle() -> u64 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut i) }.as_bool() {
        return 0;
    }
    (unsafe { windows::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(i.dwTime) / 1000) as u64
}
/// The installer closes this app itself once it is ready to copy, and starts the new one. If it gives up earlier, we are still here.
pub fn install(setup: &std::path::Path, quiet: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(setup);
    c.raw_arg("/S /UPDATE /R");
    if quiet {
        c.raw_arg("/ARGS --hidden");
    }
    let r = c.status().map_err(|e| tr!("Could not open the installer ({e}).", "Không mở được bộ cài ({e})."))?;
    Err(tr!("The installer stopped halfway (code {}). The old version still works.", "Bộ cài dừng giữa chừng (mã {}). Bản cũ vẫn dùng được.", r.code().unwrap_or(-1)))
}
pub fn browse(_: &str) -> Result<(), String> {
    Ok(())
}
