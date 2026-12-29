//! The game's own duffle on his back, for goods of the mod (the owner,
//! 2026-12-29: "its supposed to work like a vanilla unmodded bag"). As the
//! game's store robbery does it: the way to carry it is loaded, then
//! TASK_CARRIABLE with it and the place on his back. Its strap, how it moves,
//! putting it down or in a car are the game's.
//!
//! It must be on him BEFORE the goods: given to him while a Stash Bag of the
//! inventory's is worn, the game puts that one away with all in it (the
//! owner's log, 02:11 UTC). So shopwhole.rs asks for it here first, and loads
//! once this has answered. A bag of the inventory's alone is not shown by the
//! game; a prop fixed to his spine (dev276, dev278) looked wrong: never again.

use super::{DOES_ENTITY_EXIST, FREEZE_ENTITY_POSITION, GET_ENTITY_MODEL, Prop, PropState, SET_ENTITY_VISIBLE, call, mm3, unplace};
use crate::modaddr::Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

const DUFFLE: &str = "prop_am_con_bag_player_duffle_01a";
/// How the game's store robbery has it carried (its script, as other mods'
/// makers found; the place is `ON_BACK`).
const CONFIG: u64 = 0xf381_087c;
/// _REQUEST_CARRIABLE_CONFIG (config, entity 2), and whether it is loaded.
const ASK_CONFIG: Addr = Addr(0x44c_22e0);
const HAS_CONFIG: Addr = Addr(0x44b_f900);
/// TASK_CARRIABLE (object 2, config, carrier 2, place, flags). Read in its
/// code, 0x44eb8b0: no flag is needed for at once, and 0x200 would hide it.
const CARRY: Addr = Addr(0x44c_45b0);
/// _DELETE_CARRIABLE (the address of the handle).
const DELETE_CARRIABLE: Addr = Addr(0x3c0_6f40);
const IS_VISIBLE: Addr = Addr(0x3c0_e7d0);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const CHANNEL: u8 = 203;
/// One he put down or away: the game's to keep, with what is in it.
const LEFT: u8 = 204;
/// The game has so long to load that, to hang the bag there, and to make its
/// own item of it.
const LOADS: u64 = 6_000;
const HANGS: u64 = 2_500;
const ITS_OWN: u64 = 1_000;
/// Nothing came in it for so long: it goes.
const EMPTY: u64 = 15_000;
/// What was in it is gone for so long (sold): it goes.
const SOLD: u64 = 1_500;

const IDLE: u8 = 0;
const WORKS: u8 = 1;
const ON: u8 = 2;
const NO: u8 = 3;
static ANSWER: AtomicU8 = AtomicU8::new(IDLE);
/// It did not work once: no bag is shown any more until the next start.
static REFUSED: AtomicBool = AtomicBool::new(false);

/// He is to have it on his back.
pub(crate) fn ask() {
    ANSWER.store(if REFUSED.load(Ordering::Relaxed) { NO } else { WORKS }, Ordering::Relaxed);
}

/// Still at it.
pub(crate) fn works() -> bool {
    ANSWER.load(Ordering::Relaxed) == WORKS
}

/// It is on his back.
pub(crate) fn on() -> bool {
    ANSWER.load(Ordering::Relaxed) == ON
}

pub(crate) fn refused() -> bool {
    REFUSED.load(Ordering::Relaxed)
}

