//! Street pickups, as the older games of the series have them (the owner,
//! 2026-12-31). At night a grown woman waits at a corner in some parts of
//! town; he stops a car beside her, honks, and she gets in. In a
//! quiet place he pays, the screen goes black, time passes, and he has some of
//! his health back. Nothing of it is ever shown. The rules (no police about, a
//! free front seat, a stopped car nobody can see into) are those of the old
//! games, written anew; no code or text of theirs is here.
//!
//! The rooms' maker thread moves her and the screen; the hook's script thread
//! shows the lines and takes the money. Nothing of it is kept with a save.

use super::alley::{self, BLOCK_EVENTS, CLEAR_TASKS, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, FLEE_ATTRIBUTES, GET_COORDS, HEALTH, IS_RAGDOLL, KEEP_TASK, MISSION_ENTITY, SET_HEADING, SPOTS, WANDER};
use super::{IS_MODEL_IN_CDIMAGE, call, lottest, mm3, people_within, police, spawn_allowed, staff, unplace};
use crate::modaddr::Addr;
use crate::modsave;
use crate::shopconfig::{self as cfg, K};
use crate::shopmoney::{self, Ask as Money, money};
use crate::shopprompt::{self, Source};
use std::sync::Mutex;

type Entity = [u64; 2];
type Pos = [f32; 3];

const VEHICLE_USING: Addr = Addr(0x4bf_5050);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);
const SEAT_FREE: Addr = Addr(0x4a8_a720);
const ENTER_VEHICLE: Addr = Addr(0x4bf_a020);
const LEAVE_ANY_VEHICLE: Addr = Addr(0x44c_7440);
const ENTITY_MODEL: Addr = Addr(0x3c0_a460);
const ENTITY_SPEED: Addr = Addr(0x3c0_a900);
const MODEL_IS_CAR: Addr = Addr(0x4a8_9840);
/// SET_VEHICLE_HANDBRAKE (vehicle 2, on).
const HANDBRAKE: Addr = Addr(0x4a9_3540);
/// _IS_PED_PRESSING_HORN (ped 2): within the last 250 ms.
const HORN: Addr = Addr(0x4bd_1390);
const GET_MAX_HEALTH: Addr = Addr(0x3c0_a3e0);
const SET_HEALTH: Addr = Addr(0x3c1_3be0);
const GET_WANTED: Addr = Addr(0x3e8_85a0);
const SET_WANTED: Addr = Addr(0x3e9_1db0);
const CLOCK_HOURS: Addr = Addr(0x3cd_0e10);
const ADD_TO_CLOCK: Addr = Addr(0x3cc_d6d0);
const FLEE: Addr = Addr(0x44c_5080);
/// SET_PED_AS_NO_LONGER_NEEDED (its handle's address).
const NO_LONGER_NEEDED: Addr = Addr(0x3c1_2f70);

const NEEDS: [Addr; 16] = [VEHICLE_USING, IN_ANY_VEHICLE, PED_IN_SEAT, SEAT_FREE, ENTER_VEHICLE, LEAVE_ANY_VEHICLE, ENTITY_MODEL, ENTITY_SPEED, MODEL_IS_CAR, GET_MAX_HEALTH, SET_HEALTH, GET_WANTED, SET_WANTED, CLOCK_HOURS, ADD_TO_CLOCK, NO_LONGER_NEEDED];

/// The corners, by their number in `SPOTS`: Salton, Little Cuba twice, Key
/// Lento, Port Gellhorn twice, Hamlet, Vice Beach twice, Ocean Beach, La Perle,
/// Downtown, Rockridge.
const CORNERS: [usize; 13] = [1, 4, 27, 5, 6, 24, 7, 8, 28, 10, 17, 23, 34];

/// Grown women of the title's own night crowd.
const WOMEN: [&str; 4] = [
    "a_f_x_aa_hiphop_nightlife_mixed_mid_00",
    "a_f_x_aa_promotergirl_nightlife_mixed_mid_00",
    "a_f_x_aa_criminalcitycrime_mixed_mixed_mid_00",
    "a_f_x_aa_criminalcity_mixed_mixed_mid_00",
];

