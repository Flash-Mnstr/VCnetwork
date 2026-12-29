//! The suite in the Y Hotel as the game's own safehouse.
//!
//! In Chapter 4 the story lets him live there: it switches the home's entry on
//! (step FABA87F4), its award gives the property property_hotel_y, and the mark
//! FlowSafehouseHotel says that he lives there (587239C3). In "Sunset" it takes
//! the three away again (8FE75B55); in saves made before and after, these are
//! what differs for the home (2026-12-28). Its unlock stays.
//!
//! While he rents the suite here (it is not sold), the mod gives the same three, as for
//! Bayside (shopestate.rs), and takes them back when he moves out. Then the
//! game's own way up, bed, wardrobe and shower are to work: no line of ours.

use super::*;

/// The game's own icon at its front ("Y Hotel").
pub(crate) const LOBBY: [f32; 3] = [1960.50, 1571.36, 5.48];
/// Metres from there. (The suite is 52 m from it, by a save made in it.)
pub(crate) const AWAY: f32 = 120.0;
const NEAR: f32 = 400.0;
const FAR: f32 = 500.0;

/// "Y Hotel" in the title's list.
const ESTATE: u32 = 0x2390_1020;
const PROPERTY: u32 = joaat(b"property_hotel_y");
const AWARD: u32 = 0x78d9_c80f;
const LIVES: u32 = joaat(b"FlowSafehouseHotel");

/// We gave the mark since the game started.
static MARKED: AtomicBool = AtomicBool::new(false);
static OFFERED: AtomicBool = AtomicBool::new(false);
static GAVE: AtomicBool = AtomicBool::new(false);
static HOME: AtomicBool = AtomicBool::new(false);
static RUN: Mutex<Run> = Mutex::new(Run::new(Mark { ours: false, gave: false, left: false, late: false }));

/// WHEN IT IS FOR RENT, decided here only: once the story has moved him on to
/// its next home, in Chapter 5 and after the end. (Chapter 1 Forever answers yes
/// for the "...Complete" ones: it is known by FlowChapter1.)
fn for_rent(reached: impl Fn(&[u8]) -> bool) -> bool {
    !reached(b"FlowChapter1") && (reached(b"FlowChapter5") || reached(b"FlowChapter5Complete"))
}

/// Listed in the app: for rent, or his.
pub(crate) fn offered() -> bool {
    cfg!(test) || OFFERED.load(Ordering::Relaxed)
}

/// Whether the property among his things came from us (the Vice Seven Condo is
/// sold as the same one).
pub(crate) fn gave() -> bool {
    GAVE.load(Ordering::Relaxed)
}

/// Whether the game marks it on the map itself.
pub(crate) fn on_the_map() -> bool {
    HOME.load(Ordering::Relaxed)
}

pub(crate) fn save_lines() -> Vec<String> {
    lines_of(RUN.lock().unwrap_or_else(|e| e.into_inner()).mark, ESTATE)
}

pub(crate) fn restore(lines: &[String]) {
    let mark = read(lines, ESTATE);
    OFFERED.store(false, Ordering::Relaxed);
    HOME.store(false, Ordering::Relaxed);
    GAVE.store(mark.gave, Ordering::Relaxed);
    *RUN.lock().unwrap_or_else(|e| e.into_inner()) = Run::new(mark);
}

/// "He lives in the hotel", while he is near it.
///
/// # Safety
/// As `call`, on the script thread.
unsafe fn mark(image: usize, on: bool) {
    if !on && !MARKED.load(Ordering::Relaxed) || [MARK_ON, MARK_OFF].iter().any(|a| image + *a == 0) {
        return;
    }
    // SAFETY: by contract; the block is ours and larger than the call reads.
    unsafe {
        let has = || call(image + HAS_TAG, &[u64::from(LIVES)])[0] & 0xff != 0;
        if on && !has() {
            let block = shop::cells(8);
            block[0] = u64::from(LIVES);
            call(image + MARK_ON, &[block.as_ptr() as u64]);
            if !has() {
                // As the story's steps give theirs.
                block[0] = u64::from(LIVES) | 10 << 32;
                block[1] = u64::from(joaat(b"flow"));
                call(image + MARK_ON, &[block.as_ptr() as u64]);
            }
            MARKED.store(true, Ordering::Relaxed);
            tracing::info!("hotel: the mark FlowSafehouseHotel given: {}", has());
        } else if !on {
            call(image + MARK_OFF, &[u64::from(LIVES)]);
            MARKED.store(false, Ordering::Relaxed);
            tracing::info!("hotel: the mark FlowSafehouseHotel taken: {}", !has());
        }
    }
}

