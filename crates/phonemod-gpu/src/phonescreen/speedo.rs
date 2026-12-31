//! The speedometer: small, see through, in the colours of Vice City at night.
//! Seven-segment numbers, a row of squares for the engine, a thin one for the
//! fuel. (The owner's pick of 2026-12-31, from the drawing in
//! notes/speedometer/e.html; the numbers here are that drawing's, at 1080p.)

use super::pill::{Paint, packed};
use super::text::Font;

/// What it shows. Two alike look alike, so nothing is drawn again.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Dash {
    pub mph: u32,
    /// How many of the [`SQUARES`] are lit.
    pub revs: u32,
    pub fuel: u32,
    /// Fast enough for a star.
    pub over: bool,
}

pub const SQUARES: u32 = 26;

impl Dash {
    /// From parts of 0 to 1.
    pub fn new(mph: u32, revs: f32, fuel: f32, over: bool) -> Dash {
        let lit = |v: f32| (v.clamp(0.0, 1.0) * SQUARES as f32).round() as u32;
        Dash { mph: mph.min(999), revs: lit(revs), fuel: lit(fuel), over }
    }
}

const W: f32 = 210.0;
const H: f32 = 66.0;
const GROUND: u32 = 0x120a22;
const SHADE: u32 = 0x0a0418;
const PINK: u32 = 0xff7cc6;
const RED: u32 = 0xff3d6e;
const WHITE: u32 = 0xffffff;
/// Digits: this much of the segments' own size, and how far they lean.
const SIZE: f32 = 0.68;
const LEAN: f32 = -0.105_1;

/// The segments a to g, in a box about 34 wide and 50 high.
const SEGMENTS: [&[[f32; 2]]; 7] = [
    &[[4.0, 0.0], [26.0, 0.0], [21.0, 5.0], [9.0, 5.0]],
    &[[27.0, 1.0], [27.0, 24.0], [22.0, 20.0], [22.0, 6.0]],
    &[[27.0, 26.0], [27.0, 49.0], [22.0, 44.0], [22.0, 30.0]],
    &[[4.0, 50.0], [26.0, 50.0], [21.0, 45.0], [9.0, 45.0]],
    &[[3.0, 26.0], [3.0, 49.0], [8.0, 44.0], [8.0, 30.0]],
    &[[3.0, 1.0], [3.0, 24.0], [8.0, 20.0], [8.0, 6.0]],
    &[[5.0, 25.0], [9.0, 22.5], [21.0, 22.5], [25.0, 25.0], [21.0, 27.5], [9.0, 27.5]],
];
/// Which of them each digit has: bit 0 is a.
const DIGITS: [u8; 10] = [0b011_1111, 0b000_0110, 0b101_1011, 0b100_1111, 0b110_0110, 0b110_1101, 0b111_1101, 0b000_0111, 0b111_1111, 0b110_1111];

/// A filled shape without dents, 4 by 4 looks a pixel.
fn shape(p: &mut Paint, points: &[[f32; 2]], rgb: u32) {
    let span = |k: usize| points.iter().fold((f32::MAX, f32::MIN), |m, q| (m.0.min(q[k]), m.1.max(q[k])));
    let (x, y) = (span(0), span(1));
    let inside = |at: [f32; 2]| {
        let side = |i: usize| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0])
        };
        (0..points.len()).all(|i| side(i) >= 0.0) || (0..points.len()).all(|i| side(i) <= 0.0)
    };
    for py in y.0.floor() as i32..=y.1.ceil() as i32 {
        for px in x.0.floor() as i32..=x.1.ceil() as i32 {
            let hits = (0..16).filter(|i| inside([px as f32 + ((i % 4) as f32 + 0.5) / 4.0, py as f32 + ((i / 4) as f32 + 0.5) / 4.0])).count();
            p.over(px, py, rgb, hits as f32 / 16.0);
        }
    }
}

/// A square of a row, with whole edges at whole pixels.
fn square(p: &mut Paint, b: [f32; 4], rgb: u32, a: f32) {
    let b = b.map(|v| v.round() as i32);
    for y in b[1]..b[3].max(b[1] + 1) {
        for x in b[0]..b[2].max(b[0] + 1) {
            p.over(x, y, rgb, a);
        }
    }
}

/// From cyan to pink, the last part red.
fn heat(i: u32) -> u32 {
    let t = i as f32 / SQUARES as f32;
    if t > 0.85 {
        return RED;
    }
    let mix = |a: f32, b: f32| (a + (b - a) * t).round() as u32;
    mix(64.0, 255.0) << 16 | mix(224.0, 92.0) << 8 | mix(240.0, 178.0)
}