/// She is there from this hour to that one.
const FROM: u32 = 20;
const TILL: u32 = 5;
const MAKE_AT: f32 = 100.0;
/// Seen by him she is only made from so far off.
const FAR_ENOUGH: f32 = 55.0;
const TOO_NEAR: f32 = 18.0;
const LEAVE_AT: f32 = 150.0;
/// So near and so slow the car must be.
const CALLS_AT: f32 = 9.0;
const SLOW: f32 = 1.5;
/// No cop so near when she is asked, and none so near where they park.
const COPS_AT_CORNER: f32 = 30.0;
const COPS_AT_SPOT: f32 = 25.0;
/// Whoever is so near and could see him is one too many.
const EYES: f32 = 20.0;
const AWAY_FROM_CORNER: f32 = 40.0;
const STOPPED_MS: u64 = 2_500;
const GETS_IN_MS: u64 = 20_000;
const RIDE_MS: u64 = 6 * 60_000;
const READY_MS: u64 = 40_000;
const DARK_MS: u64 = 3_500;
const DARK_MINUTES: u64 = 10;
/// A corner stays empty so long after it.
const EMPTY_MS: u64 = 10 * 60_000;
/// Percent of the pickups that are a trap.
const UNDERCOVER: u32 = 4;
const SET_UP: u32 = 4;
/// What each time costs, and the part of his health it gives back.
const TIMES: [(u32, i32); 3] = [(50, 50), (70, 75), (100, 100)];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// At the corner.
    Stands,
    /// On her way into the car.
    GetsIn { since: u64 },
    Rides { since: u64, stopped: Option<u64> },
    /// A good place: he may pay.
    Ready { since: u64 },
    /// He paid (told by the script thread).
    Paid,
    Dark { since: u64, black: Option<u64> },
    GetsOut { since: u64, asked: u64, runs: bool },
    /// On her way, nobody's business any more.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    Invite,
    Pay(u32),
}

struct Her {
    ped: Entity,
    corner: usize,
    car: Entity,
    /// Her health as she was made.
    whole: i32,
    seed: u32,
    times: usize,
    phase: Phase,
}

struct Street {
    making: Option<(usize, [u64; 4], u64, usize, Pos)>,
    her: Option<Her>,
    /// Corners with nobody, until when.
    empty: Vec<(usize, u64)>,
    /// Near which corner since when, and how many of its places were looked at.
    near: Option<(usize, u64, usize)>,
    line: Option<Line>,
    /// He honked at the price; the horn at the last look.
    yes: bool,
    horn: bool,
    paying: Option<u64>,
    said: Option<(String, u64)>,
    generation: u64,
    seed: u32,
    next: u64,
    tick: u64,
}

static STREET: Mutex<Street> = Mutex::new(Street {
    making: None, her: None, empty: Vec::new(), near: None, line: None, yes: false, horn: false, paying: None, said: None, generation: 0, seed: 7, next: 0, tick: 0,
});

impl Street {
    fn say(&mut self, now: u64, text: &str) {
        tracing::info!("street: {text}");
        self.said = Some((text.to_owned(), now + 5_000));
    }

    fn roll(&mut self, now: u64) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223 ^ now as u32);
        self.seed >> 8
    }
}

pub(crate) fn is_mod_actor(ped: Entity) -> bool {
    STREET.try_lock().map_or(true, |s| s.her.as_ref().is_some_and(|h| h.ped == ped))
}

fn night(hour: u32) -> bool {
    hour >= FROM || hour < TILL
}

fn flat(a: Pos, b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The nearest corner in reach that has somebody tonight.
fn corner(at: Pos, empty: &[(usize, u64)]) -> Option<usize> {
    CORNERS.into_iter().filter(|c| !empty.iter().any(|e| e.0 == *c)).map(|c| (c, flat(at, SPOTS[c].at[0]))).filter(|c| c.1 < MAKE_AT).min_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0)
}

