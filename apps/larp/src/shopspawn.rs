//! Where a load starts him (the owner, 2026-12-30: "change where jason spawns
//! depending on where he last slept", "last bed he slept in natural game spawn
//! point like jasons house"). The title has a list of start places all over
//! the map. For a load its script asks for one: the title makes a record of
//! each place and gives it to the script, which scores it and keeps the best
//! ITSELF [D: shared program 0x08d17348, func_6527b8 and func_6523fd]; what
//! the title answers at the end is thrown away (dev319 changed that: no use).
//! The houses of the map the mod sells have no such place, so he began a few
//! blocks away. While a load asks, just after a save with a night in one of
//! those beds was read, every place shown to the script is one at that bed:
//! whichever it keeps, the title starts him there by its own way, standing.
//! Only for a save made near that house; for any other the title's own places
//! are left as they are. He is NOT moved after the load (the owner had that taken out of the other
//! mod); only if he falls through the floor there is he put back on it, once.

use super::{call, place, unplace};
use crate::modaddr::Addr;
use crate::shop::joaat;
use larp_hle::modules::xgamesave;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::Instant;

/// Asks for a start place (record, ped, near, radius, kind, bool, bool, the
/// script's own judge or 0) [D: title+0x5c042e0].
const FOR_PED: Addr = Addr(0x5c0_42e0);
/// Makes the record of one place (record, place, ped, near) [D: +0x19126f0].
const RECORD: Addr = Addr(0x191_26f0);
/// Whether a volume of one of those types is within so far of a place
/// (place, radius, types) [D: title+0x1a20ea0]: the judge's one condition
/// that every way of asking has.
const VOLUMES: Addr = Addr(0x1a2_0ea0);
static FOR_PED_WAS: AtomicUsize = AtomicUsize::new(0);
static RECORD_WAS: AtomicUsize = AtomicUsize::new(0);
static VOLUMES_WAS: AtomicUsize = AtomicUsize::new(0);
/// The kinds of place asked for where he starts: a load's, an ordinary one,
/// and the one after the hospital. (7 is where his car or a friend is put:
/// the title looks for that near his own place, and is left to it.)
const STARTS: [u32; 3] = [0, 2, 14];
/// So long after a save was read its questions are the load's.
const LOAD_SECS: u64 = 120;
/// Once he has his place, it is asked for again only so soon after (later he
/// was knocked out).
const AGAIN_SECS: u64 = 20;
/// The load asks in up to five ways, each with fewer conditions; if the bed
/// was refused so often, the title's own places are shown again.
const REFUSED: u32 = 3;
/// A place of the title's: 0xe0 bytes [D: title+0x19126f0]. Its kinds are
/// bits; he comes in by the scene.
const SIZE: usize = 0xe0;
const KINDS: usize = 4;
const AT: usize = 0x30;
const TURN: usize = 0x40;
const SCENE: usize = 0x7c;
/// A place for two, which the judge wants if somebody is with him.
const FOR_TWO: u32 = 1 << 13;
/// He just stands there: one of the four the title itself takes for a place
/// without a scene.
const WAITS: &str = "scripted@respawns@player@general@rsp_stand@rsp_stand_wait";
/// Such places are on the floor; he is one metre over it.
const OVER: f32 = 1.0;
/// He is in a home's bed if within so far of the home's middle.
const HOME_REACH: f32 = 30.0;
/// So near the bed a save counts as made at the house, in metres.
const NEAR_M: f32 = 100.0;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Slept {
    key: u32,
    /// Where he stood by the bed, and his turn, as the title gives them.
    at: [f32; 4],
    /// The game's time as he woke.
    then: i64,
}
static SLEPT: Mutex<Option<Slept>> = Mutex::new(None);
/// The place at the bed, while the load asks.
static ASKS: AtomicBool = AtomicBool::new(false);
static PLACE: Mutex<[u32; SIZE / 4]> = Mutex::new([0; SIZE / 4]);
/// How many places were shown as the bed, and how often it was refused.
static SHOWN: AtomicU32 = AtomicU32::new(0);
static NO: AtomicU32 = AtomicU32::new(0);
/// When a place by the bed was taken or refused last.
static ANSWERED: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
/// Where the load was told to start him, until he was seen there.
static SEEN: AtomicBool = AtomicBool::new(false);
static WATCH: Mutex<Option<([f32; 4], Instant)>> = Mutex::new(None);