/// Every few seconds, with the save read; `far` from the lobby.
///
/// # Safety
/// As `call`, on the script thread.
pub(crate) unsafe fn tick(image: usize, inventory: u32, lives: bool, far: f32) {
    // SAFETY: by contract, throughout.
    unsafe {
        if [PLAYER_CHARACTER, HAS_TAG, IS_ON, SWITCH_ON, SWITCH_OFF].iter().any(|a| image + *a == 0) {
            return;
        }
        // Lucia's things are never touched.
        if call(image + PLAYER_CHARACTER, &[0])[0] as u32 != JASON {
            return;
        }
        let mut r = RUN.lock().unwrap_or_else(|e| e.into_inner());
        let is_on = || call(image + IS_ON, &[u64::from(ESTATE), 1])[0] & 0xff != 0;
        let on = is_on();
        let held = call(image + COUNT_WITH_ITEMID, &[u64::from(inventory), u64::from(PROPERTY), 0])[0] as i64 > 0;
        let reached = |tag: &[u8]| call(image + HAS_TAG, &[u64::from(joaat(tag))])[0] & 0xff != 0;
        // (On and not by us: the story's own home, not ours to let.)
        let offered = lives || for_rent(reached) && !(on && !r.mark.ours);
        if OFFERED.swap(offered, Ordering::Relaxed) != offered {
            tracing::info!("hotel: listed in the app: {offered}");
        }
        // (The game marks it only once the property is his too, as at Bayside:
        // until then ours stays. The request can wait while the map is open.)
        HOME.store(on && held, Ordering::Relaxed);
        mark(image, lives && !r.mark.left && far < if MARKED.load(Ordering::Relaxed) { FAR } else { NEAR });
        if !lives && r.mark == Mark::default() {
            return;
        }
        if r.said != Some((on, held)) {
            r.said = Some((on, held));
            tracing::info!("hotel: entry on {on}, property his {held}, he lives there {lives}, {:?}", r.mark);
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
        // (Never the story's: it is done with the place when this is his.)
        match next(r.mark, Look { lives, away: far > AWAY, on, held, full, story: false }, r.seen) {
            Act::Rest => {}
            Act::On if r.on_tries < TRIES => {
                r.on_tries += 1;
                call(image + SWITCH_ON, &[hashes.as_ptr() as u64, 1, 1]);
                let took = is_on();
                tracing::info!("hotel: home entry switched on, try {}: {took}", r.on_tries);
                if took {
                    r.mark.ours = true;
                    r.mark.late = true;
                    r.seen = true;
                }
            }
            Act::Give if r.give_tries < TRIES => {
                if r.request != 0 {
                    tracing::info!("hotel: the last request ended {:?}", shop::request_state(image, inventory, r.request));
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
                tracing::info!("hotel: property asked for, way {how}: request {:#x}", r.request);
            }
            Act::Off => {
                call(image + SWITCH_OFF, &[hashes.as_ptr() as u64, 1, 1]);
                tracing::info!("hotel: he moved out: home entry switched off: {}", !is_on());
                r.mark.ours = false;
                r.seen = false;
            }
            Act::Take => {
                if let Some(p) = mine.filter(|_| r.take_tries < TRIES) {
                    r.take_tries += 1;
                    r.wait = 2;
                    call(image + shop::REMOVE_REQUEST, &[u64::from(inventory), shop::remove_struct(p.id, p.guid, p.count.max(1), 0x2580_f5bb) as u64]);
                    tracing::info!("hotel: he moved out: property taken back, try {}", r.take_tries);
                } else {
                    r.mark = Mark::default();
                }
            }
            Act::Left => {
                tracing::info!("hotel: the game moved him out: left alone");
                r.mark = Mark { left: true, ..Mark::default() };
            }
            Act::Forget => {
                tracing::info!("hotel: let go of ({:?}, full {full})", r.mark);
                *r = Run::new(Mark::default());
            }
            Act::On | Act::Give => {}
        }
        GAVE.store(r.mark.gave, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_the_ones_in_the_saves() {
        assert_eq!((PROPERTY, LIVES), (0x5c9c_70e7, 0x0a60_b3b1));
        assert_eq!(PROPERTY, crate::shopentry::VICE_SEVEN_CONDO);
    }

    #[test]
    fn it_is_for_rent_once_the_story_is_done_with_it() {
        let at = |marks: &[&str]| for_rent(|t| marks.iter().any(|m| m.as_bytes() == t));
        assert!(!at(&[]) && !at(&["FlowChapter3Complete", "FlowChapter4"]));
        // Between Sunset and the tower.
        assert!(!at(&["FlowChapter4Complete"]));
        assert!(at(&["FlowChapter4Complete", "FlowChapter5"]) && at(&["FlowChapter5Complete"]));
        // Chapter 1 Forever.
        assert!(!at(&["FlowChapter1", "FlowChapter4Complete", "FlowChapter5Complete"]));
    }

    #[test]
    fn its_line_is_not_the_apartments() {
        let mark = Mark { ours: true, gave: true, left: false, late: true };
        let lines = lines_of(mark, ESTATE);
        assert_eq!((read(&lines, ESTATE), read(&lines, super::super::ESTATE)), (mark, Mark::default()));
    }
}
