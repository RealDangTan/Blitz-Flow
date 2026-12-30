//! Where the small button lives: on one of the four screen edges, out of sight until the pointer comes near.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn has(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    fn far(&self, x: f64, y: f64) -> f64 {
        let dx = (self.x - x).max(x - self.x - self.w).max(0.0);
        let dy = (self.y - y).max(y - self.y - self.h).max(0.0);
        dx.hypot(dy)
    }
    fn grow(&self, d: f64) -> Rect {
        Rect { x: self.x - d, y: self.y - d, w: self.w + 2.0 * d, h: self.h + 2.0 * d }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// `at` is how far along the edge the middle of the button sits (0 to 1), so it survives a change of resolution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dock {
    pub screen: String,
    pub edge: Edge,
    pub at: f64,
}

impl Default for Dock {
    fn default() -> Self {
        Self { screen: String::new(), edge: Edge::Bottom, at: 0.5 }
    }
}

#[derive(Clone, Debug)]
pub struct Screen {
    pub name: String,
    /// The part not covered by the taskbar.
    pub area: Rect,
    pub scale: f64,
    pub primary: bool,
}

/// The dock's own screen, or the main one while that is unplugged.
pub fn screen<'a>(d: &Dock, all: &'a [Screen]) -> Option<&'a Screen> {
    all.iter().find(|s| s.name == d.screen).or_else(|| all.iter().find(|s| s.primary)).or(all.first())
}

/// The nearest edge to where the button was dropped.
pub fn snap(x: f64, y: f64, all: &[Screen]) -> Option<Dock> {
    let s = all.iter().min_by(|a, b| a.area.far(x, y).total_cmp(&b.area.far(x, y)))?;
    let a = s.area;
    let (fx, fy) = (((x - a.x) / a.w).clamp(0.0, 1.0), ((y - a.y) / a.h).clamp(0.0, 1.0));
    let (dl, dt) = (x - a.x, y - a.y);
    let (edge, _) = [(Edge::Left, dl), (Edge::Right, a.w - dl), (Edge::Top, dt), (Edge::Bottom, a.h - dt)].into_iter().min_by(|p, q| p.1.total_cmp(&q.1))?;
    Some(Dock { screen: s.name.clone(), edge, at: if matches!(edge, Edge::Left | Edge::Right) { fy } else { fx } })
}

/// Top-left corner of a `w` by `h` window sitting against its edge, always fully on the screen.
pub fn place(d: &Dock, a: Rect, w: f64, h: f64) -> (f64, f64) {
    let along = |start: f64, len: f64, size: f64| (start + len * d.at - size / 2.0).clamp(start, (start + len - size).max(start));
    match d.edge {
        Edge::Left => (a.x, along(a.y, a.h, h)),
        Edge::Right => (a.x + a.w - w, along(a.y, a.h, h)),
        Edge::Top => (along(a.x, a.w, w), a.y),
        Edge::Bottom => (along(a.x, a.w, w), a.y + a.h - h),
    }
}

/// Decides when the button is out. It needs a short stop near its edge, not a pass on the way elsewhere.
#[derive(Default)]
pub struct Reveal {
    pub shown: bool,
    since: Option<u64>,
}

pub const NEAR_MS: u64 = 110;
pub const AWAY_MS: u64 = 500;

