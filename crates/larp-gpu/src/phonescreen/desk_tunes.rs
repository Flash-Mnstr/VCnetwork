//! Settings on the computer's screen (desk.rs): the kinds on the left, the
//! chosen one's settings in the middle, all about the chosen one on the right.
use super::super::tunes::{Tune, first};
use super::super::{AppIcon, Canvas, Tunes};
use super::{Area, BLUE, GOOD, GREY, INK, ORANGE, PALE, RULE, WHITE, sheet};
use larp_i18n::tr;

const HEAD: f32 = 84.0;
const LEFT: f32 = 430.0;
const RIGHT: f32 = 500.0;
const KIND: f32 = 76.0;
const ROW: f32 = 62.0;
const AMBER: u32 = 0xb86a00;

pub(super) fn paint(c: &mut Canvas, t: &Tunes, area: Area) {
    let [x, y, w, h] = area;
    sheet(c, area, WHITE);
    c.app_icon(AppIcon::Settings, x + 24.0, y + 15.0, 54.0);
    c.line(x + 94.0, y + 30.0, w - 700.0, 32.0, 700, BLUE, &tr("Settings"), 0);
    c.line(x + 94.0, y + 61.0, w - 700.0, 19.0, 600, GREY, &tr("Make VC Network play your way"), 0);
    let hints: Vec<&str> = t.hints.iter().map(String::as_str).filter(|h| !h.is_empty()).collect();
    c.line(x + w - 28.0, y + 44.0, 600.0, 20.0, 600, GREY, &hints.join("      "), 2);
    let top = y + HEAD;
    let high = h - HEAD;
    c.block(x, top, LEFT, high, 9.0, PALE);
    c.block(x, top, LEFT, 30.0, 0.0, PALE);
    c.block(x + LEFT - 20.0, top, 20.0, high, 0.0, PALE);
    c.block(x, top - 2.0, w, 2.0, 0.0, RULE);
    c.block(x + LEFT, top, 1.5, high, 0.0, RULE);
    kinds(c, t, [x + 16.0, top + 10.0, LEFT - 32.0, high - 20.0]);
    let middle = [x + LEFT + 24.0, top + 14.0, w - LEFT - RIGHT - 48.0, high - 28.0];
    rows(c, t, middle);
    c.block(x + w - RIGHT, top, 1.5, high, 0.0, RULE);
    if let Some(r) = t.rows.get(t.at) {
        about(c, r, [x + w - RIGHT + 30.0, top + 30.0, RIGHT - 60.0, high - 60.0]);
    }
}

fn edge(on: bool, here: bool) -> (u32, f32) {
    match (on, here) {
        (true, true) => (ORANGE, 3.0),
        (true, false) => (BLUE, 2.0),
        _ => (RULE, 1.0),
    }
}

fn kinds(c: &mut Canvas, t: &Tunes, [x, y, w, h]: Area) {
    let shown = (h / KIND) as usize;
    let from = first(t.kind, t.kinds.len(), shown);
    for (i, k) in t.kinds.iter().enumerate().skip(from).take(shown) {
        let (ky, on) = (y + (i - from) as f32 * KIND, i == t.kind);
        let (line, thick) = edge(on, !t.inside);
        c.framed([x, ky, w, KIND - 8.0], 8.0, thick, line, if on { 0xe2effc } else { WHITE });
        c.app_icon(k.icon, x + 12.0, ky + 10.0, 48.0);
        c.line(x + 74.0, ky + 23.0, w - 130.0, 21.0, 700, INK, &k.name, 0);
        c.line(x + 74.0, ky + 48.0, w - 88.0, 17.0, 400, GREY, &k.about, 0);
        if k.changed > 0 {
            c.block(x + w - 44.0, ky + 12.0, 30.0, 22.0, 11.0, ORANGE);
            c.line(x + w - 29.0, ky + 23.0, 28.0, 16.0, 700, WHITE, &k.changed.to_string(), 1);
        }
    }
}

fn switch(c: &mut Canvas, right: f32, mid: f32, on: bool) {
    c.block(right - 50.0, mid - 14.0, 50.0, 28.0, 14.0, if on { GOOD } else { 0xb3bfca });
    c.block(if on { right - 25.0 } else { right - 47.0 }, mid - 11.0, 22.0, 22.0, 11.0, WHITE);
}

