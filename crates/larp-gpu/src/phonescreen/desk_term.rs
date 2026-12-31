//! The VC Network Master Terminal: a program that fills the computer's whole
//! screen (the owner's pick, 2026-12-31 17:40 UTC, from the drawings in
//! notes/master-control/source-own.html). Its pages: what needs him now, the
//! operations as a wall of photos, and lists; at the right the chosen thing
//! and what he can do there. Units are pixels of a screen 1920 wide.
use super::super::{AppIcon, Canvas, SANS, mix, network};
use super::{Area, Desk};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Light {
    #[default]
    Plain,
    Blue,
    Good,
    Low,
    Bad,
}

/// A row: something to do, or one of a list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TermRow {
    pub photo: Option<PathBuf>,
    pub icon: Option<AppIcon>,
    pub name: String,
    pub line: String,
    pub value: String,
    pub light: Light,
}

/// A place on the wall.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TermCard {
    pub photo: Option<PathBuf>,
    pub state: String,
    pub light: Light,
    pub name: String,
    pub worth: String,
    /// Label, how much, of how much, its colour.
    pub bars: Vec<(String, u32, u32, Light)>,
    /// Said in place of the bars.
    pub line: String,
    /// Not his: in grey.
    pub grey: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TermAct {
    pub name: String,
    pub value: String,
    pub off: bool,
}

/// The chosen thing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TermSide {
    pub photo: Option<PathBuf>,
    pub icon: Option<AppIcon>,
    pub name: String,
    pub line: String,
    pub big: String,
    pub under: String,
    pub warn: String,
    pub facts: Vec<(String, String)>,
    pub acts: Vec<TermAct>,
}