/// How much of the drawing is at each place, softened `r` pixels each way.
fn soft(p: &Paint, r: i32) -> Vec<f32> {
    let (w, h) = (p.w, p.h);
    let mut a: Vec<f32> = p.px.iter().map(|c| c[3]).collect();
    for _ in 0..2 {
        for (dx, dy) in [(1, 0), (0, 1)] {
            let was = a.clone();
            for y in 0..h {
                for x in 0..w {
                    let sum: f32 = (-r..=r).map(|i| (x + i * dx, y + i * dy)).filter(|q| q.0 >= 0 && q.1 >= 0 && q.0 < w && q.1 < h).map(|q| was[(q.1 * w + q.0) as usize]).sum();
                    a[(y * w + x) as usize] = sum / (2 * r + 1) as f32;
                }
            }
        }
    }
    a
}

/// The speedometer for a screen `screen` pixels high; as `pill`'s.
pub fn speedo(d: &Dash, screen: i32) -> (i32, i32, Vec<u32>) {
    let k = (screen as f32 / 1080.0).clamp(0.6, 3.0);
    let (w, h) = ((W * k).round() as i32, (H * k).round() as i32);
    let clear = || Paint { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    let mut top = clear();
    let digits = d.mph.to_string();
    let wide = digits.len() as f32 * 34.0 * SIZE;
    let left = W / 2.0 - wide / 2.0 - 2.0;
    for (i, c) in digits.bytes().enumerate() {
        let on = DIGITS[usize::from(c - b'0')];
        for (s, points) in SEGMENTS.iter().enumerate().filter(|s| on >> s.0 & 1 != 0) {
            let _ = s;
            let at: Vec<[f32; 2]> = points.iter().map(|q| [(left + i as f32 * 34.0 * SIZE + (q[0] + q[1] * LEAN) * SIZE) * k, (5.0 + q[1] * SIZE) * k]).collect();
            shape(&mut top, &at, if d.over { RED } else { PINK });
        }
    }
    let small = (10.0 * k).round() as i32;
    let font = Font::new(small, 700, "Bahnschrift SemiCondensed");
    top.words(&font, ((W / 2.0 + wide / 2.0 + 5.0) * k) as i32, (35.0 * k) as i32, small * 6 / 5, "mph", WHITE, 0.82);
    for i in 0..SQUARES {
        let x = 14.0 + i as f32 * 7.0;
        let at = |y: f32, high: f32| [x * k, y * k, (x + 5.0) * k, (y + high) * k];
        let (c, a) = if i < d.revs { (heat(i), 1.0) } else { (WHITE, 0.09) };
        square(&mut top, at(46.0, 5.0), c, a);
        let (c, a) = match i < d.fuel {
            true if d.fuel * 5 < SQUARES => (RED, 1.0),
            true => (WHITE, 0.69),
            false => (WHITE, 0.09),
        };
        square(&mut top, at(54.0, 2.0), c, a);
    }
    let mut p = clear();
    p.boxed([0.0, 0.0, w as f32, h as f32], 9.0 * k, GROUND, 0.42, None);
    for (i, a) in soft(&top, (1.5 * k).round().max(1.0) as i32).into_iter().enumerate() {
        p.over(i as i32 % w, i as i32 / w, SHADE, a * 0.75);
    }
    for (to, from) in p.px.iter_mut().zip(&top.px) {
        for (t, f) in to.iter_mut().zip(from) {
            *t = *t * (1.0 - from[3]) + f;
        }
    }
    (w, h, packed(&p))
}

#[test]
fn it_is_small_see_through_and_red_when_too_fast() {
    for (i, (d, screen)) in [(Dash::new(42, 0.38, 0.7, false), 1080), (Dash::new(94, 0.92, 0.7, true), 1080), (Dash::new(0, 0.0, 0.1, false), 1080), (Dash::new(128, 0.6, 0.5, false), 2160)].into_iter().enumerate() {
        let begun = std::time::Instant::now();
        let (w, h, px) = speedo(&d, screen);
        println!("{w}x{h} in {:?}", begun.elapsed());
        assert_eq!((w, h, px.len()), (210 * screen / 1080, 66 * screen / 1080, (w * h) as usize));
        assert_eq!(px[0], 0);
        assert!((90..125).contains(&(px[(h / 2 * w + w / 20) as usize] >> 24)));
        assert!(px.iter().all(|p| (0..3).all(|s| p >> (8 * s) & 255 <= p >> 24)));
        let has = |rgb: u32| px.iter().any(|&p| p == 0xff00_0000 | rgb);
        assert_eq!((has(PINK), has(RED)), (!d.over, d.over || d.fuel * 5 < SQUARES && d.fuel > 0));
        if let Ok(dir) = std::env::var("PILL_PREVIEW") {
            let raw: Vec<u8> = px.iter().flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/speedo{i}-{w}x{h}.bgra"), raw).unwrap();
        }
    }
}

#[test]
fn small_changes_are_not_drawn_again() {
    assert_eq!(Dash::new(42, 0.400, 0.7, false), Dash::new(42, 0.401, 0.699, false));
    assert_eq!(Dash::new(5_000, 9.0, -1.0, false), Dash { mph: 999, revs: SQUARES, fuel: 0, over: false });
}
