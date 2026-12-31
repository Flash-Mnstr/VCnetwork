//! Silk Alley on the computer's screen (desk.rs): its window's inside. What
//! is chosen moves as on the phone (alleypage.rs): his things two beside each
//! other, everything else one column.
use super::super::{Alley, AlleyLine, AlleyOrder, Canvas, SANS, alley::picture};
use super::{Area, GREY, INK, ORANGE, RULE, WHITE, sheet, toast};
use larp_i18n::tr;

const GREEN: u32 = 0x26733a;
const PAPER: u32 = 0xf3f4f2;
/// Behind the chosen one.
const TINT: u32 = 0xeaf5ec;
const HEAD: f32 = 96.0;
const TABS: f32 = 54.0;
/// The left part, where there is a list and the chosen one beside it.
const SIDE: f32 = 960.0;

pub(super) fn paint(c: &mut Canvas, a: &Alley, area: Area) {
    let [x, y, w, h] = area;
    sheet(c, area, PAPER);
    c.block(x, y, w, HEAD, 0.0, WHITE);
    c.circle((x + 58.0) * c.u, (y + 48.0) * c.u, 31.0 * c.u, GREEN);
    c.line(x + 58.0, y + 47.0, 50.0, 36.0, 700, WHITE, "S", 1);
    let (tx, ty, tw) = (c.px(x + 106.0), c.px(y + 10.0), c.px(700.0));
    c.text(tx, ty, 42.0, 400, "Georgia", GREEN, &a.title, tw, 0);
    c.line(x + 107.0, y + 75.0, 700.0, 20.0, 600, GREY, &tr("Anonymous market"), 0);
    c.line(x + w - 28.0, y + 30.0, 500.0, 21.0, 600, GREY, &a.seller[0], 2);
    c.line(x + w - 28.0, y + 64.0, 500.0, 31.0, 700, GREEN, &a.seller[1], 2);
    c.block(x, y + HEAD, w, TABS, 0.0, GREEN);
    for (i, t) in a.tabs.iter().enumerate() {
        let tx = x + i as f32 * 320.0;
        if i == a.tab {
            c.block(tx, y + HEAD + 4.0, 320.0, TABS - 4.0, 0.0, PAPER);
        }
        c.line(tx + 160.0, y + HEAD + 28.0, 290.0, 23.0, 700, if i == a.tab { GREEN } else { WHITE }, t, 1);
    }
    let top = y + HEAD + TABS;
    let body = [x, top, w, h - HEAD - TABS];
    if let Some(o) = &a.order {
        order(c, a, o, body);
    } else if let Some(t) = &a.thing {
        thing(c, a, t, body);
    } else if a.lines.is_empty() {
        c.line(x + w / 2.0, top + 270.0, w - 80.0, 32.0, 700, INK, &a.empty[0], 1);
        c.line(x + w / 2.0, top + 318.0, w - 80.0, 23.0, 400, GREY, &a.empty[1], 1);
    } else {
        if a.tab == 0 {
            shelf(c, a, body);
        } else {
            list(c, a, body);
        }
        beside(c, a, body);
    }
    if let Some(line) = &a.notice {
        toast(c, line, false, x + w / 2.0, y + h - 110.0);
    }
}

/// (In words: a colour alone does not say what it does.)
fn state(on: bool) -> String {
    tr(if on { "Selling" } else { "Not selling" })
}

fn card(c: &mut Canvas, at: Area, on: bool) {
    if on {
        c.framed([at[0] - 3.0, at[1] - 3.0, at[2] + 6.0, at[3] + 6.0], 10.0, 4.0, ORANGE, TINT);
    } else {
        c.framed(at, 8.0, 1.0, RULE, WHITE);
    }
}

/// The first row shown of `all`, `shown` at a time, so that `at` is among
/// them (with one below it).
fn first(at: usize, all: usize, shown: usize) -> usize {
    (at + 2).saturating_sub(shown).min(all.saturating_sub(shown))
}

