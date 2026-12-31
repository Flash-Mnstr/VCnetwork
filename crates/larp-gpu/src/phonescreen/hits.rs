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
    /// "1.4 mi".
    pub far: String,
    pub pay: String,
    /// The one he took.
    pub taken: bool,
    /// "Tier 3, 2 bodyguards", and the two by themselves.
    pub risk: String,
    pub tier: String,
    pub guard: String,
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
    /// On the computer: the list's button; over the reason on the page.
    pub open: String,
    pub why: String,
    /// Said where nobody is on the list.
    pub empty: [String; 2],
    pub hints: [String; 2],
    pub notice: Option<String>,
}

/// Look: "Intel board" (the owner's pick of three, 2026-12-31): slate, one cold
/// blue, black and white photos.
const NIGHT: u32 = 0x141a1f;
const CARD: u32 = 0x1c242b;
const COLD: u32 = 0x8fb8c9;
const BEHIND: u32 = 0x5f7f8d;
const WHITE: u32 = 0xffffff;
const PALE: u32 = 0xd3dbe0;
const DIM: u32 = 0x8a98a3;
const LINE: u32 = 0x2c363e;
const OFF: u32 = 0x465560;
const SHUT: u32 = 0x5d6a74;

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

/// Black and white, a little harder than the picture.
pub(super) fn portrait(c: &mut Canvas, l: &Line, x: f32, y: f32, side: f32) {
    let (x0, y0, n) = (c.px(x), c.px(y), c.px(side).max(1));
    if !l.photo.as_ref().is_some_and(|p| c.picture(p, x0, y0, x0 + n, y0 + n, 0.)) {
        match face(l.face, n as u32) {
            Some(img) => c.paint_photo(&img, x0, y0, x0 + n, y0 + n, 0.),
            None => return c.block(x, y, side, side, 0., CARD),
        }
    }
    for py in y0..y0 + n {
        for px in x0..x0 + n {
            if let Some(p) = c.at(px, py) {
                let v = 0.114 * f32::from(p[2]) + 0.587 * f32::from(p[1]) + 0.299 * f32::from(p[0]);
                let v = ((v - 128.) * 1.1 + 124.).clamp(0., 255.) as u8;
                (p[0], p[1], p[2]) = (v, v, v);
            }
        }
    }
}

/// Darker and darker down to `rgb`.
fn fade(c: &mut Canvas, [x, y, w, h]: [f32; 4], rgb: u32) {
    let (y0, y1) = (c.px(y), c.px(y + h));
    for py in y0..y1 {
        let a = (py - y0) as f32 / (y1 - y0).max(1) as f32;
        for px in c.px(x)..c.px(x + w) {
            c.blend(px, py, rgb, a * a * (3. - 2. * a));
        }
    }
}

/// The edge of a box, `wide` across, over the page's own colour.
#[allow(clippy::too_many_arguments)]
fn edge(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, wide: f32, rgb: u32, fill: u32) {
    c.block(x, y, w, h, 2., rgb);
    c.block(x + wide, y + wide, w - 2. * wide, h - 2. * wide, 1., fill);
}

pub(super) fn paint(c: &mut Canvas, h: &Hits) {
    c.block(0., 0., 320., 640., 0., NIGHT);
    match &h.file {
        Some(f) => file(c, h, f),
        None => list(c, h),
    }
    c.print(16., 608., 190., 13., 600, DIM, &h.hints[0], 0);
    c.print(304., 608., 90., 13., 600, DIM, &h.hints[1], 2);
    if let Some(line) = &h.notice {
        c.toast(line);
    }
}

/// What stands under a tier's name.
pub(super) fn word(step: &Step) -> String {
    match step {
        Step::Done(t) | Step::Last(t) => t.clone(),
        Step::On(n) => larp_i18n::tr_args("{0} of {1}", &[&n.to_string(), "3"]),
        Step::Locked => larp_i18n::tr("Locked"),
    }
}

