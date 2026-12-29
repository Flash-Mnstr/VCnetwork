//! The Wait app's wishes, for the script side (shophome.rs), and the time
//! of the day it reads there.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const NONE: u32 = u32::MAX;
static NOW: AtomicU32 = AtomicU32::new(NONE);
static ASKED: AtomicU32 = AtomicU32::new(NONE);

/// Minutes of the day.
pub fn set_now(minutes: u32) {
    NOW.store(minutes % 1440, Ordering::Relaxed);
}

pub fn now() -> Option<u32> {
    Some(NOW.load(Ordering::Relaxed)).filter(|&n| n != NONE)
}

/// Until this hour.
pub fn ask(hour: u32) {
    ASKED.store(hour % 24, Ordering::Release);
}

pub fn take_ask() -> Option<u32> {
    Some(ASKED.swap(NONE, Ordering::AcqRel)).filter(|&n| n != NONE)
}

/// Real time: whether it is on, and a press on its tile (shopclock.rs).
static REAL: AtomicBool = AtomicBool::new(false);
static REAL_ASKED: AtomicBool = AtomicBool::new(false);

pub fn set_real(on: bool) {
    if REAL.swap(on, Ordering::Relaxed) != on {
        super::super::phoneapp::refresh();
    }
}

pub fn real() -> bool {
    REAL.load(Ordering::Relaxed)
}

pub fn ask_real() {
    REAL_ASKED.store(true, Ordering::Release);
}

pub fn take_real() -> bool {
    REAL_ASKED.load(Ordering::Relaxed) && REAL_ASKED.swap(false, Ordering::AcqRel)
}