impl Reveal {
    /// `size` is the button's window. `hold` keeps it out: listening, showing a result, being dragged.
    pub fn update(&mut self, d: &Dock, s: &Screen, size: (f64, f64), cursor: (f64, f64), hold: bool, now: u64) -> bool {
        let (x, y) = place(d, s.area, size.0, size.1);
        let r = Rect { x, y, w: size.0, h: size.1 };
        let near = if self.shown {
            r.grow(24.0 * s.scale).has(cursor.0, cursor.1)
        } else {
            // a thin strip along the edge, a bit longer than the button; one pixel past it covers the very edge
            let (deep, more) = (14.0 * s.scale, 36.0 * s.scale);
            let z = match d.edge {
                Edge::Left => Rect { x: s.area.x - 1.0, y: r.y - more, w: deep + 1.0, h: r.h + 2.0 * more },
                Edge::Right => Rect { x: s.area.x + s.area.w - deep, y: r.y - more, w: deep + 1.0, h: r.h + 2.0 * more },
                Edge::Top => Rect { x: r.x - more, y: s.area.y - 1.0, w: r.w + 2.0 * more, h: deep + 1.0 },
                Edge::Bottom => Rect { x: r.x - more, y: s.area.y + s.area.h - deep, w: r.w + 2.0 * more, h: deep + 1.0 },
            };
            z.has(cursor.0, cursor.1)
        };
        let want = near || hold;
        if want == self.shown {
            self.since = None;
        } else if hold {
            self.shown = true;
            self.since = None;
        } else {
            let t = *self.since.get_or_insert(now);
            if now.saturating_sub(t) >= if want { NEAR_MS } else { AWAY_MS } {
                self.shown = want;
                self.since = None;
            }
        }
        self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn two() -> Vec<Screen> {
        vec![
            Screen { name: "A".into(), area: Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1040.0 }, scale: 1.0, primary: true },
            Screen { name: "B".into(), area: Rect { x: 1920.0, y: -200.0, w: 2560.0, h: 1400.0 }, scale: 1.5, primary: false },
        ]
    }
    #[test]
    fn snaps_to_all_four_edges_and_both_screens() {
        let s = two();
        for (x, y, n, e) in [(30.0, 500.0, "A", Edge::Left), (960.0, 20.0, "A", Edge::Top), (900.0, 1000.0, "A", Edge::Bottom), (1900.0, 500.0, "A", Edge::Right), (4400.0, 300.0, "B", Edge::Right), (3000.0, -190.0, "B", Edge::Top), (900.0, 1075.0, "A", Edge::Bottom)] {
            let d = snap(x, y, &s).unwrap();
            assert_eq!((d.screen.as_str(), d.edge), (n, e), "{x},{y}");
        }
    }
    #[test]
    fn stays_on_screen_even_in_a_corner_or_after_growing() {
        let s = two();
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            for at in [0.0, 0.5, 1.0] {
                for (w, h) in [(90.0, 60.0), (420.0, 300.0)] {
                    let a = s[1].area;
                    let (x, y) = place(&Dock { screen: "B".into(), edge, at }, a, w, h);
                    assert!(x >= a.x && y >= a.y && x + w <= a.x + a.w && y + h <= a.y + a.h);
                }
            }
        }
    }
    #[test]
    fn comes_out_near_its_place_and_goes_back() {
        let s = two();
        let d = Dock::default();
        let mut r = Reveal::default();
        let sz = (90.0, 60.0);
        let mut at = |c: (f64, f64), hold, t| r.update(&d, &s[0], sz, c, hold, t);
        assert!(!at((960.0, 500.0), false, 0));
        assert!(!at((200.0, 1039.0), false, 100)); // the same edge, far from the button
        assert!(!at((960.0, 1039.0), false, 200)); // just arrived
        assert!(!at((960.0, 500.0), false, 250)); // only passing by
        assert!(!at((960.0, 1039.0), false, 300));
        assert!(at((960.0, 1039.0), false, 420));
        assert!(at((960.0, 1000.0), false, 2000)); // on the button
        assert!(at((960.0, 500.0), false, 2100));
        assert!(!at((960.0, 500.0), false, 2700));
        assert!(at((0.0, 0.0), true, 2710)); // listening shows it at once
        assert!(at((0.0, 0.0), false, 2720) && !at((0.0, 0.0), false, 3300));
    }
    #[test]
    fn unplugged_screen_falls_back() {
        let s = two();
        assert_eq!(screen(&Dock { screen: "gone".into(), ..Default::default() }, &s).unwrap().name, "A");
        assert!(screen(&Dock::default(), &[]).is_none() && snap(0.0, 0.0, &[]).is_none());
    }
}
