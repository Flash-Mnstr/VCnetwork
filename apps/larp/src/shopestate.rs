//! Bayside Apartment as the game's own safehouse.
//!
//! The title keeps a list of the places the characters live in ("estates"):
//! Jason's Keys House, Port Gellhorn Motel, Bayside Apartment, Y Hotel. A place
//! works as a home (its icon, bed, wardrobe, shower) while its entry is
//! switched on and its property is among his things. The story does both when
//! he moves in (step C403E1BD). While he rents or owns the apartment here, the
//! mod does the same two, and takes them back when he moves out.
//!
//! What the rooms look like: the story gives the mark FlowSafehouseApartment
//! ("he lives in the apartment", 4CEB5C54 of the step B9B1AA7E), as
//! FlowSafehouseKeys stands for the house in Key Lento. The mark is on only
//! while he is near: his house in Key Lento looks at such marks too, 7 km away.
//!
//! The interior (nm16_apt_1_gfa_bespoke) has 22 layers, nine of them whole
//! states of the flat, one on at a time (read from their pieces in game,
//! 2026-12-26). Without the story the last tenant's own is on. He gets the tidy
//! one: nm16_apt1b_bedroom_master_tidy, _lounge_kitchen_tidy, _parcels_tidied,
//! _bathroom_clean and so on, with nothing ransacked or moved out in it.
//!
//! The story comes first: an entry it switched on is never touched, and one it
//! switches off while ours stays off until he moves in here again. Kept with
//! the save (tag `estate`).

use crate::modaddr::Addr;
use crate::shop::{self, call, joaat};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// "Bayside Apartment" in the title's list.
const ESTATE: u32 = 0x33d5_374f;
/// property_apartment_bayside.
const PROPERTY: u32 = 0x3bbf_01dd;
const CASH: u32 = 0x7c40_7083;
const JASON: u32 = 0x072b_3ff4;

/// _GET_PERSISTENT_HASH_ACTIVE (hash, 1) -> bool.
const IS_ON: Addr = Addr(0x4c1_3ac0);
/// _SET_PERSISTENT_HASH_LIST_ACTIVE / _INACTIVE (hashes*, count, 1).
const SWITCH_ON: Addr = Addr(0x4c1_7750);
const SWITCH_OFF: Addr = Addr(0x4c1_77b0);
/// VI_GET_PLAYER_CHARACTER_HASH (0).
const PLAYER_CHARACTER: Addr = Addr(0x450_0a90);
const COUNT_WITH_ITEMID: Addr = Addr(0x3e8_a820);
const HAS_TAG: Addr = Addr(0x3cc_f7c0);

/// The flat's states: the tidy one, the last tenant's, then those of ransacking
/// and moving out. And a place in it.
const TIDY: u32 = 0x18c9_8709;
const TENANT: u32 = 0xc309_302b;
const OTHERS: [u32; 7] = [0x66a8_9e7e, 0x75a4_09f8, 0x33f3_5c83, 0x6f3b_8cb0, 0x7565_18c0, 0x3dc4_9a60, 0x09c1_c348];
const ROOMS: [f32; 3] = [-467.752, 1235.862, 8.13];
const INTERIOR_AT: Addr = Addr(0x3e8_5d40);
const IS_VALID: Addr = Addr(0x3e8_c660);
const LAYER_ON: Addr = Addr(0x3e9_3510);
const LAYER_BARRED: Addr = Addr(0x3e9_3570);
const LAYER_ALLOW: Addr = Addr(0x3e9_3680);
const ACTIVATE: Addr = Addr(0x3e8_2440);
const DEACTIVATE: Addr = Addr(0x3e9_3140);
/// _CONDITION_ACTIVATE (block*: the mark, then zeros for one that is not
/// saved), its opposite (the mark): as the title's own routine 17ca1d94:063a6d.
const MARK_ON: Addr = Addr(0x3cc_f5a0);
const MARK_OFF: Addr = Addr(0x3cc_f6a0);
/// The award the story gives with the apartment (step C403E1BD), and the call
/// that gives it: {class, reason, 0, award, an empty list}.
const AWARD: u32 = 0xbb89_1b76;
const GRANT: Addr = Addr(0x3e8_9b20);
const AWARD_IS: Addr = Addr(0x3e8_de50);
const HAS_AWARD: Addr = Addr(0x3e8_9700);
const REQUEST_CLASS: u64 = 0xc2c5_7075_9322_ba5b;
const REASON: u32 = 0x43b7_248b;
/// The story's things that are nobody's own.
const SHARED: u32 = 0xc000_0002;

