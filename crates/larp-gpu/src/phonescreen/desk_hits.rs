//! The Assassination Market on the computer's screen (desk.rs): its window's
//! inside. The targets stand side by side, as left and right go through them
//! (hitpage.rs); the chosen one is large over them.
use super::super::{Canvas, HitFile, HitLine, HitStep, Hits, SANS, hits::portrait};
use super::{Area, ORANGE, WHITE, sheet, toast};

const NIGHT: u32 = 0x141a1f;
const PANEL: u32 = 0x26323a;
const DARK: u32 = 0x1c242b;
const COLD: u32 = 0x8fb8c9;
const PALE: u32 = 0xd3dbe0;
const SOFT: u32 = 0x8a98a3;
const LINE: u32 = 0x2c363e;
const OFF: u32 = 0x465560;
/// The locked tiers' words.
const SHUT: u32 = 0x5d6a74;

pub(super) fn paint(c: &mut Canvas, h: &Hits, area: Area) {
    sheet(c, area, NIGHT);
    match &h.file {
        Some(f) => file(c, h, f, area),
        None => list(c, h, area),
    }
    if let Some(line) = &h.notice {
        toast(c, line, false, area[0] + area[2] / 2.0, area[1] + area[3] - 110.0);
    }
}

fn wide(c: &Canvas, text: &str, size: f32) -> f32 {
    c.measure(&c.font(size, 700, SANS), text) as f32 / c.u
}

/// A square picture with a blue edge.
fn framed_face(c: &mut Canvas, l: &HitLine, x: f32, y: f32, side: f32) {
    c.block(x, y, side, side, 0.0, COLD);
    portrait(c, l, x + 3.0, y + 3.0, side - 6.0);
}

/// A button on the dark; the chosen one blue, with the orange ring.
fn button(c: &mut Canvas, [x, y, w, h]: Area, text: &str, on: bool) {
    if on {
        c.framed([x - 8.0, y - 8.0, w + 16.0, h + 16.0], 15.0, 4.0, ORANGE, NIGHT);
        c.block(x, y, w, h, 3.0, COLD);
    } else {
        c.framed([x, y, w, h], 3.0, 2.0, OFF, DARK);
    }
    c.line(x + w / 2.0, y + h / 2.0, w - 30.0, 25.0, 700, if on { NIGHT } else { WHITE }, text, 1);
}

/// The tiers beside each other, up to `right`.
fn tiers(c: &mut Canvas, h: &Hits, right: f32, y: f32) {
    let (tw, th, gap) = (172.0, 70.0, 12.0);
    let from = right - h.tiers.len() as f32 * (tw + gap) + gap;
    for (i, (name, step)) in h.tiers.iter().enumerate() {
        let x = from + i as f32 * (tw + gap);
        let (back, ink) = match step {
            HitStep::Done(_) => (PANEL, COLD),
            HitStep::On(_) | HitStep::Last(_) => (COLD, NIGHT),
            HitStep::Locked => (DARK, SHUT),
        };
        c.block(x, y, tw, th, 3.0, back);
        let mid = x + tw / 2.0;
        c.line(mid, y + 23.0, tw - 16.0, 21.0, 700, ink, name, 1);
        match step {
            HitStep::Done(t) | HitStep::Last(t) => c.line(mid, y + 50.0, tw - 16.0, 19.0, 600, ink, t, 1),
            // (Three jobs: those done are full.)
            HitStep::On(n) => (0..3).for_each(|k| {
                let bx = mid - 33.0 + k as f32 * 25.0;
                c.block(bx, y + 42.0, 16.0, 16.0, 8.0, ink);
                if k >= *n {
                    c.block(bx + 2.5, y + 44.5, 11.0, 11.0, 5.5, back);
                }
            }),
            // A lock.
            HitStep::Locked => {
                c.block(mid - 7.0, y + 39.0, 14.0, 18.0, 7.0, ink);
                c.block(mid - 4.0, y + 42.0, 8.0, 14.0, 4.0, back);
                c.block(mid - 11.0, y + 48.0, 22.0, 14.0, 3.0, ink);
            }
        }
    }
}

/// How risky he is; blue for the one he is on.
fn risk(c: &mut Canvas, l: &HitLine, x: f32, y: f32) {
    let w = wide(c, &l.risk, 22.0) + 44.0;
    c.block(x, y - 21.0, w, 42.0, 3.0, if l.taken { COLD } else { PANEL });
    c.line(x + w / 2.0, y, w, 22.0, 700, if l.taken { NIGHT } else { COLD }, &l.risk, 1);
}

/// The first shown of `all`, `shown` at a time, so that `at` is among them
/// (with one after it).
fn first(at: usize, all: usize, shown: usize) -> usize {
    (at + 2).saturating_sub(shown).min(all.saturating_sub(shown))
}