fn slept_now() -> std::sync::MutexGuard<'static, Option<Slept>> {
    SLEPT.lock().unwrap_or_else(|e| e.into_inner())
}

/// He slept in a bed of the mod's, `at` where he stood by it.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn slept(image: usize, at: [f32; 4]) {
    let near = |key: &u32| {
        crate::shopentry::bed_home_at(*key).is_some_and(|c| (at[0] - c[0]).hypot(at[1] - c[1]) < HOME_REACH && (at[2] - c[2]).abs() < 12.0)
    };
    // (The houseboat floats: its floor isn't where it was.)
    let key = crate::shopentry::bed_homes().find(near);
    // SAFETY: by contract.
    let then = unsafe { crate::shopclock::raw_epoch(image) };
    let new = key.map(|key| Slept { key, at, then });
    tracing::info!("spawn: he slept at {new:?}: a load starts him there");
    *slept_now() = new;
}

fn line(s: &Slept) -> String {
    format!("slept {:08x} {:.3} {:.3} {:.3} {:.3} then {}", s.key, s.at[0], s.at[1], s.at[2], s.at[3], s.then)
}

fn read<'a>(lines: impl IntoIterator<Item = &'a String>) -> Option<Slept> {
    lines.into_iter().find_map(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        let ["slept", key, x, y, z, turn, "then", then] = w[..] else { return None };
        let f = |t: &str| t.parse::<f32>().ok().filter(|v| v.is_finite());
        let s = Slept { key: u32::from_str_radix(key, 16).ok()?, at: [f(x)?, f(y)?, f(z)?, f(turn)?], then: then.parse().ok()? };
        // (Never to a place that isn't in that home.)
        let c = crate::shopentry::bed_home_at(s.key)?;
        ((s.at[0] - c[0]).hypot(s.at[1] - c[1]) < HOME_REACH && (s.at[2] - c[2]).abs() < 12.0).then_some(s)
    })
}

/// Whether he slept somewhere else after `then`, by the title's own record
/// (which the mod's beds write too, at about the same time).
fn elsewhere(then: i64, last: Option<u32>) -> bool {
    last.is_some_and(|t| i64::from(t) > then + 3600)
}

pub(crate) fn save_lines() -> Vec<String> {
    let mut g = slept_now();
    // (Not by who owns it: just after a load the list of homes isn't there
    // yet, and the place was lost. A sold home is told by `forget`.)
    if let Some(s) = *g
        && elsewhere(s.then, crate::shoprested::times().map(|t| t.0))
    {
        tracing::info!("spawn: {:08x} is not where he last slept any more", s.key);
        *g = None;
    }
    g.iter().map(line).collect()
}

/// He sold it.
pub(crate) fn forget(key: u32) {
    let mut g = slept_now();
    if g.is_some_and(|s| s.key == key) {
        tracing::info!("spawn: {key:08x} is sold: the title's own places again");
        *g = None;
    }
}

pub(crate) fn restore(lines: &[String]) {
    let mut s = read(lines);
    // (0: the ready save of The World Is Yours, whose night there never was.)
    if let Some(s) = s.as_mut().filter(|s| s.then == 0) {
        s.then = crate::modsave::clock();
    }
    *slept_now() = s;
}