/// We gave the mark since the game started.
static MARKED: AtomicBool = AtomicBool::new(false);
static TIDIED: AtomicBool = AtomicBool::new(false);

/// "He lives in the apartment", while he is near it.
///
/// # Safety
/// As `call`, on the script thread.
unsafe fn mark(image: usize, on: bool) {
    if !on && !MARKED.load(Ordering::Relaxed) || [MARK_ON, MARK_OFF].iter().any(|a| image + *a == 0) {
        return;
    }
    let tag = joaat(b"FlowSafehouseApartment");
    // SAFETY: by contract; the block is ours and larger than the call reads.
    unsafe {
        let has = || call(image + HAS_TAG, &[u64::from(tag)])[0] & 0xff != 0;
        if on && !has() {
            let block = shop::cells(8);
            block[0] = u64::from(tag);
            call(image + MARK_ON, &[block.as_ptr() as u64]);
            if !has() {
                // As the story's steps give theirs.
                block[0] = u64::from(tag) | 10 << 32;
                block[1] = u64::from(joaat(b"flow"));
                call(image + MARK_ON, &[block.as_ptr() as u64]);
            }
            MARKED.store(true, Ordering::Relaxed);
            tracing::info!("estate: the mark FlowSafehouseApartment given: {}", has());
        } else if !on {
            call(image + MARK_OFF, &[u64::from(tag)]);
            MARKED.store(false, Ordering::Relaxed);
            tracing::info!("estate: the mark FlowSafehouseApartment taken: {}", !has());
        }
    }
}

/// The rooms tidy, or as they were.
///
/// # Safety
/// As `call`, on the script thread.
unsafe fn tidy(image: usize, tidy: bool) {
    if !tidy && !TIDIED.load(Ordering::Relaxed) {
        return;
    }
    // SAFETY: by contract; the calls and their order are the story's own.
    unsafe {
        if [INTERIOR_AT, IS_VALID, LAYER_ON, LAYER_BARRED, LAYER_ALLOW, ACTIVATE, DEACTIVATE].iter().any(|a| image + *a == 0) {
            return;
        }
        let place = [u64::from(ROOMS[0].to_bits()) | u64::from(ROOMS[1].to_bits()) << 32, u64::from(ROOMS[2].to_bits())];
        let interior = u64::from(call(image + INTERIOR_AT, &place)[0] as u32);
        if interior == 0 || call(image + IS_VALID, &[interior])[0] & 0xff == 0 {
            return;
        }
        let on = |h: u32| call(image + LAYER_ON, &[interior, u64::from(h)])[0] & 0xff != 0;
        let (want, not) = if tidy { (TIDY, TENANT) } else { (TENANT, TIDY) };
        let off: Vec<u32> = OTHERS.into_iter().chain([not]).filter(|h| on(*h)).collect();
        if on(want) && off.is_empty() {
            TIDIED.store(tidy, Ordering::Relaxed);
            return;
        }
        for h in &off {
            call(image + DEACTIVATE, &[interior, u64::from(*h), 1]);
        }
        if call(image + LAYER_BARRED, &[interior, u64::from(want)])[0] & 0xff != 0 {
            call(image + LAYER_ALLOW, &[interior, u64::from(want)]);
        }
        if !on(want) {
            call(image + ACTIVATE, &[interior, u64::from(want), 0, 1]);
        }
        tracing::info!("estate: Bayside Apartment {}: {want:08x} on {}, {off:08x?} off", if tidy { "tidied" } else { "as it was" }, on(want));
        TIDIED.store(tidy, Ordering::Relaxed);
    }
}

/// Asks for a home's property as the story gives it, by its award.
///
/// # Safety
/// As `call`, on the script thread.
unsafe fn award(image: usize, inventory: u32, which: u32) -> u64 {
    // SAFETY: by contract; cells of our own, as the add request's (shop.rs).
    unsafe {
        if [GRANT, AWARD_IS, HAS_AWARD].iter().any(|a| image + *a == 0) {
            return 0;
        }
        let is = call(image + AWARD_IS, &[u64::from(which), 0])[0] & 0xff != 0;
        let had = call(image + HAS_AWARD, &[u64::from(inventory), u64::from(which)])[0] & 0xff != 0;
        tracing::info!("estate: award {which:08x}: known to the game {is}, had by {inventory:#x} {had}");
        if !is {
            return 0;
        }
        let class = shop::cells(4);
        class[2] = REQUEST_CLASS;
        let s = shop::cells(8);
        s[0] = class.as_ptr() as u64;
        s[1] = u64::from(REASON);
        s[2] = u64::from(which) << 32;
        s[3] = shop::array(0, 12, &[]) as u64;
        call(image + GRANT, &[u64::from(inventory), s.as_ptr() as u64])[0] & 0xffff_ffff
    }
}

