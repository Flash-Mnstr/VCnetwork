//! Jason's house in Key Lento beside The World Is Yours (the owner, 2026-12-30:
//! "Trailer free, buy Jason's house"). A player who starts with that mod's own
//! save has Donnie's trailer, and the house is for sale here. That save comes
//! with a state file of ours which says so (`twiy start`); in every other save
//! the house is his as before, and nothing of this shows.
//!
//! Bought, all in it is the game's own (bed, wardrobe, fridge): the other mod
//! switches the home on, by `state`. Until then its doors are kept locked.

use crate::shopmap::{HOME_SPRITE, Marker, Status, Want};
use crate::modaddr::Addr;
use crate::shop::call;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub(crate) const KEY: u32 = 0x504d_4811;
pub(crate) const NAME: &str = "Keys Beach House";
pub(crate) const ABOUT: &str = "Jason's old place on the water in Key Lento, with his bed, his wardrobe and his boat at the dock. It stays locked until you buy it.";
/// In front of it, where a car can get to.
pub(crate) const FRONT: [f32; 3] = [-2340.68, -5530.03, 2.0];
/// The house's middle.
pub(crate) const MIDDLE: [f32; 3] = [-2350.01, -5536.57, 7.1];

static START: AtomicBool = AtomicBool::new(false);

pub(crate) fn restore(lines: &[String]) {
    START.store(crate::modsave::tagged(lines, "twiy").any(|w| w.first() == Some(&"start")), Ordering::Release);
}

pub(crate) fn save_lines() -> Vec<String> {
    START.load(Ordering::Acquire).then(|| "twiy start".to_owned()).into_iter().collect()
}

/// Whether the house is something to buy in this save at all.
pub(crate) fn for_sale_here() -> bool {
    START.load(Ordering::Acquire) && super::story::tower_here()
}

/// Not bought yet: shut.
pub(crate) fn locked() -> bool {
    for_sale_here() && !super::owned(KEY)
}

/// For the other mod: -1 the save isn't read yet, 0 not his yet, 1 his.
pub(crate) fn state() -> i32 {
    answer(crate::modsave::ready(), START.load(Ordering::Acquire), super::owned(KEY))
}

fn answer(ready: bool, start: bool, his: bool) -> i32 {
    if ready { i32::from(!start || his) } else { -1 }
}

/// Its icon while it is for sale; bought, the game has its own.
pub(crate) fn marker() -> Option<Marker> {
    locked().then(|| Marker::new(Want { key: KEY, at: FRONT, sprite: HOME_SPRITE, label: 0 }, NAME, Status::ForSale))
}

/// _SET_WORLD_BLIP_GROUP_SUPPRESSED (name hash, held back): undone by the game
/// when the script that asked ends; and what reads it, and whether it is on.
const HOLD_BACK: Addr = Addr(0x3cd_75f0);
const IS_HELD: Addr = Addr(0x3cd_2150);
const IS_ON: Addr = Addr(0x3cd_3f80);
/// The game's own icons at the house (names: VISE's place list): his home, and
/// the place "Jason's House". dev325 held back whichever was nearest, which was
/// a mission's ("Building a Life").
const HOME_ICON: u32 = 0x4fdf_20e8;
const PLACE_ICON: u32 = 0x4487_475f;
/// The state of the two last told, two bits each.
static TOLD: AtomicU32 = AtomicU32::new(u32::MAX);

/// Which of the two (home, place) are to be held back: both while the house is
/// for sale and has our icon, the second beside the first once it is his.
fn hold(locked: bool, home_on: bool) -> [bool; 2] {
    [locked, locked || home_on]
}

/// One icon at the house (the owner: "delete one of the icons its double
/// icons", and again on dev325). In a save where it was his all along the
/// game's are left alone.
///
/// # Safety
/// As `call`, on the script thread that makes our icons.
pub(crate) unsafe fn one_icon(image: usize) {
    if !for_sale_here() || [HOLD_BACK, IS_HELD, IS_ON].iter().any(|a| image + *a == 0) {
        return;
    }
    // SAFETY: by contract; each takes the group's name and at most a bool.
    unsafe {
        let is = |a: Addr, group: u32| call(image + a, &[u64::from(group)])[0] & 0xff != 0;
        let groups = [HOME_ICON, PLACE_ICON];
        let on = groups.map(|g| is(IS_ON, g));
        let mut told = u32::from(locked());
        for (i, want) in hold(locked(), on[0]).into_iter().enumerate() {
            if is(IS_HELD, groups[i]) != want {
                call(image + HOLD_BACK, &[u64::from(groups[i]), u64::from(want)]);
            }
            told |= (u32::from(on[i]) | u32::from(is(IS_HELD, groups[i])) << 1) << (2 * i + 1);
        }
        if TOLD.swap(told, Ordering::Relaxed) != told {
            tracing::info!("shop map: the game's own icons at {NAME}: home on {} held {}, place on {} held {}", on[0], told >> 2 & 1, on[1], told >> 4 & 1);
        }
    }
}

#[test]
fn one_icon_at_the_house_for_sale_or_his() {
    assert_eq!([hold(true, true), hold(true, false), hold(false, true), hold(false, false)], [[true, true], [true, true], [false, true], [false, false]]);
}

#[test]
fn only_the_mods_own_start_has_the_house_for_sale() {
    assert_eq!([answer(false, true, true), answer(true, false, false), answer(true, true, false), answer(true, true, true)], [-1, 1, 0, 1]);
}
