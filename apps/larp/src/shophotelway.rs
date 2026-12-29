//! The mod's own way up to the Y Hotel suite, for him who rents it. Down he takes the
//! game's own elevator, which works (his log, 2026-12-28 09:11 UTC; the owner: "remove
//! prompts including the balcony prompt and leave prompt"). A way down of ours is only
//! for him whose rent ends while he is up there.
//!
//! In Chapter 5 the game's own elevators give no prompt there, with the home's
//! entry, property and mark all on, also after a load (2026-12-28). The owner:
//! "if anything add an enter hotel promp by the elevatir", "infront of reception
//! is better since theres multiple elevator".

use super::*;
use crate::shopestate::hotel::LOBBY;

/// Where he can go up: at the game's icon by the front, and further in, where
/// he stood trying the elevators. Both walked on by him (his log). Standing height.
const UP: [[f32; 3]; 2] = [[1960.68, 1570.41, 4.63], [1943.98, 1586.68, 4.62]];
/// Where he comes in: a Chapter 4 save has him standing there.
const SUITE: [f32; 3] = [2006.98, 1595.93, 25.72];
/// The way down for him who doesn't rent any more: in the room, and at both ends of
/// the balcony (at the second the game starts him after a load), whose door is locked then.
const DOWN: [[f32; 3]; 3] = [SUITE, [2001.70, 1599.50, 25.80], [2014.80, 1597.14, 25.81]];

#[derive(Clone, Copy, Debug, PartialEq)]
enum To {
    Up,
    Down,
}
/// Metres from a place that its line shows.
const UP_REACH: f32 = 3.5;

#[derive(Clone, Copy, Debug)]
struct Trip {
    to: To,
    since: u64,
    interior: i32,
    scene: bool,
    generation: u64,
}

static TRIP: Mutex<Option<Trip>> = Mutex::new(None);

/// What is offered at `pos`: up or down, and how far its place is.
fn spot(pos: [f32; 3], rents: bool, ours: bool, reach: f32) -> Option<(To, f32)> {
    let near = |list: &[[f32; 3]], reach: f32| {
        list.iter().filter(|p| (pos[2] - p[2]).abs() < 2.5).map(|p| flat(pos, [p[0], p[1], p[2], 0.0])).filter(|d| *d < reach).min_by(f32::total_cmp)
    };
    // Nobody is shut in up there when the rent ends; never a line for him who rents.
    // (Not in Chapter 4, when the suite is the story's and its elevators run.)
    if let Some(d) = near(&DOWN, reach).filter(|_| !rents && ours) {
        return Some((To::Down, d));
    }
    near(&UP, UP_REACH).filter(|_| rents).map(|d| (To::Up, d))
}