fn list(c: &mut Canvas, h: &Hits, [x, y, w, th]: Area) {
    let aside = h.tiers.len() as f32 * 184.0 + 40.0;
    c.line(x + 32.0, y + 40.0, w - 64.0 - aside, 34.0, 700, WHITE, &h.title, 0);
    c.line(x + 32.0, y + 78.0, w - 64.0 - aside, 21.0, 600, SOFT, &h.note, 0);
    tiers(c, h, x + w - 32.0, y + 22.0);
    c.block(x, y + 112.0, w, 1.5, 0.0, LINE);
    let n = h.lines.len();
    let at = h.chosen.min(n.saturating_sub(1));
    let Some(l) = h.lines.get(at) else {
        c.line(x + w / 2.0, y + 410.0, w - 80.0, 34.0, 700, WHITE, &h.empty[0], 1);
        c.line(x + w / 2.0, y + 460.0, w - 80.0, 23.0, 400, SOFT, &h.empty[1], 1);
        return;
    };
    let (py, side) = (y + 140.0, 480.0);
    framed_face(c, l, x + 32.0, py, side);
    let (rx, rw) = (x + 32.0 + side + 52.0, w - side - 116.0);
    c.line(rx, py + 50.0, rw, 52.0, 700, WHITE, &l.name, 0);
    c.line(rx, py + 128.0, rw, 60.0, 700, WHITE, &l.pay, 0);
    c.line(rx, py + 200.0, rw, 26.0, 600, SOFT, &larp_i18n::tr_args("{0}, {1}", &[&l.place, &l.away]), 0);
    risk(c, l, rx, py + 262.0);
    button(c, [rx + 8.0, py + side - 80.0, 460.0, 72.0], &h.open, true);
    // Everyone, side by side.
    const SHOWN: usize = 5;
    let (sy, sh) = (py + side + 28.0, 150.0);
    let from = first(at, n, SHOWN);
    let step = (w - 64.0 + 16.0) / SHOWN as f32;
    for (i, l) in h.lines.iter().enumerate().skip(from).take(SHOWN) {
        let (cx, cw) = (x + 32.0 + (i - from) as f32 * step, step - 16.0);
        if i == at {
            c.framed([cx - 3.0, sy - 3.0, cw + 6.0, sh + 6.0], 13.0, 4.0, ORANGE, PANEL);
        } else {
            c.framed([cx, sy, cw, sh], 10.0, 1.0, LINE, DARK);
        }
        portrait(c, l, cx + 12.0, sy + 12.0, sh - 24.0);
        let (tx, tw) = (cx + sh + 2.0, cw - sh - 12.0);
        let name = c.wrap_px(&l.name, c.px(tw - 6.0), SANS, 19.0);
        for (k, part) in name.iter().take(3).enumerate() {
            c.line(tx, sy + 27.0 + k as f32 * 25.0, tw, 19.0, 700, WHITE, part, 0);
        }
        // (The one he is on: its pay on blue.)
        let pw = wide(c, &l.pay, 22.0);
        if l.taken {
            c.block(tx - 2.0, sy + sh - 45.0, pw + 24.0, 34.0, 3.0, COLD);
        }
        c.line(tx + if l.taken { 10.0 } else { 0.0 }, sy + sh - 28.0, tw, 22.0, 700, if l.taken { NIGHT } else { WHITE }, &l.pay, 0);
    }
    if n > SHOWN {
        let all = w - 64.0;
        c.block(x + 32.0 + all * from as f32 / n as f32, (sy + sh + 16.0).min(y + th - 14.0), all * SHOWN as f32 / n as f32, 6.0, 3.0, OFF);
    }
}

