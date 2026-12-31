//! Weather & Time on the computer's screen (desk.rs): the kinds in the
//! phone's three columns, the sky now and the chosen one beside them.
use super::super::network::{self, ACROSS};
use super::super::{AppIcon, Canvas, Network};
use super::{Area, BAD, GOOD, GREY, INK, ORANGE, PALE, RULE, WHITE, sheet, toast};

const SKY: u32 = 0x1a78b8;
const HEAD: f32 = 84.0;
const SIDE: f32 = 930.0;
/// The bar under the tiles, if there is one.
const BAR: f32 = 78.0;

fn face(c: &mut Canvas, icon: AppIcon, x: f32, y: f32, side: f32) {
    if let Some(p) = network::picture(icon) {
        c.icon(p, x, y, side);
    }
}

pub(super) fn paint(c: &mut Canvas, n: &Network, area: Area) {
    let [x, y, w, h] = area;
    sheet(c, area, WHITE);
    c.app_icon(AppIcon::Weather, x + 24.0, y + 15.0, 54.0);
    c.line(x + 94.0, y + HEAD / 2.0, w - 130.0, 32.0, 700, SKY, &n.title, 0);
    let top = y + HEAD;
    c.block(x, top, SIDE, h - HEAD, 9.0, PALE);
    c.block(x, top, SIDE, 30.0, 0.0, PALE);
    c.block(x + SIDE - 20.0, top, 20.0, h - HEAD, 0.0, PALE);
    c.block(x, top - 2.0, w, 2.0, 0.0, RULE);
    c.block(x + SIDE, top, 1.5, h - HEAD, 0.0, RULE);
    let under = if n.bar.is_some() { BAR } else { 0.0 };
    tiles(c, n, [x + 18.0, top + 10.0, SIDE - 38.0, h - HEAD - 20.0 - under]);
    if let Some((name, on)) = &n.bar {
        c.push([x + 32.0, y + h - BAR + 2.0, SIDE - 64.0, 58.0], name, None, *on, SKY);
    }

    // The sky now.
    let (rx, rw) = (x + SIDE + 32.0, w - SIDE - 64.0);
    c.block(rx, top + 26.0, rw, 132.0, 12.0, SKY);
    let now = n.apps.iter().find(|a| a.1 == n.cash).map_or(AppIcon::Weather, |a| a.0);
    face(c, now, rx + 24.0, top + 48.0, 88.0);
    c.line(rx + 134.0, top + 66.0, rw - 156.0, 21.0, 600, 0xdcedf8, &n.label, 0);
    c.line(rx + 134.0, top + 108.0, rw - 156.0, 40.0, 700, WHITE, &n.cash, 0);

    // The chosen one.
    let cy = top + 184.0;
    c.framed([rx, cy, rw, y + h - 24.0 - cy], 12.0, 1.0, RULE, WHITE);
    let mid = rx + rw / 2.0;
    if n.bar.as_ref().is_none_or(|b| !b.1) && let Some((icon, _)) = n.apps.get(n.chosen) {
        face(c, *icon, mid - 75.0, cy + 34.0, 150.0);
    }
    c.line(mid, cy + 228.0, rw - 48.0, 40.0, 700, INK, &n.card[0], 1);
    c.line(mid, cy + 276.0, rw - 48.0, 28.0, 700, SKY, &n.card[1], 1);
    let font = 23.0;
    let lines = c.wrap_px(&n.card[2], c.px(rw - 64.0), super::SANS, font);
    for (i, l) in lines.iter().take(3).enumerate() {
        c.line(mid, cy + 324.0 + i as f32 * 32.0, rw - 48.0, font, 400, GREY, l, 1);
    }
    let below = cy + 324.0 + lines.len().min(3) as f32 * 32.0;
    if let Some((line, good)) = &n.change {
        c.line(mid, below + 6.0, rw - 48.0, 22.0, 700, if *good { GOOD } else { BAD }, line, 1);
    }
    c.line(mid, y + h - 58.0, rw - 48.0, 22.0, 700, SKY, &n.hints[0], 1);
    if let Some(line) = &n.notice {
        toast(c, line, false, x + w / 2.0, y + h - 110.0);
    }
}

