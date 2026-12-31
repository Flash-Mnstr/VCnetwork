//! VC Network on a computer: whether it is open, kept alive by who sits there
//! (the application's shopdesk.rs), and what it shows of the title (the clock,
//! the wallpaper). The pages are phoneapp.rs's.
use super::super::phoneapp;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static OPEN: AtomicBool = AtomicBool::new(false);
/// B on its desktop or its login: he gets up.
static LEFT: AtomicBool = AtomicBool::new(false);
static SINCE: AtomicU64 = AtomicU64::new(0);
/// Kept last (ms): it lapses 2 s after, so the title always gets its pad back.
static ALIVE: AtomicU64 = AtomicU64::new(0);
const LAPSES: u64 = 2_000;

#[derive(Clone, Default)]
pub struct Look {
    pub time: String,
    pub day: String,
    pub wall: Option<PathBuf>,
    pub credit: String,
}

static LOOK: Mutex<Look> = Mutex::new(Look { time: String::new(), day: String::new(), wall: None, credit: String::new() });

pub fn look() -> Look {
    LOOK.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The login shows (false: it can't now).
pub fn open(wall: Option<PathBuf>, credit: String) -> bool {
    {
        let mut l = LOOK.lock().unwrap_or_else(|e| e.into_inner());
        (l.wall, l.credit) = (wall, credit);
    }
    LEFT.store(false, Ordering::Release);
    SINCE.store(super::chooser_ms(), Ordering::Release);
    keep();
    phoneapp::open_desk()
}

/// He still sits there (call at least every 2 s while it is open).
pub fn keep() {
    ALIVE.store(super::chooser_ms(), Ordering::Release);
}

/// The title's clock, to ten minutes: not a new picture every few seconds.
pub fn clock(epoch: i64) {
    let (time, day) = told(epoch);
    let mut l = LOOK.lock().unwrap_or_else(|e| e.into_inner());
    if l.time != time {
        (l.time, l.day) = (time, day);
        drop(l);
        phoneapp::refresh_alarm();
    }
}

fn told(epoch: i64) -> (String, String) {
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    // (The first of 1970 was a Thursday.)
    let (days, s) = (epoch.div_euclid(86_400), epoch.rem_euclid(86_400));
    let (h, m) = (s / 3_600, s % 3_600 / 600 * 10);
    (format!("{}:{m:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }), larp_i18n::tr(DAYS[(days + 4).rem_euclid(7) as usize]))
}

/// It came up less than so long ago.
pub(in crate::settings) fn is_new() -> bool {
    super::chooser_ms() < SINCE.load(Ordering::Acquire) + 2_000
}

pub fn is_open() -> bool {
    OPEN.load(Ordering::Acquire) && super::chooser_ms() <= ALIVE.load(Ordering::Acquire) + LAPSES
}

/// Nobody keeps it any more, and it was not closed.
pub(in crate::settings) fn lapsed() -> bool {
    OPEN.load(Ordering::Acquire) && !is_open()
}

pub(in crate::settings) fn set(on: bool) {
    OPEN.store(on, Ordering::Release);
}

pub(in crate::settings) fn left() {
    LEFT.store(true, Ordering::Release);
}

/// Whether he logged off since the last call.
pub fn take_left() -> bool {
    LEFT.swap(false, Ordering::AcqRel)
}

/// It goes (he was moved off the chair).
pub fn close() {
    if OPEN.load(Ordering::Acquire) {
        phoneapp::close();
    }
}

#[test]
fn the_clock_is_told_to_ten_minutes_with_its_day() {
    // 2026-12-30 19:24:15 UTC was a Wednesday.
    assert_eq!(told(1_798_658_655), ("7:20 PM".to_owned(), "Wednesday".to_owned()));
    assert_eq!(told(0), ("12:00 AM".to_owned(), "Thursday".to_owned()));
    assert_eq!(told(12 * 3_600 + 599).0, "12:00 PM");
}