/// His health after the `i`th time.
fn better(health: i32, max: i32, i: usize) -> i32 {
    (health + max / 100 * TIMES[i.min(TIMES.len() - 1)].1).min(max).max(health)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Trap {
    None,
    Cop,
    Robbers,
}

fn trap(seed: u32) -> Trap {
    match seed % 100 {
        r if r < UNDERCOVER => Trap::Cop,
        r if r < UNDERCOVER + SET_UP => Trap::Robbers,
        _ => Trap::None,
    }
}

/// The lines, and the money.
///
/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    let Ok(mut g) = STREET.try_lock() else { return };
    let s = &mut *g;
    if now < s.tick {
        return;
    }
    s.tick = now + 100;
    if s.said.as_ref().is_some_and(|x| now >= x.1) {
        s.said = None;
    }
    if s.line.is_none() && s.said.is_none() && s.paying.is_none() {
        // (An offer of ours goes stale by itself.)
        return;
    }
    if let Some(ticket) = s.paying {
        if let Some(o) = shopmoney::take(ticket) {
            s.paying = None;
            paid(s, o.charged(), now);
        }
        return;
    }
    let honked = std::mem::take(&mut s.yes);
    let Some(line) = s.line else {
        shopprompt::offer(Source::Street, s.said.as_ref().map(|x| (40.0, x.0.clone())));
        return;
    };
    let text = match line {
        Line::Invite => "Honk to invite her in".to_owned(),
        Line::Pay(n) => format!("Honk to pay her {}", money(n.into())),
    };
    shopprompt::offer(Source::Street, Some((0.5, text)));
    if !honked {
        return;
    }
    match line {
        Line::Invite => {}
        Line::Pay(_) if larp_hle::settings::shop::free() => paid(s, true, now),
        Line::Pay(n) if modsave::ready() && shopmoney::idle() => {
            // SAFETY: by contract.
            let started = unsafe {
                let me = call(original, &[]);
                let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
                shopmoney::start(image, inventory, Money::Charge(n), "a street pickup")
            };
            match started {
                Ok(t) => match shopmoney::take(t) {
                    Some(o) => paid(s, o.charged(), now),
                    None => s.paying = Some(t),
                },
                Err(why) => {
                    tracing::info!("street: not paid: {why}");
                    paid(s, false, now);
                }
            }
        }
        Line::Pay(_) => {}
    }
}

fn paid(s: &mut Street, yes: bool, now: u64) {
    s.line = None;
    let Some(h) = s.her.as_mut() else { return };
    if !yes {
        h.phase = Phase::GetsOut { since: now, asked: 0, runs: false };
        s.say(now, "\"No cash? Don't waste my time.\"");
    } else if matches!(h.phase, Phase::Ready { .. } | Phase::Rides { .. }) {
        h.phase = Phase::Paid;
    }
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = STREET.try_lock() else { return };
    let s = &mut *g;
    if now < s.next {
        return;
    }
    s.next = now + 200;
    let generation = modsave::generation();
    if s.generation != generation {
        // (After a load the old handles are nobody's.)
        s.generation = generation;
        if s.her.as_ref().is_some_and(|h| matches!(h.phase, Phase::Dark { .. })) {
            crate::shophome::door_light();
        }
        (s.making, s.her, s.near, s.line, s.said, s.paying, s.yes) = (None, None, None, None, None, None, false);
        s.empty.clear();
        return;
    }
    let on = cfg::int(K::STREET_PICKUPS) != 0;
    if !on && s.her.is_none() && s.making.is_none() || NEEDS.iter().any(|&a| image + a == 0) {
        return;
    }
    // SAFETY: by contract, throughout; only who was made here is changed.
    unsafe {
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        s.empty.retain(|e| now < e.1);
        if let Some((task, pin, since, at, place)) = &mut s.making {
            let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return };
            let (at, place) = (*at, *place);
            s.making = None;
            if e == [0; 2] {
                tracing::warn!("street: nobody was made (status {status})");
                s.empty.push((at, now + EMPTY_MS));
                return;
            }
            let [a, b] = e;
            call(image + MISSION_ENTITY, &[a, b, 1, 1]);
            call(image + SET_HEADING, &[a, b, u64::from((-(him[0] - place[0])).atan2(him[1] - place[1]).to_bits())]);
            for native in [BLOCK_EVENTS, KEEP_TASK] {
                call(image + native, &[a, b, 1]);
            }
            call(image + FLEE_ATTRIBUTES, &[a, b, 0, 0]);
            stands_about(image, e);
            let whole = call(image + HEALTH, &e)[0] as i32;
            let seed = s.roll(now);
            tracing::info!("street: she waits in {} at {place:.2?}", SPOTS[at].area);
            s.her = Some(Her { ped: e, corner: at, car: [0; 2], whole, seed, times: 0, phase: Phase::Stands });
            return;
        }
        if s.her.is_some() {
            her(image, me, s, him, on, now);
            return;
        }
        if s.empty.len() >= CORNERS.len() {
            return;
        }
        let Some(c) = corner(him, &s.empty) else {
            s.near = None;
            return;
        };
        let hour = call(image + CLOCK_HOURS, &[])[0] as u32 % 24;
        if !night(hour) || police::in_mission() || police::stands().0 > 0 || crate::shopweather::wild() || crate::shopclock::standing() || !spawn_allowed(image) {
            return;
        }
        // (The ground shows a while after he comes near.)
        let near = *s.near.get_or_insert((c, now, 0));
        if near.0 != c {
            s.near = Some((c, now, 0));
            return;
        }
        if now < near.1 + 1_200 {
            return;
        }
        let spot = &SPOTS[c];
        s.near = Some((c, near.1, near.2 + 1));
        if near.2 >= spot.at.len() * 40 {
            tracing::info!("street: no open place in {}", spot.area);
            s.empty.push((c, now + EMPTY_MS));
            return;
        }
        let p = spot.at[near.2 % spot.at.len()];
        let far = flat(him, p);
        if far < TOO_NEAR {
            return;
        }
        let Some(z) = alley::outside(image, p, spot.z, him[2] - 1.0, true) else { return };
        if far < FAR_ENOUGH && !super::guards::unseen(image, him, [p[0], p[1], z]) || people_within(image, [p[0], p[1], z + 1.0], 2.5).iter().any(|o| o.0 != me) {
            return;
        }
        let first = s.roll(now) as usize;
        let Some(model) = (0..WOMEN.len()).map(|i| mm3(WOMEN[(first + i) % WOMEN.len()])).find(|&m| call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff != 0) else {
            s.empty.push((c, now + EMPTY_MS));
            return;
        };
        let turn = (-(him[0] - p[0])).atan2(him[1] - p[1]).to_degrees().rem_euclid(360.0);
        if let Some((task, pin)) = staff::ask(image, maker, model, [p[0], p[1], z, turn]) {
            s.making = Some((task, pin, now, c, [p[0], p[1], z]));
            s.near = None;
        }
    }
}

