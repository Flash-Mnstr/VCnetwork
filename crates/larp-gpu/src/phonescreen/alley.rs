//! Silk Alley: what he has to sell, who wants some, and the deal under way.
//! It looks like the old markets of the dark web (the owner, 2026-12-29):
//! white and green, a picture of each thing. Logical phone units (320 wide),
//! as network.rs.
use super::{Canvas, SANS};
use std::sync::{Arc, Mutex};

/// By the places the game's side gives them (shopalley.rs DRUGS).
const PICTURES: [&[u8]; 10] = [
    include_bytes!("drugs/weed.png"), include_bytes!("drugs/dank.png"), include_bytes!("drugs/shrooms.png"), include_bytes!("drugs/pills.png"), include_bytes!("drugs/acid.png"),
    include_bytes!("drugs/molly.png"), include_bytes!("drugs/crystal.png"), include_bytes!("drugs/cocaine.png"), include_bytes!("drugs/crack.png"), include_bytes!("drugs/meth.png"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub name: String,
    pub under: String,
    pub right: String,
    /// At its right: being sold or not.
    pub on: Option<bool>,
    /// Said there instead of that.
    pub tag: Option<String>,
    pub pic: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    /// What was written, his own (true) at the right.
    pub said: Vec<(bool, String)>,
    pub want: String,
    pub pay: String,
    pub place: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alley {
    pub title: String,
    /// At the right of the head: his deals, what his stock is worth.
    pub seller: [String; 2],
    /// Said where the list has nothing.
    pub empty: [String; 2],
    pub notice: Option<String>,
    pub tabs: [String; 2],
    pub tab: usize,
    /// Over the list, where there is something to say.
    pub note: String,
    pub lines: Vec<Line>,
    pub chosen: usize,
    /// The one thing looked at; its lines are the ways to sell it.
    pub thing: Option<Line>,
    pub reviews: Vec<String>,
    pub order: Option<Order>,
    pub acts: Vec<String>,
    pub hints: [String; 2],
}

const PAPER: u32 = 0xf3f4f2;
const CARD: u32 = 0xffffff;
const RIM: u32 = 0xd0d4ce;
const GREEN: u32 = 0x3a8a4b;
const DEEP: u32 = 0x2a7239;
const INK: u32 = 0x1e2320;
const SOFT: u32 = 0x646b66;
const PALE: u32 = 0xe1e5df;

/// The picture of a kind, cut to fit, kept for the next drawing.
fn photo(at: usize, w: u32, h: u32) -> Option<Arc<super::super::png::Image>> {
    type Kept = Vec<((usize, u32, u32), Arc<super::super::png::Image>)>;
    static MADE: Mutex<Kept> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = made.iter().find(|m| m.0 == (at, w, h)) {
        return Some(m.1.clone());
    }
    let img = super::super::png::decode(PICTURES.get(at)?).ok()?;
    let new = Arc::new(super::cover(&img, w, h));
    // (Three sizes of them.)
    if made.len() >= 3 * PICTURES.len() {
        made.remove(0);
    }
    made.push(((at, w, h), new.clone()));
    Some(new)
}

pub(super) fn picture(c: &mut Canvas, at: usize, x: f32, y: f32, w: f32, h: f32) {
    let (x0, y0, x1, y1) = (c.px(x), c.px(y), c.px(x + w), c.px(y + h));
    match photo(at, (x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32) {
        Some(img) => c.paint_photo(&img, x0, y0, x1, y1, 0.),
        None => c.block(x, y, w, h, 0., PALE),
    }
}

/// A white box; the chosen one in green.
fn card(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, on: bool) {
    let e = if on { 2.5 } else { 1. };
    c.block(x - e, y - e, w + 2. * e, h + 2. * e, 3. + e, if on { GREEN } else { RIM });
    c.block(x, y, w, h, 3., CARD);
}

/// (In words: a switch alone didn't say what it does.)
fn state(on: bool) -> String {
    larp_i18n::tr(if on { "Selling" } else { "Not selling" })
}

pub(super) fn paint(c: &mut Canvas, a: &Alley) {
    c.block(0., 0., 320., 640., 0., PAPER);
    c.block(0., 0., 320., 68., 0., CARD);
    c.block(16., 21., 38., 38., 19., GREEN);
    c.print(35., 26., 34., 21., 700, CARD, "S", 1);
    let (x, y, w) = (c.px(63.), c.px(20.), c.px(140.));
    c.text(x, y, 23., 700, "Georgia", DEEP, &a.title, w, 0);
    c.print(64., 47., 130., 11.5, 600, SOFT, &larp_i18n::tr("Anonymous market"), 0);
    c.print(306., 25., 106., 12.5, 600, SOFT, &a.seller[0], 2);
    c.print(306., 42., 106., 14., 700, DEEP, &a.seller[1], 2);
    c.block(0., 68., 320., 34., 0., GREEN);
    for (i, t) in a.tabs.iter().enumerate() {
        let x = i as f32 * 160.;
        if i == a.tab {
            c.block(x, 71., 160., 31., 0., PAPER);
        }
        c.print(x + 80., 77., 150., 14.5, 700, if i == a.tab { DEEP } else { CARD }, t, 1);
    }
    if let Some(o) = &a.order {
        order(c, a, o);
    } else if let Some(t) = &a.thing {
        thing(c, a, t);
    } else if a.lines.is_empty() {
        c.print(160., 250., 280., 17., 700, INK, &a.empty[0], 1);
        c.print(160., 278., 290., 14., 600, SOFT, &a.empty[1], 1);
    } else if a.tab == 0 {
        shelf(c, a);
    } else {
        list(c, a);
    }
    c.print(18., 610., 190., 13., 600, SOFT, &a.hints[0], 0);
    c.print(302., 610., 90., 13., 600, SOFT, &a.hints[1], 2);
    if let Some(line) = &a.notice {
        c.toast(line);
    }
}

/// The first row shown of `all`, `shown` at a time, so that `at` is among them
/// (with one below it).
fn first(at: usize, all: usize, shown: usize) -> usize {
    (at + 2).saturating_sub(shown).min(all.saturating_sub(shown))
}

/// How far along the list he is, at the right edge.
fn along(c: &mut Canvas, from: usize, all: usize, shown: usize, y: f32, tall: f32) {
    if all > shown {
        c.block(313., y + tall * from as f32 / all as f32, 3., tall * shown as f32 / all as f32, 1.5, GREEN);
    }
}

/// His things, two beside each other.
fn shelf(c: &mut Canvas, a: &Alley) {
    let rows = a.lines.len().div_ceil(2);
    let from = first(a.chosen / 2, rows, 3);
    along(c, from, rows, 3, 112., 484.);
    for (i, l) in a.lines.iter().enumerate().skip(from * 2).take(6) {
        let (x, y) = (14. + (i % 2) as f32 * 149., 112. + (i / 2 - from) as f32 * 164.);
        card(c, x, y, 143., 156., i == a.chosen);
        picture(c, l.pic, x + 6., y + 6., 131., 84.);
        c.print(x + 71.5, y + 94., 133., 15.5, 700, DEEP, &l.name, 1);
        c.print(x + 71.5, y + 114., 133., 14., 700, INK, &l.right, 1);
        let on = l.on == Some(true);
        c.print(x + 71.5, y + 133., 133., 12.5, 700, if on { GREEN } else { SOFT }, &format!("{} · {}", l.under, state(on)), 1);
    }
}

fn list(c: &mut Canvas, a: &Alley) {
    c.print(16., 110., 288., 13.5, 600, SOFT, &a.note, 0);
    let from = first(a.chosen, a.lines.len(), 6);
    along(c, from, a.lines.len(), 6, 136., 460.);
    for (i, l) in a.lines.iter().enumerate().skip(from).take(6) {
        let y = 136. + (i - from) as f32 * 77.;
        card(c, 14., y, 292., 68., i == a.chosen);
        picture(c, l.pic, 20., y + 6., 74., 56.);
        c.print(104., y + 12., 118., 16.5, 700, DEEP, &l.name, 0);
        c.print(104., y + 37., 190., 13., 600, SOFT, &l.under, 0);
        c.print(296., y + 12., 72., 17., 700, INK, &l.right, 2);
    }
}

fn thing(c: &mut Canvas, a: &Alley, t: &Line) {
    c.block(13., 113., 112., 92., 3., RIM);
    picture(c, t.pic, 14., 114., 110., 90.);
    c.print(136., 113., 170., 19., 700, DEEP, &t.name, 0);
    c.print(136., 139., 170., 26., 700, INK, &t.right, 0);
    c.print(136., 178., 170., 13.5, 600, SOFT, &t.under, 0);
    c.print(16., 218., 288., 15., 700, INK, &a.note, 0);
    let step = if a.lines.len() > 3 { 62. } else { 69. };
    let below = 246. + step * a.lines.len().max(3) as f32 + 7.;
    for (i, l) in a.lines.iter().enumerate() {
        let y = 246. + i as f32 * step;
        card(c, 14., y, 292., 57., i == a.chosen);
        c.print(25., y + 10., 170., 16.5, 700, INK, &l.name, 0);
        c.print(25., y + 34., 166., 13., 600, SOFT, &l.under, 0);
        let on = l.on == Some(true);
        c.block(210., y + 8., 86., 21., 3., if on { GREEN } else { PALE });
        c.print(253., y + 11., 82., 12.5, 700, if on { CARD } else { SOFT }, l.tag.as_ref().unwrap_or(&state(on)), 1);
        c.print(296., y + 34., 104., 14., 700, INK, &l.right, 2);
    }
    // (Only those there is room for over the hints.)
    let room = ((600. - below - 26.) / 31.).max(0.) as usize;
    if room > 0 && !a.reviews.is_empty() {
        c.print(16., below, 288., 15., 700, INK, &larp_i18n::tr("Buyer reviews"), 0);
    }
    for (i, r) in a.reviews.iter().take(room).enumerate() {
        let y = below + 26. + i as f32 * 31.;
        c.block(16., y, 3., 25., 0., 0xa9cdb1);
        c.print(27., y + 4., 277., 13.5, 600, SOFT, r, 0);
    }
}

fn order(c: &mut Canvas, a: &Alley, o: &Order) {
    let mut y = 114.;
    for (mine, t) in &o.said {
        let lines = c.wrap_px(t, c.px(196.), SANS, 16.);
        let tall = lines.len() as f32 * 20. + 14.;
        let w = 224.;
        let x = if *mine { 306. - w } else { 14. };
        c.block(x - 1., y - 1., w + 2., tall + 2., 9., if *mine { GREEN } else { RIM });
        c.block(x, y, w, tall, 8., if *mine { GREEN } else { CARD });
        for (k, l) in lines.iter().enumerate() {
            c.print(x + 13., y + 6. + k as f32 * 20., 204., 16., 600, if *mine { CARD } else { INK }, l, 0);
        }
        y += tall + 8.;
    }
    let y = 376.;
    card(c, 14., y, 292., 98., false);
    for (i, (n, v)) in [(larp_i18n::tr("Wants"), &o.want), (larp_i18n::tr("Pays"), &o.pay), (larp_i18n::tr("Where"), &o.place)].iter().enumerate() {
        let y = y + 9. + i as f32 * 28.;
        c.print(26., y, 70., 15., 600, SOFT, n, 0);
        c.print(294., y, 196., 16., 700, if i == 1 { DEEP } else { INK }, v, 2);
    }
    for (i, t) in a.acts.iter().enumerate() {
        let y = 488. + i as f32 * 56.;
        let on = i == a.chosen;
        if on {
            c.block(14., y, 292., 46., 4., GREEN);
        } else {
            card(c, 14., y, 292., 46., false);
        }
        c.print(160., y + 12., 270., 17., 700, if on { CARD } else { INK }, t, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_picture_and_the_chosen_one_is_shown() {
        for i in 0..PICTURES.len() {
            assert_eq!(photo(i, 131, 84).unwrap().pixels.len(), 131 * 84);
        }
        assert!(photo(PICTURES.len(), 9, 9).is_none());
        for (all, shown) in [(1, 3), (3, 3), (5, 3), (10, 6)] {
            assert!((0..all).all(|at| (first(at, all, shown)..first(at, all, shown) + shown).contains(&at)));
        }
    }
}
