//! The computer at the Waning Sands house (the owner, 2026-12-30: "have this
//! chair face the computer and be able to sit and log into the computer with a
//! little small circle", then "a prompt that says log into computer jason
//! animation sits with chair facing right way then login instead of two
//! different prompts"). The chair is the house's own: it is looked for by the
//! desk, turned to the desk as he presses, he sits by a scenario, and once he
//! is down `login_opened` is called. NEVER make a scenario point on it and
//! delete it (shopchair.rs: black screen). Nothing of it is kept with the save.

use super::casita::lets_go;
use super::chair::{lies, points};
use super::{call, mm3, place, ray, unplace};
use crate::modaddr::Addr;
use crate::shop::joaat;
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop as menu;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

type Pos = [f32; 3];

/// Where he stood at the desk (read in game, 19:03:42 UTC), and the floor.
const DESK: Pos = [2.18, 3514.31, 3.69];
const FLOOR: f32 = 2.69;
/// Where who sits there looks if the things on the desk don't tell: he looked
/// to 196 there, and the house's walls are at 5, 95, 185, 275 (the garage's way
/// out is 95). A GUESS until seen in game.
const LOOKS: f32 = 185.0;
const SHOWN: f32 = 12.0;
/// The chair is within so far of that spot.
const REACH: f32 = 2.2;
/// The line is from so near the chair or the spot.
const NEAR: f32 = 2.4;

/// The game's office and desk chairs (names from the public list).
const CHAIRS: [&str; 17] = [
    "prop_am_chair_office_01a",
    "prop_am_chair_office_01b",
    "prop_am_chair_office_02a",
    "prop_am_chair_office_02b",
    "prop_am_chair_office_03a",
    "prop_am_chair_office_04a",
    "prop_am_chair_office_05a",
    "prop_am_chair_office_06a",
    "prop_am_chair_office_07a",
    "prop_am_chair_office_08a",
    "prop_am_chair_office_09a",
    "prop_am_chair_office_10a",
    "prop_am_chair_office_11a",
    "prop_am_chair_office_sn42_01a",
    "prop_am_chair_office_sn42_01b",
    "prop_am_chair_leather_01a",
    "prop_am_chair_leather_02a",
];
/// What stands on a desk before who sits at it.
const ON_DESK: [&str; 8] = [
    "prop_am_monitor_lcd_01a",
    "prop_am_monitor_lcd_01d",
    "prop_am_monitor_lcd_01g",
    "prop_am_pc_keyboard_01a",
    "prop_am_laptop_01a",
    "prop_am_laptop_01b",
    "prop_am_laptop_02a",
    "prop_am_laptop_02b",
];
static CHAIR_KEYS: LazyLock<Vec<u64>> = LazyLock::new(|| CHAIRS.iter().map(|n| mm3(n)).collect());
static DESK_KEYS: LazyLock<HashSet<u64>> = LazyLock::new(|| ON_DESK.iter().map(|n| mm3(n)).collect());

// (All of them already in use elsewhere here, with the same arguments.)
const GET_HEADING: Addr = Addr(0x3c0_9ed0);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const EXISTS: Addr = Addr(0x3c0_7510);
const SET_HEADING: Addr = Addr(0x3c1_3b80);
const FREEZE: Addr = Addr(0x3c0_8a00);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
const SCENARIO_AT: Addr = Addr(0x44c_8540);
const USING_SCENARIO: Addr = Addr(0x445_fc30);
const USE_POINT: Addr = Addr(0x44c_8b70);
const SET_COLLISION: Addr = Addr(0x3c1_34d0);

/// The ways to sit after the chair's own place: the scenario, its flag for a
/// seat (the title's scripts give 1 with it, 0 for the next), and whether he is
/// put on the seat at once (else he goes there and sits down). The owner on
/// dev315: "sitting works and animation of getting up works but getting in the
/// chair its jarring": sit_officechair_atdesk_computer never began, 4 s each
/// way, then he was put on the seat. So that one is out, and the one that
/// works is asked to be walked to first.
const WAYS: [(u32, bool, bool); 4] = [
    (joaat(b"sit_officechair_attable"), true, false),
    (joaat(b"sit_officechair_attable"), false, false),
    (joaat(b"sit_officechair_attable"), false, true),
    (joaat(b"dps_sit_chair_attable"), false, true),
];
/// The first of them that puts him there at once: in the dark.
const AT_ONCE: usize = 3;
/// The way the last sitting went, so the next one doesn't wait for the others.
/// (Walked to, he never sat in any test: 13 s of standing there. So the first
/// is the dark one.)
static WORKED: AtomicUsize = AtomicUsize::new(AT_ONCE);
/// The seat over the chair's foot if it can't be felt.
const SEAT: f32 = 0.48;