/// # Safety
/// As `maker_tick`; `e` is there.
unsafe fn stands_about(image: usize, e: Entity) {
    // SAFETY: by contract.
    unsafe { call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(b"dps_stand")), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]) };
}

/// The car he drives, and its speed; none on foot, as a passenger, or in
/// anything but a car.
///
/// # Safety
/// As `maker_tick`.
unsafe fn his_car(image: usize, me: Entity) -> Option<(Entity, f32)> {
    // SAFETY: by contract; the driver asked of a car that is there.
    unsafe {
        let v = call(image + VEHICLE_USING, &[me[0], me[1], 0]);
        let car = [v[0], v[1]];
        if car == [0; 2] || call(image + DOES_EXIST, &car)[0] & 0xff == 0 {
            return None;
        }
        let d = call(image + PED_IN_SEAT, &[car[0], car[1], u64::from(u32::MAX)]);
        let model = call(image + ENTITY_MODEL, &car)[0];
        ([d[0], d[1]] == me && model != 0 && call(image + MODEL_IS_CAR, &[model])[0] & 0xff != 0).then(|| (car, f32::from_bits(call(image + ENTITY_SPEED, &car)[0] as u32)))
    }
}

/// Whether anybody but those in the car could look into it.
///
/// # Safety
/// As `maker_tick`.
unsafe fn seen_there(image: usize, me: Entity, her: Entity, car: Entity, him: Pos) -> bool {
    // SAFETY: by contract; handles of the ped pool, read now.
    unsafe {
        people_within(image, him, EYES).iter().any(|p| {
            let [a, b] = p.0;
            if p.0 == me || p.0 == her || call(image + DEAD_OR_DYING, &[a, b, 1])[0] & 0xff != 0 {
                return false;
            }
            let v = call(image + VEHICLE_USING, &[a, b, 0]);
            [v[0], v[1]] != car && police::sees(image, p.0, me)
        })
    }
}

