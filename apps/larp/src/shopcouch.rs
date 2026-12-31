//! The couch before the TV at the Waning Sands house (the owner, 2026-12-30:
//! "add a sit down prompt on the couch and see how the game switches tv look at
//! tv with lt and change channel", "when sitting it should be the only time
//! where you can change tv channel"). He sits by the scenario the title seats
//! Jason with before his own TV (dps_sit_sofa_watchtv); the left trigger, held,
//! looks at the TV, and only then the D-pad is the TV's (shoptv.rs). Jason's
//! own couch has the same ("add sit prompt where im tanding no sit prompt on
//! jasons couch"), on the very seat the title's scene puts him on. NEVER make
//! a scenario point on a seat and delete it (shopchair.rs: black screen).

use super::casita::lets_go;
use super::chair::{lies, points};
use super::tv::{self, Ask};
use super::{call, mm3, place, ray, unplace};
use crate::modaddr::Addr;
use crate::shop::joaat;
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop as menu;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

type Pos = [f32; 3];
type View = ([Pos; 4], Pos);

/// A couch to sit on: whose home it is in (none: Jason's own), where the owner
/// stood at it, the floor, and the seat. Each is measured once, never felt for
/// while he plays: a chair moved about by him turned the seat round (22:54 UTC).
#[derive(Clone, Copy)]
struct Couch {
    home: Option<u32>,
    spot: Pos,
    floor: f32,
    /// None: not measured yet, what stands there is only told in the log.
    seat: Option<Seat>,
}
const COUCHES: [Couch; 3] = [
    // Waning Sands: as it was felt in each of six loads before that one.
    Couch { home: Some(crate::shopentry::WANING_SANDS), spot: [-11.78, 3505.62, 3.72], floor: 2.69, seat: Some(Seat { at: [-11.65, 3506.17, 3.10], looks: 185.0 }) },
    // Jason's own (switchscenes: that very scenario at -2353.6616, -5527.428,
    // 6.401517, -1.572389 radians).
    Couch { home: None, spot: [-2353.07, -5527.48, 7.00], floor: 5.98, seat: Some(Seat { at: [-2353.6616, -5527.428, 6.4015], looks: 269.91 }) },
    // Donnie's trailer: a part of the trailer, no object, and no TV ("just make
    // a spot to sit": the owner stood before it, facing it).
    Couch { home: Some(crate::shopentry::KEYS_TRAILER), spot: [-2684.69, -6051.39, 4.10], floor: 3.06, seat: Some(Seat { at: [-2685.28, -6051.25, 3.48], looks: 257.0 }) },
];
const SHOWN: f32 = 12.0;
const NEAR: f32 = 2.4;
/// The TV is within so far of the couch.
const TV_REACH: f32 = 9.0;

const TVS: [&str; 20] = [
    "prop_am_tv_01a", "prop_am_tv_01b", "prop_am_tv_02a", "prop_am_tv_02b", "prop_am_tv_02c", "prop_am_tv_02d", "prop_am_tv_03a",
    "prop_am_tv_03b", "prop_am_tv_04a", "prop_am_tv_04b", "prop_am_tv_05a", "prop_am_tv_06a", "prop_am_tv_06b", "prop_am_tv_07a",
    "prop_am_tv_08a", "prop_am_tv_08b", "prop_am_tv_09a", "prop_am_tv_10a", "prop_am_tv_11a", "prop_am_tv_12a",
];
static TV_KEYS: LazyLock<Vec<u64>> = LazyLock::new(|| TVS.iter().map(|n| mm3(n)).collect());

// (All of them already in use elsewhere here, with the same arguments.)
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const EXISTS: Addr = Addr(0x3c0_7510);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
const SCENARIO_AT: Addr = Addr(0x44c_8540);
const USING_SCENARIO: Addr = Addr(0x445_fc30);
const USE_POINT: Addr = Addr(0x44c_8b70);