const TURN_MS: u64 = 500;
const BEGINS_MS: u64 = 2_500;
/// So long if he is on his way there.
const WALKS_MS: u64 = 13_000;
/// He counts as down after so long whatever his pelvis says.
const DOWN_MS: u64 = 5_000;
const WALKED_DOWN_MS: u64 = 9_000;
const HINT_MS: u64 = 7_000;
/// Looking for the chair: so often, so many times quickly, then seldom.
const LOOK_MS: u64 = 1_500;
const LOOK_SELDOM_MS: u64 = 15_000;
const QUICK_LOOKS: u32 = 5;

#[derive(Clone, Copy)]
struct Chair {
    e: [u64; 2],
    at: Pos,
    /// Its front, from its own +y, in degrees to the left.
    front: f32,
    seat: f32,
    /// Where it is to look, in degrees.
    looks: f32,
}

#[derive(Clone, Copy)]
enum Act {
    Idle,
    Turning { from: f32, to: f32, since: u64 },
    Sitting(Sit),
}

#[derive(Clone, Copy)]
struct Sit {
    /// 0 is the chair's own place, then WAYS.
    way: usize,
    asked: u64,
    held: Option<u64>,
    /// He was put right on the seat once.
    righted: bool,
    opened: bool,
    at: Pos,
    /// Where he was when asked.
    from: Pos,
    /// The screen goes dark since then, and he is put on the seat in it.
    dark: Option<u64>,
}

impl Sit {
    fn by(way: usize, at: Pos, from: Pos, now: u64) -> Sit {
        Sit { way, asked: now, held: None, righted: false, opened: false, at, from, dark: (way >= AT_ONCE).then_some(now) }
    }
}

/// How long the way may take to begin: more if he is walking there.
fn patience(way: usize, moved: f32) -> u64 {
    if way < AT_ONCE && moved > 0.2 { WALKS_MS } else { BEGINS_MS }
}

