//! The Weather & Time app: the kinds of weather in the network's own grid,
//! and Wait (waitpage.rs) after them.

use super::{App, AppIcon, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, Network, PREV_PAGE, Page, RIGHT, UP, money, on_grid, shop, tr, tr_args};
use shop::wait;
use shop::weather::{self, DYNAMIC, HAARP, KINDS, View, locked};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    at: usize,
    /// HAARP pressed once: the next press buys it.
    sure: bool,
}

pub(super) fn open(a: &mut App) {
    a.weather = Browser { open: true, ..Browser::default() };
    weather::watch(true);
}

/// The tile after the kinds: the Wait page.
const WAIT: usize = KINDS.len();
/// And after it the switch for the computer's own time.
const REAL: usize = WAIT + 1;

/// The kinds shown, as places in KINDS, and Wait.
fn shown(view: Option<View>) -> Vec<usize> {
    view.map_or_else(Vec::new, |v| (0..KINDS.len()).filter(|&i| v.there[i]).collect()).into_iter().chain([WAIT, REAL]).collect()
}

impl Browser {
    fn input(&mut self, shown: &[usize], act: u32) -> Option<usize> {
        if act & BACK != 0 {
            self.open = false;
        } else if shown.is_empty() {
            return None;
        } else if act & (UP | DOWN | LEFT | RIGHT | PREV_PAGE | NEXT_PAGE) != 0 {
            self.at = on_grid(self.at.min(shown.len() - 1), shown.len(), act);
            self.sure = false;
        } else if act & CONFIRM != 0 {
            return shown.get(self.at).copied();
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.weather.open {
        return false;
    }
    let v = weather::view().unwrap_or_default();
    let say = |a: &mut App, line: String, refused: bool| {
        a.notice_refused = refused;
        a.notice = Some((line, std::time::Instant::now()));
    };
    if let Some(kind) = a.weather.input(&shown(weather::view()), act) {
        if kind == WAIT {
            super::waitpage::open(a);
            return true;
        }
        if kind == REAL {
            wait::ask_real();
            say(a, tr(if wait::real() { "Real time is off." } else { "Real time is on. It's the same time as on your computer." }), false);
            return true;
        }
        if locked(kind) && !v.haarp {
            say(a, tr("Locked. You need HAARP for that."), true);
            return true;
        }
        if kind == HAARP {
            if v.haarp {
                say(a, tr("It is yours. Pick any weather."), false);
            } else if v.short > 0 {
                say(a, tr_args("Deposit {0} more in the bank first.", &[&money(v.short as u64)]), true);
            } else if !std::mem::replace(&mut a.weather.sure, true) {
                say(a, tr("Are you sure? Press it once more."), false);
            } else {
                a.weather.sure = false;
                weather::ask(kind);
                say(a, tr("HAARP is yours. You control the weather."), false);
            }
            return true;
        }
        change(a, kind);
    }
    if !a.weather.open {
        weather::watch(false);
    }
    true
}

/// To this kind of weather, or the switch (one he may choose).
pub(super) fn change(a: &mut App, kind: usize) {
        weather::ask(kind);
        a.notice_refused = false;
        let on = weather::view().is_some_and(|v| v.dynamic);
        let line = if kind == DYNAMIC { tr(if on { "Dynamic weather is off." } else { "Dynamic weather is on." }) } else if kind == 0 { tr("The game picks the weather again.") } else { tr_args("{0} is on its way.", &[&tr(KINDS[kind].name)]) };
        a.notice = Some((line, std::time::Instant::now()));
}

pub(super) fn page(a: &mut App, notice: Option<String>) -> Page {
    let view = weather::view();
    let shown = shown(view);
    let at = a.weather.at.min(shown.len().saturating_sub(1));
    let now = view.and_then(|v| v.now);
    let card = match shown.get(at) {
        Some(&WAIT) => [tr("Wait"), String::new(), tr("Let time pass, no rest and no save")],
        Some(&REAL) => [tr("Real time"), tr(if wait::real() { "On" } else { "Off" }), tr("Same time and speed as your computer")],
        Some(&DYNAMIC) => {
            let v = view.unwrap_or_default();
            [tr(KINDS[DYNAMIC].name), tr(if v.dynamic { "On" } else { "Off" }), tr(if v.warned { "Hurricane warning. Evacuate now" } else { KINDS[DYNAMIC].about })]
        }
        Some(&HAARP) => {
            let v = view.unwrap_or_default();
            [tr(KINDS[HAARP].name), if v.haarp { tr("Yours") } else if v.price > 0 { money(v.price as u64) } else { tr("Free") }, tr(KINDS[HAARP].about)]
        }
        Some(&8) if view.is_some_and(|v| v.storm.is_some()) => [tr(KINDS[8].name), tr("Right now"), tr(view.and_then(|v| v.storm).unwrap_or_default())],
        Some(&k) => [tr(KINDS[k].name), if now == Some(k) { tr("Right now") } else if locked(k) && !view.is_some_and(|v| v.haarp) { tr("Locked") } else { String::new() }, tr(KINDS[k].about)],
        None => [tr("Weather"), String::new(), tr("Looking at the sky...")],
    };
    Page {
        network: Some(Network {
            title: tr("Weather & Time"),
            label: tr("Right now"),
            cash: now.map_or_else(|| tr("Mixed"), |k| tr(KINDS[k].name)),
            apps: shown.iter().map(|&k| if k == WAIT { (AppIcon::Wait, tr("Wait")) } else if k == REAL { (AppIcon::RealTime, tr("Real time")) } else { (KINDS[k].icon, tr(KINDS[k].name)) }).collect(),
            chosen: at,
            card,
            change: None,
            hints: [tr(match (shown.get(at), view) { (Some(&WAIT), _) => "A  Open", (Some(&REAL), _) => if wait::real() { "A  Turn off" } else { "A  Turn on" }, (Some(&HAARP), Some(v)) if !v.haarp => if a.weather.sure { "A  Yes, buy it" } else { "A  Buy it" }, (Some(&HAARP), _) => "A  Look", (Some(&DYNAMIC), Some(v)) if v.dynamic => "A  Turn off", (Some(&DYNAMIC), _) => "A  Turn on", (Some(&8), Some(v)) if v.storm.is_some() => "A  Skip ahead", _ => "A  Change to this" }), tr("B  Back")],
            notice,
            ..Network::default()
        }),
        ..Page::default()
    }
}

#[test]
fn a_press_asks_for_the_kind_under_the_cursor() {
    let mut there = [true; KINDS.len()];
    there[2] = false;
    let s = shown(Some(View { there, ..View::default() }));
    assert_eq!(s, [0, 1, 3, 4, 5, 6, 7, 8, 9, 10, WAIT, REAL]);
    // Wait is there even before the sky was read.
    assert_eq!(shown(None), [WAIT, REAL]);
    assert!(!locked(0) && !locked(DYNAMIC) && !locked(HAARP) && (1..=8).all(locked));
    let mut b = Browser { open: true, ..Browser::default() };
    assert_eq!(b.input(&s, CONFIRM), Some(0));
    b.input(&s, RIGHT);
    b.input(&s, DOWN);
    assert_eq!(b.input(&s, CONFIRM), Some(5));
    // Nothing known yet: nothing to press, and Back still leaves.
    assert_eq!(b.input(&[], CONFIRM), None);
    b.input(&[], BACK);
    assert!(!b.open);
}

/// `LARP_PHONE_PAGE_OUT=<folder>`: the page on the switch for Real time.
#[cfg(target_os = "linux")]
#[test]
fn the_page_with_real_time() {
    let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
    let mut there = [true; KINDS.len()];
    weather::publish(View { there, now: Some(1), haarp: true, ..View::default() });
    let mut a = App { weather: Browser { open: true, at: REAL, sure: false }, ..App::default() };
    let raw: Vec<u8> = larp_gpu::phonescreen::draw(&page(&mut a, None), 512, 1024).iter().flatten().copied().collect();
    std::fs::write(out.join("realtime.raw"), raw).unwrap();
}
