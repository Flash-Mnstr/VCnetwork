//! The Assassination Market: who there is a price on, one of them up close,
//! and the job under way. Logical phone units (320 wide), as network.rs.
//!
//! The faces are pictures of the game's own people of that kind, made with
//! OpenRAGE. A picture of the same name in `catalog\targets` beside the mod
//! (`golfer.png`) is shown in their place.
use super::{Canvas, SANS};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

/// By the places the game's side gives them (shophits.rs PEOPLE).
const FACES: [&[u8]; 20] = [
    include_bytes!("faces/golfer.png"), include_bytes!("faces/biker.png"), include_bytes!("faces/tycoon.png"), include_bytes!("faces/dj.png"),
    include_bytes!("faces/tennis.png"), include_bytes!("faces/builder.png"), include_bytes!("faces/undertaker.png"), include_bytes!("faces/socialite.png"),
    include_bytes!("faces/cyclist.png"), include_bytes!("faces/fisher.png"), include_bytes!("faces/yachtsman.png"), include_bytes!("faces/heiress.png"),
    include_bytes!("faces/judge.png"), include_bytes!("faces/detective.png"), include_bytes!("faces/narc.png"), include_bytes!("faces/mayor.png"), include_bytes!("faces/warden.png"), include_bytes!("faces/prosecutor.png"),
    include_bytes!("faces/soldier.png"), include_bytes!("faces/officer.png"),
];

/// A tier's box at the top of the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Step {
    /// Behind him, with the word for it.
    Done(String),
    /// The one he is at: jobs done of three.
    On(u32),
    /// The last one, open: a word or how long to wait.
    Last(String),
    #[default]
    Locked,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub face: usize,
    /// His own picture of them, if there is one.
    pub photo: Option<PathBuf>,
    pub name: String,
    pub place: String,
    /// "1.4 mi away".
    pub away: String,
    pub pay: String,
    /// The one he took.
    pub taken: bool,
    /// "Tier 3, 2 bodyguards".
    pub risk: String,
}

/// One of them, up close.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    pub who: Line,
    pub about: String,
    pub facts: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hits {
    pub title: String,
    pub note: String,
    /// The tiers' names, and how far he is.
    pub tiers: Vec<(String, Step)>,
    pub lines: Vec<Line>,
    pub chosen: usize,
    pub file: Option<File>,
    pub acts: Vec<String>,
    /// On the list's button; over the reason on the page.
    pub open: String,
    pub why: String,
    /// Said where nobody is on the list.
    pub empty: [String; 2],
    pub hints: [String; 2],
    pub notice: Option<String>,
}

const NIGHT: u32 = 0x0d0c0a;
const PANEL: u32 = 0x2a251a;
const DARK: u32 = 0x161411;
const GOLD: u32 = 0xd8b56a;
const WHITE: u32 = 0xffffff;
const PALE: u32 = 0xe8e2d3;
const SOFT: u32 = 0xb9b2a2;
const DIM: u32 = 0x8d8677;
const LINE: u32 = 0x3a3528;
const OFF: u32 = 0x4a4436;

/// A face made to fit a box of `side` pixels, kept for the next drawing.
fn face(at: usize, side: u32) -> Option<Arc<super::super::png::Image>> {
    type Kept = Vec<((usize, u32), Arc<super::super::png::Image>)>;
    static ALL: [OnceLock<Option<super::super::png::Image>>; FACES.len()] = [const { OnceLock::new() }; FACES.len()];
    static MADE: Mutex<Kept> = Mutex::new(Vec::new());
    let img = ALL.get(at)?.get_or_init(|| super::super::png::decode(FACES[at]).ok()).as_ref()?;
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = made.iter().find(|m| m.0 == (at, side)) {
        return Some(m.1.clone());
    }
    let new = Arc::new(super::smooth(img, side));
    // (Two sizes of twelve faces.)
    if made.len() >= 2 * FACES.len() {
        made.remove(0);
    }
    made.push(((at, side), new.clone()));
    Some(new)
}

fn portrait(c: &mut Canvas, l: &Line, x: f32, y: f32, side: f32, round: f32) {
    let (x0, y0, n) = (c.px(x), c.px(y), c.px(side).max(1));
    let r = round * c.u;
    if l.photo.as_ref().is_some_and(|p| c.picture(p, x0, y0, x0 + n, y0 + n, r)) {
        return;
    }
    match face(l.face, n as u32) {
        Some(img) => c.paint_photo(&img, x0, y0, x0 + n, y0 + n, r),
        None => c.block(x, y, side, side, round, PANEL),
    }
}

/// The edge of a box, `wide` across, over the page's own colour.
#[allow(clippy::too_many_arguments)]
fn edge(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, round: f32, wide: f32, rgb: u32) {
    c.block(x, y, w, h, round, rgb);
    c.block(x + wide, y + wide, w - 2. * wide, h - 2. * wide, (round - wide).max(0.), NIGHT);
}

pub(super) fn paint(c: &mut Canvas, h: &Hits) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    match &h.file {
        Some(f) => file(c, h, f),
        None => list(c, h),
    }
    c.print(18., 608., 190., 13., 600, DIM, &h.hints[0], 0);
    c.print(302., 608., 90., 13., 600, DIM, &h.hints[1], 2);
    if let Some(line) = &h.notice {
        c.toast(line);
    }
}