/// How far down the list he is.
fn along(c: &mut Canvas, x: f32, y: f32, tall: f32, from: usize, all: usize, shown: usize) {
    if all > shown {
        c.block(x, y + tall * from as f32 / all as f32, 6.0, tall * shown as f32 / all as f32, 3.0, 0xaeb8b0);
    }
}

/// What A does here: the page's own words.
fn does(c: &mut Canvas, x: f32, y: f32, w: f32, hint: &str) {
    let mut tx = x;
    let words = match hint.strip_prefix("A  ") {
        Some(rest) => {
            c.block(x, y - 16.0, 32.0, 32.0, 16.0, 0x3fae4c);
            c.line(x + 16.0, y, 32.0, 19.0, 700, WHITE, "A", 1);
            tx += 44.0;
            rest
        }
        None => hint,
    };
    c.line(tx, y, x + w - tx, 22.0, 600, INK, words, 0);
}

/// His things, two beside each other.
fn shelf(c: &mut Canvas, a: &Alley, [x, y, _, h]: Area) {
    const SHOWN: usize = 3;
    let rows = a.lines.len().div_ceil(2);
    let from = first(a.chosen / 2, rows, SHOWN);
    let (step, cw) = ((h - 32.0) / SHOWN as f32, 448.0);
    along(c, x + SIDE - 18.0, y + 24.0, h - 48.0, from, rows, SHOWN);
    for (i, l) in a.lines.iter().enumerate().skip(from * 2).take(SHOWN * 2) {
        let at = [x + 24.0 + (i % 2) as f32 * (cw + 16.0), y + 24.0 + (i / 2 - from) as f32 * step, cw, step - 16.0];
        card(c, at, i == a.chosen);
        let (cx, cy, ch) = (at[0], at[1], at[3]);
        picture(c, l.pic, cx + 12.0, cy + 12.0, 190.0, ch - 24.0);
        let (tx, tw) = (cx + 220.0, cw - 234.0);
        // (A long name goes on on a second line.)
        let name = c.wrap_px(&l.name, c.px(tw - 14.0), SANS, 25.0);
        let mut ty = cy + if name.len() > 1 { 34.0 } else { 50.0 };
        for part in name.iter().take(2) {
            c.line(tx, ty, tw, 25.0, 700, GREEN, part, 0);
            ty += 31.0;
        }
        c.line(tx, ty + 6.0, tw, 22.0, 700, INK, &l.right, 0);
        c.line(tx, ty + 41.0, tw, 20.0, 600, GREY, &l.under, 0);
        let on = l.on == Some(true);
        c.line(tx, ty + 71.0, tw, 20.0, 700, if on { GREEN } else { GREY }, &state(on), 0);
    }
}

/// Who wants what.
fn list(c: &mut Canvas, a: &Alley, [x, y, _, h]: Area) {
    const SHOWN: usize = 6;
    c.line(x + 26.0, y + 32.0, SIDE - 60.0, 22.0, 600, GREY, &a.note, 0);
    let (top, n) = (y + 60.0, a.lines.len());
    let step = (h - 68.0) / SHOWN as f32;
    let from = first(a.chosen, n, SHOWN);
    along(c, x + SIDE - 18.0, top, step * SHOWN as f32 - 14.0, from, n, SHOWN);
    for (i, l) in a.lines.iter().enumerate().skip(from).take(SHOWN) {
        let at = [x + 24.0, top + (i - from) as f32 * step, 912.0, step - 14.0];
        card(c, at, i == a.chosen);
        let (cx, cy, ch) = (at[0], at[1], at[3]);
        picture(c, l.pic, cx + 9.0, cy + 9.0, 124.0, ch - 18.0);
        c.line(cx + 154.0, cy + ch / 2.0 - 16.0, 500.0, 25.0, 700, GREEN, &l.name, 0);
        c.line(cx + 154.0, cy + ch / 2.0 + 18.0, 500.0, 20.0, 400, GREY, &l.under, 0);
        c.line(cx + 890.0, cy + ch / 2.0, 220.0, 27.0, 700, INK, &l.right, 2);
    }
}