/// # Safety
/// As `maker_tick`; there is one.
unsafe fn her(image: usize, me: Entity, s: &mut Street, him: Pos, on: bool, now: u64) {
    // (Honk only: "y exits car", the owner, 2026-12-31. Once per honk.)
    // SAFETY: by contract.
    let horn = larp_hle::settings::shop::horn_down() || image + HORN != 0 && unsafe { call(image + HORN, &me)[0] & 0xff != 0 };
    let honks = horn && !std::mem::replace(&mut s.horn, horn);
    s.horn = horn;
    let Some(h) = s.her.as_mut() else { return };
    let e = h.ped;
    let [a, b] = e;
    let out = |runs: bool| Phase::GetsOut { since: now, asked: 0, runs };
    // SAFETY: by contract, throughout.
    unsafe {
        let is = |native: Addr, cells: &[u64]| call(image + native, cells)[0] & 0xff != 0;
        let dark = matches!(h.phase, Phase::Dark { .. });
        let alive = is(DOES_EXIST, &e) && !is(DEAD_OR_DYING, &[a, b, 1]);
        if !alive || is(DEAD_OR_DYING, &[me[0], me[1], 1]) {
            if dark {
                lets_go(image, h.car);
            }
            if is(DOES_EXIST, &e) {
                let mut at = e;
                call(image + NO_LONGER_NEEDED, &[at.as_mut_ptr() as u64]);
            }
            tracing::info!("street: it is over ({:?}), she is {}", h.phase, if alive { "well" } else { "dead or gone" });
            s.empty.push((h.corner, now + EMPTY_MS));
            (s.her, s.line) = (None, None);
            return;
        }
        let at = unplace(&call(image + GET_COORDS, &[a, b, 1]));
        let far = flat(him, [at[0], at[1]]);
        let car = his_car(image, me);
        let wanted = call(image + GET_WANTED, &me)[0] as i32;
        let in_car = |car: Entity| {
            let v = call(image + VEHICLE_USING, &[a, b, 0]);
            car != [0; 2] && [v[0], v[1]] == car
        };
        let was = h.phase;
        let mut say = None;
        let mut line = None;
        let mut take_away = false;
        match h.phase {
            Phase::Stands => {
                let hurt = (call(image + HEALTH, &e)[0] as i32) < h.whole || is(IS_RAGDOLL, &e);
                let day = !on || !night(call(image + CLOCK_HOURS, &[])[0] as u32 % 24) || police::in_mission();
                if hurt || wanted > 0 && far < 40.0 {
                    h.phase = out(true);
                } else if far > LEAVE_AT || day && far > 50.0 {
                    take_away = true;
                } else if day {
                    h.phase = out(false);
                } else if let Some((v, _)) = car.filter(|c| far < CALLS_AT && c.1 < SLOW && (him[2] - at[2]).abs() < 3.0) {
                    let asked = honks;
                    if !is(SEAT_FREE, &[v[0], v[1], 0]) {
                        if asked {
                            say = Some("\"You got no room up front, baby.\"");
                        } else {
                            line = Some(Line::Invite);
                        }
                    } else if !asked {
                        line = Some(Line::Invite);
                    } else if police::cop_near(image, me, him, COPS_AT_CORNER) {
                        say = Some("\"Not with cops around. Come back later.\"");
                    } else {
                        h.car = v;
                        call(image + CLEAR_TASKS, &[a, b, 0, 0]);
                        call(image + ENTER_VEHICLE, &[a, b, v[0], v[1], GETS_IN_MS, 0, u64::from(1.0f32.to_bits()), 1]);
                        h.phase = Phase::GetsIn { since: now };
                        say = Some("\"Hey. Take us somewhere quiet.\"");
                    }
                }
            }
            Phase::GetsIn { since } => {
                if in_car(h.car) && !is(super::guards::GETTING_IN, &e) {
                    h.phase = Phase::Rides { since: now, stopped: None };
                } else if wanted > 0 {
                    h.phase = out(true);
                } else if now > since + GETS_IN_MS || far > 25.0 || car.is_none_or(|c| c.0 != h.car) {
                    h.phase = out(false);
                    say = Some("\"Forget it.\"");
                }
            }
            Phase::Rides { since, stopped } => {
                let slow = car.filter(|c| c.0 == h.car && c.1 < 0.6).is_some();
                let stopped = slow.then(|| stopped.unwrap_or(now));
                h.phase = Phase::Rides { since, stopped };
                if !in_car(h.car) {
                    h.phase = out(false);
                } else if wanted > 0 {
                    (h.phase, say) = (out(true), Some("\"Cops? I'm out of here.\""));
                } else if police::in_mission() || car.is_none() && far > 12.0 || now > since + RIDE_MS {
                    (h.phase, say) = (out(false), Some("\"I don't have all night. Bye.\""));
                } else if stopped.is_some_and(|t| now >= t + STOPPED_MS) {
                    if flat(him, SPOTS[h.corner].at[0]) < AWAY_FROM_CORNER {
                        say = Some("\"Not here. Drive a bit.\"");
                    } else if police::cop_near(image, me, him, COPS_AT_SPOT) {
                        say = Some("\"There's a cop right there. Keep driving.\"");
                    } else if seen_there(image, me, e, h.car, him) {
                        say = Some("\"Too many eyes here. Find somewhere quiet.\"");
                    } else {
                        h.phase = Phase::Ready { since: now };
                    }
                    if say.is_some() {
                        // (Looked at again in a while.)
                        h.phase = Phase::Rides { since, stopped: Some(now + 4_000) };
                    }
                }
            }
            Phase::Ready { since } => {
                if !in_car(h.car) {
                    h.phase = out(false);
                } else if wanted > 0 {
                    (h.phase, say) = (out(true), Some("\"Cops? I'm out of here.\""));
                } else if s.paying.is_some() {
                } else if car.is_none_or(|c| c.0 != h.car || c.1 > SLOW) {
                    h.phase = if h.times == 0 { Phase::Rides { since: now, stopped: None } } else { out(false) };
                } else if now > since + READY_MS {
                    (h.phase, say) = (out(false), Some("\"Time is money. See you.\""));
                } else {
                    line = Some(Line::Pay(TIMES[h.times].0));
                    s.yes |= honks;
                }
            }
            Phase::Paid => {
                let what = if h.times == 0 { trap(h.seed) } else { Trap::None };
                tracing::info!("street: paid {}, {what:?}", TIMES[h.times].0);
                match what {
                    Trap::Cop => {
                        if wanted < 1 {
                            call(image + SET_WANTED, &[me[0], me[1], 1]);
                        }
                        (h.phase, say) = (out(true), Some("It's a sting! She's an undercover cop."));
                    }
                    Trap::Robbers => {
                        super::gang::come(2, h.seed);
                        (h.phase, say) = (out(true), Some("It's a setup! Her friends are here to rob you."));
                    }
                    Trap::None => {
                        call(image + HANDBRAKE, &[h.car[0], h.car[1], 1]);
                        h.phase = Phase::Dark { since: now, black: None };
                    }
                }
            }
            Phase::Dark { since, black: None } => {
                if crate::shophome::door_dark(image, now, since) {
                    call(image + ADD_TO_CLOCK, &[0, DARK_MINUTES, 0]);
                    h.phase = Phase::Dark { since, black: Some(now) };
                }
            }
            Phase::Dark { black: Some(t), .. } if now >= t + DARK_MS => {
                lets_go(image, h.car);
                let (had, max) = (call(image + HEALTH, &me)[0] as i32, call(image + GET_MAX_HEALTH, &[me[0], me[1], 0])[0] as i32);
                let has = better(had, max, h.times);
                if has > had {
                    call(image + SET_HEALTH, &[me[0], me[1], has as u64, 0, 0, 0, 0]);
                }
                tracing::info!("street: time {}: his health {had} to {has} of {max}", h.times + 1);
                h.times += 1;
                if police::seen_by_cop(image, me, him, 45.0) {
                    if wanted < 1 {
                        call(image + SET_WANTED, &[me[0], me[1], 1]);
                    }
                    (h.phase, say) = (out(true), Some("A cop saw you."));
                } else if h.times >= TIMES.len() {
                    (h.phase, say) = (out(false), Some("\"That's all for tonight. Take care.\""));
                } else {
                    h.phase = Phase::Ready { since: now };
                    say = Some("\"Want me to stay?\"");
                }
            }
            Phase::Dark { .. } => {}
            Phase::GetsOut { since, asked, runs } => {
                if is(IN_ANY_VEHICLE, &[a, b, 0, 0, 0]) {
                    // (Not out of a moving car.)
                    let moves = f32::from_bits(call(image + ENTITY_SPEED, &e)[0] as u32) > 2.0;
                    if !moves && now >= asked + 6_000 {
                        call(image + LEAVE_ANY_VEHICLE, &[a, b, 0, 0]);
                        h.phase = Phase::GetsOut { since, asked: now, runs };
                    }
                } else {
                    call(image + BLOCK_EVENTS, &[a, b, 0]);
                    call(image + CLEAR_TASKS, &[a, b, 0, 0]);
                    if runs && image + FLEE != 0 {
                        call(image + FLEE, &[a, b, me[0], me[1], 20, 0x4080, u64::from((-1.0f32).to_bits()), u64::from(u32::MAX), 0, 0]);
                    } else {
                        call(image + WANDER, &[a, b, u64::from(10.0f32.to_bits()), 10]);
                    }
                    s.empty.push((h.corner, now + EMPTY_MS));
                    h.phase = Phase::Gone;
                }
            }
            Phase::Gone => take_away = far > 130.0 || far > 45.0 && super::guards::unseen(image, him, [at[0], at[1], at[2] - 1.0]),
        }
        if std::mem::discriminant(&was) != std::mem::discriminant(&h.phase) {
            tracing::info!("street: {was:?} to {:?}, {far:.1} m off", h.phase);
        }
        if take_away {
            let mut at = e;
            call(image + MISSION_ENTITY, &[a, b, 1, 1]);
            call(image + DELETE_PED, &[at.as_mut_ptr() as u64]);
            tracing::info!("street: she is taken away, {far:.0} m off");
            (s.her, line) = (None, None);
        }
        s.line = line;
        if let Some(t) = say {
            s.say(now, t);
        }
    }
}

