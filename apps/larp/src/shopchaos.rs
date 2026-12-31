//! During our hurricane people in the street go wild (the
//! owner, 2026-12-30: "i want everyone to go crazy chaos mode"): most run
//! from one another, many fight with their fists, some have a gun, and a few
//! go for the player. Only people the title made itself for the street: none
//! of a mission, of the mod, or a friend. The title empties the street in a
//! storm (one or two people within 55 m, his log of dev294), so some are
//! made here. Each look asks about two of them
//! at most, for every question holds the game up a little.

use super::alley::{CLEAR_TASKS, COMBAT_ATTR, COMBAT_PED, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, GET_COORDS, GIVE_LOADOUT, LOADOUT, LOADOUT_STAGE, MISSION_ENTITY, WANDER};
use super::{IS_MISSION_ENTITY, IS_MODEL_IN_CDIMAGE, call, dist, hits, lottest, mm3, palmer, people_within, ray, spawn_allowed, staff, unplace};
use crate::modaddr::Addr;
use std::sync::Mutex;

type Entity = [u64; 2];

/// VI_TASK_FLEE_PED_ADVANCED (ped 2, from 2, how, flags, metres or -1, ms or
/// -1, entity 2); IS_PED_HUMAN (ped 2); IS_PED_IN_ANY_VEHICLE (ped 2, ...).
const FLEE: Addr = Addr(0x44c_5080);
const HUMAN: Addr = Addr(0x4bd_0a10);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const PLAYER_ALLY: u32 = 0xa448_ef1c;

const R: f32 = 55.0;
const LOOK_MS: u64 = 700;
const A_LOOK: usize = 2;
/// Whoever still stands after this long goes wild anew.
const ANEW_MS: u64 = 30_000;
/// So many fight at a time, and so many of those with him.
const FIGHTERS: usize = 12;
const AT_HIM: usize = 2;