/// Where this load is to start him: only just after a save was read, by that
/// save's own file (the mod's state is taken over later).
fn start() -> Option<Slept> {
    let since = xgamesave::since_load()?;
    if since.as_secs() >= LOAD_SECS {
        return None;
    }
    // (What was answered before this load is of no matter to it.)
    let last = ANSWERED.lock().unwrap_or_else(|e| e.into_inner()).filter(|l| l.0.elapsed() < since);
    match last {
        Some((t, true)) if t.elapsed().as_secs() >= AGAIN_SECS => return None,
        Some((_, false)) => {}
        _ => NO.store(0, Ordering::Relaxed),
    }
    let (_, seen) = xgamesave::last_load();
    read(&crate::modsave::lines_of(&seen?))
}

/// Whether the save was made by the house he slept in last ("only puts me back
/// in the house i last slept in if i was near by ... if not near then put me in
/// the vanilla spots", the owner, 2026-12-31). `saved` is the place the title
/// looks near for a load.
fn by_the_house(s: &Slept, saved: [f32; 3]) -> bool {
    // (0: a new game of The World Is Yours starts by its bed, wherever its
    // save was made. A place that is none tells nothing.)
    let none = !saved.iter().all(|v| v.is_finite()) || saved[0].abs() + saved[1].abs() < 0.1;
    s.then == 0 || none || (s.at[0] - saved[0]).hypot(s.at[1] - saved[1]) < NEAR_M
}

/// A place of the title's own shape at that bed, for one kind of question.
fn place_at(s: &Slept, kind: u32) -> [u32; SIZE / 4] {
    let mut p = [0; SIZE / 4];
    p[KINDS / 4] = 1 << kind | FOR_TWO;
    p[AT / 4] = s.at[0].to_bits();
    p[AT / 4 + 1] = s.at[1].to_bits();
    p[AT / 4 + 2] = (s.at[2] - OVER).to_bits();
    p[TURN / 4] = s.at[3].to_bits();
    p[SCENE / 4] = joaat(WAITS.as_bytes());
    p
}

/// The title reads places by aligned moves.
#[repr(C, align(32))]
struct Aligned([u32; SIZE / 4]);

type ForPed = unsafe extern "win64" fn(usize, u64, usize, f32, u32, u32, u32, usize) -> u32;
type Record = unsafe extern "win64" fn(usize, usize, u64, usize) -> usize;
type Volumes = unsafe extern "win64" fn(usize, f32, usize) -> u32;

unsafe extern "win64" fn for_ped(out: usize, ped: u64, near: usize, radius: f32, kind: u32, a: u32, b: u32, judge: usize) -> u32 {
    // SAFETY: the title's own function, called as it was.
    unsafe {
        let was: ForPed = std::mem::transmute(FOR_PED_WAS.load(Ordering::Acquire));
        // (A place without a judge, or within a radius, is asked for others.)
        let bed = if judge != 0 && radius == 0.0 && STARTS.contains(&kind) { start() } else { None };
        let Some(s) = bed else { return was(out, ped, near, radius, kind, a, b, judge) };
        let saved = *(near as *const [f32; 3]);
        if !by_the_house(&s, saved) {
            tracing::info!("spawn: the load asks for a start place near {saved:.1?}, not near the bed of {:08x} at {:.1?}: the title's own", s.key, s.at);
            return was(out, ped, near, radius, kind, a, b, judge);
        }
        *PLACE.lock().unwrap_or_else(|e| e.into_inner()) = place_at(&s, kind);
        SHOWN.store(0, Ordering::Relaxed);
        ASKS.store(true, Ordering::Release);
        let found = was(out, ped, near, radius, kind, a, b, judge);
        ASKS.store(false, Ordering::Release);
        let shown = SHOWN.load(Ordering::Relaxed);
        *ANSWERED.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), found & 0xff != 0));
        if found & 0xff != 0 {
            tracing::info!("spawn: the load asks for a start place, kind {kind}: {shown} shown, all by the bed of {:08x} at {:.2?}: taken (asked near {saved:.1?})", s.key, s.at);
            *WATCH.lock().unwrap_or_else(|e| e.into_inner()) = Some((s.at, Instant::now()));
            SEEN.store(false, Ordering::Release);
            return found;
        }
        let no = NO.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::warn!("spawn: the load asks for a start place, kind {kind}: {shown} shown, all by the bed: refused, {no} times now");
        if no > REFUSED { was(out, ped, near, radius, kind, a, b, judge) } else { found }
    }
}