fn file(c: &mut Canvas, h: &Hits, f: &HitFile, [x, y, w, th]: Area) {
    // (All of it stays over the notice at the foot.)
    let side = 554.0;
    framed_face(c, &f.who, x + 32.0, y + 32.0, side);
    // Who and how much, under the picture.
    let ny = y + 32.0 + side;
    c.line(x + 32.0, ny + 48.0, side, 42.0, 700, WHITE, &f.who.name, 0);
    c.line(x + 32.0, ny + 112.0, 260.0, 46.0, 700, WHITE, &f.who.pay, 0);
    let rw = wide(c, &f.who.risk, 22.0) + 44.0;
    risk(c, &f.who, x + 32.0 + side - rw, ny + 112.0);
    let (rx, rw) = (x + side + 84.0, w - side - 124.0);
    c.line(rx, y + 52.0, rw, 22.0, 600, SOFT, &h.why, 0);
    c.para(rx, y + 80.0, rw, 27.0, PALE, &f.about, 4);
    // The facts, two beside each other.
    let (fy, cw) = (y + 256.0, (rw - 40.0) / 2.0);
    for (i, (n, v)) in f.facts.iter().enumerate() {
        let (cx, cy) = (rx + (i % 2) as f32 * (cw + 40.0), fy + (i / 2) as f32 * 112.0);
        c.block(cx, cy, cw, 1.5, 0.0, LINE);
        c.line(cx, cy + 32.0, cw, 20.0, 600, SOFT, n, 0);
        c.line(cx, cy + 68.0, cw, 27.0, 700, WHITE, v, 0);
    }
    let from = y + th - 112.0 - h.acts.len() as f32 * 96.0;
    for (i, t) in h.acts.iter().enumerate() {
        button(c, [rx + 8.0, from + i as f32 * 96.0, rw - 16.0, 74.0], t, i == h.chosen);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::super::{AppIcon, Page, draw};
    use super::super::Desk;
    use super::*;

    /// With DESK_OUT=<folder> each page is written there as a PNG.
    #[test]
    fn hits_are_drawn_on_the_computer() {
        let who = |face, name: &str, place: &str, away: &str, pay: &str, risk: &str| HitLine { face, photo: None, name: name.into(), place: place.into(), away: away.into(), far: String::new(), pay: pay.into(), taken: false, risk: risk.into(), tier: risk.split(", ").next().unwrap_or_default().into(), guard: risk.split(", ").nth(1).unwrap_or_default().into() };
        let four = vec![
            who(12, "Judge Renfield", "Vice City Courthouse", "12.4 mi away", "$36,250", "Tier 3, 2 bodyguards"),
            who(16, "Warden Teague", "Little Cuba", "0.8 mi away", "$14,000", "Tier 2, armed"),
            who(15, "Mayor Glenn Abbot", "Vice City Hall", "2.1 mi away", "$66,250", "Tier 4, 3 bodyguards"),
            who(18, "Sgt. Dale Mercer", "Mile Zero Air Base", "4.5 mi away", "$22,000", "Tier 2, armed"),
        ];
        let mut many = four.clone();
        many.extend([0, 1, 3, 7].map(|i| who(i, "Bartholomew Vanderhoeven", "Vice Beach", "350 ft away", "$4,500", "Tier 1, unarmed")));
        many[5].taken = true;
        let steps = |last: [HitStep; 2]| {
            let [a, b] = last;
            vec![("Tier 1".into(), HitStep::Done("Done".into())), ("Tier 2".into(), HitStep::Done("Done".into())), ("Tier 3".into(), a), ("Tier 4".into(), b)]
        };
        let base = Hits { title: "Assassination Market".into(), open: "Open file".into(), why: "Why".into(), hints: ["Left / Right  Next".into(), "B  Back".into()], empty: ["No targets right now.".into(), "New ones come in soon.".into()], ..Hits::default() };
        let list = |lines, chosen| Hits { note: "2 more Tier 3 jobs unlock Tier 4".into(), tiers: steps([HitStep::On(1), HitStep::Locked]), lines, chosen, ..base.clone() };
        let up = |i: usize, taken, acts: [&str; 2], chosen| {
            let who = HitLine { taken, ..four[i].clone() };
            let facts = [("Client", "A gun runner"), ("Where", &who.place), ("Distance", &who.away), ("Risk", &who.risk)].map(|f| (f.0.to_owned(), f.1.to_owned())).to_vec();
            Hits { file: Some(HitFile { about: "Took a bribe to give him ten years. He served all of them, and has been counting the days since. He wants it known who sent you.".into(), facts, who }), acts: acts.map(Into::into).to_vec(), chosen, notice: taken.then(|| "Mayor Glenn Abbot is on your map.".to_owned()), hints: ["A  Choose".into(), "B  Back".into()], ..base.clone() }
        };
        let pages = [
            ("list", list(four.clone(), 0)),
            ("list-long", Hits { note: "Your target is on your map".into(), tiers: steps([HitStep::Done("Done".into()), HitStep::Last("31 h".into())]), ..list(many, 5) }),
            ("list-empty", list(vec![], 0)),
            ("file", up(0, false, ["Take the job", "Back to the list"], 0)),
            ("file-taken", up(2, true, ["Call it off", "Back to the list"], 1)),
        ];
        for (name, hits) in pages {
            let desk = Desk {
                apps: vec![(AppIcon::Underworld, "Underworld".into())], open: Some(0), bank: "$1,204,500".into(), time: "10:40 AM".into(), day: "Tuesday".into(),
                wall: std::env::var_os("DESK_WALL").map(Into::into), ..Desk::default()
            };
            let px = draw(&Page { desk: Some(desk), hits: Some(hits), ..Page::default() }, 1920, 1080);
            assert_eq!(px.len(), 1920 * 1080, "{name}");
            if let Some(dir) = std::env::var_os("DESK_OUT") {
                std::fs::write(std::path::PathBuf::from(dir).join(format!("hits-{name}.png")), super::super::super::super::png::encode(1920, 1080, &px, true)).unwrap();
            }
        }
    }
}