/// The chosen one, large.
fn beside(c: &mut Canvas, a: &Alley, [x, y, w, h]: Area) {
    let Some(l) = a.lines.get(a.chosen) else { return };
    c.block(x + SIDE, y, w - SIDE, h - 9.0, 0.0, WHITE);
    c.block(x + SIDE, y + h - 40.0, w - SIDE, 40.0, 9.0, WHITE);
    c.block(x + SIDE, y + h - 9.0, 40.0, 9.0, 0.0, WHITE);
    c.block(x + SIDE, y, 1.5, h, 0.0, RULE);
    let (dx, dw) = (x + SIDE + 28.0, w - SIDE - 56.0);
    picture(c, l.pic, dx, y + 24.0, dw, 350.0);
    c.line(dx, y + 418.0, dw, 38.0, 700, GREEN, &l.name, 0);
    c.line(dx, y + 470.0, dw, 36.0, 700, INK, &l.right, 0);
    c.line(dx, y + 516.0, dw, 23.0, 400, GREY, &l.under, 0);
    if let Some(on) = l.on {
        c.line(dx + dw, y + 516.0, dw * 0.45, 23.0, 700, if on { GREEN } else { GREY }, &state(on), 2);
    }
    c.block(dx, y + 548.0, dw, 1.5, 0.0, RULE);
    does(c, dx, y + 586.0, dw, &a.hints[0]);
}

/// One thing, and the ways to sell it.
fn thing(c: &mut Canvas, a: &Alley, t: &AlleyLine, [x, y, w, h]: Area) {
    let (lx, lw) = (x + 28.0, 560.0);
    picture(c, t.pic, lx, y + 24.0, lw, 290.0);
    c.line(lx, y + 352.0, lw, 36.0, 700, GREEN, &t.name, 0);
    c.line(lx, y + 400.0, lw * 0.4, 34.0, 700, INK, &t.right, 0);
    c.line(lx + lw, y + 402.0, lw * 0.58, 21.0, 400, GREY, &t.under, 2);
    if !a.reviews.is_empty() {
        c.block(lx, y + 436.0, lw, 1.5, 0.0, RULE);
        c.line(lx, y + 466.0, lw, 23.0, 700, INK, &tr("Buyer reviews"), 0);
        let mut ry = y + 492.0;
        for r in &a.reviews {
            let lines = c.lines_of(r, lw - 20.0, 21.0).min(2) as f32;
            if ry + lines * 28.6 > y + h - 14.0 {
                break;
            }
            c.block(lx, ry, 4.0, lines * 28.6, 0.0, 0xa9cdb1);
            c.para(lx + 18.0, ry, lw - 20.0, 21.0, GREY, r, 2);
            ry += lines * 28.6 + 16.0;
        }
    }
    const SHOWN: usize = 5;
    let (rx, rw) = (x + 628.0, w - 628.0 - 34.0);
    c.line(rx, y + 40.0, rw, 26.0, 700, INK, &a.note, 0);
    let (top, n) = (y + 70.0, a.lines.len());
    let from = first(a.chosen, n, SHOWN);
    let step = 110.0;
    along(c, rx + rw + 14.0, top, step * SHOWN as f32 - 14.0, from, n, SHOWN);
    for (i, l) in a.lines.iter().enumerate().skip(from).take(SHOWN) {
        let at = [rx, top + (i - from) as f32 * step, rw, step - 14.0];
        card(c, at, i == a.chosen);
        let mid = at[1] + at[3] / 2.0;
        c.line(rx + 24.0, mid - 17.0, 400.0, 26.0, 700, INK, &l.name, 0);
        c.line(rx + 24.0, mid + 19.0, 400.0, 20.0, 400, GREY, &l.under, 0);
        c.line(rx + rw - 230.0, mid, 210.0, 25.0, 700, INK, &l.right, 2);
        // (What it does, or whether it is on.)
        let on = l.on == Some(true);
        c.block(rx + rw - 206.0, mid - 22.0, 184.0, 44.0, 6.0, if on { GREEN } else { 0xe1e5df });
        c.line(rx + rw - 114.0, mid, 170.0, 21.0, 700, if on { WHITE } else { GREY }, l.tag.as_ref().unwrap_or(&state(on)), 1);
    }
    does(c, rx, top + step * n.min(SHOWN) as f32 + 24.0, rw, &a.hints[0]);
}