unsafe extern "win64" fn record(out: usize, of: usize, ped: u64, near: usize) -> usize {
    // SAFETY: as above; the place given instead has the title's own shape,
    // and it is only read.
    unsafe {
        let was: Record = std::mem::transmute(RECORD_WAS.load(Ordering::Acquire));
        if !ASKS.load(Ordering::Acquire) {
            return was(out, of, ped, near);
        }
        SHOWN.fetch_add(1, Ordering::Relaxed);
        let mut bed = Aligned(*PLACE.lock().unwrap_or_else(|e| e.into_inner()));
        // (Its name: the title's own, so that it isn't an empty one.)
        bed.0[0] = *(of as *const u32);
        was(out, bed.0.as_ptr() as usize, ped, near)
    }
}

unsafe extern "win64" fn volumes(at: usize, radius: f32, types: usize) -> u32 {
    // SAFETY: as above.
    unsafe {
        let was: Volumes = std::mem::transmute(VOLUMES_WAS.load(Ordering::Acquire));
        let has = was(at, radius, types);
        if has & 0xff != 0 && ASKS.load(Ordering::Acquire) {
            if SHOWN.load(Ordering::Relaxed) <= 1 {
                tracing::info!("spawn: the bed is in a volume the title starts nobody in: passed over");
            }
            return 0;
        }
        has
    }
}

/// # Safety
/// Once, as the shop's other hooks are placed.
pub(crate) unsafe fn install(image: usize) {
    // (The question last: without the other two it changes nothing.)
    for (at, hook, was) in [
        (image + RECORD, record as *const () as usize, &RECORD_WAS),
        (image + VOLUMES, volumes as *const () as usize, &VOLUMES_WAS),
        (image + FOR_PED, for_ped as *const () as usize, &FOR_PED_WAS),
    ] {
        // (An address this build of the game doesn't have reads as nothing.)
        if at == 0 {
            tracing::info!("spawn: this build of the game isn't known: its own start places stay");
            return;
        }
        // SAFETY: a whole function of this image; the hook has its shape.
        if let Err(e) = unsafe { larp_loader::detour_found(at, at + 0x30, hook, was) } {
            tracing::warn!("spawn: the start place is not watched: {e}");
            return;
        }
    }
}

/// After such a load: whether he stands there, and back up if he fell.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn tick(image: usize, handler: usize) {
    let mut g = WATCH.lock().unwrap_or_else(|e| e.into_inner());
    let Some((to, since)) = *g else { return };
    if !crate::modsave::ready() || since.elapsed().as_secs() < 3 {
        return;
    }
    // SAFETY: by contract.
    unsafe {
        let me = call(handler, &[]);
        if (me[0], me[1]) == (0, 0) {
            return;
        }
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        if !SEEN.swap(true, Ordering::AcqRel) {
            tracing::info!("spawn: after the load he is at {pos:.2?}");
        }
        let (aside, under) = ((pos[0] - to[0]).hypot(pos[1] - to[1]), to[2] - pos[2]);
        if aside < 8.0 && under > 3.0 {
            tracing::warn!("spawn: he fell through the floor by the bed ({under:.1} m under it): back on it");
            let q = place([to[0], to[1], to[2]]);
            call(image + SET_COORDS, &[me[0], me[1], q[0], q[1], 0, 0, 0, 0, 0]);
        } else if since.elapsed().as_secs() < 90 {
            return;
        } else {
            tracing::info!("spawn: 90 s on he is {aside:.1} m from the bed's spot");
        }
    }
    *g = None;
}

