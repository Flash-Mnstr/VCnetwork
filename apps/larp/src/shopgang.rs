//! The robber's friends (the owner, 2026-12-28: "some guys show up with guns
//! youre being robbed"): when a buyer of Silk Alley turns out to be a robber,
//! a few men with guns come at him, more for a bigger deal. The buyer keeps
//! what was handed over (shopalley.rs); these only fight. Made by the rooms'
//! maker thread, one after the other, a little way off and out of his sight
//! if there is such a place.

use super::alley::{self, ACCURACY, ALLY, BLOCK_EVENTS, CLEAR_TASKS, COMBAT_PED, DEAD_OR_DYING, DELETE_PED, DOES_EXIST, ENEMY, GET_COORDS, HEALTH, IS_DEAD, KEEP_TASK, MISSION_ENTITY, REL_BETWEEN, SET_REL, WANDER, spent};
use super::{IS_MODEL_IN_CDIMAGE, call, hits, lottest, mm3, ray, spawn_allowed, staff, unplace};
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];
type Pos = [f32; 3];

const PEOPLE: [&str; 3] = ["a_m_x_aa_criminalcitycrime_casual_mixed_mid_00", "a_m_x_aa_criminalcity_casual_mixed_mid_00", "a_m_x_aa_criminalrural_casual_mixed_mid_00"];
/// How far off they are made; so long only where he does not see it, and so
/// long at all.
const RINGS: [f32; 3] = [24.0, 30.0, 18.0];
const HIDDEN_MS: u64 = 2_500;
const COMES_MS: u64 = 15_000;
/// They let him go beyond this, and are taken away beyond that.
const LETS_GO: f32 = 140.0;
const GONE_M: f32 = 70.0;

/// How many come with the buyer, by what the deal was to pay.
pub(super) fn size(pay: u32) -> usize {
    match pay {
        0..8_000 => 2,
        8_000..14_000 => 3,
        _ => 4,
    }
}

#[derive(Default)]
struct Thug {
    ped: Entity,
    making: Option<(usize, [u64; 4], u64)>,
    whole: i32,
    told: u64,
    down: bool,
}

struct Gang {
    /// Still to come, since when, and the next place looked at.
    due: usize,
    since: Option<u64>,
    at: usize,
    seed: u32,
    men: Vec<Thug>,
    /// It is over: they go their way.
    leaves: bool,
    generation: u64,
    next: u64,
}

static GANG: Mutex<Gang> = Mutex::new(Gang { due: 0, since: None, at: 0, seed: 0, men: Vec::new(), leaves: false, generation: 0, next: 0 });

fn gang() -> MutexGuard<'static, Gang> {
    GANG.lock().unwrap_or_else(|e| e.into_inner())
}

/// The buyer robs him: `n` more come.
pub(super) fn come(n: usize, seed: u32) {
    let mut g = gang();
    (g.due, g.since, g.at, g.seed, g.leaves) = (n, None, 0, seed, false);
    if g.men.is_empty() {
        g.generation = crate::modsave::generation();
    }
    tracing::info!("gang: {n} are coming");
}

pub(crate) fn is_mod_actor(ped: Entity) -> bool {
    GANG.try_lock().map_or(true, |g| g.men.iter().any(|m| m.ped == ped))
}