/// The Y Hotel, the same way.
#[path = "shophotel.rs"]
pub(crate) mod hotel;

const TRIES: u32 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Mark {
    /// We switched the entry on.
    ours: bool,
    /// We gave the property.
    gave: bool,
    /// The story took it back while it was ours.
    left: bool,
    /// We switched it on past chapter 3: the story had been done with it, so
    /// it is ours to take back.
    late: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Look {
    lives: bool,
    away: bool,
    on: bool,
    held: bool,
    /// Something of his is in the property (a car, cash).
    full: bool,
    /// From chapter 3 on: the story itself may live here.
    story: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Rest,
    On,
    Give,
    Off,
    Take,
    Left,
    Forget,
}

/// `seen`: it was on, by us, since this save was loaded.
fn next(m: Mark, l: Look, seen: bool) -> Act {
    if !l.lives {
        return match m {
            Mark { ours: false, gave: false, left: false, .. } => Act::Rest,
            _ if l.story && !m.late || m.left => Act::Forget,
            _ if !l.away => Act::Rest,
            Mark { ours: true, .. } if l.on => Act::Off,
            Mark { gave: true, .. } if l.held && !l.full => Act::Take,
            _ => Act::Forget,
        };
    }
    if m.left {
        Act::Rest
    } else if !l.on {
        if m.ours && seen { Act::Left } else { Act::On }
    } else if m.ours && !l.held {
        Act::Give
    } else {
        Act::Rest
    }
}

struct Run {
    mark: Mark,
    seen: bool,
    on_tries: u32,
    give_tries: u32,
    take_tries: u32,
    wait: u32,
    request: u64,
    said: Option<(bool, bool)>,
}
impl Run {
    const fn new(mark: Mark) -> Run {
        Run { mark, seen: false, on_tries: 0, give_tries: 0, take_tries: 0, wait: 0, request: 0, said: None }
    }
}
static RUN: Mutex<Run> = Mutex::new(Run::new(Mark { ours: false, gave: false, left: false, late: false }));

static HOME: AtomicBool = AtomicBool::new(false);

/// Whether the game has the apartment as his home: it marks it on the map
/// itself then, and the mod's own icon would be a second one.
pub(crate) fn on_the_map() -> bool {
    HOME.load(Ordering::Relaxed)
}

pub(crate) fn save_lines() -> Vec<String> {
    let m = RUN.lock().unwrap_or_else(|e| e.into_inner()).mark;
    lines_of(m, ESTATE)
}

fn lines_of(m: Mark, estate: u32) -> Vec<String> {
    if m == Mark::default() {
        return Vec::new();
    }
    vec![format!("estate {estate:08x} {} {} {}{}", u8::from(m.ours), u8::from(m.gave), u8::from(m.left), if m.late { " late" } else { "" })]
}

fn read(lines: &[String], estate: u32) -> Mark {
    let key = format!("{estate:08x}");
    crate::modsave::tagged(lines, "estate")
        .find(|w| w.len() >= 4 && w[0] == key)
        .map_or(Mark::default(), |w| Mark { ours: w[1] == "1", gave: w[2] == "1", left: w[3] == "1", late: w.get(4) == Some(&"late") })
}

pub(crate) fn restore(lines: &[String]) {
    HOME.store(false, Ordering::Relaxed);
    *RUN.lock().unwrap_or_else(|e| e.into_inner()) = Run::new(read(lines, ESTATE));
}

/// Every few seconds, with the save read.
///
/// # Safety
/// As `call`, on the script thread.
pub(crate) unsafe fn tick(image: usize, inventory: u32, lives: bool, far: f32) {
    let (away, near) = (far > 40.0, far < if MARKED.load(Ordering::Relaxed) { 500.0 } else { 400.0 });
    // SAFETY: by contract, throughout.
    unsafe {
        if [PLAYER_CHARACTER, HAS_TAG].iter().any(|a| image + *a == 0) {
            return;
        }
        // Lucia's things are never touched.
        if call(image + PLAYER_CHARACTER, &[0])[0] as u32 != JASON {
            return;
        }
        let mut r = RUN.lock().unwrap_or_else(|e| e.into_inner());
        let reached = |tag: &[u8]| call(image + HAS_TAG, &[u64::from(joaat(tag))])[0] & 0xff != 0;
        // (Not the "...Complete" ones: Chapter 1 Forever answers yes for those.)
        let past = reached(b"FlowChapter4") || reached(b"FlowChapter5");
        let story = past || reached(b"FlowChapter3");
        let held = call(image + COUNT_WITH_ITEMID, &[u64::from(inventory), u64::from(PROPERTY), 0])[0] as i64 > 0;
        crate::shopentry::trailer_from_before(held && !r.mark.gave);
        // (Not while he is there after moving out, nor over the story's own.)
        let his = lives && !r.mark.left && (r.mark.ours || !story);
        mark(image, his && near);
        if his {
            tidy(image, true);
        } else if !lives && away && !story {
            tidy(image, false);
        }
        // (The look does not hang on these.)
        if [IS_ON, SWITCH_ON, SWITCH_OFF].iter().any(|a| image + *a == 0) {
            return;
        }
        let is_on = || call(image + IS_ON, &[u64::from(ESTATE), 1])[0] & 0xff != 0;
        let on = is_on();
        if HOME.swap(on && held, Ordering::Relaxed) != (on && held) {
            tracing::info!("estate: the icon of Bayside Apartment is {}", if on && held { "the game's; ours is left out" } else { "ours" });
        }
        if !lives && r.mark == Mark::default() {
            return;
        }
        if r.said != Some((on, held)) {
            r.said = Some((on, held));
            tracing::info!("estate: Bayside Apartment: entry on {on}, property his {held}, he lives there {lives}, {:?}", r.mark);
        }
        if r.mark.ours && on {
            r.seen = true;
        }
        // A request takes a moment to show.
        if r.wait > 0 {
            r.wait -= 1;
            return;
        }
        let mine = if held { shop::children(image, inventory, shop::properties()).into_iter().find(|c| c.id == PROPERTY) } else { None };
        let full = mine.is_some_and(|p| holds(image, inventory, p.guid, 3));
        let hashes: &'static [u32; 2] = &[ESTATE, 0];
        match next(r.mark, Look { lives, away, on, held, full, story }, r.seen) {
            Act::Rest => {}
            Act::On if r.on_tries < TRIES => {
                r.on_tries += 1;
                call(image + SWITCH_ON, &[hashes.as_ptr() as u64, 1, 1]);
                let took = is_on();
                tracing::info!("estate: Bayside Apartment switched on, try {}: {took}", r.on_tries);
                if took {
                    r.mark.ours = true;
                    r.mark.late = past;
                    r.seen = true;
                }
            }
            Act::Give if r.give_tries < TRIES => {
                if r.request != 0 {
                    tracing::info!("estate: the last request ended {:?}", shop::request_state(image, inventory, r.request));
                }
                let how = r.give_tries;
                r.give_tries += 1;
                r.mark.gave = true;
                r.request = match how {
                    0 => award(image, inventory, AWARD),
                    1 => award(image, SHARED, AWARD),
                    _ => shop::give_property(image, inventory, PROPERTY, 0),
                };
                r.wait = 2;
                tracing::info!("estate: property {PROPERTY:08x} asked for, way {how}: request {:#x}", r.request);
            }
            Act::Off => {
                call(image + SWITCH_OFF, &[hashes.as_ptr() as u64, 1, 1]);
                tracing::info!("estate: he moved out: Bayside Apartment switched off: {}", !is_on());
                r.mark.ours = false;
                r.mark.late &= r.mark.gave;
                r.seen = false;
            }
            Act::Take => {
                if let Some(p) = mine.filter(|_| r.take_tries < TRIES) {
                    r.take_tries += 1;
                    r.wait = 2;
                    call(image + shop::REMOVE_REQUEST, &[u64::from(inventory), shop::remove_struct(p.id, p.guid, p.count.max(1), 0x2580_f5bb) as u64]);
                    tracing::info!("estate: he moved out: property taken back, try {}", r.take_tries);
                } else {
                    r.mark = Mark::default();
                }
            }
            Act::Left => {
                tracing::info!("estate: the story moved him out of Bayside Apartment: left alone");
                r.mark = Mark { left: true, ..Mark::default() };
            }
            Act::Forget => {
                tracing::info!("estate: Bayside Apartment let go of ({:?}, full {full}, chapter 3 {story})", r.mark);
                *r = Run::new(Mark::default());
            }
            Act::On | Act::Give => {}
        }
    }
}

/// Whether a car or cash is under `guid`.
unsafe fn holds(image: usize, inventory: u32, guid: [u32; 4], depth: usize) -> bool {
    // SAFETY: by contract (tick).
    unsafe {
        shop::children(image, inventory, guid).into_iter().any(|c| {
            shop::VEHICLE_SLOTS.contains(&c.slot) || c.id == CASH && c.count > 0 || depth > 0 && holds(image, inventory, c.guid, depth - 1)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVES: Look = Look { lives: true, away: false, on: false, held: false, full: false, story: false };
    const OURS: Mark = Mark { ours: true, gave: true, left: false, late: false };

    #[test]
    fn moves_in_in_two_steps_and_then_rests() {
        assert_eq!(next(Mark::default(), LIVES, false), Act::On);
        let on = Look { on: true, ..LIVES };
        assert_eq!(next(Mark { ours: true, ..Mark::default() }, on, true), Act::Give);
        assert_eq!(next(OURS, Look { held: true, ..on }, true), Act::Rest);
    }

    #[test]
    fn the_storys_own_home_is_never_touched() {
        let on = Look { on: true, held: true, story: true, ..LIVES };
        assert_eq!(next(Mark::default(), on, false), Act::Rest);
        assert_eq!(next(Mark::default(), Look { held: false, ..on }, false), Act::Rest);
        assert_eq!(next(Mark::default(), Look { lives: false, away: true, ..on }, false), Act::Rest);
        // Ours first, then his lease ends in chapter 3: it stays.
        assert_eq!(next(OURS, Look { lives: false, away: true, ..on }, true), Act::Forget);
        // The story moves him out: not switched on again.
        assert_eq!(next(OURS, LIVES, true), Act::Left);
        assert_eq!(next(Mark { left: true, ..Mark::default() }, LIVES, false), Act::Rest);
    }

    /// Chapter 5: the story gave the flat, and took it back; he rents it here.
    #[test]
    fn rented_after_the_story_is_done_with_it_and_given_back() {
        let late = Look { story: true, ..LIVES };
        assert_eq!(next(Mark::default(), late, false), Act::On);
        let ours = Mark { late: true, ..OURS };
        assert_eq!(next(Mark { gave: false, ..ours }, Look { on: true, ..late }, true), Act::Give);
        let gone = Look { lives: false, away: true, on: true, held: true, ..late };
        assert_eq!(next(ours, gone, true), Act::Off);
        assert_eq!(next(Mark { ours: false, ..ours }, Look { on: false, ..gone }, false), Act::Take);
        assert_eq!(read(&lines_of(ours, ESTATE), ESTATE), ours);
        // A property the story left with him is not taken.
        assert_eq!(next(Mark { ours: false, gave: false, ..ours }, Look { on: false, ..gone }, false), Act::Rest);
    }

    #[test]
    fn moving_out_takes_both_back_but_never_his_things() {
        let gone = Look { lives: false, away: true, on: true, held: true, ..LIVES };
        assert_eq!(next(OURS, Look { away: false, ..gone }, true), Act::Rest);
        assert_eq!(next(OURS, gone, true), Act::Off);
        let off = Mark { ours: false, ..OURS };
        assert_eq!(next(off, Look { on: false, ..gone }, false), Act::Take);
        assert_eq!(next(off, Look { on: false, full: true, ..gone }, false), Act::Forget);
        assert_eq!(next(off, Look { on: false, held: false, ..gone }, false), Act::Forget);
        assert_eq!(next(Mark::default(), gone, false), Act::Rest);
    }

    /// One that is not on the list is refused in the game (dev176 to 178: nothing here ran).
    #[test]
    fn every_call_is_on_the_resolvers_list() {
        for a in [IS_ON, SWITCH_ON, SWITCH_OFF, PLAYER_CHARACTER, COUNT_WITH_ITEMID, HAS_TAG, INTERIOR_AT, IS_VALID, LAYER_ON, LAYER_BARRED, LAYER_ALLOW, ACTIVATE, DEACTIVATE, MARK_ON, MARK_OFF, GRANT, AWARD_IS, HAS_AWARD] {
            assert!(modsig::table::ENTRIES.iter().any(|e| e.legacy as usize == a.0), "{:#x}", a.0);
        }
    }

    #[test]
    fn the_states_of_the_flat_are_nine() {
        let all: std::collections::BTreeSet<u32> = OTHERS.into_iter().chain([TIDY, TENANT]).collect();
        assert_eq!(all.len(), 9);
        // The snacks in the cupboard are no state of it.
        assert!(!all.contains(&joaat(b"set_snack_cupboard")));
    }

    #[test]
    fn kept_with_the_save() {
        for m in [Mark::default(), OURS, Mark { left: true, ..Mark::default() }] {
            assert_eq!(read(&lines_of(m, ESTATE), ESTATE), m);
        }
        assert_eq!(read(&["estate 12345678 1 1 0".into(), "estate".into()], ESTATE), Mark::default());
    }
}