// (Both in use elsewhere here with the same arguments.)
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const SET_COORDS: Addr = Addr(0x3c1_3760);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_he_slept_is_kept_with_the_save() {
        let c = crate::shopentry::bed_home_at(crate::shopentry::WANING_SANDS).unwrap();
        let s = Slept { key: crate::shopentry::WANING_SANDS, at: [c[0] + 1.5, c[1] - 2.25, c[2], 1.625], then: 1_900_000_000 };
        assert_eq!(read(&[line(&s)]), Some(s));
        // Not in that home, not a home, cut short.
        assert_eq!(read(&[line(&Slept { at: [c[0] + 500.0, c[1], c[2], 0.0], ..s })]), None);
        assert_eq!(read(&[line(&Slept { key: 1, ..s })]), None);
        assert_eq!(read(&["slept 504d4809 1 2".to_owned()]), None);
    }

    #[test]
    fn donnies_trailer_counts_and_the_houseboat_does_not() {
        use crate::shopentry::{KEYS_TRAILER, RAUL_BOAT, bed_home_at, bed_homes};
        let bed = [-2677.40, -6052.80, 3.16, 0.0];
        let s = Slept { key: KEYS_TRAILER, at: bed, then: 1_900_000_000 };
        assert_eq!(read(&[line(&s)]), Some(s));
        // A new game of The World Is Yours.
        let new = read(&["slept 3bbf01dd -2679.320 -6052.010 4.090 1.344 then 0".to_owned()]).unwrap();
        assert_eq!((new.key, new.at, new.then), (KEYS_TRAILER, [-2679.32, -6052.01, 4.09, 1.344], 0));
        assert!(bed_home_at(RAUL_BOAT).is_none() && bed_homes().all(|k| bed_home_at(k).is_some()) && bed_homes().count() == 9);
    }

    #[test]
    fn only_a_save_made_near_the_house_starts_there() {
        let s = Slept { key: 1, at: [-10.2, 3512.0, 3.7, 0.0], then: 1_900_000_000 };
        assert!(by_the_house(&s, [-10.0, 3511.0, 3.7]) && by_the_house(&s, [60.0, 3480.0, 2.0]));
        assert!(!by_the_house(&s, [200.0, 3512.0, 3.7]) && !by_the_house(&s, [2000.0, 1600.0, 25.0]));
        assert!(by_the_house(&s, [0.0; 3]) && by_the_house(&Slept { then: 0, ..s }, [2000.0, 1600.0, 25.0]));
    }

    #[test]
    fn a_later_sleep_elsewhere_ends_it() {
        assert!(!elsewhere(1000, None));
        assert!(!elsewhere(1000, Some(1600)));
        assert!(elsewhere(1000, Some(9000)));
    }

    #[test]
    fn the_place_by_the_bed_has_the_titles_shape() {
        let s = Slept { key: 1, at: [-10.211, 3511.979, 3.709, 0.028], then: 0 };
        for kind in STARTS {
            let p = place_at(&s, kind);
            assert_eq!(p[1] & 1 << kind, 1 << kind);
            // The judge refuses the car's places (7); the others mean a car
            // or a place of a story (1, 6, 8, 9, 15).
            assert_eq!(p[1] & (1 << 1 | 1 << 6 | 1 << 7 | 1 << 8 | 1 << 9 | 1 << 15), 0);
            assert_eq!([12, 13, 16].map(|i| f32::from_bits(p[i])), [-10.211, 3511.979, 0.028]);
            assert!((f32::from_bits(p[14]) - 2.709).abs() < 1e-4);
            assert_eq!(p[0x7c / 4], 0x9921_2410);
            // No lists of other places (their counts and addresses).
            assert!([0x10, 0x58, 0x60, 0x68, 0x70, 0xb0, 0xc0].iter().all(|o| p[o / 4] == 0 && p[o / 4 + 1] == 0));
        }
        assert_eq!(std::mem::align_of::<Aligned>(), 32);
    }
}