/// The `k`th place round him: all round one ring, then the next.
fn spot(k: usize, seed: u32, him: Pos) -> [f32; 2] {
    let r = RINGS[k / 8 % RINGS.len()];
    // (Three eighths on each time, so that they come from different sides.)
    let a = (seed % 360) as f32 + (k * 3 % 8) as f32 * 45.0;
    [him[0] + a.to_radians().sin() * r, him[1] + a.to_radians().cos() * r]
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut guard) = GANG.try_lock() else { return };
    let g = &mut *guard;
    if g.due == 0 && g.men.is_empty() || now < g.next {
        return;
    }
    g.next = now + 100;
    let generation = crate::modsave::generation();
    if g.generation != generation {
        // (After a load the old handles are nobody's.)
        (g.due, g.since, g.generation) = (0, None, generation);
        g.men.clear();
        return;
    }
    // SAFETY: by contract, throughout; only what was made here is changed.
    unsafe {
        let yes = |native: crate::modaddr::Addr, cells: &[u64]| call(image + native, cells)[0] & 0xff != 0;
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        if yes(DEAD_OR_DYING, &[me[0], me[1], 1]) {
            (g.due, g.leaves) = (0, true);
        }
        if g.due > 0 && g.men.iter().all(|m| m.making.is_none()) {
            let since = *g.since.get_or_insert(now);
            if now > since + COMES_MS {
                tracing::info!("gang: no place for {} more", g.due);
                g.due = 0;
            } else if spawn_allowed(image) {
                let p = spot(g.at, g.seed, him);
                g.at += 1;
                let eye = [him[0], him[1], him[2] + 0.7];
                let place = alley::good(image, p, him[2] - 1.0, false).filter(|z| now > since + HIDDEN_MS || ray(image, eye, [p[0], p[1], z + 1.0], 1).is_some());
                if let Some(z) = place {
                    let first = g.seed as usize + g.due;
                    let model = (0..PEOPLE.len()).map(|i| mm3(PEOPLE[(first + i) % PEOPLE.len()])).find(|&m| yes(IS_MODEL_IN_CDIMAGE, &[m]));
                    let turn = (p[0] - him[0]).atan2(him[1] - p[1]).to_degrees();
                    if let Some((task, pin)) = model.and_then(|m| staff::ask(image, maker, m, [p[0], p[1], z, turn])) {
                        g.men.push(Thug { making: Some((task, pin, now)), whole: 1, ..Thug::default() });
                        g.due -= 1;
                    }
                }
            }
        }
        let leaves = g.leaves;
        let mut away = false;
        g.men.retain_mut(|m| {
            if let Some((task, pin, since)) = &mut m.making {
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return true };
                m.making = None;
                if e == [0; 2] {
                    tracing::warn!("gang: one was not made (status {status})");
                    return false;
                }
                let [a, b] = e;
                m.ped = e;
                for (native, on) in [(MISSION_ENTITY, 1u64), (BLOCK_EVENTS, 1), (KEEP_TASK, 1)] {
                    call(image + native, &[a, b, on, 1]);
                }
                call(image + SET_REL, &[a, b, ENEMY]);
                call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
                hits::tough(image, e);
                // (Several at once: each no better a shot than the buyer.)
                call(image + ACCURACY, &[a, b, 15]);
            }
            let [a, b] = m.ped;
            if !yes(DOES_EXIST, &m.ped) {
                return false;
            }
            let at = unplace(&call(image + GET_COORDS, &[a, b, 1]));
            let far = (at[0] - him[0]).hypot(at[1] - him[1]);
            if (m.down || leaves) && far > GONE_M {
                let mut h = m.ped;
                call(image + MISSION_ENTITY, &[a, b, 1, 1]);
                call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
                return false;
            }
            if m.down || leaves && m.told == u64::MAX {
                return true;
            }
            if leaves {
                m.told = u64::MAX;
                call(image + CLEAR_TASKS, &[a, b, 1, 0]);
                call(image + WANDER, &[a, b, u64::from(10.0f32.to_bits()), 10]);
                return true;
            }
            let health = call(image + HEALTH, &m.ped)[0] as i32;
            m.whole = m.whole.max(health);
            if yes(DEAD_OR_DYING, &[a, b, 1]) || yes(IS_DEAD, &[a, b, 0]) || spent(health, m.whole) || health < m.whole && alley::floored(image, m.ped) {
                tracing::info!("gang: one is down (health {health} of {})", m.whole);
                m.down = true;
                return true;
            }
            away |= far > LETS_GO;
            if now >= m.told + 2_000 {
                let first = m.told == 0;
                m.told = now;
                let fights = image + hits::IN_COMBAT != 0 && yes(hits::IN_COMBAT, &[a, b, me[0], me[1]]);
                if first || !fights {
                    let (held, gun) = super::guards::draws(image, m.ped);
                    tracing::info!("gang: one at {far:.0} m goes for him, held {held:08x}, best {gun:08x}");
                    call(image + COMBAT_PED, &[a, b, me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                }
            }
            true
        });
        // (He got away from one of them: they give up.)
        if away {
            (g.due, g.leaves) = (0, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_come_for_more_money() {
        assert_eq!([1_000, 5_780, 9_000, 19_230].map(size), [2, 2, 3, 4]);
    }

    #[test]
    fn they_come_from_all_sides() {
        let him = [100.0, -50.0, 3.0];
        let mut all: Vec<[i32; 2]> = (0..24).map(|k| spot(k, 0, him).map(|v| (v * 10.0).round() as i32)).collect();
        for (k, p) in (0..24).map(|k| (k, spot(k, 77, him))) {
            assert!(((p[0] - him[0]).hypot(p[1] - him[1]) - RINGS[k / 8]).abs() < 0.01);
        }
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 24);
    }
}