/// The goods don't go in it, or it took them off him: without it from now on.
pub(crate) fn refuse(why: &str) {
    tracing::warn!("worn: {why}: no bag is shown until the next start");
    REFUSED.store(true, Ordering::Relaxed);
    ANSWER.store(NO, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// None is on its way.
    No,
    /// The way to carry it is being loaded, since then.
    Loads(u64),
    /// Given to the game to carry at this time.
    Asked(u64),
    /// The game carries it since then; whether goods were in it, and since
    /// when the inventory has no bag on him.
    Back { since: u64, held: bool, bare: Option<u64> },
}

struct State {
    next: u64,
    way: Way,
    /// Of which save it is.
    of: u64,
}

static STATE: Mutex<State> = Mutex::new(State { next: 0, way: Way::No, of: 0 });

/// Whether the bag on his back is done with.
fn done(since: u64, held: bool, bare: Option<u64>, now: u64) -> bool {
    if held { bare.is_some_and(|t| now >= t + SOLD) } else { now >= since + EMPTY }
}

/// Off him the game's way first, as shopfence.rs does with a sold one: the
/// props' own delete can pass it by.
unsafe fn off(image: usize, p: &mut Prop, now: u64) {
    p.until = now;
    if p.state == PropState::Made {
        let mut h = p.entity;
        // SAFETY: by contract; the native gets the address of its own copy.
        unsafe {
            if call(image + DOES_ENTITY_EXIST, &h)[0] & 0xff != 0 {
                call(image + DELETE_CARRIABLE, &[h.as_mut_ptr() as u64]);
            }
        }
    }
}

/// # Safety
/// As the rooms' `call`, on the script thread that makes the props.
pub(super) unsafe fn maker_tick(image: usize, me: [u64; 2], props: &mut Vec<Prop>, now: u64) {
    let Ok(mut s) = STATE.try_lock() else { return };
    if now < s.next || s.way == Way::No && !works() {
        return;
    }
    s.next = now + 100;
    let mine = props.iter().position(|p| p.channel == CHANNEL && p.until > now && !matches!(p.state, PropState::Failed | PropState::Deleted));
    let generation = u64::from(crate::modsave::generation());
    // SAFETY: by contract, throughout.
    unsafe {
        let ends = |s: &mut State, props: &mut Vec<Prop>, why: Option<&str>| {
            if let Some(i) = mine {
                off(image, &mut props[i], now);
            }
            s.way = Way::No;
            match why {
                Some(why) => refuse(why),
                None => ANSWER.store(IDLE, Ordering::Relaxed),
            }
        };
        // Another save, or it was refused from outside.
        if s.way != Way::No && (s.of != generation || refused()) {
            ends(&mut s, props, None);
            return;
        }
        let Some(i) = mine else {
            if s.way != Way::No {
                if matches!(s.way, Way::Back { .. }) {
                    ends(&mut s, props, None);
                } else {
                    ends(&mut s, props, Some("the bag could not be made"));
                }
                return;
            }
            if [CARRY, ASK_CONFIG, HAS_CONFIG, DELETE_CARRIABLE, IS_VISIBLE].iter().any(|&a| image + a == 0) {
                refuse("a function of the game's was not found");
                return;
            }
            let at = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            let mut p = Prop::new(mm3(DUFFLE), [at[0], at[1], at[2] - 4.0], 0.0, true, None, u64::MAX, now);
            p.channel = CHANNEL;
            props.push(p);
            call(image + ASK_CONFIG, &[CONFIG, me[0], me[1]]);
            (s.way, s.of) = (Way::Loads(now), generation);
            return;
        };
        let e = props[i].entity;
        let made = props[i].state == PropState::Made;
        if made && (call(image + DOES_ENTITY_EXIST, &e)[0] & 0xff == 0 || call(image + GET_ENTITY_MODEL, &e)[0] != props[i].model) {
            // (Sold: shopfence.rs took it. Or the game did.)
            props[i].until = now;
            tracing::info!("worn: the bag is gone (it was {:?})", s.way);
            s.way = Way::No;
            ANSWER.store(IDLE, Ordering::Relaxed);
            return;
        }
        let there = made && crate::shopfence::on_back(image, me).contains(&e);
        let bags = || {
            let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &me)[0] as u32;
            crate::shopfence::worn(image, inventory)
        };
        match s.way {
            Way::No => ends(&mut s, props, None),
            Way::Loads(t) => {
                if made && call(image + HAS_CONFIG, &[CONFIG, me[0], me[1]])[0] & 0xff != 0 {
                    call(image + FREEZE_ENTITY_POSITION, &[e[0], e[1], 0]);
                    call(image + CARRY, &[e[0], e[1], CONFIG, me[0], me[1], u64::from(crate::shopfence::ON_BACK), 0]);
                    s.way = Way::Asked(now);
                } else if now >= t + LOADS {
                    ends(&mut s, props, Some("the bag or the way to carry it did not load"));
                }
            }
            Way::Asked(t) if there => {
                tracing::info!("worn: the game carries the bag on his back, after {} ms", now - t);
                s.way = Way::Back { since: now, held: false, bare: None };
            }
            Way::Asked(t) => {
                if now >= t + HANGS {
                    ends(&mut s, props, Some("the game would not carry it"));
                }
            }
            Way::Back { since, held, bare } => {
                if now < since + 10_000 && there && call(image + IS_VISIBLE, &me)[0] & 0xff == 0 {
                    // (Another mod's maker lost sight of the player so.)
                    ends(&mut s, props, Some("he is not to be seen with it"));
                    call(image + SET_ENTITY_VISIBLE, &[me[0], me[1], 1]);
                    return;
                }
                let worn = bags();
                if works() {
                    // The game may make its own item of it first.
                    if !worn.is_empty() || now >= since + ITS_OWN {
                        tracing::info!("worn: ready after {} ms; the game's bags on him {:08x?}", now - since, worn.iter().map(|b| b.id).collect::<Vec<_>>());
                        ANSWER.store(ON, Ordering::Relaxed);
                    }
                    return;
                }
                s.next = now + 500;
                if !there {
                    // In his hand, down on the ground or in a car, with what is in it.
                    if held && worn.is_empty() {
                        tracing::info!("worn: he put the bag down or away: it is the game's now");
                        props[i].channel = LEFT;
                        s.way = Way::No;
                        ANSWER.store(IDLE, Ordering::Relaxed);
                    }
                    return;
                }
                let bare = if worn.is_empty() { bare.or(Some(now)) } else { None };
                let held = held || !worn.is_empty();
                s.way = Way::Back { since, held, bare };
                if done(since, held, bare, now) {
                    tracing::info!("worn: nothing is in the bag any more: it goes");
                    ends(&mut s, props, None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bag_goes_when_it_is_empty_and_not_before() {
        assert!(!done(0, true, None, 99_999) && !done(0, true, Some(1_000), 2_000) && done(0, true, Some(1_000), 2_500));
        // The goods may take a moment to come.
        assert!(!done(0, false, Some(0), 9_000) && done(0, false, Some(0), 15_000));
    }

    #[test]
    fn the_bag_and_the_place_are_the_robberys() {
        assert_eq!(mm3(DUFFLE), 0xcc8b_2ec5_037e_818d);
        assert_eq!(crate::shopfence::ON_BACK, 0x831e_3be5);
    }
}