/// Offers the line and makes the trip. Only while no other home's door is near.
///
/// # Safety
/// As `call`, on the script thread.
pub(super) unsafe fn run(image: usize, me: [u64; 2], pos: [f32; 3], now: u64, pressed: bool, in_vehicle: bool) {
    let mut trip = TRIP.lock().unwrap_or_else(|e| e.into_inner());
    let generation = crate::modsave::generation() as u64;
    let line = |what: Option<(f32, String)>| crate::shopprompt::offer(Source::Door, what);
    // SAFETY: by contract, throughout; the natives as in `step`.
    unsafe {
        let Some(t) = *trip else {
            let ready = crate::modsave::ready() && in_settings(HOTEL) && !in_vehicle;
            let rents = crate::shoplease::lives(HOTEL);
            let far_off = flat(pos, [LOBBY[0], LOBBY[1], 0.0, 0.0]) > 100.0;
            if !ready || far_off {
                line(None);
                return;
            }
            // Beside a bed or a fridge of the game's the way down reaches 1 m only.
            let reach = if crate::shophome::any_game_prompt_now(image) { 1.0 } else { NEAR };
            let Some((to, d)) = spot(pos, rents, crate::shopestate::hotel::offered(), reach) else {
                line(None);
                return;
            };
            if !pressed {
                line(Some((d, match to {
                    To::Up => "Hold Y   Enter Y Hotel suite",
                    To::Down => "Hold Y   Leave Y Hotel suite",
                }.to_owned())));
                return;
            }
            let (mut interior, mut scene) = (0, false);
            if to != To::Down {
                let p = place([SUITE[0], SUITE[1], SUITE[2], 0.0]);
                interior = call(image + GET_INTERIOR_AT_COORDS, &[p[0], p[1]])[0] as i32;
                if interior != 0 {
                    call(image + PIN_INTERIOR, &[interior as u32 as u64]);
                }
                call(image + REQUEST_COLLISION_AT_COORD, &[p[0], p[1]]);
            } else {
                let p = place([UP[0][0], UP[0][1], UP[0][2], 0.0]);
                call(image + REQUEST_COLLISION_AT_COORD, &[p[0], p[1]]);
                scene = call(image + LOAD_SCENE_SPHERE, &[p[0], p[1], u64::from(50f32.to_bits()), 0])[0] & 0xff != 0;
            }
            tracing::info!("hotel way: Y at {pos:.1?}, {to:?}, interior {interior:#x}, load scene {scene}");
            *trip = Some(Trip { to, since: now, interior, scene, generation });
            line(Some((0.0, "One moment.".to_owned())));
            return;
        };
        let end = |trip: &mut Option<Trip>| {
            if t.interior != 0 {
                call(image + UNPIN_INTERIOR, &[t.interior as u32 as u64]);
            }
            if t.scene {
                call(image + LOAD_SCENE_STOP, &[]);
            }
            crate::shophome::door_light();
            line(None);
            *trip = None;
        };
        // Another save, or a car meanwhile: nobody is moved.
        if t.generation != generation || in_vehicle {
            end(&mut trip);
            return;
        }
        let dark = crate::shophome::door_dark(image, now, t.since);
        let late = now >= t.since + READY_WAIT_MS;
        if t.to != To::Down {
            let mut interior = t.interior;
            if interior == 0 {
                let p = place([SUITE[0], SUITE[1], SUITE[2], 0.0]);
                call(image + REQUEST_COLLISION_AT_COORD, &[p[0], p[1]]);
                interior = call(image + GET_INTERIOR_AT_COORDS, &[p[0], p[1]])[0] as i32;
                if interior != 0 {
                    call(image + PIN_INTERIOR, &[interior as u32 as u64]);
                    *trip = Some(Trip { interior, ..t });
                    return;
                }
            }
            let ready = interior != 0 && call(image + IS_INTERIOR_READY, &[interior as u32 as u64])[0] & 0xff != 0;
            if dark && ready {
                put(image, me, [SUITE[0], SUITE[1], SUITE[2] - 0.7, 0.0]);
                tracing::info!("hotel way: in after {} ms (interior {interior:#x})", now - t.since);
                end(&mut trip);
            } else if late {
                // Never into a room that isn't there: he would fall.
                tracing::warn!("hotel way: the suite is not ready (interior {interior:#x}), he stays down");
                larp_hle::settings::shop::status("The suite is still loading. Try again in a moment.");
                end(&mut trip);
            }
        } else {
            let loaded = t.scene && call(image + IS_LOAD_SCENE_LOADED, &[])[0] & 0xff != 0;
            if dark && (loaded || !t.scene) || late {
                put(image, me, [UP[0][0], UP[0][1], UP[0][2] - 0.7, 302.7]);
                tracing::info!("hotel way: down after {} ms (loaded {loaded})", now - t.since);
                end(&mut trip);
            }
        }
        if trip.is_some() {
            line(Some((0.0, "One moment.".to_owned())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_for_him_who_rents_and_down_only_when_the_rent_is_over() {
        for p in UP {
            assert_eq!(spot(p, true, true, NEAR).map(|s| s.0), Some(To::Up));
            assert!(spot(p, false, true, NEAR).is_none());
            // Not on the floors above it.
            assert!(spot([p[0], p[1], p[2] + 4.0], true, true, NEAR).is_none());
        }
        for p in DOWN {
            assert!(spot(p, true, true, NEAR).is_none(), "the game's own elevator and door");
            assert_eq!(spot(p, false, true, NEAR).map(|s| s.0), Some(To::Down));
            assert!(spot(p, false, false, NEAR).is_none());
        }
    }
}
