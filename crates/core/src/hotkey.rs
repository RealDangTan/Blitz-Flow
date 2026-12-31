//! Which key presses mean something. The system layer feeds every key in and is told what to do and what to swallow.
use crate::tr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dictate,
    Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Start(Kind),
    /// Released: turn what was said into text.
    Stop,
    Cancel,
    /// Keep listening with no key held.
    HandsFree,
    PasteLast,
    Template(u8),
    /// The hold key was only tapped: let it do its normal job.
    Tap(String),
}

/// Keys by name: "CapsLock", "Ctrl", "Alt", "Shift", "Win", "Space", "Esc", "A".."Z", "0".."9", "F1".."F24".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Binds {
    pub hold: Vec<String>,
    pub hands_free: Vec<String>,
    pub command: Vec<String>,
    pub paste_last: Vec<String>,
}

fn v(k: &[&str]) -> Vec<String> {
    k.iter().map(|s| s.to_string()).collect()
}

impl Default for Binds {
    fn default() -> Self {
        Self { hold: v(&["CapsLock"]), hands_free: v(&["Ctrl", "Win", "Space"]), command: v(&["Ctrl", "Win", "Alt"]), paste_last: v(&["Alt", "Shift", "Z"]) }
    }
}

impl Binds {
    /// A binding that would take over normal typing is refused.
    pub fn check(keys: &[String]) -> Result<(), &'static str> {
        let modifier = |k: &String| matches!(k.as_str(), "Ctrl" | "Alt" | "Shift" | "Win");
        let alone = |k: &String| k == "CapsLock" || k == "Pause" || k == "ScrollLock" || k == "Insert" || (k.len() > 1 && k.starts_with('F') && k[1..].parse::<u8>().is_ok());
        match keys {
            [] => Err(tr("No keys yet", "Chưa có phím nào")),
            [k] if alone(k) => Ok(()),
            [_] => Err(tr("This key is for typing. Add Ctrl, Alt or Win", "Phím này dùng để gõ chữ, hãy thêm Ctrl, Alt hoặc Win")),
            _ if keys.contains(&"Esc".into()) => Err(tr("Esc is for cancelling", "Esc dùng để hủy")),
            _ if keys.iter().any(|k| modifier(k) && k != "Shift") || keys.iter().any(alone) => Ok(()),
            _ => Err(tr("Ctrl, Alt or Win has to be one of the keys", "Cần có Ctrl, Alt hoặc Win")),
        }
    }
}

#[derive(PartialEq)]
enum Mode {
    Idle,
    /// `again`: pressed a second time right after a tap, so another short press keeps listening.
    Hold { since: u64, keys: Vec<String>, kind: Kind, again: bool },
    Free,
}

pub struct Machine {
    pub binds: Binds,
    /// Template numbers that exist, so Alt+7 still reaches the app when there is no template 7.
    pub templates: u8,
    down: BTreeSet<String>,
    swallowed: BTreeSet<String>,
    mode: Mode,
    /// The last short press: when it ended and what it would have started.
    tapped: Option<(u64, Kind)>,
}

/// A press shorter than this is a tap, not speech.
const TAP_MS: u64 = 250;
/// Two taps this close together are a double press.
const TWICE_MS: u64 = 400;