fn tiers(c: &mut Canvas, h: &Hits) {
    for (i, (name, step)) in h.tiers.iter().enumerate() {
        let x = 16. + i as f32 * 73.4;
        let (bar, ink, under) = match step {
            Step::Done(_) => (BEHIND, WHITE, DIM),
            Step::On(_) | Step::Last(_) => (COLD, WHITE, COLD),
            Step::Locked => (LINE, SHUT, SHUT),
        };
        c.block(x, 68., 68., 3., 0., bar);
        c.print(x, 76., 68., 13., 600, ink, name, 0);
        c.print(x, 93., 68., 12., 500, under, &word(step), 0);
    }
}

/// The chosen one large, the others in rows under it.
fn list(c: &mut Canvas, h: &Hits) {
    let n = h.lines.len();
    let at = h.chosen.min(n.saturating_sub(1));
    let Some(l) = h.lines.get(at) else {
        head(c, h);
        c.print(160., 290., 280., 18., 700, WHITE, &h.empty[0], 1);
        c.print(160., 318., 290., 14., 500, DIM, &h.empty[1], 1);
        return;
    };
    // The photo first, larger than its place; the rest goes over its ends.
    portrait(c, l, 18., 84., 284.);
    c.block(0., 0., 320., 122., 0., NIGHT);
    c.block(16., 120., 288., 2., 0., COLD);
    fade(c, [18., 232., 284., 74.], CARD);
    c.block(16., 306., 288., 62., 0., COLD);
    c.block(18., 306., 284., 60., 0., CARD);
    c.block(16., 120., 2., 248., 0., COLD);
    c.block(302., 120., 2., 248., 0., COLD);
    c.block(16., 368., 288., 6., 0., NIGHT);
    head(c, h);
    c.print(28., 278., 172., 20., 700, WHITE, &l.name, 0);
    c.print(292., 278., 96., 20., 700, WHITE, &l.pay, 2);
    for (x, w, name, words) in [(28., 118., "Where", &l.place), (154., 62., "Distance", &l.far), (222., 74., "Protection", &l.guard)] {
        c.print(x, 316., w, 12., 500, DIM, &larp_i18n::tr(name), 0);
        c.print(x, 333., w, 14.5, 600, WHITE, words, 0);
    }
    for (k, l) in (1..n).map(|k| &h.lines[(at + k) % n]).take(3).enumerate() {
        let y = 378. + k as f32 * 72.;
        portrait(c, l, 16., y + 7., 56.);
        c.print(84., y + 16., 138., 15.5, 600, WHITE, &l.name, 0);
        c.print(84., y + 38., 138., 13., 500, DIM, &larp_i18n::tr_args("{0}, {1}", &[&l.tier, &l.away]), 0);
        c.print(304., y + 25., 78., 16.5, 600, if l.taken { COLD } else { WHITE }, &l.pay, 2);
        c.block(16., y + 70., 288., 1., 0., LINE);
    }
}

fn head(c: &mut Canvas, h: &Hits) {
    c.print(16., 16., 288., 19., 700, WHITE, &h.title, 0);
    c.print(16., 41., 288., 13., 500, DIM, &h.note, 0);
    tiers(c, h);
}