/// The kinds, row by row; moved so the chosen one is in view.
fn tiles(c: &mut Canvas, n: &Network, [x, y, w, h]: Area) {
    let rows = n.apps.len().div_ceil(ACROSS).max(1) as f32;
    // (Five rows still fit.)
    let step = (h / rows).clamp(144.0, 176.0);
    let wide = w / ACROSS as f32;
    let all = rows * step;
    let off = if all > h + 0.5 { (((n.chosen / ACROSS) as f32 + 1.4) * step - h).clamp(0.0, all - h) } else { 0.0 };
    let room = (c.px(y), c.px(y + h));
    let clip = std::mem::replace(&mut c.clip, room);
    for (i, (icon, name)) in n.apps.iter().enumerate() {
        let (tx, ty) = (x + (i % ACROSS) as f32 * wide, y - off + (i / ACROSS) as f32 * step);
        if ty + step <= y || ty >= y + h {
            continue;
        }
        let on = i == n.chosen && n.bar.as_ref().is_none_or(|b| !b.1);
        c.framed([tx + 7.0, ty + 6.0, wide - 14.0, step - 12.0], 10.0, if on { 4.0 } else { 1.0 }, if on { ORANGE } else { RULE }, if on { 0xe2effc } else { WHITE });
        let side = step - 72.0;
        face(c, *icon, tx + (wide - side) / 2.0, ty + 17.0, side);
        c.line(tx + wide / 2.0, ty + step - 32.0, wide - 34.0, 22.0, 600, INK, name, 1);
        if let Some(b) = n.badges.iter().find(|b| b.0 == i) {
            super::badge(c, tx + (wide + side) / 2.0, ty + 22.0, b.1);
        }
    }
    if all > h + 0.5 {
        c.block(x + w + 6.0, y + h * off / all, 6.0, h * h / all, 3.0, 0xb3bfca);
    }
    c.clip = clip;
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::super::{Page, draw};
    use super::super::Desk;
    use super::*;

    #[test]
    fn the_weather_is_drawn_on_the_computer() {
        use AppIcon::*;
        let apps: Vec<(AppIcon, String)> = [(WxNormal, "Normal"), (WxSunny, "Sunny"), (WxClear, "Clear"), (WxCloudy, "Cloudy"), (WxOvercast, "Overcast"), (WxFoggy, "Fog"), (WxRain, "Rain"), (WxStorm, "Storm"), (WxHurricane, "Hurricane"), (WxDynamic, "Dynamic"), (WxHaarp, "HAARP"), (Wait, "Wait"), (RealTime, "Real time")]
            .map(|a| (a.0, a.1.to_owned())).to_vec();
        let of = |chosen, now: &str, card: [&str; 3], hint: &str, notice: Option<&str>| Network {
            title: "Weather & Time".into(), label: "Right now".into(), cash: now.into(), apps: apps.clone(), chosen, card: card.map(Into::into),
            hints: [hint.into(), "B  Back".into()], notice: notice.map(Into::into), ..Network::default()
        };
        let few = Network { apps: apps[11..].to_vec(), ..of(0, "Mixed", ["Wait", "", "Let time pass, no rest and no save"], "A  Open", None) };
        let all = [
            ("weather", of(1, "Sunny", ["Sunny", "Right now", "Blue sky and plenty of sun"], "A  Change to this", None)),
            ("weather-haarp", of(10, "Mixed", ["HAARP", "$2,500,000", "Government surplus. Controls the weather"], "A  Buy it", Some("Deposit $1,295,500 more in the bank first."))),
            ("weather-last", of(12, "Hurricane", ["Real time", "Off", "Same time and speed as your computer"], "A  Turn on", None)),
            ("weather-few", few),
        ];
        for (name, net) in all {
            let desk = Desk { apps: vec![(Weather, "Weather & Time".into())], open: Some(0), bank: "$1,204,500".into(), time: "10:40 AM".into(), day: "Tuesday".into(), wall: std::env::var_os("DESK_WALL").map(Into::into), ..Desk::default() };
            let px = draw(&Page { desk: Some(desk), network: Some(net), ..Page::default() }, 1920, 1080);
            // One tile has the ring, all of it in view.
            let ring = px.iter().filter(|p| **p == [0xff, 0x7a, 0, 255]).count();
            assert!(ring > 2000, "{name}: {ring}");
            if let Some(dir) = std::env::var_os("DESK_OUT") {
                std::fs::write(std::path::PathBuf::from(dir).join(format!("{name}.png")), super::super::super::super::png::encode(1920, 1080, &px, true)).unwrap();
            }
        }
    }
}