/// After the couch's own place: the scenario, its flag for a seat, and whether
/// he is put there at once (else he walks there and sits down).
const WAYS: [(u32, bool, bool); 5] = [
    (joaat(b"dps_sit_sofa_watchtv"), true, false),
    (joaat(b"dps_sit_sofa_watchtv"), false, false),
    (joaat(b"dps_sit_sofa_watchtv"), false, true),
    (joaat(b"dps_sit_sofa_middle"), false, true),
    (joaat(b"sit_chair"), false, true),
];
/// The first of them that puts him there at once: in the dark.
const AT_ONCE: usize = 3;
static WORKED: AtomicUsize = AtomicUsize::new(0);
const BEGINS_MS: u64 = 2_500;
const WALKS_MS: u64 = 13_000;
const DOWN_MS: u64 = 5_000;
const WALKED_DOWN_MS: u64 = 9_000;
const HINT_MS: u64 = 6_000;
const LOOK_MS: u64 = 2_000;
const LOOK_SELDOM_MS: u64 = 20_000;
const LOOKS: u32 = 5;
/// It is felt for from so near (the house is there by then).
const FELT_FROM: f32 = 7.0;

#[derive(Clone, Copy, Debug)]
struct Seat {
    at: Pos,
    /// Where who sits there looks, in degrees.
    looks: f32,
}

#[derive(Clone, Copy)]
struct Tv {
    e: [u64; 2],
    /// Its middle.
    at: Pos,
}

#[derive(Clone, Copy)]
struct Sit {
    /// 0 is the couch's own place, then WAYS.
    way: usize,
    asked: u64,
    held: Option<u64>,
    righted: bool,
    down: bool,
    at: Pos,
    from: Pos,
    dark: Option<u64>,
    /// He looks at the TV.
    watches: bool,
}

impl Sit {
    fn by(way: usize, at: Pos, from: Pos, now: u64) -> Sit {
        Sit { way, asked: now, held: None, righted: false, down: false, at, from, dark: (way >= AT_ONCE).then_some(now), watches: false }
    }
}