/// What was written, and what he can answer.
fn order(c: &mut Canvas, a: &Alley, o: &AlleyOrder, [x, y, w, h]: Area) {
    const TEXT: f32 = 24.0;
    let (lx, ly, lw, lh) = (x + 24.0, y + 24.0, 880.0, h - 48.0);
    c.framed([lx, ly, lw, lh], 8.0, 1.0, RULE, WHITE);
    let said: Vec<(bool, Vec<String>)> = o.said.iter().map(|(mine, t)| (*mine, c.wrap_px(t, c.px(500.0), SANS, TEXT))).collect();
    let tall = |l: &[String]| l.len() as f32 * 33.0 + 26.0;
    // (The newest stay in view.)
    let mut from = said.len();
    let mut left = lh - 34.0;
    while from > 0 && left >= tall(&said[from - 1].1) {
        from -= 1;
        left -= tall(&said[from].1) + 14.0;
    }
    let font = c.font(TEXT, 600, SANS);
    let mut by = ly + 24.0;
    for (mine, lines) in &said[from..] {
        let bw = lines.iter().map(|l| c.measure(&font, l)).max().unwrap_or(0) as f32 / c.u + 44.0;
        let bx = if *mine { lx + lw - 24.0 - bw } else { lx + 24.0 };
        c.block(bx, by, bw, tall(lines), 16.0, if *mine { GREEN } else { 0xe9ece8 });
        for (k, l) in lines.iter().enumerate() {
            c.line(bx + 22.0, by + 29.0 + k as f32 * 33.0, bw - 30.0, TEXT, 600, if *mine { WHITE } else { INK }, l, 0);
        }
        by += tall(lines) + 14.0;
    }
    let (rx, rw) = (lx + lw + 32.0, w - lw - 88.0);
    c.framed([rx, ly, rw, 252.0], 8.0, 1.0, RULE, WHITE);
    for (i, (n, v)) in [(tr("Wants"), &o.want), (tr("Pays"), &o.pay), (tr("Where"), &o.place)].iter().enumerate() {
        let ry = ly + 6.0 + i as f32 * 80.0;
        c.line(rx + 24.0, ry + 40.0, 110.0, 22.0, 400, GREY, n, 0);
        c.line(rx + rw - 24.0, ry + 40.0, rw - 170.0, if i == 1 { 34.0 } else { 24.0 }, 700, if i == 1 { GREEN } else { INK }, v, 2);
        if i < 2 {
            c.block(rx + 24.0, ry + 79.0, rw - 48.0, 1.5, 0.0, RULE);
        }
    }
    for (i, t) in a.acts.iter().enumerate() {
        c.push([rx + 7.0, ly + 288.0 + i as f32 * 90.0, rw - 14.0, 68.0], t, None, i == a.chosen, GREEN);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::super::{AppIcon, Page, draw};
    use super::super::Desk;
    use super::*;

    /// With DESK_OUT=<folder> each page is written there as a PNG.
    #[test]
    fn alley_is_drawn_on_the_computer() {
        let line = |pic, name: &str, under: &str, right: &str, on| AlleyLine { name: name.into(), under: under.into(), right: right.into(), on, tag: None, pic };
        let base = |tab| Alley { title: "Silk Alley".into(), seller: ["37 deals".into(), "$115,000".into()], tabs: ["My shop".into(), "Orders (2)".into()], tab, empty: ["Your shop is empty.".into(), "Text Juan Gomez to stock up.".into()], hints: ["A  Choose".into(), "B  Back".into()], ..Alley::default() };
        let names = ["Weed", "Purple Dank", "Shrooms", "Pills", "Acid", "Molly", "Crystal", "Cocaine", "Crack (La Casita)", "Meth (Cottonmouth)"];
        let all: Vec<AlleyLine> = names.iter().enumerate().map(|(i, n)| line(i, n, "368g", if i > 7 { "up to $410 a gram" } else { "$170 a gram" }, Some(i % 3 != 1))).collect();
        let way = |n: &str, u: &str, r: &str, on, tag: Option<&str>| AlleyLine { tag: tag.map(Into::into), ..line(8, n, u, r, Some(on)) };
        let deal = |said: Vec<(bool, String)>, acts: &[&str]| Alley { order: Some(AlleyOrder { said, want: "3.5g of crack (8-ball)".into(), pay: "$9,690".into(), place: "Vice City Courthouse, 1.4 mi".into() }), acts: acts.iter().map(|s| (*s).to_owned()).collect(), ..base(1) };
        let asked = vec![(false, "yo you the one selling on the alley?".to_owned()), (false, "need 3.5g of crack (8-ball). i got cash".to_owned())];
        let mut going = asked.clone();
        going.extend([(true, "On my way".into()), (false, "bet. hurry up its hot out here and my cousin is waiting on me, he says he knows you from the marina".into())]);
        let pages = [
            ("shop", Alley { lines: all[..5].to_vec(), chosen: 1, hints: ["A  Sell or stop".into(), "B  Back".into()], ..base(0) }),
            ("shop-long", Alley { lines: all.clone(), chosen: 8, hints: ["A  Who you sell to".into(), "B  Back".into()], notice: Some("Crack: selling again.".into()), ..base(0) }),
            ("shop-empty", base(0)),
            ("orders", Alley { note: "8 people want something".into(), chosen: 5, lines: (0..8).map(|i| line(i, "57g of crystal", "Little Cuba, 1.4 mi", "$9,690", None)).collect(), hints: ["A  Open".into(), "B  Back".into()], ..base(1) }),
            ("ways", Alley {
                thing: Some(line(8, "Crack", "Cooked at La Casita", "223g", None)), note: "Who you sell to".into(), chosen: 3,
                reviews: vec!["2/5  \"cops everywhere. good price tho\"".into(), "4/5  \"good stuff. seller was sweating a lot\"".into()],
                lines: vec![way("Tyrone", "He sells it for you", "$120 a gram", true, None), way("Front door", "They come to La Casita", "$280 a gram", false, None), way("Distribute", "You bring it to buyers", "$410 a gram", true, None), way("Wholesale", "A bag for Key Lento", "$100 a gram", true, Some("Sell 220g")), way("Fly it north", "Your plane, from Southpoint", "$140 a gram", true, Some("Fly 220g"))],
                ..base(0)
            }),
            ("order", deal(asked, &["On my way", "Not today"])),
            ("order-going", deal(going, &["Call it off"])),
        ];
        for (name, alley) in pages {
            let desk = Desk {
                apps: vec![(AppIcon::Underworld, "Underworld".into())], open: Some(0), bank: "$1,204,500".into(), time: "10:40 AM".into(), day: "Tuesday".into(),
                wall: std::env::var_os("DESK_WALL").map(Into::into), ..Desk::default()
            };
            let px = draw(&Page { desk: Some(desk), alley: Some(alley), ..Page::default() }, 1920, 1080);
            assert_eq!(px.len(), 1920 * 1080, "{name}");
            if let Some(dir) = std::env::var_os("DESK_OUT") {
                std::fs::write(std::path::PathBuf::from(dir).join(format!("alley-{name}.png")), super::super::super::super::png::encode(1920, 1080, &px, true)).unwrap();
            }
        }
        for (all, shown) in [(1, 3), (3, 3), (5, 3), (10, 6)] {
            assert!((0..all).all(|at| (first(at, all, shown)..first(at, all, shown) + shown).contains(&at)));
        }
    }
}