/// Those made here: as many at most, while fewer than so many are near. One
/// at a time, on the roads round him, out of his sight if it can be, and
/// gone beyond this.
const OURS: usize = 9;
const ENOUGH: usize = 12;
const RINGS: [f32; 3] = [32.0, 42.0, 24.0];
const GONE_M: f32 = 85.0;
/// Deeper water over the road than this is no place to run about.
const WADES: f32 = 1.35;
const PEOPLE: [&str; 9] = [
    "a_m_x_aa_criminalcity_casual_mixed_mid_00",
    "a_f_x_aa_criminalcity_mixed_mixed_mid_00",
    "a_m_x_aa_genpopshabby_casual_mixed_low_00",
    "a_f_x_aa_hiphop_nightlife_mixed_mid_00",
    "a_m_x_aa_trailerparkcity_mixed_mixed_low_00",
    "a_m_m_aa_corporate_formal_mixed_high_00",
    "a_f_x_aa_trailerparkcity_mixed_mixed_low_00",
    "a_m_x_aa_motorcycleclassic_casual_mixed_mid_00",
    "a_f_x_aa_tweaker_mixed_mixed_low_00",
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does { Nothing, Runs, Fights, Shoots, AtHim }

struct One {
    ped: Entity,
    does: Does,
    at: u64,
}

struct Chaos {
    /// The people made here, and the one being made.
    ours: Vec<Entity>,
    making: Option<(usize, [u64; 4], u64)>,
    tries: usize,
    /// Since when there are too few.
    few: Option<u64>,
    known: Vec<One>,
    generation: u64,
    seed: u32,
    next: u64,
    told: u64,
}

static CHAOS: Mutex<Chaos> = Mutex::new(Chaos { ours: Vec::new(), making: None, tries: 0, few: None, known: Vec::new(), generation: 0, seed: 1, next: 0, told: 0 });

/// What one does by a roll (0..100), with so many at it already.
fn pick(roll: u32, driver: bool, fighters: usize, at_him: usize) -> Does {
    match roll % 100 {
        r if driver => if r < 50 { Does::Runs } else { Does::Nothing },
        0..40 => Does::Runs,
        r if r >= 93 && at_him < AT_HIM => Does::AtHim,
        _ if fighters >= FIGHTERS => Does::Runs,
        r if r >= 82 => Does::Shoots,
        _ => Does::Fights,
    }
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut guard) = CHAOS.try_lock() else { return };
    let c = &mut *guard;
    let wild = crate::shopweather::wild();
    if !wild && c.known.is_empty() && c.ours.is_empty() && c.making.is_none() || now < c.next || [FLEE, COMBAT_PED, CLEAR_TASKS, IS_MISSION_ENTITY, palmer::GET_REL].iter().any(|&a| image + a == 0) {
        return;
    }
    c.next = now + LOOK_MS;
    let generation = crate::modsave::generation();
    if c.generation != generation {
        // (After a load the old handles are nobody's.)
        c.generation = generation;
        c.known.clear();
        c.ours.clear();
        (c.making, c.few) = (None, None);
        return;
    }
    let _t = crate::shopcost::span("maker: chaos");
    // SAFETY: by contract, throughout; handles of the ped pool, read now.
    unsafe {
        let yes = |native: Addr, cells: &[u64]| call(image + native, cells)[0] & 0xff != 0;
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        if let Some((task, pin, since)) = &mut c.making {
            if let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) {
                c.making = None;
                if e == [0; 2] {
                    tracing::warn!("chaos: one was not made (status {status})");
                } else {
                    call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                    c.ours.push(e);
                }
            }
        }
        // One of them a look: too far, or no more there.
        if let Some(e) = c.ours.pop() {
            let there = yes(DOES_EXIST, &e);
            if there && dist(unplace(&call(image + GET_COORDS, &[e[0], e[1], 1])), him) > if wild { GONE_M } else { 60.0 } {
                let mut h = e;
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
            } else if there {
                c.ours.insert(0, e);
            }
        }
        if !wild || crate::shopweather::story_now(image) {
            for _ in 0..A_LOOK {
                let Some(o) = c.known.pop() else { break };
                let [a, b] = o.ped;
                if o.does == Does::Nothing || !yes(DOES_EXIST, &o.ped) || yes(DEAD_OR_DYING, &[a, b, 1]) || yes(IN_ANY_VEHICLE, &[a, b, 0, 0, 0]) {
                    continue;
                }
                call(image + COMBAT_ATTR, &[a, b, 7, 0]);
                call(image + CLEAR_TASKS, &[a, b, 1, 0]);
                call(image + WANDER, &[a, b, u64::from(10.0f32.to_bits()), 10]);
            }
            return;
        }
        let mut people = people_within(image, him, R);
        people.sort_by(|a, b| dist(a.2, him).total_cmp(&dist(b.2, him)));
        c.known.retain(|o| people.iter().any(|p| p.0 == o.ped));
        if people.len() >= ENOUGH || c.ours.len() >= OURS {
            c.few = None;
        } else if c.making.is_none() && spawn_allowed(image) {
            let since = *c.few.get_or_insert(now);
            c.tries += 1;
            let k = c.tries;
            let (at, r) = ((k * 135 % 360) as f32 + (k / 8 * 17) as f32, RINGS[k % RINGS.len()]);
            let p = [him[0] + r * at.to_radians().cos(), him[1] + r * at.to_radians().sin(), him[2]];
            // (On his own level, so not on a bridge over him.)
            let road = hits::node(image, p).map(|n| [n[0], n[1], n[2]]).filter(|n| (18.0..60.0).contains(&dist(*n, him)) && (n[2] - him[2]).abs() < 8.0);
            let road = road.filter(|n| people.iter().all(|o| dist(o.2, *n) > 3.0) && crate::shopphotos::water(image, n[0], n[1], 20.0).is_none_or(|t| t - n[2] < WADES));
            let seen = |n: [f32; 3]| ray(image, [him[0], him[1], him[2] + 0.7], [n[0], n[1], n[2] + 1.0], 1).is_none();
            if let Some(n) = road.filter(|n| now > since + 6_000 || !seen(*n)) {
                let model = (0..PEOPLE.len()).map(|i| mm3(PEOPLE[(k + i) % PEOPLE.len()])).find(|&m| yes(IS_MODEL_IN_CDIMAGE, &[m]));
                if let Some((task, pin)) = model.and_then(|m| staff::ask(image, maker, m, [n[0], n[1], n[2], (k * 77 % 360) as f32])) {
                    c.making = Some((task, pin, now));
                    c.few = None;
                }
            }
        }
        if now >= c.told + 120_000 {
            c.told = now;
            let n = |d: Does| c.known.iter().filter(|o| o.does == d).count();
            // (How the waves come into the streets.)
            let wet: Vec<f32> = [0.0, 8.0, 16.0].iter().filter_map(|d| crate::shopphotos::water(image, him[0] + d, him[1], him[2] + 20.0)).collect();
            tracing::info!("flood: the water at {wet:.2?} round him, he at {:.2}", him[2]);
            tracing::info!("chaos: {} people near, {} of them ours; {} run, {} fight, {} with a gun, {} go for him", people.len(), c.ours.len(), n(Does::Runs), n(Does::Fights), n(Does::Shoots), n(Does::AtHim));
        }
        let due: Vec<_> = people.iter().filter(|p| p.0 != me && c.known.iter().find(|o| o.ped == p.0).is_none_or(|o| o.does != Does::Nothing && now > o.at + ANEW_MS)).take(A_LOOK).copied().collect();
        for (ped, _, at) in due {
            c.known.retain(|o| o.ped != ped);
            let [a, b] = ped;
            let group = || call(image + palmer::GET_REL, &ped)[0] as u32;
            let left_out = !c.ours.contains(&ped) && (staff::is_mod_actor(ped) || yes(IS_MISSION_ENTITY, &ped) || yes(DEAD_OR_DYING, &[a, b, 1]) || image + HUMAN != 0 && !yes(HUMAN, &ped) || {
                let g = group();
                g == PLAYER_ALLY || palmer::at_peace(g, now)
            }) || c.ours.contains(&ped) && yes(DEAD_OR_DYING, &[a, b, 1]);
            if left_out {
                c.known.push(One { ped, does: Does::Nothing, at: now });
                continue;
            }
            c.seed = c.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223 ^ now as u32);
            let roll = c.seed >> 12;
            let count = |f: fn(Does) -> bool| c.known.iter().filter(|o| f(o.does)).count();
            let does = pick(roll, yes(IN_ANY_VEHICLE, &[a, b, 0, 0, 0]), count(|d| matches!(d, Does::Fights | Does::Shoots)), count(|d| d == Does::AtHim));
            // The nearest one that isn't left out himself; else the player.
            let other = people.iter().filter(|p| p.0 != ped && p.0 != me && !staff::is_mod_actor(p.0) && c.known.iter().any(|o| o.ped == p.0 && o.does != Does::Nothing)).min_by(|x, y| dist(x.2, at).total_cmp(&dist(y.2, at))).filter(|p| dist(p.2, at) < 30.0).map(|p| p.0);
            // (Nobody to fight with yet: he runs, and is asked again soon.)
            let (does, whom) = match (does, other) {
                (Does::AtHim, _) => (Does::AtHim, me),
                (d, Some(o)) => (d, o),
                (_, None) => (Does::Runs, me),
            };
            let since = if other.is_none() && does == Does::Runs { now.saturating_sub(ANEW_MS - 6_000) } else { now };
            c.known.push(One { ped, does, at: since });
            if does == Does::Runs {
                call(image + FLEE, &[a, b, whom[0], whom[1], 20, 0x4080, u64::from((-1.0f32).to_bits()), u64::from(u32::MAX), 0, 0]);
                continue;
            }
            // (Always fights, does not flee.)
            call(image + COMBAT_ATTR, &[a, b, 7, 1]);
            call(image + COMBAT_ATTR, &[a, b, 43, 1]);
            if does == Does::Shoots {
                call(image + GIVE_LOADOUT, &[a, b, LOADOUT, LOADOUT_STAGE]);
            }
            call(image + COMBAT_PED, &[a, b, whom[0], whom[1], 0, 0, u64::from(u32::MAX), 0]);
        }
    }
}

#[test]
fn most_run_many_fight_and_few_come_for_him() {
    let of = |does: Does, fighters: usize, at_him: usize| (0..100).filter(|&r| pick(r, false, fighters, at_him) == does).count();
    assert_eq!([Does::Runs, Does::Fights, Does::Shoots, Does::AtHim].map(|d| of(d, 0, 0)), [40, 42, 11, 7]);
    assert_eq!((of(Does::AtHim, 0, AT_HIM), of(Does::Runs, FIGHTERS, AT_HIM)), (0, 100));
    assert!((0..100).all(|r| matches!(pick(r, true, 0, 0), Does::Runs | Does::Nothing)));
}