impl Machine {
    pub fn new(binds: Binds) -> Self {
        Self { binds, templates: 3, down: BTreeSet::new(), swallowed: BTreeSet::new(), mode: Mode::Idle, tapped: None }
    }
    /// Listening began or ended without a key (a click on the dock, silence, an error).
    pub fn set_listening(&mut self, on: bool) {
        self.mode = if on { Mode::Free } else { Mode::Idle };
    }
    /// Catch up with what is really going on, for systems that only report whole shortcuts.
    pub fn follow(&mut self, listening: bool) {
        match (&self.mode, listening) {
            (Mode::Idle, true) => self.mode = Mode::Free,
            (Mode::Free, false) => self.mode = Mode::Idle,
            _ => {}
        }
    }
    /// Forget keys the system says are up; their release was never seen (lock screen, elevated window).
    pub fn sync(&mut self, really_down: impl Fn(&str) -> bool) {
        // the system never saw a swallowed key go down, so it cannot say
        self.down.retain(|k| self.swallowed.contains(k) || really_down(k));
    }
    /// Returns what to do and whether the key must not reach the app.
    pub fn key(&mut self, k: &str, down: bool, now: u64) -> (Vec<Action>, bool) {
        if !down {
            self.down.remove(k);
            let eat = self.swallowed.remove(k);
            if let Mode::Hold { since, keys, kind, again } = &self.mode && keys.iter().any(|x| x == k) {
                let tap = now.saturating_sub(*since) < TAP_MS;
                let mut out = vec![match (tap, again) {
                    (true, true) => Action::HandsFree,
                    (true, false) => Action::Cancel,
                    _ => Action::Stop,
                }];
                // the second tap is passed on too, which puts Caps Lock back as it was
                if tap && keys.len() == 1 {
                    out.push(Action::Tap(k.into()));
                }
                self.tapped = (tap && !again).then_some((now, *kind));
                self.mode = if tap && *again { Mode::Free } else { Mode::Idle };
                return (out, eat);
            }
            return (vec![], eat);
        }
        if !self.down.insert(k.into()) {
            return (vec![], self.swallowed.contains(k)); // auto-repeat
        }
        let is = |b: &[String]| b.len() == self.down.len() && b.iter().all(|x| self.down.contains(x));
        let (hold, free, cmd, last) = (is(&self.binds.hold), is(&self.binds.hands_free), is(&self.binds.command), is(&self.binds.paste_last));
        let tapped = self.tapped;
        if !self.binds.hold.iter().chain(&self.binds.command).any(|x| x == k) {
            self.tapped = None; // something else was typed in between
        }
        let out = match &self.mode {
            Mode::Idle if hold || cmd => {
                let (kind, keys) = if hold { (Kind::Dictate, &self.binds.hold) } else { (Kind::Command, &self.binds.command) };
                self.mode = Mode::Hold { since: now, keys: keys.clone(), kind, again: tapped.is_some_and(|(t, was)| was == kind && now.saturating_sub(t) < TWICE_MS) };
                self.tapped = None;
                vec![Action::Start(kind)]
            }
            Mode::Idle if free => {
                self.mode = Mode::Free;
                vec![Action::Start(Kind::Dictate), Action::HandsFree]
            }
            Mode::Idle if last => vec![Action::PasteLast],
            Mode::Idle if self.down.len() == 2 && self.down.contains("Alt") => match k.parse::<u8>() {
                Ok(n) if n >= 1 && n <= self.templates => vec![Action::Template(n)],
                _ => vec![],
            },
            Mode::Hold { .. } | Mode::Free if k == "Esc" => {
                self.mode = Mode::Idle;
                vec![Action::Cancel]
            }
            Mode::Hold { .. } if k == "Space" => {
                self.mode = Mode::Free;
                vec![Action::HandsFree]
            }
            Mode::Free if hold || free => {
                self.mode = Mode::Idle;
                vec![Action::Stop]
            }
            _ => vec![],
        };
        let eat = !out.is_empty();
        if eat {
            self.swallowed.insert(k.into());
        }
        (out, eat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    fn run(m: &mut Machine, s: &[(&str, bool, u64)]) -> (Vec<Action>, Vec<bool>) {
        let (mut a, mut e) = (vec![], vec![]);
        for (k, d, t) in s {
            let (x, y) = m.key(k, *d, *t);
            a.extend(x);
            e.push(y);
        }
        (a, e)
    }
    fn m() -> Machine {
        Machine::new(Binds::default())
    }
    #[test]
    fn hold_speak_release() {
        let (a, e) = run(&mut m(), &[("CapsLock", true, 0), ("CapsLock", true, 30), ("CapsLock", false, 900)]);
        assert_eq!(a, [Start(Kind::Dictate), Stop]);
        assert_eq!(e, [true, true, true]);
    }
    #[test]
    fn a_tap_is_still_caps_lock() {
        let (a, _) = run(&mut m(), &[("CapsLock", true, 0), ("CapsLock", false, 120)]);
        assert_eq!(a, [Start(Kind::Dictate), Cancel, Tap("CapsLock".into())]);
    }
    #[test]
    fn two_taps_listen_until_the_next_press() {
        let tap = || Tap("CapsLock".into());
        let two = [("CapsLock", true, 0), ("CapsLock", false, 80), ("CapsLock", true, 250), ("CapsLock", false, 330)];
        let mut x = m();
        // passed on twice, so Caps Lock ends as it began
        assert_eq!(run(&mut x, &two).0, [Start(Kind::Dictate), Cancel, tap(), Start(Kind::Dictate), HandsFree, tap()]);
        assert!(run(&mut x, &[("A", true, 900), ("A", false, 950)]).0.is_empty());
        assert_eq!(run(&mut x, &[("CapsLock", true, 9000), ("CapsLock", false, 9080)]), (vec![Stop], vec![true, true]));
        // and the press that ended it does not count as the first of two
        assert_eq!(run(&mut x, &[("CapsLock", true, 9200), ("CapsLock", false, 9280)]).0, [Start(Kind::Dictate), Cancel, tap()]);
    }
    #[test]
    fn slow_or_interrupted_taps_are_two_single_ones() {
        let one = [Start(Kind::Dictate), Cancel, Tap("CapsLock".into())];
        for s in [vec![("CapsLock", true, 900), ("CapsLock", false, 980)], vec![("A", true, 120), ("A", false, 150), ("CapsLock", true, 250), ("CapsLock", false, 330)]] {
            let mut x = m();
            assert_eq!(run(&mut x, &[("CapsLock", true, 0), ("CapsLock", false, 80)]).0, one);
            assert_eq!(run(&mut x, &s).0, one);
        }
    }
    #[test]
    fn a_tap_then_a_hold_is_a_hold() {
        assert_eq!(run(&mut m(), &[("CapsLock", true, 0), ("CapsLock", false, 80), ("CapsLock", true, 250), ("CapsLock", false, 2000)]).0, [Start(Kind::Dictate), Cancel, Tap("CapsLock".into()), Start(Kind::Dictate), Stop]);
    }
    #[test]
    fn a_chord_can_be_pressed_twice_too() {
        let mut x = Machine::new(Binds { hold: v(&["Ctrl", "Win"]), ..Default::default() });
        let (a, _) = run(&mut x, &[("Ctrl", true, 0), ("Win", true, 10), ("Win", false, 90), ("Ctrl", false, 95), ("Ctrl", true, 220), ("Win", true, 230), ("Win", false, 300), ("Ctrl", false, 310)]);
        assert_eq!(a, [Start(Kind::Dictate), Cancel, Start(Kind::Dictate), HandsFree]);
    }
    #[test]
    fn follows_what_was_started_with_the_mouse() {
        let mut x = m();
        x.follow(true);
        assert_eq!(x.key("CapsLock", true, 0).0, [Stop]);
        x.key("CapsLock", false, 50);
        x.follow(false);
        assert_eq!(x.key("CapsLock", true, 5000).0, [Start(Kind::Dictate)]);
    }
    #[test]
    fn space_locks_then_the_key_stops() {
        let (a, e) = run(&mut m(), &[("CapsLock", true, 0), ("Space", true, 500), ("Space", false, 550), ("CapsLock", false, 600), ("A", true, 700), ("A", false, 710), ("CapsLock", true, 5000), ("CapsLock", false, 5050)]);
        assert_eq!(a, [Start(Kind::Dictate), HandsFree, Stop]);
        assert_eq!(e, [true, true, true, true, false, false, true, true]);
    }
    #[test]
    fn escape_cancels_and_only_while_listening() {
        let (a, e) = run(&mut m(), &[("Esc", true, 0), ("Esc", false, 1), ("CapsLock", true, 10), ("Esc", true, 400), ("Esc", false, 410), ("CapsLock", false, 800)]);
        assert_eq!(a, [Start(Kind::Dictate), Cancel]);
        assert_eq!(e, [false, false, true, true, true, true]);
    }
    #[test]
    fn chords() {
        let (a, e) = run(&mut m(), &[("Ctrl", true, 0), ("Win", true, 5), ("Alt", true, 10), ("Alt", false, 2000), ("Win", false, 2001), ("Ctrl", false, 2002)]);
        assert_eq!(a, [Start(Kind::Command), Stop]);
        assert_eq!(e, [false, false, true, true, false, false]);
        assert_eq!(run(&mut m(), &[("Ctrl", true, 0), ("Win", true, 5), ("Space", true, 10)]).0, [Start(Kind::Dictate), HandsFree]);
        assert_eq!(run(&mut m(), &[("Alt", true, 0), ("Shift", true, 5), ("Z", true, 10)]).0, [PasteLast]);
        assert_eq!(run(&mut m(), &[("Alt", true, 0), ("2", true, 5), ("2", false, 9), ("9", true, 10)]).0, [Template(2)]);
        assert!(run(&mut m(), &[("Ctrl", true, 0), ("Shift", true, 5), ("Z", true, 10), ("Ctrl", true, 11)]).0.is_empty());
    }
    #[test]
    fn stuck_keys_are_forgotten() {
        let mut x = m();
        run(&mut x, &[("Win", true, 0), ("L", true, 5)]); // the releases go to the lock screen
        x.sync(|_| false);
        assert_eq!(x.key("CapsLock", true, 10).0, [Start(Kind::Dictate)]);
    }
    #[test]
    fn typing_keys_are_refused_as_bindings() {
        assert!(Binds::check(&v(&["A"])).is_err() && Binds::check(&v(&["Shift", "A"])).is_err() && Binds::check(&[]).is_err());
        assert!(Binds::check(&v(&["F9"])).is_ok() && Binds::check(&v(&["Ctrl", "Alt"])).is_ok() && Binds::check(&v(&["CapsLock"])).is_ok());
    }
}
