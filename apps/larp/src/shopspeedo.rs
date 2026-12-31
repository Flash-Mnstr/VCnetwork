//! The speedometer's readings (the owner, 2026-12-31: "design a simple
//! speedometer", "in the middle of the screen bottom"; his pick: small, see
//! through, Vice City colours). Read here some ten times a second while he
//! drives, drawn by the DLL's own window (phonemod-hle overlay/speedo.rs).

use super::{call, unplace};
use crate::modaddr::Addr;
use crate::shopconfig::{self as cfg, K};
use larp_hle::overlay::speedo::{self, Reading};
use std::sync::Mutex;

const VEHICLE_USING: Addr = Addr(0x4bf_5050);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);
const ENTITY_SPEED: Addr = Addr(0x3c0_a900);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
/// Where an entity is in memory, by its handle; 0 for one that is gone. (The
/// title's PED_RESOLVE asks this one, then for the kind.)
const ENTITY_RESOLVE: Addr = Addr(0x437_2d0);
/// The engines of a vehicle, by the id its parts are found by; 0 for none.
/// What is where in it: Kerosene, src/drivetrain_car.cpp (MIT, NOTICE.txt).
const ENGINE_OF: Addr = Addr(0x505_72a0);
/// So often the road's limit is asked for.
const LIMIT_MS: u64 = 700;
const STEP_MS: u64 = 80;

type Entity = [u64; 2];

struct State {
    next: u64,
    limit_at: u64,
    limit: f32,
    told: bool,
}
static STATE: Mutex<State> = Mutex::new(State { next: 0, limit_at: 0, limit: -1.0, told: false });

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_bits(super::u32_at(b, at))
}

/// How far up its range an engine is, by what it does now and its most (both
/// in radians a second); none for numbers no engine has.
fn revs(now: f32, most: f32) -> Option<f32> {
    let rpm = 60.0 / std::f32::consts::TAU;
    ((1_000.0..=25_000.0).contains(&(most * rpm)) && (0.0..=40_000.0).contains(&(now * rpm))).then(|| (now / most).clamp(0.0, 1.0))
}

/// # Safety
/// On a script thread; `v` exists.
unsafe fn engine(image: usize, v: Entity) -> Option<f32> {
    if image + ENTITY_RESOLVE == 0 || image + ENGINE_OF == 0 {
        return None;
    }
    // SAFETY: by contract; both only look things up, and what they give is
    // read with a check.
    unsafe {
        let resolve: extern "win64" fn(*const u64) -> usize = std::mem::transmute(image + ENTITY_RESOLVE);
        let parts: extern "win64" fn(u32) -> usize = std::mem::transmute(image + ENGINE_OF);
        let at = resolve(v.as_ptr());
        let id = super::read(at + 0x9c, 4).map(|b| super::u32_at(&b, 0))?;
        let of = parts(id);
        let head = super::read(of + 0xec, 12)?;
        if !(1..=16).contains(&super::u32_at(&head, 0)) {
            return None;
        }
        let first = super::read(super::u64_at(&head, 4) as usize, 0x78)?;
        revs(f32_at(&first, 0x34), f32_at(&first, 0x70))
    }
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, me: Entity, now: u64) {
    if cfg::int(K::SPEEDOMETER) == 0 || !crate::modsave::ready() || [VEHICLE_USING, PED_IN_SEAT, ENTITY_SPEED, GET_COORDS].iter().any(|&a| image + a == 0) {
        return;
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if now < s.next {
        return;
    }
    s.next = now + STEP_MS;
    // SAFETY: by contract, throughout; the handles were read just now.
    unsafe {
        let v = call(image + VEHICLE_USING, &[me[0], me[1], 0]);
        let v = [v[0], v[1]];
        if v == [0; 2] {
            return;
        }
        let d = call(image + PED_IN_SEAT, &[v[0], v[1], u64::from(u32::MAX)]);
        // (The pause menu: the clock stands.)
        if [d[0], d[1]] != me || crate::shopclock::standing() {
            return;
        }
        let speed = f32::from_bits(call(image + ENTITY_SPEED, &v)[0] as u32);
        if !speed.is_finite() {
            return;
        }
        if now >= s.limit_at {
            s.limit_at = now + LIMIT_MS;
            let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            s.limit = if speed < 7.0 || super::police::in_mission() { -1.0 } else { super::police::road_limit(image, him) };
        }
        let engine = engine(image, v);
        let fuel = super::lottest::copy::fuel_now(image, v);
        if !s.told {
            s.told = true;
            tracing::info!("speedometer: {speed:.1} m/s, engine at {engine:?} of its range, fuel {fuel:.2}, limit {:.1} m/s", s.limit);
        }
        speedo::set(Reading { mph: (speed / 0.447_04).round() as u32, revs: engine.unwrap_or(0.0), fuel, over: super::police::star_speed(speed, s.limit) });
    }
}

#[test]
fn an_engine_is_between_nothing_and_its_most() {
    // 3,000 of 6,500 a minute.
    let r = |rpm: f32| rpm / 60.0 * std::f32::consts::TAU;
    assert!((revs(r(3_000.0), r(6_500.0)).unwrap() - 3.0 / 6.5).abs() < 1e-3);
    assert_eq!(revs(r(7_000.0), r(6_500.0)), Some(1.0));
    assert_eq!(revs(0.0, r(6_500.0)), Some(0.0));
    for (now, most) in [(1.0, 0.0), (1.0, f32::NAN), (f32::NAN, 600.0), (-5.0, 600.0), (1.0, 1e9)] {
        assert_eq!(revs(now, most), None);
    }
}