/// A box at the foot of the first page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TermBox {
    pub title: String,
    pub value: String,
    pub light: Light,
    pub facts: Vec<(String, String)>,
    /// A graph in place of the facts: under each point its letter.
    pub graph: Vec<(String, i64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TermBody {
    Overview { rows: Vec<TermRow>, boxes: Vec<TermBox> },
    Wall(Vec<TermCard>),
    /// The title, and what is said where there is nothing.
    List { title: String, rows: Vec<TermRow>, none: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    pub tabs: Vec<String>,
    pub tab: usize,
    pub body: TermBody,
    pub at: usize,
    pub side: Option<TermSide>,
    /// The cursor is on this one of the actions, not in the list.
    pub act: Option<usize>,
    pub hints: Vec<String>,
    pub notice: Option<(String, bool)>,
}

const GROUND: u32 = 0x120b1f;
const PANEL: u32 = 0x1c122e;
const BUTTON: u32 = 0x2d1f47;
const PINK: u32 = 0xff5f8f;
const DARK: u32 = 0x24050f;
const SOFT: u32 = 0xb9a8d0;
const PALE: u32 = 0xd8cbe8;
const BLUE: u32 = 0x6fd0ff;
const GOOD: u32 = 0x3fe8bd;
const LOW: u32 = 0xffc04d;
const BAD: u32 = 0xff5468;
const WHITE: u32 = 0xffffff;
const LEFT: f32 = 36.0;
const TOP: f32 = 104.0;
const FOOT: f32 = 1012.0;
const SIDE_W: f32 = 460.0;
const SIDE_X: f32 = 1920.0 - LEFT - SIDE_W;

impl Light {
    fn rgb(self) -> u32 {
        match self {
            Light::Plain => SOFT,
            Light::Blue => BLUE,
            Light::Good => GOOD,
            Light::Low => LOW,
            Light::Bad => BAD,
        }
    }
}

impl Canvas {
    /// How wide the line is, in units.
    fn long(&self, s: &str, size: f32, weight: i32) -> f32 {
        self.measure(&self.font(size, weight, SANS), s) as f32 / self.u
    }

    /// The photo, or the icon on the panel's own colour.
    fn thing(&mut self, photo: Option<&PathBuf>, icon: Option<AppIcon>, [x, y, w, h]: Area, r: f32) {
        let at = (self.px(x), self.px(y), self.px(x + w), self.px(y + h));
        if photo.is_some_and(|p| self.picture(p, at.0, at.1, at.2, at.3, r * self.u)) {
            return;
        }
        self.block(x, y, w, h, r, BUTTON);
        if let Some(p) = icon.and_then(network::picture) {
            let side = (h * 0.72).min(w * 0.72).min(170.0);
            self.icon(p, x + (w - side) / 2.0, y + (h - side) / 2.0, side);
        }
    }

    fn shade(&mut self, [x, y, w, h]: Area, rgb: u32, cover: impl Fn(f32, f32) -> f32) {
        let (x0, y0, x1, y1) = (self.px(x), self.px(y), self.px(x + w), self.px(y + h));
        for py in y0..y1 {
            for px in x0..x1 {
                let c = cover((px - x0) as f32 / (x1 - x0).max(1) as f32, (py - y0) as f32 / (y1 - y0).max(1) as f32);
                if c > 0.0 {
                    self.blend(px, py, rgb, c.min(1.0));
                }
            }
        }
    }
}

pub(super) fn paint(c: &mut Canvas, t: &Term, desk: &Desk) {
    let sky = matches!(t.body, TermBody::Overview { .. });
    for y in 0..c.h {
        let v = y as f32 / c.h as f32;
        let rgb = match v {
            _ if !sky => GROUND,
            v if v < 0.55 => mix(0x1a1030, 0x3b1748, v / 0.55),
            v if v < 0.82 => mix(0x3b1748, 0x7a2c55, (v - 0.55) / 0.27),
            v => mix(0x7a2c55, 0xb9514f, (v - 0.82) / 0.18),
        };
        for x in 0..c.w {
            c.blend(x, y, rgb, 1.0);
        }
    }
    head(c, t, desk);
    match &t.body {
        TermBody::Overview { rows, boxes } => {
            overview(c, t, rows);
            foot(c, boxes);
        }
        TermBody::Wall(cards) => {
            wall(c, t, cards);
            side(c, t);
        }
        TermBody::List { title, rows, none } => {
            list(c, t, title, rows, none);
            side(c, t);
        }
    }
    keys(c, &t.hints);
    if let Some((line, bad)) = &t.notice {
        note(c, line, *bad);
    }
}

fn head(c: &mut Canvas, t: &Term, desk: &Desk) {
    let (cx, cy, r) = (65.0 * c.u, 46.0 * c.u, 29.0 * c.u);
    for y in (cy - r) as i32..=(cy + r) as i32 {
        for x in (cx - r) as i32..=(cx + r) as i32 {
            let (u, v) = ((x as f32 + 0.5 - cx) / r, (y as f32 + 0.5 - cy) / r);
            let edge = ((1.0 - u.hypot(v)) * r + 0.5).clamp(0.0, 1.0);
            if edge > 0.0 {
                let m = network::mark(u, v).map(|k| k as u32);
                c.blend(x, y, m[0] << 16 | m[1] << 8 | m[2], edge);
            }
        }
    }
    c.line(112.0, 36.0, 320.0, 27.0, 700, WHITE, &larp_i18n::tr("Master Terminal"), 0);
    c.line(112.0, 63.0, 320.0, 16.5, 600, SOFT, "VC Network", 0);
    let mut x = 372.0;
    for (i, name) in t.tabs.iter().enumerate() {
        let w = c.long(name, 18.5, 700) + 40.0;
        if i == t.tab {
            c.block(x, 24.0, w, 46.0, 23.0, PINK);
        }
        c.line(x + w / 2.0, 47.0, w, 18.5, 700, if i == t.tab { DARK } else { SOFT }, name, 1);
        x += w + 6.0;
    }
    let right = 1920.0 - LEFT;
    c.line(right, 34.0, 420.0, 23.0, 700, WHITE, &desk.bank, 2);
    c.line(right, 62.0, 420.0, 16.0, 600, SOFT, format!("{} {}", desk.day, desk.time).trim(), 2);
}

/// Which of `n` is the first shown, `fit` of them at once.
fn first(at: usize, n: usize, fit: usize) -> usize {
    (at + 2).saturating_sub(fit).min(n.saturating_sub(fit))
}

fn rows_of(c: &mut Canvas, t: &Term, rows: &[TermRow], [x, y, w, h]: Area, clear: bool) {
    let (tall, gap) = (104.0, 11.0);
    let fit = ((h + gap) / (tall + gap)) as usize;
    let from = first(t.at, rows.len(), fit);
    for (k, r) in rows.iter().enumerate().skip(from).take(fit) {
        let top = y + (k - from) as f32 * (tall + gap);
        // (In his hand: white. His hand is among the actions: only a ring.)
        let (on, here) = (k == t.at, k == t.at && t.act.is_none());
        if here {
            c.block(x, top, w, tall, 14.0, WHITE);
        } else if clear {
            c.veil([x, top, w, tall], 14.0, 0x160c28, 0.85);
        } else {
            c.block(x, top, w, tall, 14.0, PANEL);
        }
        if on && !here {
            let a = [x, top, x + w, top + tall].map(|v| c.px(v));
            c.round_ring(a[0], a[1], a[2], a[3], 14.0 * c.u, 3.0 * c.u, PINK);
        }
        c.thing(r.photo.as_ref(), r.icon, [x + 14.0, top + 14.0, 112.0, 76.0], 8.0);
        let (ink, soft) = if here { (0x1d1030, 0x5f4d78) } else { (WHITE, 0xc7b6dd) };
        let room = if r.value.is_empty() { 0.0 } else { c.long(&r.value, 19.0, 700).min(w * 0.4) + 20.0 };
        c.line(x + w - 20.0, top + tall / 2.0, w * 0.4, 19.0, 700, if here { ink } else if r.light == Light::Plain { WHITE } else { r.light.rgb() }, &r.value, 2);
        let wide = w - 162.0 - room;
        let mid = if r.line.is_empty() { tall / 2.0 } else { 38.0 };
        c.line(x + 142.0, top + mid, wide, 21.0, 700, ink, &r.name, 0);
        c.line(x + 142.0, top + 68.0, wide, 17.0, 600, soft, &r.line, 0);
    }
    if rows.len() > fit {
        // Where in the list this is.
        let (all, part) = (h - 4.0, fit as f32 / rows.len() as f32);
        c.block(x + w + 7.0, y, 5.0, all, 2.5, BUTTON);
        c.block(x + w + 7.0, y + all * from as f32 / rows.len() as f32, 5.0, all * part, 2.5, SOFT);
    }
}

/// What he can do, from `y` down; the chosen one stays in view.
fn acts(c: &mut Canvas, t: &Term, all: &[TermAct], [x, y, w, h]: Area, plain: bool) {
    const STEP: f32 = 69.0;
    let fit = ((h + 11.0) / STEP).max(1.0) as usize;
    let from = first(t.act.unwrap_or(0), all.len(), fit);
    for (k, a) in all.iter().enumerate().skip(from).take(fit) {
        let top = y + (k - from) as f32 * STEP;
        let on = t.act == Some(k);
        if on {
            c.block(x, top, w, 58.0, 29.0, PINK);
        } else if plain {
            c.block(x, top, w, 58.0, 29.0, BUTTON);
        } else {
            c.veil([x, top, w, 58.0], 29.0, WHITE, 0.15);
        }
        let ink = if on { DARK } else if a.off { SOFT } else { WHITE };
        let room = if a.value.is_empty() { 0.0 } else { c.long(&a.value, 19.5, 700).min(w * 0.5) + 16.0 };
        c.line(x + w - 24.0, top + 29.0, w * 0.5, 19.5, 700, ink, &a.value, 2);
        c.line(x + 24.0, top + 29.0, w - 48.0 - room, 19.5, 700, ink, &a.name, 0);
    }
    if from + fit < all.len() {
        let (mx, my) = (x + w / 2.0, y + fit as f32 * STEP + 2.0);
        c.strokes(&[[mx - 8.0, my - 4.0, mx, my + 3.0], [mx, my + 3.0, mx + 8.0, my - 4.0]], 3.0, SOFT);
    }
}

fn overview(c: &mut Canvas, t: &Term, rows: &[TermRow]) {
    c.line(LEFT, TOP + 14.0, 590.0, 22.0, 700, WHITE, &larp_i18n::tr("Needs you now"), 0);
    rows_of(c, t, rows, [LEFT, TOP + 40.0, 590.0, FOOT - TOP - 40.0], true);
    let Some(s) = &t.side else { return };
    let hero = [650.0, TOP, 1234.0, 584.0];
    let [x, y, w, h] = hero;
    let at = (c.px(x), c.px(y), c.px(x + w), c.px(y + h));
    let shot = s.photo.as_ref().is_some_and(|p| c.picture(p, at.0, at.1, at.2, at.3, 16.0 * c.u));
    if shot {
        // Dark at the left, where the words are. (Not over its round corners.)
        for (from, to, a, b) in [(0.0, 0.34, 0.95, 0.72), (0.34, 0.68, 0.72, 0.0)] {
            c.shade([x + w * from, y, w * (to - from), h], 0x0d0619, |u, v| {
                let (px, py) = ((from + u * (to - from)) * w, v * h);
                let (dx, dy) = ((16.0 - px).max(0.0), (16.0 - py).max(16.0 - (h - py)).max(0.0));
                if dx > 0.0 && dy > 0.0 && dx.hypot(dy) > 16.8 { 0.0 } else { a + (b - a) * u }
            });
        }
    } else {
        c.veil(hero, 16.0, 0x160c28, 0.85);
        if let Some(p) = s.icon.and_then(network::picture) {
            c.icon(p, x + w - 420.0, y + 130.0, 300.0);
        }
    }
    let (tx, tw) = (x + 38.0, 560.0);
    let mut at = y + 36.0;
    for l in c.wrap_px(&s.name, c.px(tw), SANS, 42.0).iter().take(2) {
        c.line(tx, at + 22.0, tw + 20.0, 42.0, 700, WHITE, l, 0);
        at += 49.0;
    }
    // (With many buttons the words get less room.)
    let need = s.acts.len().min(4) as f32 * 69.0;
    let most = if need > 210.0 { 2 } else { 4 };
    let text = if s.warn.is_empty() { &s.line } else { &s.warn };
    at = c.para(tx, at + 12.0, tw, 20.5, 0xdccdee, text, most) + 18.0;
    if !s.big.is_empty() {
        c.line(tx, at + 32.0, tw, 62.0, 700, GOOD, &s.big, 0);
        at += 78.0;
    }
    acts(c, t, &s.acts, [tx, at, 470.0, y + h - 24.0 - at], false);
}

fn foot(c: &mut Canvas, boxes: &[TermBox]) {
    let (y, h) = (712.0, FOOT - 712.0);
    let wide = [530.0, 338.0, 338.0];
    let mut x = 650.0;
    for (b, w) in boxes.iter().zip(wide) {
        c.veil([x, y, w, h], 16.0, 0x160c28, 0.85);
        let (tx, tw) = (x + 24.0, w - 48.0);
        c.line(tx, y + 33.0, tw, 18.0, 600, 0xc7b6dd, &b.title, 0);
        c.line(tx, y + 72.0, tw, 36.0, 700, if b.light == Light::Plain { WHITE } else { b.light.rgb() }, &b.value, 0);
        facts(c, &b.facts, [tx, y + 118.0, tw, 0.0], 36.0);
        graph(c, &b.graph, [tx + 8.0, y + 122.0, tw - 16.0, 118.0]);
        x += w + 14.0;
    }
}

fn facts(c: &mut Canvas, all: &[(String, String)], [x, y, w, _]: Area, step: f32) {
    for (i, (name, value)) in all.iter().enumerate() {
        let mid = y + 14.0 + i as f32 * step;
        let room = c.long(value, 18.0, 700).min(w * 0.62) + 14.0;
        c.line(x + w, mid, w * 0.62, 18.0, 700, WHITE, value, 2);
        c.line(x, mid, w - room, 18.0, 600, 0xcfc0e4, name, 0);
    }
}

fn graph(c: &mut Canvas, all: &[(String, i64)], [x, y, w, h]: Area) {
    if all.len() < 2 {
        return;
    }
    let most = all.iter().map(|p| p.1).max().unwrap_or(0).max(1) as f32;
    let at = |i: usize| [x + w * i as f32 / (all.len() - 1) as f32, y + h - (all[i].1.max(0) as f32 / most) * (h - 8.0)];
    c.block(x, y + h, w, 1.5, 0.0, 0x55406b);
    let lines: Vec<[f32; 4]> = (1..all.len()).map(|i| (at(i - 1), at(i))).map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect();
    c.strokes(&lines, 4.0, GOOD);
    let [ex, ey] = at(all.len() - 1);
    c.circle(ex * c.u, ey * c.u, 7.0 * c.u, GOOD);
    for (i, (day, _)) in all.iter().enumerate() {
        c.line(at(i)[0], y + h + 24.0, 40.0, 15.5, 600, 0xc7b6dd, day, 1);
    }
}

fn wall(c: &mut Canvas, t: &Term, cards: &[TermCard]) {
    const ACROSS: usize = 3;
    let (w, h, gap) = (446.0, 296.0, 12.0);
    let from = first(t.at / ACROSS, cards.len().div_ceil(ACROSS), 3);
    for (i, k) in cards.iter().enumerate().skip(from * ACROSS).take(9) {
        let (x, y) = (LEFT + (i % ACROSS) as f32 * (w + gap), 100.0 + (i / ACROSS - from) as f32 * (h + gap));
        c.thing(k.photo.as_ref(), Some(AppIcon::Underworld), [x, y, w, h], 12.0);
        let grey = k.grey;
        c.shade([x, y, w, h], 0x0a0513, |u, v| {
            // (The corners are round.)
            let (px, py) = (u * w, v * h);
            let (dx, dy) = ((12.0 - px).max(12.0 - (w - px)).max(0.0), (12.0 - py).max(12.0 - (h - py)).max(0.0));
            if dx > 0.0 && dy > 0.0 && dx.hypot(dy) > 12.8 {
                return 0.0;
            }
            let dark = if v < 0.34 { 0.6 * (1.0 - v / 0.34) } else if v > 0.40 { 0.93 * ((v - 0.40) / 0.5).min(1.0) } else { 0.0 };
            if grey { dark.max(0.55) } else { dark }
        });
        let wide = c.long(&k.state, 16.5, 700) + 46.0;
        c.veil([x + 16.0, y + 14.0, wide, 32.0], 16.0, 0x0a0513, 0.85);
        c.circle((x + 32.0) * c.u, (y + 30.0) * c.u, 4.8 * c.u, k.light.rgb());
        c.line(x + 46.0, y + 30.0, wide, 16.5, 700, k.light.rgb(), &k.state, 0);
        let foot = y + h;
        let room = c.long(&k.worth, 21.5, 700) + 14.0;
        c.line(x + 16.0, foot - 70.0, w - 32.0 - room, 21.5, 700, WHITE, &k.name, 0);
        c.line(x + w - 16.0, foot - 70.0, 200.0, 21.5, 700, WHITE, &k.worth, 2);
        c.line(x + 16.0, foot - 32.0, w - 32.0, 16.5, 600, PALE, &k.line, 0);
        let each = (w - 32.0 - 16.0) / 2.0;
        for (n, (name, have, of, light)) in k.bars.iter().take(2).enumerate() {
            let bx = x + 16.0 + n as f32 * (each + 16.0);
            c.line(bx, foot - 40.0, each * 0.5, 15.5, 600, WHITE, name, 0);
            c.line(bx + each, foot - 40.0, each * 0.6, 15.5, 700, WHITE, &format!("{have} / {of}"), 2);
            c.veil([bx, foot - 25.0, each, 8.0], 4.0, WHITE, 0.25);
            if *have > 0 {
                c.block(bx, foot - 25.0, (each * (*have as f32 / (*of).max(1) as f32).min(1.0)).max(8.0), 8.0, 4.0, light.rgb());
            }
        }
        if i == t.at {
            let a = [x - 4.0, y - 4.0, x + w + 4.0, y + h + 4.0].map(|v| c.px(v));
            c.round_ring(a[0], a[1], a[2], a[3], 15.0 * c.u, 5.0 * c.u, if t.act.is_none() { PINK } else { 0x9a3f63 });
        }
    }
}

fn list(c: &mut Canvas, t: &Term, title: &str, rows: &[TermRow], none: &str) {
    c.line(LEFT, TOP + 14.0, 1362.0, 22.0, 700, WHITE, title, 0);
    if rows.is_empty() {
        c.line(LEFT, TOP + 76.0, 1362.0, 21.0, 600, SOFT, none, 0);
    }
    rows_of(c, t, rows, [LEFT, TOP + 40.0, 1350.0, FOOT - TOP - 40.0], false);
}

fn side(c: &mut Canvas, t: &Term) {
    c.block(SIDE_X, 100.0, SIDE_W, 912.0, 12.0, PANEL);
    let Some(s) = &t.side else { return };
    let (x, w) = (SIDE_X + 28.0, SIDE_W - 56.0);
    let mut y = 128.0;
    // (On the wall its photo is large already.)
    if !matches!(t.body, TermBody::Wall(_)) && (s.photo.is_some() || s.icon.is_some()) {
        c.thing(s.photo.as_ref(), s.icon, [x, y, w, 200.0], 10.0);
        y += 222.0;
    }
    for l in c.wrap_px(&s.name, c.px(w), SANS, 30.0).iter().take(2) {
        c.line(x, y + 16.0, w + 16.0, 30.0, 700, WHITE, l, 0);
        y += 37.0;
    }
    if !s.line.is_empty() {
        y = c.para(x, y + 2.0, w, 18.5, SOFT, &s.line, 4);
    }
    if !s.big.is_empty() {
        let size = (54.0 * w / c.long(&s.big, 54.0, 700).max(w)).max(30.0);
        c.line(x, y + 46.0, w + 10.0, size, 700, GOOD, &s.big, 0);
        y += 80.0;
        if !s.under.is_empty() {
            y = c.para(x, y, w, 18.0, SOFT, &s.under, 2);
        }
    }
    if !s.warn.is_empty() {
        let lines = c.lines_of(&s.warn, w - 34.0, 18.0).min(4) as f32;
        let h = lines * 24.5 + 26.0;
        y += 18.0;
        c.veil([x, y, w, h], 6.0, BAD, 0.16);
        c.block(x, y, 5.0, h, 2.0, BAD);
        c.para(x + 20.0, y + 13.0, w - 34.0, 18.0, WHITE, &s.warn, 4);
        y += h;
    }
    // The actions are at the foot, the facts get what is left.
    let want = s.acts.len() as f32 * 69.0 - 11.0;
    let foot = 1012.0 - 26.0;
    let show = ((foot - y - 24.0 - want.min(334.0)) / 33.0).clamp(0.0, 12.0) as usize;
    let some = &s.facts[..s.facts.len().min(show)];
    facts(c, some, [x, y + 20.0, w, 0.0], 33.0);
    y += 20.0 + some.len() as f32 * 33.0 + 14.0;
    if !s.acts.is_empty() {
        acts(c, t, &s.acts, [x, y, w, foot - y], true);
    }
}

fn keys(c: &mut Canvas, hints: &[String]) {
    let mid = 1080.0 - 28.0;
    let parts: Vec<(Vec<&str>, String)> = hints.iter().map(|h| {
        let n = h.split_whitespace().take_while(|t| matches!(*t, "A" | "B" | "X" | "Y" | "LB" | "RB")).count();
        (h.split_whitespace().take(n).collect(), h.split_whitespace().skip(n).collect::<Vec<_>>().join(" "))
    }).collect();
    let cap = |c: &Canvas, k: &str| (c.long(k, 15.5, 700) + 16.0).max(28.0);
    let long = |c: &Canvas, p: &(Vec<&str>, String)| p.0.iter().map(|k| cap(c, k) + 7.0).sum::<f32>() + c.long(&p.1, 18.5, 600);
    let all: f32 = parts.iter().map(|p| long(c, p)).sum::<f32>() + 48.0 * parts.len().saturating_sub(1) as f32;
    let mut x = 960.0 - all / 2.0;
    for p in &parts {
        let end = x + long(c, p) + 48.0;
        for k in &p.0 {
            let w = cap(c, k);
            c.block(x, mid - 14.0, w, 28.0, 14.0, 0x3d2a5c);
            c.line(x + w / 2.0, mid, w, 15.5, 700, WHITE, k, 1);
            x += w + 7.0;
        }
        c.line(x, mid, end - x, 18.5, 600, PALE, &p.1, 0);
        x = end;
    }
}

fn note(c: &mut Canvas, text: &str, bad: bool) {
    let lines = c.wrap_px(text, c.px(700.0), SANS, 21.0);
    let h = 28.0 + 29.0 * lines.len().min(3) as f32;
    let y = FOOT - 14.0 - h;
    c.veil([590.0, y - 5.0, 740.0, h + 10.0], 19.0, 0, 0.4);
    c.block(595.0, y, 730.0, h, 14.0, if bad { 0x7d1f35 } else { 0x155a4b });
    for (i, l) in lines.iter().take(3).enumerate() {
        c.line(960.0, y + 28.0 + i as f32 * 29.0, 700.0, 21.0, 700, WHITE, l, 1);
    }
}

/// `TERM_OUT=<folder>`: its pictures; `TERM_PHOTOS`: the catalogue's folder of
/// buildings.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::super::Page;
    use super::*;

    fn photo(key: &str) -> Option<PathBuf> {
        std::env::var_os("TERM_PHOTOS").map(|d| PathBuf::from(d).join(format!("{key}.png"))).filter(|p| p.exists())
    }

    fn act(name: &str, value: &str) -> TermAct {
        TermAct { name: name.into(), value: value.into(), off: value == "Yours" }
    }

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }

    fn cards() -> Vec<TermCard> {
        [("Sunrise RV Park Trailer", 31, 40, 28, 40, "$12,600"), ("Northern Weed Grow", 18, 60, 54, 60, "$48,600"), ("June Warehouse", 44, 60, 9, 60, "$17,100"), ("Farm Fix Lab", 62, 80, 71, 80, "$99,400"), ("Palmer Fishing Dock", 80, 100, 100, 100, "$310,000"), ("Westline Warehouse", 52, 80, 33, 80, "$61,050"), ("Northwood Sawmill", 0, 0, 0, 0, "$1,500,000"), ("Cottonmouth Meth Lab", 12, 20, 6, 20, "$9,600"), ("Acid Lab", 14, 20, 11, 20, "$8,800"), ("La Casita", 4, 12, 210, 500, "$18,900")]
            .iter().enumerate().map(|(i, k)| {
                let full = k.3 >= k.4 && k.4 > 0;
                let (state, light) = if k.4 == 0 { ("For sale", Light::Plain) } else if full { ("Full, raid risk", Light::Bad) } else { ("Running", Light::Blue) };
                TermCard { photo: photo(&format!("e3e000{i}0")), state: state.into(), light, name: k.0.into(), worth: k.5.into(), grey: k.4 == 0, line: if k.4 == 0 { "Cocaine, skimmed".into() } else { String::new() }, bars: if k.4 == 0 { Vec::new() } else { vec![("Supplies".into(), k.1, k.2, Light::Blue), ("Stock".into(), k.3, k.4, if full { Light::Bad } else { Light::Good })] } }
            }).collect()
    }

    #[test]
    fn it_fills_the_screen() {
        let dock = TermSide { photo: photo("e3e00040"), icon: Some(AppIcon::Underworld), name: "Palmer Fishing Dock".into(), line: "Kilos of cocaine".into(), big: "$310,000".into(), under: "100 of 100 in stock".into(), warn: "The stock is full. Sell it, or it gets raided in about 9 in-game hours.".into(), facts: vec![pair("Makes", "12.5 an hour"), pair("Supplies", "80 of 100"), pair("A raid would take", "$77,500")], acts: vec![act("Start a sale", "$310,000"), act("Fill supplies", "$23,000"), act("Security", "$99,000"), act("Equipment", "$120,000"), act("Staff", "Yours"), act("Fill every place", "$71,400")] };
        let row = |p: &str, name: &str, line: &str, value: &str, light| TermRow { photo: photo(p), icon: Some(AppIcon::Bank), name: name.into(), line: line.into(), value: value.into(), light };
        let rows = vec![
            row("e3e00040", "Palmer Fishing Dock is full", "Raid in about 9 in-game hours", "$310,000", Light::Bad), row("e3e00010", "Northern Weed Grow runs low", "Supplies for 2 more hours", "$14,700", Light::Low),
            row("e3e00030", "Farm Fix Lab is nearly full", "71 of 80 bags of ecstasy", "$99,400", Light::Good), row("504d4807", "Y Hotel rent is due", "Tomorrow at 8 AM", "$3,000", Light::Low),
            row("", "3 new messages", "Mandy: where are you", "Open", Light::Plain), row("e3e00060", "You can afford Northwood Sawmill", "Cocaine, skimmed bricks", "$1,500,000", Light::Plain),
            row("01c675fb", "A contract is waiting", "3 targets in Vice City", "Open", Light::Plain), row("", "Eighth", "", "", Light::Plain), row("", "Ninth", "", "", Light::Plain),
        ];
        let boxes = vec![
            TermBox { title: "Into your bank, last 7 days".into(), value: "$183,000".into(), graph: ["W", "T", "F", "S", "S", "M", "T"].iter().zip([21, 24, 19, 31, 28, 22, 38]).map(|(d, v)| (d.to_string(), v * 1000)).collect(), ..TermBox::default() },
            TermBox { title: "Empire".into(), value: "8 of 9 places".into(), facts: vec![pair("Stock", "$567,150"), pair("Fill every place", "$71,400"), pair("Without security", "5")], ..TermBox::default() },
            TermBox { title: "You".into(), value: "No stars".into(), light: Light::Good, facts: vec![pair("BuckMe", "$8,450"), pair("With you", "Mandy"), pair("Weather", "Clear")], ..TermBox::default() },
        ];
        let tabs: Vec<String> = ["Overview", "Empire", "Money", "Police", "Garage", "Crew", "Contracts", "Weather"].map(String::from).to_vec();
        let hints: Vec<String> = ["A  Choose", "LB RB  Page", "B  Close"].map(String::from).to_vec();
        let term = |tab, body, at, side, act| Term { tabs: tabs.clone(), tab, body, at, side, act, hints: hints.clone(), notice: None };
        for (name, t) in [
            ("overview", term(0, TermBody::Overview { rows: rows.clone(), boxes: boxes.clone() }, 0, Some(dock.clone()), None)),
            ("overview-act", term(0, TermBody::Overview { rows: rows.clone(), boxes }, 4, Some(TermSide { photo: None, icon: Some(AppIcon::Messages), acts: vec![act("Open Messages", "")], big: String::new(), warn: String::new(), name: "3 new messages".into(), line: "Mandy: where are you".into(), ..dock.clone() }), Some(0))),
            ("empire", term(1, TermBody::Wall(cards()), 4, Some(dock.clone()), None)),
            ("empire-act", Term { notice: Some(("The place is marked on your map. Load the goods there, then drive them to Key Lento.".into(), false)), ..term(1, TermBody::Wall(cards()), 9, Some(dock.clone()), Some(1)) }),
            ("list", term(2, TermBody::List { title: "Money".into(), rows, none: String::new() }, 8, Some(TermSide { warn: String::new(), ..dock }), None)),
            ("none", term(6, TermBody::List { title: "Contracts".into(), rows: Vec::new(), none: "No contracts right now.".into() }, 0, None, None)),
        ] {
            let begun = std::time::Instant::now();
            let desk = Desk { bank: "$1,204,500".into(), time: "10:40 AM".into(), day: "Tuesday".into(), ..Desk::default() };
            let px = super::super::draw(&Page { term: Some(t), ..Page::default() }, &desk, 1920, 1080);
            println!("{name}: {} ms", begun.elapsed().as_millis());
            assert_eq!(px.len(), 1920 * 1080);
            if let Some(dir) = std::env::var_os("TERM_OUT") {
                std::fs::write(PathBuf::from(dir).join(format!("term-{name}.png")), super::super::super::super::png::encode(1920, 1080, &px, true)).unwrap();
            }
        }
    }

    #[test]
    fn a_long_list_follows_the_cursor() {
        assert_eq!([first(0, 9, 7), first(5, 9, 7), first(6, 9, 7), first(8, 9, 7), first(3, 4, 7)], [0, 0, 1, 2, 0]);
    }
}
