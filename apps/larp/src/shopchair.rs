//! The lawn chair before La Casita (the owner, 2026-12-28, with a picture: "add
//! a static lawn chair you can sit in here make sure its sittable", "facing 45
//! degrees to the left to the sidewalk"). It stands where he stood; he sits by
//! the player's own scenario for a chair (the owner, 2026-12-29: "use the
//! vanilla mechanic for chair"), put on the seat. NEVER make a scenario point
//! on it and delete it: the game hung in that at every load (dev268 to dev271,
//! black screen). Nothing of it is kept with the save.

use super::casita::{Size, lets_go, put, size_of};
use super::{call, gymmotion::{BONE_INDEX, BONE_POSITION}, managed_points, place, ray, site_props_of, unplace};
use crate::modaddr::Addr;
use crate::shop::joaat;
use crate::shopprompt::{self, Source};
use std::sync::Mutex;

type Pos = [f32; 3];

pub(super) const SITE: u32 = 0x4341_4348;
/// Where he stood in his picture (his log, 23:50:37 UTC); the ground is felt
/// for from there.
const AT: Pos = [-2874.52, -3334.62, 7.43];
const GROUND: f32 = 6.43;
/// Where who sits there looks, in degrees (0 north, 90 west): the sidewalk is
/// to the west, half a right angle to the left of it.
const LOOKS: f32 = 135.0;
const SHOWN: f32 = 45.0;
/// Not made on top of him; and the prompt is from so near.
const CLEAR: f32 = 1.3;
const NEAR: f32 = 2.4;

/// White plastic lawn chairs, one with arms (so wide at least) first; then the
/// folding and the camping ones.
const MODELS: [&str; 11] = [
    "prop_am_chair_plastic_01a",
    "prop_am_chair_plastic_02a",
    "prop_am_chair_plastic_03a",
    "prop_am_chair_plastic_04a",
    "prop_am_chair_plastic_05a",
    "prop_am_chair_plastic_06a",
    "prop_am_chair_plastic_07a",
    "prop_am_chair_plastic_08a",
    "prop_am_chair_fold_01a",
    "prop_am_chair_camping_01a",
    "prop_am_chair_camping_02a",
];
const ARMS: f32 = 0.55;

const GET_HEADING: Addr = Addr(0x3c0_9ed0);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
const SCENARIO_AT: Addr = Addr(0x44c_8540);
const USING_SCENARIO: Addr = Addr(0x445_fc30);
/// TASK_USE_SCENARIO_POINT (ped, point, 0, -1, true, false, 0, false, -1.0,
/// false, false), as shoprooms.rs's tests of the story's bed.
const USE_POINT: Addr = Addr(0x44c_8b70);
const POINTS_OF: Addr = Addr(0x445_ee50);
const POINT_THERE: Addr = Addr(0x446_1ef0);
const POINT_AT: Addr = Addr(0x446_1e80);
const POINT_HEADING: Addr = Addr(0x445_efb0);
const POINT_TYPE: Addr = Addr(0x445_f260);
const POINT_TYPE_USED: Addr = Addr(0x445_f1e0);
const INTERACTION_TARGET: Addr = Addr(0x450_1370);
/// The player's own way to sit on a chair, then the people's: on a plastic
/// armchair, on a chair (names by ViceMenu's list).
const SITS: [u32; 3] = [joaat(b"dps_sit_chair"), joaat(b"sit_armchairplastic"), joaat(b"sit_chair")];
const PELVIS: [u32; 3] = [joaat(b"skel_pelvis"), joaat(b"skel_pelvis1"), joaat(b"ph_pelvis")];
/// His pelvis is so far over the seat when he sits on it.
const OVER_SEAT: f32 = 0.10;

/// How he is asked to sit: by the chair's point; put on the seat at once, by
/// each of the three.
const WAYS: usize = 1 + SITS.len();
/// The title's own prompt is waited for so long before ours shows.
const OFFERS_MS: u64 = 700;
const BEGINS_MS: u64 = 4_500;
const SETTLED_MS: u64 = 4_000;
const HINT_MS: u64 = 7_000;

#[derive(Clone, Copy)]
struct Sit {
    way: usize,
    asked: u64,
    /// Since when he sits.
    held: Option<u64>,
    /// His height was looked at (and put right once).
    checked: bool,
    at: Pos,
}