fn rows(c: &mut Canvas, t: &Tunes, [x, y, w, h]: Area) {
    let shown = (h / ROW) as usize;
    let from = first(t.at, t.rows.len(), shown);
    for (i, r) in t.rows.iter().enumerate().skip(from).take(shown) {
        let ry = y + (i - from) as f32 * ROW;
        let on = t.inside && i == t.at;
        let (line, thick) = edge(on, true);
        c.framed([x, ry, w, ROW - 8.0], 8.0, thick, line, if on { 0xe2effc } else { WHITE });
        let mid = ry + (ROW - 8.0) / 2.0;
        if r.changed {
            c.circle((x + 15.0) * c.u, mid * c.u, 4.5 * c.u, ORANGE);
        }
        c.line(x + 28.0, mid, w - 215.0, 20.0, 600, if r.press { BLUE } else { INK }, &r.name, 0);
        match r.on {
            Some(v) => switch(c, x + w - 16.0, mid, v),
            None if on && !r.press => {
                let right = x + w - 18.0;
                c.strokes(&[[right - 5.0, mid - 6.0, right, mid], [right, mid, right - 5.0, mid + 6.0]], 2.4, BLUE);
                c.line(right - 14.0, mid, 160.0, 20.0, 700, INK, &r.value, 2);
            }
            None => c.line(x + w - 18.0, mid, 170.0, 20.0, 700, if r.changed { ORANGE } else { INK }, &r.value, 2),
        }
    }
    let n = t.rows.len() as f32;
    if t.rows.len() > shown {
        let all = shown as f32 * ROW - 8.0;
        c.block(x + w + 9.0, y + all * from as f32 / n, 6.0, all * shown as f32 / n, 3.0, 0xb3bfca);
    }
}

fn about(c: &mut Canvas, r: &Tune, [x, y, w, h]: Area) {
    let mut at = c.para(x, y, w, 28.0, INK, &r.name, 2);
    if !r.press {
        let (line, rgb) = match r.on {
            Some(true) => (tr("On"), GOOD),
            Some(false) => (tr("Off"), GREY),
            None => (r.value.clone(), BLUE),
        };
        c.line(x, at + 28.0, w, 34.0, 700, rgb, &line, 0);
        at += 62.0;
        if r.on.is_none() {
            c.block(x, at + 6.0, w, 8.0, 4.0, 0xd9e2ea);
            c.block(x, at + 6.0, (w * r.part).max(8.0), 8.0, 4.0, BLUE);
            c.block(x + (w - 3.0) * r.own, at, 3.0, 20.0, 1.5, GREY);
            c.circle((x + 10.0 + (w - 20.0) * r.part) * c.u, (at + 10.0) * c.u, 11.0 * c.u, BLUE);
            c.circle((x + 10.0 + (w - 20.0) * r.part) * c.u, (at + 10.0) * c.u, 6.0 * c.u, WHITE);
            at += 42.0;
        }
    } else {
        at += 14.0;
    }
    at = c.para(x, at, w, 21.0, INK, &r.about, 7) + 18.0;
    if !r.tip.is_empty() {
        let tall = c.lines_of(&r.tip, w - 40.0, 19.0).min(5) as f32 * 19.0 * 1.36 + 26.0;
        c.block(x, at, w, tall, 8.0, 0xe2effc);
        c.block(x, at, 6.0, tall, 3.0, BLUE);
        c.para(x + 22.0, at + 12.0, w - 40.0, 19.0, INK, &r.tip, 5);
    }
    if !r.when.is_empty() {
        let foot = y + h - 84.0;
        c.block(x, foot, w, 1.5, 0.0, RULE);
        c.line(x, foot + 26.0, w / 2.0, 18.0, 600, GREY, &r.facts[0], 0);
        c.line(x + w, foot + 26.0, w / 2.0, 18.0, 600, GREY, &r.facts[1], 2);
        c.circle((x + 6.0) * c.u, (foot + 60.0) * c.u, 5.0 * c.u, if r.later { AMBER } else { GOOD });
        c.line(x + 20.0, foot + 60.0, w - 20.0, 18.0, 600, if r.later { AMBER } else { GREY }, &r.when, 0);
    }
}

/// `TUNES_OUT=<folder>`: the pages.
#[cfg(all(test, target_os = "linux"))]
#[test]
fn settings_are_drawn_on_the_computer() {
    use super::super::{Page, draw, tunes::example};
    for (i, tunes) in [example(false, 0), example(true, 2)].into_iter().enumerate() {
        let desk = super::Desk { apps: vec![(AppIcon::Settings, "Settings".into())], open: Some(0), bank: "$1,204,500".into(), time: "10:40 AM".into(), day: "Tuesday".into(), ..super::Desk::default() };
        let px = draw(&Page { desk: Some(desk), tunes: Some(tunes), ..Page::default() }, 1920, 1080);
        assert!(px.contains(&[0xff, 0x7a, 0, 255]));
        if let Some(dir) = std::env::var_os("TUNES_OUT") {
            std::fs::write(std::path::PathBuf::from(dir).join(format!("desk{i}.png")), super::super::super::png::encode(1920, 1080, &px, true)).unwrap();
        }
    }
}
