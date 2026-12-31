//! Raul's houseboat. The game keeps it out of its map (the owner's log and
//! tour, 2026-12-30: he fell in the water there): `raulshouseboatselector`
//! stands at `inactive`, asked for by `raulshouseboat` with weight 10. While
//! the player owns it, it is asked for here with a little more; a mission's
//! own wish weighs far more and still wins.

use super::{Addr, call};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::shop::joaat;

/// (who, place, way, weight, on, 0, 0.0, 0): asks for a place's way.
const ASK: Addr = Addr(0x3c1_8770);
/// (who, place, 1): takes that back.
const TAKE_BACK: Addr = Addr(0x3c1_a3f0);
/// (place) -> the way it has now.
const WAY_NOW: Addr = Addr(0x3c1_90f0);

const PLACE: u32 = 0x3163_95a8;
const ACTIVE: u32 = 0x1884_f554;
const INACTIVE: u32 = 0xb615_2ec3;
const WEIGHT: u64 = 15;

static ASKED: AtomicBool = AtomicBool::new(false);
static SAVE: AtomicU64 = AtomicU64::new(u64::MAX);
static NEXT: AtomicU64 = AtomicU64::new(0);

fn who() -> u64 {
    u64::from(joaat(b"vcnetwork_houseboat"))
}

/// # Safety
/// As `call`, on the script thread.
pub(super) unsafe fn tick(image: usize, ready: bool, owned: bool, now: u64) {
    if !ready || [ASK, TAKE_BACK, WAY_NOW].into_iter().any(|a| image + a == 0) {
        return;
    }
    // (Another save: the wish of the one before went with its world.)
    let save = crate::modsave::generation();
    if SAVE.swap(save, Ordering::Relaxed) != save {
        ASKED.store(false, Ordering::Relaxed);
        NEXT.store(0, Ordering::Relaxed);
    }
    // SAFETY: by contract; all plain numbers.
    unsafe {
        if owned && now >= NEXT.load(Ordering::Relaxed) {
            let way = call(image + WAY_NOW, &[u64::from(PLACE)])[0] as u32;
            if way == INACTIVE || way == 0 {
                NEXT.store(now + 30_000, Ordering::Relaxed);
                ASKED.store(true, Ordering::Relaxed);
                call(image + ASK, &[who(), u64::from(PLACE), u64::from(ACTIVE), WEIGHT, 1, 0, 0, 0]);
                tracing::info!("houseboat: was {way:08x}, asked for in the map: now {:08x}", call(image + WAY_NOW, &[u64::from(PLACE)])[0] as u32);
            }
        } else if !owned && ASKED.swap(false, Ordering::Relaxed) {
            call(image + TAKE_BACK, &[who(), u64::from(PLACE), 1]);
            tracing::info!("houseboat: not his any more: the game's own wish for it again");
        }
    }
}