struct State {
    next: u64,
    look: u64,
    looks: u32,
    chair: Option<Chair>,
    point: Option<[u64; 2]>,
    act: Act,
    sign: Option<Pos>,
    told_game: bool,
    said: Option<(&'static str, u64)>,
}

impl State {
    const fn new() -> State {
        State { next: 0, look: 0, looks: 0, chair: None, point: None, act: Act::Idle, sign: None, told_game: false, said: None }
    }
}

static STATE: Mutex<State> = Mutex::new(State::new());

/// Where the line hangs: over the desk's edge before the chair.
pub(crate) fn sign() -> Option<Pos> {
    STATE.try_lock().ok()?.sign
}

/// He sits at the computer: the login opens. The wallpaper is a file of its
/// own (catalog\\desktop\\wall.png, credit.txt), so it is easily another.
pub(super) fn login_opened() {
    let dir = crate::shopphone::pictures().join("desktop");
    let wall = Some(dir.join("wall.png")).filter(|p| p.is_file());
    let credit = std::fs::read_to_string(dir.join("credit.txt")).unwrap_or_default().trim().to_owned();
    let has = wall.is_some();
    let on = menu::desk::open(wall, credit);
    tracing::info!("desk: he is at the computer, the login opens ({on}, wallpaper {has})");
}

fn wrap(d: f32) -> f32 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

/// The way a heading in degrees looks (0 north, 90 west).
fn way(h: f32) -> [f32; 2] {
    [-h.to_radians().sin(), h.to_radians().cos()]
}

fn heading(v: [f32; 2]) -> f32 {
    (-v[0]).atan2(v[1]).to_degrees().rem_euclid(360.0)
}

fn flat(a: Pos, b: Pos) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Whether a thing of this size, its foot so high over the floor, may be a desk
/// chair: it stands on the floor, about as wide as deep, with a back.
fn like_a_chair(lo: Pos, hi: Pos, foot: f32) -> bool {
    let s = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    (0.45..=0.95).contains(&s[0]) && (0.45..=0.95).contains(&s[1]) && (0.8..=1.5).contains(&s[2]) && foot.abs() < 0.3
}

/// Of (known by name, like a chair, how far): a known one first, then the
/// nearest one that is like one.
fn choose(all: &[(bool, bool, f32)]) -> Option<usize> {
    (0..all.len()).filter(|&i| all[i].0 || all[i].1).min_by(|&a, &b| all[b].0.cmp(&all[a].0).then(all[a].2.total_cmp(&all[b].2)))
}

/// The chair's front from how high it is near its edges (+y, -x, -y, +x): away
/// from its back, which is well over the rest. None if none is.
fn front(high: [Option<f32>; 4]) -> Option<f32> {
    let h = high.map(|h| h.unwrap_or(0.0));
    let back = (0..4).max_by(|&a, &b| h[a].total_cmp(&h[b]))?;
    let next = (0..4).filter(|&i| i != back).map(|i| h[i]).fold(0.0, f32::max);
    (h[back] > 0.7 && h[back] > next + 0.12).then_some((back as f32 * 90.0 + 180.0).rem_euclid(360.0))
}

/// Which of the house's four ways goes from the chair to what is on the desk.
fn desk_side(chair: Pos, things: &[Pos]) -> f32 {
    let n = things.len() as f32;
    let mid = things.iter().fold([0.0; 2], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
    let to = [mid[0] - chair[0], mid[1] - chair[1]];
    if things.is_empty() || to[0].hypot(to[1]) < 0.3 {
        return LOOKS;
    }
    (LOOKS + (wrap(heading(to) - LOOKS) / 90.0).round() * 90.0).rem_euclid(360.0)
}

/// The turn so far, the short way round, slow at both ends.
fn turned(from: f32, to: f32, ms: u64) -> f32 {
    let t = (ms as f32 / TURN_MS as f32).clamp(0.0, 1.0);
    from + wrap(to - from) * t * t * (3.0 - 2.0 * t)
}

/// Whether a pelvis is on the seat.
fn seated(pelvis: Pos, seat: Pos) -> bool {
    flat(pelvis, seat) < 0.4 && (-0.25..0.35).contains(&(pelvis[2] - seat[2]))
}

/// A place of the chair's own, in the world (told from the chair if attached).
fn in_world(p: Pos, chair: Pos, h: f32) -> Pos {
    if flat(p, chair) < 3.0 {
        return p;
    }
    let (f, r) = (way(h), way(h - 90.0));
    [chair[0] + r[0] * p[0] + f[0] * p[1], chair[1] + r[1] * p[0] + f[1] * p[1], chair[2] + p[2]]
}

fn away(s: &mut State) {
    if s.chair.is_some() || s.looks > 0 {
        menu::desk::close();
        shopprompt::offer(Source::Desk, None);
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
    s.next = now + if s.chair.is_some() { 100 } else { 500 };
    // SAFETY: by contract, throughout.
    unsafe {
        let me = call(original, &[]);
        let me = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let off = flat(pos, DESK);
        if off.is_nan() || off > SHOWN || (pos[2] - DESK[2]).abs() > 3.0 {
            away(s);
            return;
        }
        match crate::shopentry::owned_if_free(crate::shopentry::WANING_SANDS) {
            Some(true) => {}
            Some(false) => return away(s),
            None => return,
        }
        let Some(mut c) = s.chair else {
            if now >= s.look {
                s.looks += 1;
                s.look = now + if s.looks < QUICK_LOOKS { LOOK_MS } else { LOOK_SELDOM_MS };
                find(image, s);
            }
            return;
        };
        if call(image + EXISTS, &[c.e[0], c.e[1]])[0] & 0xff == 0 {
            tracing::info!("desk: the chair is gone, looking for it again");
            away(s);
            return;
        }
        // (It has wheels.)
        c.at = unplace(&call(image + GET_COORDS, &[c.e[0], c.e[1], 1]));
        s.chair = Some(c);
        let w = way(c.looks);
        s.sign = Some([c.at[0] + 0.55 * w[0], c.at[1] + 0.55 * w[1], FLOOR + 0.85]);
        step(image, me, s, &c, pos, now);
    }
}

/// The chair by the desk, its front, its seat and its own places to sit.
///
/// # Safety
/// As `call`.
unsafe fn find(image: usize, s: &mut State) {
    let all = super::objects_about(image, DESK, REACH);
    // SAFETY: by contract, throughout.
    unsafe {
        let mut seen: Vec<_> = Vec::new();
        for (entry, model, at, ahead) in all {
            if let Some((lo, hi)) = super::dims(image, model) {
                seen.push((entry, model, at, ahead, lo, hi));
            }
        }
        let known = |m: u64| CHAIR_KEYS.iter().position(|k| *k == m);
        let marks: Vec<_> = seen.iter().map(|o| (known(o.1).is_some(), like_a_chair(o.4, o.5, o.2[2] + o.4[2] - FLOOR), flat(o.2, DESK))).collect();
        let Some(i) = choose(&marks) else {
            if s.looks == QUICK_LOOKS {
                tracing::warn!("desk: no chair among {} things within {REACH} m", seen.len());
                for o in seen.iter().filter(|o| o.5[2] - o.4[2] > 0.3).take(20) {
                    tracing::info!("desk: there: {:#018x} at {:.2?}, from {:.2?} to {:.2?}", o.1, o.2, o.4, o.5);
                }
            }
            return;
        };
        let (entry, model, at, ahead, lo, hi) = seen[i];
        let e = super::entity_handle(image, entry);
        if e == [0; 2] {
            return;
        }
        let h = heading(ahead);
        let (f, r) = (way(h), way(h - 90.0));
        let spot = |x: f32, y: f32| [at[0] + r[0] * x + f[0] * y, at[1] + r[1] * x + f[1] * y];
        // From over it down. (17: the map and objects.)
        let feel = |x: f32, y: f32| {
            let p = spot(x, y);
            ray(image, [p[0], p[1], at[2] + hi[2] + 0.1], [p[0], p[1], at[2] + 0.2], 17).map(|q| q.1[2] - at[2])
        };
        let high = [feel(0.0, hi[1] * 0.75), feel(lo[0] * 0.75, 0.0), feel(0.0, lo[1] * 0.75), feel(hi[0] * 0.75, 0.0)];
        let felt = front(high);
        let seat = feel(0.0, 0.0).filter(|z| (0.35..0.7).contains(z));
        let things: Vec<Pos> = seen.iter().filter(|o| DESK_KEYS.contains(&o.1)).map(|o| o.2).collect();
        let c = Chair { e, at, front: felt.unwrap_or(180.0), seat: seat.unwrap_or(SEAT), looks: desk_side(at, &things) };
        tracing::info!(
            "desk: chair {model:#018x} ({}) at {at:.2?}, heading {h:.0}, from {lo:.2?} to {hi:.2?}; high at its edges {high:.2?}, front {felt:.0?}, seat {seat:.2?}; {} things on the desk, it is to look to {:.0}",
            known(model).map_or("not a known name, by its size", |k| CHAIRS[k]),
            things.len(),
            c.looks
        );
        let own = points(image, e);
        for (p, at, h, kind) in &own {
            tracing::info!("desk: its own place [{:x}, {:x}] type {kind:#010x} at {at:.2?} looks to {h:.2}", p[0], p[1]);
        }
        s.point = own
            .into_iter()
            .map(|p| (p.0, flat(in_world(p.1, at, h), at)))
            .filter(|p| p.1 < 0.8)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|p| p.0);
        s.chair = Some(c);
    }
}

/// # Safety
/// As `call`.
unsafe fn sits(image: usize, me: [u64; 2], s: &State, c: &Chair, sit: &Sit) {
    let no_end = u64::from((-1.0f32).to_bits());
    // SAFETY: by contract; the arguments as shopchair.rs has them.
    unsafe {
        if let (0, Some(p)) = (sit.way, s.point) {
            call(image + USE_POINT, &[me[0], me[1], p[0], p[1], 0, u64::from(u32::MAX), 1, 0, 0, 0, no_end, 0, 0]);
            return;
        }
        let (kind, seat, at_once) = WAYS[sit.way.saturating_sub(1).min(WAYS.len() - 1)];
        let q = place(sit.at);
        call(image + SCENARIO_AT, &[me[0], me[1], u64::from(kind), q[0], q[1], u64::from(c.looks.to_radians().to_bits()), u64::from(u32::MAX), u64::from(seat), u64::from(at_once), 0, no_end, 0]);
    }
}

/// The press, the chair's turn, how he gets down, and up again.
///
/// # Safety
/// As `call`.
unsafe fn step(image: usize, me: [u64; 2], s: &mut State, c: &Chair, pos: Pos, now: u64) {
    let pressed = shopprompt::pressed(Source::Desk);
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, args: &[u64]| call(image + native, args)[0] & 0xff != 0;
        let well = !yes(DEAD_OR_DYING, &[me[0], me[1], 1]) && !yes(IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]);
        let using = yes(USING_SCENARIO, &[me[0], me[1], 0]);
        let off = flat(pos, c.at).min(flat(pos, DESK));
        let near = off < NEAR && (pos[2] - FLOOR - 1.0).abs() < 0.9;
        let seat = [c.at[0], c.at[1], c.at[2] + c.seat];
        // Off while he gets down: he goes round nothing and isn't pushed off it.
        let solid = |on: bool| call(image + SET_COLLISION, &[c.e[0], c.e[1], u64::from(on), 1, 0]);
        let turn_to = |h: f32| call(image + SET_HEADING, &[c.e[0], c.e[1], u64::from(wrap(h).to_radians().to_bits())]);
        match s.act {
            Act::Idle => {
                if near && !using && !s.told_game {
                    let (n, kind, with) = super::game_prompts_shown(image);
                    if n > 0 {
                        tracing::info!("desk: the game has {n} prompts of its own here, the first of type {kind}, with {with:#x}");
                        s.told_game = true;
                    }
                }
                if pressed && near && well && !using {
                    let from = f32::from_bits(call(image + GET_HEADING, &[c.e[0], c.e[1]])[0] as u32).to_degrees();
                    let to = c.looks - c.front;
                    tracing::info!("desk: pressed {off:.2} m off, the chair turns from {from:.0} to {to:.0}");
                    (s.act, s.said) = (Act::Turning { from, to, since: now }, None);
                    s.next = now;
                }
            }
            Act::Turning { from, to, since } => {
                s.next = now;
                if !well {
                    s.act = Act::Idle;
                } else {
                    turn_to(turned(from, to, now - since));
                    if now >= since + TURN_MS {
                        let is = f32::from_bits(call(image + GET_HEADING, &[c.e[0], c.e[1]])[0] as u32).to_degrees();
                        if wrap(is - to).abs() > 5.0 {
                            tracing::warn!("desk: the chair did not turn: it is at {is:.0}, not {to:.0}");
                        }
                        // It stays put while he gets down on it.
                        call(image + FREEZE, &[c.e[0], c.e[1], 1]);
                        solid(false);
                        let way = WORKED.load(Ordering::Relaxed).max(usize::from(s.point.is_none()));
                        let sit = Sit::by(way, seat, pos, now);
                        tracing::info!("desk: he sits down, way {way}, from {pos:.2?}");
                        if sit.dark.is_none() {
                            sits(image, me, s, c, &sit);
                        }
                        s.act = Act::Sitting(sit);
                    }
                }
            }
            Act::Sitting(mut sit) => {
                let mut on = true;
                let computer = menu::desk::is_open();
                if computer {
                    menu::desk::keep();
                    menu::desk::clock(crate::shopclock::raw_epoch(image));
                }
                if let Some(t) = sit.dark.filter(|_| well) {
                    if crate::shophome::door_dark(image, now, t) {
                        (sit.dark, sit.asked) = (None, now);
                        sits(image, me, s, c, &sit);
                    }
                } else if using && sit.held.is_none() {
                    tracing::info!("desk: the sitting began after {} ms (way {})", now - sit.asked, sit.way);
                    sit.held = Some(now);
                }
                if menu::desk::take_left() || shopprompt::b_stops() || !well || flat(pos, c.at) > 2.5 {
                    tracing::info!("desk: he gets up (well {well}, {:.2} m off)", flat(pos, c.at));
                    if well {
                        lets_go(image, me);
                    }
                    menu::desk::close();
                    (on, s.said) = (false, None);
                } else if let Some(t) = sit.held {
                    if !using && now > t + 1_500 {
                        tracing::info!("desk: he is up again by himself after {} ms", now - t);
                        menu::desk::close();
                        (on, s.said) = (false, None);
                    } else if using && !sit.opened {
                        let (at, by) = lies(image, me, seat);
                        let down = at.is_some_and(|p| seated(p, seat));
                        let walked = sit.way < AT_ONCE;
                        let late = now >= t + if walked { WALKED_DOWN_MS } else { DOWN_MS };
                        if late && !down {
                            tracing::warn!("desk: his pelvis is at {at:.2?}, the seat at {seat:.2?}: off by {by:.2?}");
                        }
                        match by.filter(|_| late && !down && !sit.righted) {
                            // (He is somewhere else: put there, in the dark.)
                            Some(_) if walked => sit = Sit::by(AT_ONCE, seat, pos, now),
                            Some(d) => {
                                for k in 0..3 {
                                    sit.at[k] += d[k];
                                }
                                // Put there at once, by the same scenario.
                                (sit.righted, sit.asked, sit.held) = (true, now, None);
                                sits(image, me, s, c, &sit);
                            }
                            None if down || late => {
                                tracing::info!("desk: he is down after {} ms (way {}), pelvis {at:.2?}, seat {seat:.2?}", now - sit.asked, sit.way);
                                sit.opened = true;
                                WORKED.store(sit.way, Ordering::Relaxed);
                                solid(true);
                                crate::shophome::door_light();
                                login_opened();
                            }
                            None => {}
                        }
                    } else if !computer && s.said.is_none() {
                        // (Closed without him: a call, a page that lapsed.)
                        s.said = Some(("Press B to stand up.", now + HINT_MS));
                    }
                } else if sit.dark.is_none() && now >= sit.asked + patience(sit.way, flat(pos, sit.from)) {
                    if sit.way < WAYS.len() {
                        tracing::warn!("desk: he did not sit by way {} in {} ms ({:.2} m from where he was), trying the next", sit.way, now - sit.asked, flat(pos, sit.from));
                        let was = sit.way;
                        // (He got there and did not sit: the same once more is no use.)
                let next = if was < AT_ONCE && flat(pos, sit.from) > 0.2 { AT_ONCE } else { was + 1 };
                sit = Sit::by(next, seat, pos, now);
                        // (Dark already.)
                        if was >= AT_ONCE {
                            sit.dark = None;
                        }
                        if sit.dark.is_none() {
                            sits(image, me, s, c, &sit);
                        }
                    } else {
                        tracing::warn!("desk: none of the ways to sit works");
                        lets_go(image, me);
                        (on, s.said) = (false, Some(("You can't use the computer right now.", now + 4_000)));
                    }
                }
                if on {
                    s.act = Act::Sitting(sit);
                } else {
                    solid(true);
                    crate::shophome::door_light();
                    call(image + FREEZE, &[c.e[0], c.e[1], 0]);
                    s.act = Act::Idle;
                }
            }
        }
        s.said = s.said.filter(|x| now < x.1);
        let idle = matches!(s.act, Act::Idle);
        let text = s.said.map(|x| x.0).or_else(|| (idle && near && well && !using).then_some("Hold Y   Log into computer"));
        shopprompt::offer(Source::Desk, text.map(|t| (off, t.to_owned())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_says_it_all_in_one_line() {
        assert_eq!(crate::shophud::short("Log into computer"), "Log into computer");
    }

    #[test]
    fn the_scenarios_are_the_games() {
        // (sit_officechair_attable, dps_sit_chair_attable in its scripts.)
        assert_eq!((WAYS[0].0, WAYS[3].0), (0xcedd_b381, 0xd2d9_032d));
    }

    #[test]
    fn he_walks_there_first_and_is_put_there_only_in_the_dark() {
        assert!(WAYS.iter().enumerate().all(|(i, w)| w.2 == (i + 1 >= AT_ONCE)));
        let at = |way| Sit::by(way, [0.0; 3], [0.0; 3], 7).dark;
        assert_eq!((at(0), at(1), at(2), at(3), at(4)), (None, None, None, Some(7), Some(7)));
        assert_eq!((patience(1, 0.0), patience(1, 0.5), patience(3, 0.5)), (BEGINS_MS, WALKS_MS, BEGINS_MS));
    }

    #[test]
    fn a_known_chair_goes_before_a_nearer_thing_like_one() {
        assert_eq!(choose(&[(false, true, 0.4), (true, false, 1.5), (true, true, 1.2)]), Some(2));
        assert_eq!(choose(&[(false, false, 0.1), (false, true, 1.4), (false, true, 0.9)]), Some(2));
        assert_eq!(choose(&[(false, false, 0.1)]), None);
        let on = |w: f32, d: f32, h: f32, foot: f32| like_a_chair([-w / 2.0, -d / 2.0, 0.0], [w / 2.0, d / 2.0, h], foot);
        assert!(on(0.68, 0.7, 1.2, 0.0));
        // A laptop, a side table, a sofa, a desk, a chair-sized thing on a shelf.
        assert!(!on(0.35, 0.3, 0.25, 0.75) && !on(0.6, 0.6, 0.6, 0.0) && !on(1.9, 0.9, 0.85, 0.0) && !on(1.6, 0.8, 0.75, 0.0) && !on(0.6, 0.6, 1.0, 0.9));
    }

    #[test]
    fn its_front_is_away_from_its_back() {
        // The back at +y, -x, -y, +x; the arms at the sides.
        assert_eq!(front([Some(1.2), Some(0.66), Some(0.48), Some(0.66)]), Some(180.0));
        assert_eq!(front([Some(0.66), Some(1.2), Some(0.66), None]), Some(270.0));
        assert_eq!(front([Some(0.48), Some(0.66), Some(1.2), Some(0.66)]), Some(0.0));
        assert_eq!(front([None, None, None, None]), None);
        assert_eq!(front([Some(1.2), Some(0.5), Some(1.2), Some(0.5)]), None);
        // Turned to `looks - front`, that front looks there.
        assert_eq!(wrap(185.0 - 270.0 + 270.0 - 185.0), 0.0);
    }

    #[test]
    fn it_looks_to_what_is_on_the_desk() {
        let c = [1.3, 3514.0, 2.69];
        let at = |h: f32, d: f32| [c[0] + way(h)[0] * d, c[1] + way(h)[1] * d, 3.5];
        assert_eq!(desk_side(c, &[]), LOOKS);
        assert_eq!(desk_side(c, &[at(170.0, 0.9), at(215.0, 1.0)]), 185.0);
        assert_eq!(desk_side(c, &[at(280.0, 0.9)]), 275.0);
        assert_eq!(desk_side(c, &[at(20.0, 0.9)]), 5.0);
        assert!((heading(way(196.0)) - 196.0).abs() < 1e-3);
    }

    #[test]
    fn it_turns_the_short_way_and_ends_right() {
        assert_eq!(turned(350.0, 10.0, 0), 350.0);
        assert!((turned(350.0, 10.0, TURN_MS) - 370.0).abs() < 1e-3);
        let mid = turned(350.0, 10.0, TURN_MS / 2);
        assert!((mid - 360.0).abs() < 0.1);
    }

    #[test]
    fn he_is_down_only_on_the_seat() {
        let seat = [1.3, 3514.0, 3.17];
        assert!(seated([1.35, 3514.1, 3.27], seat));
        assert!(!seated([1.35, 3514.1, 3.66], seat) && !seated([2.18, 3514.31, 3.27], seat));
    }

    #[test]
    fn a_place_told_from_the_chair_is_put_by_it() {
        let c = [1.3, 3514.0, 2.69];
        assert_eq!(in_world([1.4, 3514.1, 3.1], c, 40.0), [1.4, 3514.1, 3.1]);
        let p = in_world([0.0, 0.5, 0.4], c, 90.0);
        assert!((p[0] - 0.8).abs() < 1e-3 && (p[1] - 3514.0).abs() < 1e-3);
    }
}