fn tiers(c: &mut Canvas, h: &Hits) {
    for (i, (name, step)) in h.tiers.iter().enumerate() {
        let (x, y) = (16. + i as f32 * 73.4, 66.);
        let (back, ink) = match step {
            Step::Done(_) => (PANEL, GOLD),
            Step::On(_) | Step::Last(_) => (GOLD, NIGHT),
            Step::Locked => (DARK, 0x6b6455),
        };
        c.block(x, y, 68., 44., 6., back);
        c.print(x + 34., y + 5., 62., 13., 700, ink, name, 1);
        match step {
            Step::Done(t) | Step::Last(t) => c.print(x + 34., y + 23., 62., 12., 600, ink, t, 1),
            Step::On(n) => (0..3).for_each(|k| {
                let x = x + 14. + k as f32 * 15.;
                c.block(x, y + 27., 10., 10., 5., ink);
                if k >= *n {
                    c.block(x + 1.5, y + 28.5, 7., 7., 3.5, back);
                }
            }),
            Step::Locked => {
                c.block(x + 29.5, y + 23., 9., 12., 4.5, ink);
                c.block(x + 31.5, y + 25., 5., 10., 2.5, back);
                c.block(x + 27., y + 29.5, 14., 10., 2., ink);
            }
        }
    }
}

/// One target at a time (the owner's pick of four designs, 2026-12-26): the
/// photo big, the ones before and after it at the edges.
fn list(c: &mut Canvas, h: &Hits) {
    c.print(160., 19., 300., 15., 700, GOLD, &h.title, 1);
    c.print(160., 40., 300., 13., 600, DIM, &h.note, 1);
    tiers(c, h);
    let n = h.lines.len();
    let Some(l) = h.lines.get(h.chosen.min(n.saturating_sub(1))) else {
        c.print(160., 290., 280., 18., 700, WHITE, &h.empty[0], 1);
        c.print(160., 318., 290., 14., 600, SOFT, &h.empty[1], 1);
        return;
    };
    if n > 1 {
        let at = h.chosen.min(n - 1);
        for (k, x) in [((at + n - 1) % n, -166.), ((at + 1) % n, 286.)] {
            portrait(c, &h.lines[k], x, 142., 200., 10.);
            for y in c.px(142.)..c.px(342.) {
                for x in c.px(x.max(0.))..c.px((x + 200.).min(320.)) {
                    c.blend(x, y, NIGHT, 0.65);
                }
            }
        }
    }
    edge(c, 42., 122., 236., 236., 12., 2., GOLD);
    portrait(c, l, 46., 126., 228., 9.);
    c.print(160., 364., 300., 25., 700, WHITE, &l.name, 1);
    c.print(160., 395., 300., 30., 700, GOLD, &l.pay, 1);
    c.print(160., 437., 300., 15., 600, SOFT, &larp_i18n::tr_args("{0}, {1}", &[&l.place, &l.away]), 1);
    // (The one he is on: gold.)
    c.block(60., 466., 200., 28., 14., if l.taken { GOLD } else { PANEL });
    c.print(160., 471., 184., 14., 700, if l.taken { NIGHT } else { GOLD }, &l.risk, 1);
    let first = 160. - (n as f32 * 13. - 5.) / 2.;
    for i in 0..n {
        c.block(first + i as f32 * 13., 514., 8., 8., 4., if i == h.chosen { GOLD } else { OFF });
    }
    c.block(16., 543., 288., 46., 8., GOLD);
    c.print(160., 555., 270., 17., 700, NIGHT, &h.open, 1);
}

fn file(c: &mut Canvas, h: &Hits, f: &File) {
    edge(c, 16., 18., 96., 96., 12., 2., GOLD);
    portrait(c, &f.who, 18., 20., 92., 10.);
    c.print(126., 22., 176., 21., 700, WHITE, &f.who.name, 0);
    c.print(126., 50., 176., 25., 700, GOLD, &f.who.pay, 0);
    c.print(126., 88., 176., 14., 600, SOFT, &f.who.risk, 0);
    c.block(18., 132., 284., 1., 0., LINE);
    c.print(18., 143., 284., 13., 700, GOLD, &h.why, 0);
    for (k, l) in c.wrap_px(&f.about, c.px(278.), SANS, 15.).iter().take(3).enumerate() {
        c.print(18., 162. + k as f32 * 20., 290., 15., 500, PALE, l, 0);
    }
    for (i, (n, v)) in f.facts.iter().enumerate() {
        let y = 234. + i as f32 * 62.;
        c.block(18., y, 284., 1., 0., LINE);
        c.print(18., y + 9., 284., 13., 700, GOLD, n, 0);
        c.print(18., y + 28., 284., 18., 700, WHITE, v, 0);
    }
    for (i, t) in h.acts.iter().enumerate() {
        let y = 494. + i as f32 * 53.;
        let on = i == h.chosen;
        if on {
            c.block(16., y, 288., 46., 8., GOLD);
        } else {
            edge(c, 16., y, 288., 46., 8., 2., OFF);
        }
        c.print(160., y + 12., 270., 17., 700, if on { NIGHT } else { WHITE }, t, 1);
    }
}

#[test]
fn every_target_has_a_face() {
    for at in 0..FACES.len() {
        let img = face(at, 100).unwrap_or_else(|| panic!("{at}"));
        assert_eq!((img.width, img.height, img.pixels.len()), (100, 100, 10_000));
    }
    assert!(face(FACES.len(), 100).is_none());
}