fn file(c: &mut Canvas, h: &Hits, f: &File) {
    portrait(c, &f.who, 16., 18., 288.);
    c.block(0., 0., 320., 52., 0., NIGHT);
    fade(c, [16., 160., 288., 78.], NIGHT);
    c.block(0., 238., 320., 72., 0., NIGHT);
    c.print(16., 18., 190., 17., 700, WHITE, &h.title, 0);
    c.print(304., 20., 90., 14., 600, COLD, &f.who.tier, 2);
    c.print(24., 208., 172., 21., 700, WHITE, &f.who.name, 0);
    c.print(296., 208., 98., 21., 700, WHITE, &f.who.pay, 2);
    for (k, l) in c.wrap_px(&f.about, c.px(284.), SANS, 15.).iter().take(3).enumerate() {
        c.print(16., 248. + k as f32 * 21., 290., 15., 500, PALE, l, 0);
    }
    for (i, (n, v)) in f.facts.iter().enumerate() {
        let y = 324. + i as f32 * 39.;
        c.block(16., y, 288., 1., 0., LINE);
        c.print(16., y + 11., 92., 14., 500, DIM, n, 0);
        c.print(112., y + 10., 192., 15., 600, WHITE, v, 0);
    }
    for (i, t) in h.acts.iter().enumerate() {
        let y = 494. + i as f32 * 53.;
        let on = i == h.chosen;
        if on {
            c.block(16., y, 288., 46., 2., COLD);
        } else {
            edge(c, 16., y, 288., 46., 1.5, OFF, NIGHT);
        }
        c.print(160., y + 13., 270., 16., 600, if on { NIGHT } else { WHITE }, t, 1);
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

/// With HITS_OUT=<folder> the phone's pages are written there as PNGs.
#[cfg(all(test, target_os = "linux"))]
#[test]
fn the_list_and_a_file_are_drawn_on_the_phone() {
    let who = |face, name: &str, place: &str, away: &str, pay: &str, tier: &str, guard: &str| Line { face, photo: None, name: name.into(), place: place.into(), away: away.into(), far: away.trim_end_matches(" away").into(), pay: pay.into(), taken: false, risk: format!("{tier}, {guard}"), tier: tier.into(), guard: guard.into() };
    let lines = vec![
        who(12, "Judge Renfield", "Vice City Courthouse", "12.4 mi away", "$36,250", "Tier 3", "2 guards"),
        who(16, "Warden Teague", "Little Cuba", "0.8 mi away", "$14,000", "Tier 2", "Armed"),
        who(18, "Cmdr. Hugh Tasker", "Mile Zero Air Base", "350 ft away", "$50,000", "Tier 4", "3 guards"),
        who(0, "Chip Vandermeer", "Vice Beach", "1.4 mi away", "$8,250", "Tier 1", "Unarmed"),
    ];
    let steps = vec![("Tier 1".into(), Step::Done("Done".into())), ("Tier 2".into(), Step::Done("Done".into())), ("Tier 3".into(), Step::On(1)), ("Tier 4".into(), Step::Locked)];
    let base = Hits { title: "Assassination Market".into(), note: "2 more Tier 3 jobs unlock Tier 4".into(), tiers: steps, lines: lines.clone(), hints: ["A  Open file".into(), "B  Back".into()], empty: ["No targets right now.".into(), "New ones come in soon.".into()], ..Hits::default() };
    let facts = [("Client", "A man he jailed"), ("Where", "Vice City Courthouse"), ("Distance", "12.4 mi away"), ("Risk", "Tier 3, 2 bodyguards")].map(|f| (f.0.to_owned(), f.1.to_owned())).to_vec();
    let file = Hits { file: Some(File { who: lines[0].clone(), about: "Took a bribe to give him ten years. He served all of them.".into(), facts }), acts: vec!["Take the job".into(), "Back to the list".into()], ..base.clone() };
    let pages = [("list", base.clone()), ("list3", Hits { chosen: 2, ..base.clone() }), ("empty", Hits { lines: vec![], ..base.clone() }), ("file", file)];
    for (name, hits) in pages {
        let px = super::draw(&super::Page { hits: Some(hits), ..super::Page::default() }, 512, 1024);
        assert_eq!(px.len(), 512 * 1024, "{name}");
        if let Some(dir) = std::env::var_os("HITS_OUT") {
            std::fs::write(PathBuf::from(dir).join(format!("{name}.png")), super::super::png::encode(512, 1024, &px, true)).unwrap();
        }
    }
}