/// Light again, and the car is his.
///
/// # Safety
/// As `maker_tick`.
unsafe fn lets_go(image: usize, car: Entity) {
    crate::shophome::door_light();
    // SAFETY: by contract; the car asked for first.
    unsafe {
        if call(image + DOES_EXIST, &car)[0] & 0xff != 0 {
            call(image + HANDBRAKE, &[car[0], car[1], 0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_works_at_night() {
        assert!([20, 23, 0, 4].into_iter().all(night) && ![5, 12, 19].into_iter().any(night));
    }

    #[test]
    fn a_corner_is_near_and_not_just_used() {
        let at = SPOTS[6].at[0];
        let here = [at[0] + 30.0, at[1], 8.0];
        assert_eq!(corner(here, &[]), Some(6));
        assert_eq!(corner(here, &[(6, 1)]), None);
        assert_eq!(corner([0.0, 9_000.0, 0.0], &[]), None);
        assert!(CORNERS.iter().all(|&c| c < SPOTS.len()));
    }

    #[test]
    fn health_comes_back_and_never_goes_down() {
        assert_eq!([0, 1, 2].map(|i| better(1_000, 4_500, i)), [3_250, 4_375, 4_500]);
        assert_eq!((better(4_400, 4_500, 0), better(5_000, 4_500, 0)), (4_500, 5_000));
    }

    #[test]
    fn a_trap_is_rare() {
        let n = |t: Trap| (0..100).filter(|&i| trap(i) == t).count();
        assert_eq!([Trap::Cop, Trap::Robbers, Trap::None].map(n), [4, 4, 92]);
    }

    #[test]
    fn paid_only_counts_while_she_waits_for_it() {
        let mut s = Street { making: None, her: None, empty: Vec::new(), near: None, line: Some(Line::Pay(50)), yes: false, horn: false, paying: None, said: None, generation: 0, seed: 1, next: 0, tick: 0 };
        s.her = Some(Her { ped: [1; 2], corner: 6, car: [2; 2], whole: 1, seed: 50, times: 0, phase: Phase::Ready { since: 0 } });
        paid(&mut s, true, 5);
        assert_eq!((s.her.as_ref().unwrap().phase, s.line), (Phase::Paid, None));
        paid(&mut s, false, 6);
        assert!(matches!(s.her.as_ref().unwrap().phase, Phase::GetsOut { runs: false, .. }) && s.said.is_some());
    }
}