#[derive(Clone, Copy)]
struct Chair {
    model: &'static str,
    size: Size,
    ground: f32,
    /// The seat, over the ground.
    seat: f32,
}

struct State {
    next: u64,
    since: Option<u64>,
    chair: Option<Chair>,
    /// The chair's own turn, over where it looks. (A chair's front is to -y in
    /// the title's props, as the radio's.)
    turn: f32,
    turned: bool,
    /// The prop looked at, since when, and its point.
    seen: Option<([u64; 2], u64)>,
    point: Option<[u64; 2]>,
    /// Since when he is near it; the title's own prompt was seen here.
    came: Option<u64>,
    own: bool,
    /// Sits by the title's prompt, since when.
    his: Option<u64>,
    read: bool,
    sit: Option<Sit>,
    said: Option<(&'static str, u64)>,
}

impl State {
    const fn new() -> State {
        State { next: 0, since: None, chair: None, turn: 180.0, turned: false, seen: None, point: None, came: None, own: false, his: None, read: false, sit: None, said: None }
    }
}

static STATE: Mutex<State> = Mutex::new(State::new());

/// Where the line hangs.
pub(crate) fn sign() -> Option<Pos> {
    let c = STATE.try_lock().ok()?.chair?;
    Some([AT[0], AT[1], c.ground + 0.75])
}

/// The first with arms, else the first there is.
fn choose(sizes: &[(&'static str, Size)]) -> Option<(&'static str, Size)> {
    sizes.iter().find(|m| m.1.s[0] >= ARMS && m.1.s[1] >= 0.45 && (0.65..1.2).contains(&m.1.s[2])).or(sizes.first()).copied()
}

/// How far the chair is to be turned so that a point that looks to `has`
/// looks to `LOOKS`: by right angles, 0 if it is about right.
fn put_right(has: f32) -> f32 {
    let off = (LOOKS - has + 180.0).rem_euclid(360.0) - 180.0;
    (off / 90.0).round() * 90.0
}

/// How far `at` is to move so that a pelvis at `pelvis` is on the seat; none if
/// it is near enough, or so far off that something else is wrong.
fn moved(pelvis: Pos, seat: Pos) -> Option<Pos> {
    let d = [seat[0] - pelvis[0], seat[1] - pelvis[1], seat[2] + OVER_SEAT - pelvis[2]];
    let flat = d[0].hypot(d[1]);
    if flat > 0.8 || d[2].abs() > 0.8 || (flat < 0.22 && d[2].abs() < 0.11) {
        return None;
    }
    Some(if flat < 0.22 { [0.0, 0.0, d[2]] } else { d })
}

/// The chair's own places to sit.
///
/// # Safety
/// As `call`; the entity is there.
pub(super) unsafe fn points(image: usize, e: [u64; 2]) -> Vec<([u64; 2], Pos, f32, u32)> {
    // SAFETY: by contract; the out block is ours and large.
    unsafe {
        let mut arr = [0u64; 32];
        let n = call(image + POINTS_OF, &[e[0], e[1], arr.as_mut_ptr() as u64])[0] as i32;
        if n <= 0 {
            return vec![];
        }
        let mut all: Vec<[u64; 2]> = (0..8).map(|i| [arr[2 * i], arr[2 * i + 1]]).collect();
        if arr[0] > 0x1_0000 && arr[0] >> 47 == 0 {
            all.extend(managed_points(arr[0] as usize));
        }
        all.into_iter()
            .filter(|p| *p != [0; 2] && call(image + POINT_THERE, &[p[0], p[1]])[0] & 0xff != 0)
            .map(|p| {
                let at = unplace(&call(image + POINT_AT, &[p[0], p[1], 0])[..2]);
                let h = f32::from_bits(call(image + POINT_HEADING, &[p[0], p[1], 0])[0] as u32);
                (p, at, h, call(image + POINT_TYPE, &[p[0], p[1]])[0] as u32)
            })
            .collect()
    }
}

/// # Safety
/// As `call`.
unsafe fn sits(image: usize, me: [u64; 2], s: &State, sit: &Sit) {
    // SAFETY: by contract.
    unsafe {
        if let (0, Some(p)) = (sit.way, s.point) {
            call(image + USE_POINT, &[me[0], me[1], p[0], p[1], 0, u64::from(u32::MAX), 1, 0, 0, 0, u64::from((-1.0f32).to_bits()), 0, 0]);
            return;
        }
        let q = place(sit.at);
        let kind = SITS[sit.way.saturating_sub(1).min(SITS.len() - 1)];
        // (0, 1: as at the bed, where it works; he did not sit with 1 first.)
        call(image + SCENARIO_AT, &[me[0], me[1], u64::from(kind), q[0], q[1], u64::from(LOOKS.to_radians().to_bits()), u64::from(u32::MAX), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
    }
}

fn away(s: &mut State) {
    if s.chair.is_some() || s.since.is_some() {
        super::set_site(SITE, AT, 0.0);
        shopprompt::offer(Source::Chair, None);
        *s = State::new();
    }
}

/// # Safety
/// As `shop::call`; on the hook's script thread.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    if now < s.next || !crate::modsave::ready() {
        return;
    }
    s.next = now + 100;
    // SAFETY: by contract, throughout.
    unsafe {
        let me = call(original, &[]);
        let me = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let off = (pos[0] - AT[0]).hypot(pos[1] - AT[1]);
        if !super::trap::owned() || off.is_nan() || off > SHOWN {
            away(s);
            return;
        }
        let Some(c) = s.chair else {
            find(image, s, off, now);
            return;
        };
        super::set_site(SITE, AT, SHOWN + 5.0);
        super::set_site_extras(SITE, vec![put(c.model, c.size, [AT[0], AT[1], c.ground], LOOKS + s.turn)]);
        let Some(e) = site_props_of(SITE).first().map(|p| p.1) else {
            (s.seen, s.read, s.point) = (None, false, None);
            return;
        };
        look(image, s, &c, e, now);
        sitting(image, me, s, &c, pos, off, now);
    }
}

/// The ground there, and which chair the game has.
///
/// # Safety
/// As `call`.
unsafe fn find(image: usize, s: &mut State, off: f32, now: u64) {
    let since = *s.since.get_or_insert(now);
    if off < CLEAR {
        return;
    }
    // SAFETY: by contract. (1: the map only.)
    let ground = unsafe { ray(image, [AT[0], AT[1], AT[2] + 0.6], [AT[0], AT[1], AT[2] - 2.0], 1) }.map(|h| h.1[2]).filter(|z| (z - GROUND).abs() < 0.6);
    if ground.is_none() && now < since + 4_000 {
        return;
    }
    // SAFETY: by contract.
    let sizes: Vec<_> = MODELS.iter().filter_map(|m| Some((*m, unsafe { size_of(image, m) }?))).collect();
    let Some((model, size)) = choose(&sizes) else {
        if now > since + 6_000 {
            tracing::warn!("lawn chair: the game has none of the chairs");
            s.next = now + 60_000;
        }
        return;
    };
    let all: Vec<String> = sizes.iter().map(|m| format!("{} {:.2?}", m.0.trim_start_matches("prop_am_chair_"), m.1.s)).collect();
    tracing::info!("lawn chair: {model} on the ground at {ground:.2?}; all: {}", all.join(", "));
    s.chair = Some(Chair { model, size, ground: ground.unwrap_or(GROUND), seat: 0.43 });
}

/// Once the chair is made: its seat's height, its points and where they look.
///
/// # Safety
/// As `call`; `e` is there.
unsafe fn look(image: usize, s: &mut State, c: &Chair, e: [u64; 2], now: u64) {
    let since = match s.seen {
        Some((x, t)) if x == e => t,
        _ => {
            (s.seen, s.read, s.point) = (Some((e, now)), false, None);
            now
        }
    };
    if s.read || now < since + 700 {
        return;
    }
    s.read = true;
    // SAFETY: by contract. (17: the map and objects.)
    let (seat, all) = unsafe { (ray(image, [AT[0], AT[1], c.ground + 0.62], [AT[0], AT[1], c.ground + 0.1], 17).map(|h| h.1[2] - c.ground), points(image, e)) };
    if let (Some(h), Some(c)) = (seat.filter(|h| (0.25..0.6).contains(h)), s.chair.as_mut()) {
        c.seat = h;
    }
    tracing::info!("lawn chair: made, its seat {seat:.2?} m up, {} places of its own", all.len());
    for (p, at, h, kind) in &all {
        tracing::info!("lawn chair: place [{:x}, {:x}] type {kind:#010x} at {at:.2?} looks to {h:.2}", p[0], p[1]);
    }
    let near = |p: &Pos| (p[0] - AT[0]).hypot(p[1] - AT[1]);
    let Some((p, _, h, _)) = all.into_iter().filter(|p| near(&p.1) < 1.0).min_by(|a, b| near(&a.1).total_cmp(&near(&b.1))) else {
        return;
    };
    // (Radians, as every heading of the title's natives here.)
    if h.is_finite() && h.abs() <= std::f32::consts::TAU + 0.01 && !s.turned {
        let by = put_right(h.to_degrees());
        s.turned = true;
        if by != 0.0 {
            tracing::info!("lawn chair: it looks to {:.0}, turned by {by:.0}", h.to_degrees());
            s.turn += by;
            return;
        }
    }
    s.point = Some(p);
}

/// Where his pelvis is, and how far he is to move.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn lies(image: usize, me: [u64; 2], seat: Pos) -> (Option<Pos>, Option<Pos>) {
    // SAFETY: by contract.
    let at = unsafe {
        let bone = PELVIS.iter().map(|b| call(image + BONE_INDEX, &[me[0], me[1], u64::from(*b)])[0] as i32).find(|i| *i > 0);
        bone.map(|i| unplace(&call(image + BONE_POSITION, &[me[0], me[1], i as u64])))
    };
    (at, at.filter(|p| p.iter().all(|v| v.is_finite())).and_then(|p| moved(p, seat)))
}

/// His press, how he gets down, and up again.
///
/// # Safety
/// As `call`.
unsafe fn sitting(image: usize, me: [u64; 2], s: &mut State, c: &Chair, pos: Pos, off: f32, now: u64) {
    let pressed = shopprompt::pressed(Source::Chair);
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, args: &[u64]| call(image + native, args)[0] & 0xff != 0;
        let well = !yes(DEAD_OR_DYING, &[me[0], me[1], 1]) && !yes(IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]);
        let using = yes(USING_SCENARIO, &[me[0], me[1], 0]);
        let near = off < NEAR && (pos[2] - c.ground - 1.0).abs() < 0.9;
        let seat = [AT[0], AT[1], c.ground + c.seat];
        // (With a buyer beside him the button is for the sale.)
        let buyer = super::alley::beside().is_some();
        // The title's own prompt at it: ours keeps out of its way.
        s.came = (near && !using && s.sit.is_none()).then(|| s.came.unwrap_or(now));
        let mut target = [0u64; 2];
        let aimed = s.came.is_some() && call(image + INTERACTION_TARGET, &[0, target.as_mut_ptr() as u64, 0, 1])[0] & 0xff != 0 && s.seen.is_some_and(|x| x.0 == target);
        let (n, kind, with) = if s.came.is_some() { super::game_prompts_shown(image) } else { (0, 0, 0) };
        let theirs = s.came.is_some() && s.point.is_some() && (aimed || n > 0);
        if theirs && !s.own {
            tracing::info!("lawn chair: the game has its own prompt here (aimed at it {aimed}, {n} actions, the first of type {kind}, with {with:#x})");
            s.own = true;
        }
        let waits = s.came.is_some_and(|t| now < t + OFFERS_MS);
        // He sat down by it: where he sits, for the log and the next time.
        s.his = (near && using && s.sit.is_none()).then(|| s.his.unwrap_or(now));
        if s.his.is_some_and(|t| now >= t + SETTLED_MS && now < t + SETTLED_MS + 100) {
            let (at, by) = lies(image, me, seat);
            tracing::info!("lawn chair: he sits by the game's own prompt, type {:#010x}, pelvis {at:.2?}, off by {by:.2?}", call(image + POINT_TYPE_USED, &[me[0], me[1]])[0] as u32);
        }
        if pressed && near && well && !using && !buyer && s.sit.is_none() && !theirs {
            let way = usize::from(s.point.is_none());
            let sit = Sit { way, asked: now, held: None, checked: false, at: seat };
            tracing::info!("lawn chair: he sits down, {off:.2} m off, way {way}");
            sits(image, me, s, &sit);
            (s.sit, s.said) = (Some(sit), None);
        }
        if let Some(mut sit) = s.sit {
            let mut on = true;
            if using && sit.held.is_none() {
                let h = f32::from_bits(call(image + GET_HEADING, &[me[0], me[1]])[0] as u32);
                tracing::info!("lawn chair: he is down after {} ms (way {}), at {pos:.2?} heading {h:.2}", now - sit.asked, sit.way);
                (sit.held, s.said) = (Some(now), Some(("Press B to stand up.", now + HINT_MS)));
            }
            if crate::shopprompt::b_stops() || !well || off > 2.5 {
                tracing::info!("lawn chair: he gets up (well {well}, {off:.2} m off)");
                if well {
                    lets_go(image, me);
                }
                (on, s.said) = (false, None);
            } else if let Some(t) = sit.held {
                if !using && now > t + 1_500 {
                    tracing::info!("lawn chair: he is up again by himself after {} ms", now - t);
                    (on, s.said) = (false, None);
                } else if using && !sit.checked && now >= t + SETTLED_MS {
                    sit.checked = true;
                    let (at, by) = lies(image, me, seat);
                    tracing::info!("lawn chair: his pelvis is at {at:.2?}, the seat at {seat:.2?}: to move by {by:.2?}");
                    // (By a place of the chair's own he is right as he is.)
                    if let Some(d) = by.filter(|_| sit.way > 0) {
                        for k in 0..3 {
                            sit.at[k] += d[k];
                        }
                        sit.way = sit.way.max(1);
                        sits(image, me, s, &sit);
                    }
                }
            } else if now >= sit.asked + BEGINS_MS {
                if sit.way + 1 < WAYS {
                    sit.way += 1;
                    sit.asked = now;
                    tracing::warn!("lawn chair: he did not sit, trying way {}", sit.way);
                    sits(image, me, s, &sit);
                } else {
                    tracing::warn!("lawn chair: none of the ways to sit works");
                    lets_go(image, me);
                    (on, s.said) = (false, Some(("You can't sit here right now.", now + 4_000)));
                }
            }
            s.sit = on.then_some(sit);
        }
        s.said = s.said.filter(|x| now < x.1);
        let text = s.said.map(|x| x.0).or_else(|| (s.sit.is_none() && near && well && !using && !buyer && !theirs && !waits).then_some("Hold Y   Sit down"));
        shopprompt::offer(Source::Chair, text.map(|t| (off, t.to_owned())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_own_way_to_sit_goes_first() {
        // ("dps sit chair", "sit armchairplastic", "sit chair" in the game's list.)
        assert_eq!(SITS[..2], [0xc148_78ed, 0x84bd_61f5]);
    }

    #[test]
    fn a_chair_with_arms_goes_first() {
        let size = |w: f32| Size { lo: [-w / 2.0, -0.3, 0.0], s: [w, 0.6, 0.85] };
        assert_eq!(choose(&[("a", size(0.45)), ("b", size(0.6)), ("c", size(0.7))]).map(|c| c.0), Some("b"));
        assert_eq!(choose(&[("a", size(0.45)), ("b", size(0.5))]).map(|c| c.0), Some("a"));
        assert!(choose(&[]).is_none());
    }

    #[test]
    fn it_is_turned_till_its_place_looks_to_the_sidewalk() {
        assert_eq!([135.0, 150.0, -45.0, 315.0, 45.0, 225.0, -225.0].map(put_right).map(f32::abs), [0.0, 0.0, 180.0, 180.0, 90.0, 90.0, 0.0]);
        assert_eq!(((45.0 + put_right(45.0)) as i32, (225.0 + put_right(225.0)) as i32), (135, 135));
    }

    #[test]
    fn he_is_put_on_the_seat_once() {
        let seat = [0.0, 0.0, 6.86];
        assert_eq!(moved([0.1, 0.1, 6.95], seat), None);
        // Floating by a seat's height, sunk into it, stood on it by mistake.
        assert!((moved([0.1, 0.0, 7.4], seat).unwrap()[2] + 0.44).abs() < 1e-3 && moved([0.1, 0.0, 7.4], seat).unwrap()[0] == 0.0);
        assert!(moved([0.0, 0.0, 6.5], seat).unwrap()[2] > 0.4);
        assert_eq!(moved([0.0, 0.0, 7.9], seat), None);
        assert!(moved([0.5, 0.0, 6.96], seat).unwrap()[0] < -0.49);
    }
}