struct State {
    next: u64,
    /// Which of COUCHES he is by.
    which: usize,
    look: u64,
    looks: u32,
    seat: Option<Seat>,
    point: Option<[u64; 2]>,
    tv: Option<Tv>,
    sit: Option<Sit>,
    sign: Option<Pos>,
    said: Option<(&'static str, u64)>,
}

impl State {
    const fn new() -> State {
        State { next: 0, which: 0, look: 0, looks: 0, seat: None, point: None, tv: None, sit: None, sign: None, said: None }
    }
}

static STATE: Mutex<State> = Mutex::new(State::new());
static CAMERA: Mutex<Option<(View, Instant)>> = Mutex::new(None);

/// Where the line hangs: over the seat.
pub(crate) fn sign() -> Option<Pos> {
    STATE.try_lock().ok()?.sign
}

/// The camera while he looks at the TV; it lapses by itself.
pub(crate) fn camera() -> Option<View> {
    CAMERA.lock().unwrap_or_else(|e| e.into_inner()).filter(|c| c.1.elapsed().as_millis() < 1_000).map(|c| c.0)
}

fn show(view: Option<View>) {
    *CAMERA.lock().unwrap_or_else(|e| e.into_inner()) = view.map(|v| (v, Instant::now()));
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

/// Whether a thing of this size, its foot so high over the floor, may be a TV.
fn like_a_tv(lo: Pos, hi: Pos, foot: f32) -> bool {
    let s = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let (wide, thin) = (s[0].max(s[1]), s[0].min(s[1]));
    (0.7..2.2).contains(&wide) && thin < 0.4 && (0.4..1.4).contains(&s[2]) && (s[2] / wide) < 0.85 && (0.25..1.8).contains(&foot)
}

/// The four places tried for the camera, and what it looks at: from his eyes,
/// then nearer to the TV.
fn view(seat: &Seat, tv: Pos) -> View {
    let to = [tv[0] - seat.at[0], tv[1] - seat.at[1]];
    let far = to[0].hypot(to[1]).max(0.1);
    let at = |d: f32, z: f32| [seat.at[0] + to[0] / far * d, seat.at[1] + to[1] / far * d, seat.at[2] + z];
    let near = (far - 1.6).max(0.35);
    ([at(near.min(0.45), 0.75), at(near.min(0.8), 0.8), at(near.min(1.2), 0.9), at(near, tv[2] - seat.at[2])], tv)
}

fn away(s: &mut State) {
    if s.sit.is_some() {
        stops_watching(s);
        crate::shoppad::want_couch(None);
        crate::shophome::door_light();
    }
    if s.seat.is_some() || s.looks > 0 {
        shopprompt::offer(Source::Couch, None);
        tv::reset();
        let (next, which) = (s.next, s.which);
        *s = State::new();
        (s.next, s.which) = (next, which);
    }
}

/// A load: he sits no more, and the house's things are new ones.
pub(crate) fn reset() {
    if let Ok(mut s) = STATE.try_lock() {
        away(&mut s);
    }
    tv::reset();
}

fn stops_watching(s: &mut State) {
    if let Some(sit) = s.sit.as_mut().filter(|x| x.watches) {
        sit.watches = false;
        menu::set_chooser(false);
        show(None);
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
    s.next = now + if s.sit.is_some_and(|x| x.down) { 50 } else if s.seat.is_some() { 100 } else { 500 };
    // SAFETY: by contract, throughout.
    unsafe {
        let me = call(original, &[]);
        let me = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        super::resale::he_is(pos);
        let which = (0..COUCHES.len()).min_by(|&a, &b| flat(pos, COUCHES[a].spot).total_cmp(&flat(pos, COUCHES[b].spot))).unwrap_or(0);
        let Couch { home, spot, .. } = COUCHES[which];
        let off = flat(pos, spot);
        if off.is_nan() || off > SHOWN || (pos[2] - spot[2]).abs() > 3.0 || which != s.which {
            away(s);
            s.which = which;
            return;
        }
        match home {
            // (The story has its own use for that couch.)
            None if s.sit.is_none() && crate::shopweather::story_now(image) => return away(s),
            None => {}
            // (What stands there is told whoever owns it.)
            Some(_) if COUCHES[which].seat.is_none() => {}
            Some(key) => match crate::shopentry::owned_if_free(key) {
                Some(true) => {}
                Some(false) => return away(s),
                None => return,
            },
        }
        let Some(seat) = s.seat else {
            if now >= s.look && off < FELT_FROM && (COUCHES[which].seat.is_some() || s.looks < 2) {
                find(image, s, now);
            }
            return;
        };
        step(image, me, s, &seat, pos, now);
    }
}

/// Looks whether the couch is there, then for the TV.
///
/// # Safety
/// As `call`.
unsafe fn find(image: usize, s: &mut State, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let Couch { home, spot, floor, seat } = COUCHES[s.which];
        (s.looks, s.look) = (s.looks + 1, now + if s.looks + 1 < LOOKS { LOOK_MS } else { LOOK_SELDOM_MS });
        if let Some(seat) = seat.filter(|_| home.is_none()) {
            let [x, y, _] = seat.at;
            // (17: the map and objects.)
            let z = ray(image, [x, y, floor + 1.5], [x, y, floor + 0.05], 17).map_or(0.0, |q| q.1[2] - floor);
            if !(0.25..0.75).contains(&z) {
                if s.looks <= LOOKS {
                    tracing::info!("couch: no couch at the seat {:.2?} ({z:.2} m over the floor there)", seat.at);
                }
                return;
            }
        }
        let mut seen = Vec::new();
        for (entry, model, at, ahead) in super::objects_about(image, spot, TV_REACH) {
            if let Some((lo, hi)) = super::dims(image, model) {
                seen.push((entry, model, at, ahead, lo, hi));
            }
        }
        // (Not by a ray: for half a minute after a load it met nothing there,
        // 23:11 UTC, and the line never came.)
        let built_in = home == Some(crate::shopentry::KEYS_TRAILER);
        if let (Some(_), Some(seat), false) = (home, seat, built_in)
            && !seen.iter().any(|o| flat(o.2, seat.at) < 2.0 && (o.5[0] - o.4[0]).max(o.5[1] - o.4[1]) > 1.5 && (0.6..1.5).contains(&(o.5[2] - o.4[2])))
        {
            s.look = now + LOOK_MS;
            if s.looks <= 2 {
                tracing::info!("couch: the couch isn't there yet, {} things about", seen.len());
            }
            return;
        }
        let middle = |o: &(usize, u64, Pos, [f32; 2], Pos, Pos)| [o.2[0], o.2[1], o.2[2] + (o.4[2] + o.5[2]) / 2.0];
        let known = |m: u64| TV_KEYS.iter().position(|k| *k == m);
        let mut tvs: Vec<_> = seen.iter().filter(|_| !built_in).filter(|o| known(o.1).is_some() || home.is_some() && like_a_tv(o.4, o.5, o.2[2] + o.4[2] - floor)).collect();
        tvs.sort_by(|a, b| known(b.1).is_some().cmp(&known(a.1).is_some()).then(flat(a.2, spot).total_cmp(&flat(b.2, spot))));
        for o in tvs.iter().take(6) {
            tracing::info!("couch: a TV? {:#018x} ({}) at {:.2?}, looks to {:.0}, from {:.2?} to {:.2?}", o.1, known(o.1).map_or("by its size", |k| TVS[k]), o.2, heading(o.3), o.4, o.5);
        }
        let Some(seat) = seat else { return };
        // (The couch's own places: only one on that seat is of use.)
        s.point = None;
        for o in seen.iter().filter(|o| flat(o.2, seat.at) < 2.0 && (0.6..1.5).contains(&(o.5[2] - o.4[2])) && (o.5[0] - o.4[0]).max(o.5[1] - o.4[1]) > 0.8) {
            let e = super::entity_handle(image, o.0);
            let own = if e == [0; 2] { vec![] } else { points(image, e) };
            tracing::info!("couch: a couch? {:#018x} at {:.2?}, from {:.2?} to {:.2?}, {} places of its own", o.1, o.2, o.4, o.5, own.len());
            for (p, at, h, kind) in own.iter().take(8) {
                tracing::info!("couch: its own place [{:x}, {:x}] type {kind:#010x} at {at:.2?} looks to {:.0}", p[0], p[1], h.to_degrees());
                if s.point.is_none() && flat(*at, seat.at) < 0.5 && (WAYS.iter().any(|w| w.0 == *kind)) {
                    s.point = Some(*p);
                }
            }
        }
        s.tv = tvs.first().map(|o| Tv { e: super::entity_handle(image, o.0), at: middle(o) }).filter(|t| t.e != [0; 2]);
        tracing::info!("couch: seat at {:.2?} looks to {:.0} ({:.2} m from the spot), TV {}", seat.at, seat.looks, flat(seat.at, spot), s.tv.map_or("none".into(), |t| format!("at {:.2?}", t.at)));
        s.sign = Some([seat.at[0], seat.at[1], seat.at[2] + 0.35]);
        s.seat = Some(seat);
    }
}

/// # Safety
/// As `call`.
unsafe fn sits(image: usize, me: [u64; 2], point: Option<[u64; 2]>, seat: &Seat, sit: &Sit) {
    let no_end = u64::from((-1.0f32).to_bits());
    // SAFETY: by contract; the arguments as shopchair.rs has them.
    unsafe {
        if let (0, Some(p)) = (sit.way, point) {
            call(image + USE_POINT, &[me[0], me[1], p[0], p[1], 0, u64::from(u32::MAX), 1, 0, 0, 0, no_end, 0, 0]);
            return;
        }
        let (kind, flag, at_once) = WAYS[sit.way.saturating_sub(1).min(WAYS.len() - 1)];
        let q = place(sit.at);
        call(image + SCENARIO_AT, &[me[0], me[1], u64::from(kind), q[0], q[1], u64::from(wrap(seat.looks).to_radians().to_bits()), u64::from(u32::MAX), u64::from(flag), u64::from(at_once), 0, no_end, 0]);
    }
}

/// What the D-pad asks of the TV.
fn asked(bits: u32) -> Option<Ask> {
    [(menu::CHOOSE_RIGHT, Ask::Next), (menu::CHOOSE_LEFT, Ask::Back), (menu::CHOOSE_UP, Ask::Louder), (menu::CHOOSE_DOWN, Ask::Quieter)].into_iter().find(|a| bits & a.0 != 0).map(|a| a.1)
}

/// The press, how he gets down, the TV, and up again.
///
/// # Safety
/// As `call`.
unsafe fn step(image: usize, me: [u64; 2], s: &mut State, c: &Seat, pos: Pos, now: u64) {
    let pressed = shopprompt::pressed(Source::Couch);
    // SAFETY: by contract, throughout.
    unsafe {
        let yes = |native: Addr, args: &[u64]| call(image + native, args)[0] & 0xff != 0;
        let well = !yes(DEAD_OR_DYING, &[me[0], me[1], 1]) && !yes(IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]);
        let using = yes(USING_SCENARIO, &[me[0], me[1], 0]);
        let Couch { spot, floor, .. } = COUCHES[s.which];
        let off = flat(pos, c.at).min(flat(pos, spot));
        let near = off < NEAR && (pos[2] - floor - 1.0).abs() < 0.9;
        if s.tv.is_some_and(|t| !yes(EXISTS, &t.e)) {
            // (The house's things were put away and come again.)
            tracing::info!("couch: the TV is gone");
            s.tv = None;
            if s.sit.is_none() {
                return away(s);
            }
        }
        let Some(mut sit) = s.sit else {
            if pressed && near && well && !using {
                let way = WORKED.load(Ordering::Relaxed).max(usize::from(s.point.is_none()));
                let sit = Sit::by(way, c.at, pos, now);
                tracing::info!("couch: pressed {off:.2} m off, he sits down, way {way}");
                if sit.dark.is_none() {
                    sits(image, me, s.point, c, &sit);
                }
                (s.sit, s.said) = (Some(sit), None);
            }
            let text = s.said.filter(|x| now < x.1).map(|x| x.0).or_else(|| (s.sit.is_none() && near && well && !using).then_some("Hold Y   Sit down"));
            shopprompt::offer(Source::Couch, text.map(|t| (off, t.to_owned())));
            return;
        };
        let mut on = true;
        let bits = if sit.watches { menu::chooser_take() } else { 0 };
        if let Some(t) = sit.dark.filter(|_| well) {
            if crate::shophome::door_dark(image, now, t) {
                (sit.dark, sit.asked) = (None, now);
                sits(image, me, s.point, c, &sit);
            }
        } else if using && sit.held.is_none() {
            tracing::info!("couch: the sitting began after {} ms (way {})", now - sit.asked, sit.way);
            sit.held = Some(now);
        }
        if bits & menu::CHOOSE_B != 0 || shopprompt::b_stops() || !well || flat(pos, c.at) > 2.5 {
            tracing::info!("couch: he gets up (well {well}, {:.2} m off)", flat(pos, c.at));
            if well {
                lets_go(image, me);
            }
            (on, s.said) = (false, None);
        } else if let Some(t) = sit.held {
            if !using && now > t + 1_500 {
                tracing::info!("couch: he is up again by himself after {} ms", now - t);
                on = false;
            } else if !sit.down {
                let (at, by) = lies(image, me, c.at);
                // (Deep in a couch: lower and further back than on a chair.)
                let there = at.is_some_and(|p| flat(p, c.at) < 0.45 && (-0.3..0.35).contains(&(p[2] - c.at[2])));
                let walked = sit.way < AT_ONCE;
                let late = now >= t + if walked { WALKED_DOWN_MS } else { DOWN_MS };
                match by.filter(|_| late && !there && !sit.righted) {
                    Some(d) => {
                        tracing::warn!("couch: his pelvis is at {at:.2?}, the seat at {:.2?}: off by {by:.2?}", c.at);
                        if walked {
                            sit = Sit::by(AT_ONCE, c.at, pos, now);
                        } else {
                            for k in 0..3 {
                                sit.at[k] += d[k];
                            }
                            (sit.righted, sit.asked, sit.held) = (true, now, None);
                            sits(image, me, s.point, c, &sit);
                        }
                    }
                    None if there || late => {
                        tracing::info!("couch: he is down after {} ms (way {}), pelvis {at:.2?}, seat {:.2?}", now - sit.asked, sit.way, c.at);
                        sit.down = true;
                        WORKED.store(sit.way, Ordering::Relaxed);
                        crate::shophome::door_light();
                        s.said = Some((if s.tv.is_some() { "Hold LT to watch TV, B to get up." } else { "Press B to get up." }, now + HINT_MS));
                    }
                    None => {}
                }
            }
        } else if sit.dark.is_none() && now >= sit.asked + if sit.way < AT_ONCE && flat(pos, sit.from) > 0.2 { WALKS_MS } else { BEGINS_MS } {
            if sit.way < WAYS.len() {
                tracing::warn!("couch: he did not sit by way {} in {} ms, trying the next", sit.way, now - sit.asked);
                let was = sit.way;
                // (He got there and did not sit: the same once more is no use.)
                let next = if was < AT_ONCE && flat(pos, sit.from) > 0.2 { AT_ONCE } else { was + 1 };
                sit = Sit::by(next, c.at, pos, now);
                // (Dark already.)
                if was >= AT_ONCE {
                    sit.dark = None;
                }
                if sit.dark.is_none() {
                    sits(image, me, s.point, c, &sit);
                }
            } else {
                tracing::warn!("couch: none of the ways to sit works");
                lets_go(image, me);
                (on, s.said) = (false, Some(("You can't sit here right now.", now + 4_000)));
            }
        }
        if let Some(t) = s.tv.filter(|_| on && sit.down) {
            let looks = menu::trigger_down();
            if looks && !sit.watches {
                menu::set_chooser(true);
                tv::ask(t.e, Ask::On, now);
                s.said = Some(("Left, Right: channel. Up, Down: volume.", now + HINT_MS));
            }
            if looks {
                menu::chooser_keep();
                show(Some(view(c, t.at)));
                if let Some(what) = asked(bits) {
                    tv::ask(t.e, what, now);
                }
            }
            if !looks && sit.watches {
                menu::set_chooser(false);
                show(None);
                s.said = None;
            }
            sit.watches = looks;
            crate::shoppad::want_couch((!looks).then_some("Watch TV"));
        }
        s.sit = Some(sit);
        if !on {
            stops_watching(s);
            crate::shoppad::want_couch(None);
            crate::shophome::door_light();
            if let Some(t) = s.tv.filter(|_| sit.down) {
                tv::ask(t.e, Ask::Off, now);
            }
            s.sit = None;
        }
        s.said = s.said.filter(|x| now < x.1);
        shopprompt::offer(Source::Couch, s.said.map(|x| (0.0, x.0.to_owned())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seat_is_by_its_spot() {
        for c in COUCHES {
            assert!((c.spot[2] - c.floor - 1.0).abs() < 0.1);
            assert!(c.seat.is_none_or(|s| flat(s.at, c.spot) < NEAR && (0.25..0.75).contains(&(s.at[2] - c.floor))));
        }
    }

    #[test]
    fn a_tv_is_wide_thin_and_off_the_floor() {
        assert!(like_a_tv([-0.7, -0.06, 0.0], [0.7, 0.06, 0.82], 0.6));
        // A door, a picture lying down, a couch.
        assert!(!like_a_tv([-0.45, -0.05, 0.0], [0.45, 0.05, 2.1], 0.0) && !like_a_tv([-0.7, -0.4, 0.0], [0.7, 0.4, 0.05], 0.6) && !like_a_tv([-1.0, -0.45, 0.0], [1.0, 0.45, 0.85], 0.0));
    }

    #[test]
    fn the_scenario_is_the_one_before_jasons_own_tv() {
        assert_eq!((WAYS[0].0, WAYS[3].0), (0x40ae_8c07, 0x2d54_e64b));
        assert!(WAYS.iter().enumerate().all(|(i, w)| w.2 == (i + 1 >= AT_ONCE)));
    }

    #[test]
    fn the_camera_stays_between_him_and_the_tv() {
        let s = Seat { at: [0.0, 0.0, 0.45], looks: 0.0 };
        let (from, at) = view(&s, [0.0, 3.5, 1.2]);
        assert!(at == [0.0, 3.5, 1.2] && from.iter().all(|p| p[1] > 0.2 && p[1] < 2.0 && p[2] > 0.9));
    }

    #[test]
    fn the_pad_works_the_tv() {
        assert_eq!([menu::CHOOSE_RIGHT, menu::CHOOSE_LEFT, menu::CHOOSE_UP, menu::CHOOSE_DOWN, menu::CHOOSE_A].map(asked), [Some(Ask::Next), Some(Ask::Back), Some(Ask::Louder), Some(Ask::Quieter), None]);
    }
}
