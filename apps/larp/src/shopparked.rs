//! Cars stay where he parks them at Jason's house in Key Lento, over a save
//! and a load too: his own and those that are not (the owner, 2026-12-27).
//!
//! As the persistent-vehicle mods of the last game do it (Persistence 1.8:
//! the spot saved on getting out, taken away far off and made again when he
//! comes back, the game's own copy taken over instead of a second one):
//! - the title's own car of an item of his is left to the title. Only if it is
//!   not there some seconds after he came back is it made anew, with its look
//!   (shoplotcopy.rs), and tied to its item;
//! - one that is not his is the mod's from the moment he parks it, so that the
//!   title does not clear it away; it is the title's again as he drives it off;
//! - far off those made here are taken away.
//!
//! Never two of one item ("they are getting duplicated ... when using scooter
//! bros"): the title makes a new car for the item when Scooter Bros brings it,
//! wherever he is, and leaves one that stands about already. So the newer one
//! counts: the parked one goes, and its place at the house with it, until he
//! parks the car there again. (The same if he drives another of it, or if the
//! one made here is still out in the town.)

use super::copy::{self, Record};
use super::lot::{look, tie};
use super::{
    call, place, poll, start_vehicle, unplace, DELETE_VEHICLE, DOES_EXIST, ENGINE_ON, FREEZE, GET_COORDS, HAS_MODEL_LOADED, MISSION_ENTITY, MODEL_RELEASE,
    REQUEST_MODEL, SET_COORDS_NO_OFFSET, SET_ROTATION,
};
use crate::modaddr::Addr;
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];
type Pos = [f32; 3];
/// An item of his: the inventory and the GUID.
type Own = (u32, [u32; 4]);

/// Jason's house, and how far round it a car counts as parked at home.
const HOUSE: [f32; 2] = [-2350.0, -5536.6];
const RANGE: f32 = 80.0;

/// The garage of the Waning Sands house, once it is his (the owner, 2026-12-30:
/// "any car jason owns when called spawns here and stays here make sure it
/// doesnt duplicate"): its middle on the floor. Since 2026-12-31
/// only a place to park, for any car.
const GARAGE: Pos = [-18.79, 3511.87, 2.71];
const GARAGE_R: f32 = 2.8;
/// On its drive the game parks an SUV of the street ("make sure it doesnt").
/// What he parks there himself stays, his or not ("where cars should be parked
/// like random cars off the street"), as in the garage.
const DRIVE: Pos = [-21.40, 3505.75, 2.27];
const DRIVE_R: f32 = 3.5;
/// The parking spot beside Donnie's trailer, where the owner stood (2026-12-30:
/// "also parking spot where im standing", "how vanilla parking spots work like
/// the one infrontof the y hotel"). The game's are lots of an owned estate with
/// blip_parking on the map: what he parks there stays. A car that is called
/// comes to the street as the game has it, and if it is the one that stands
/// here, that one goes ("when calling the same car it gets removed from the
/// parking spot and put in the street", the owner, 2026-12-31 15:36 UTC).
const LOT: Pos = [-2674.51, -6044.29, 2.12];
const LOT_R: f32 = 3.2;

/// A place to park at a home of his: what he parks there stays, and the street's
/// cars are kept out of it. A car he calls is never put in ("jasons car gets
/// removed from garage and put infront of the house street", the owner,
/// 2026-12-31 15:42 UTC; dev313 to dev337 put it in).
#[derive(Clone, Copy)]
struct Yard {
    home: u32,
    at: Pos,
    has: fn(Pos) -> bool,
}
const YARDS: [Yard; 2] = [
    Yard { home: crate::shopentry::WANING_SANDS, at: GARAGE, has: at_waning },
    Yard { home: crate::shopentry::KEYS_TRAILER, at: LOT, has: in_lot },
];
/// The street's cars are kept off both while he is this near.
const VISIT: f32 = 200.0;
/// So long after he asked for a car on the phone it may come any moment.
const ASKED: u64 = 60_000;

/// Made when he is this near, taken away this far.
const COME: f32 = 250.0;
const GO: f32 = 320.0;
/// Let down on its wheels when the ground is sure to be there.
const LOOSE: f32 = 60.0;
/// The game has this long to bring its own.
const WAIT: u64 = 6_000;
const MOST: usize = 8;
/// A second one of an item is looked for this near him.
const SEEN: f32 = 150.0;
/// One made here and driven off is taken away when he is this far from it.
const LEFT: f32 = 800.0;
/// After a load the game sets the car he had last near the place where it puts
/// him (145 m from its place, the owner's Banshee of 2026-12-27, 06:13), and
/// a moment later than him: looked for this long.
const LOADED: u64 = 45_000;

const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const VEHICLE_USING: Addr = Addr(0x4bf_5050);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);
const GET_ROTATION: Addr = Addr(0x3c0_a7b0);
const SPEED: Addr = Addr(0x3c0_a900);
const ENTITY_MODEL: Addr = Addr(0x3c0_a460);
const INVENTORY_OF_PED: Addr = Addr(0x3e8_a2d0);
const SET_ITEM_FOR_ENTITY: Addr = Addr(0x3e9_0980);
const SET_INVINCIBLE: Addr = Addr(0x3c1_4370);
const IS_MISSION: Addr = Addr(0x3c0_d820);
const VEHICLE_RELEASE: Addr = Addr(0x3c1_3060);
const NEEDS_KEYS: Addr = Addr(0x4a9_3ea0);
const SET_OWNED: Addr = Addr(0x4a9_35a0);
const SET_STOLEN: Addr = Addr(0x4a9_3af0);
/// Whether a model is a boat, a plane or a helicopter.
const KINDS: [Addr; 3] = [Addr(0x4a8_97e0), Addr(0x4a8_98a0), Addr(0x4a8_9900)];

struct Kept {
    /// Counted up: only to tell them apart.
    id: u32,
    /// Its item, if it is a car of his.
    own: Option<Own>,
    at: Pos,
    /// Radians, as the title has it.
    turn: Pos,
    rec: Record,
    /// The car in the world, and whether it is the mod's (made here, or one
    /// that is not his).
    car: Option<Entity>,
    ours: bool,
    /// Held in the air until he is near.
    held: bool,
    /// Looks in a row at which his things had no such item.
    missing: u8,
}

struct Make {
    id: u32,
    step: u8,
    since: u64,
    task: usize,
    pin: [u64; 4],
    car: Entity,
    round: u32,
    last: (usize, usize),
    stuck: u32,
    finishes: u32,
}

struct State {
    /// Those he drove in this session (none of them is the street's).
    driven: Vec<Entity>,
    /// Cars near there that somebody drove on this visit.
    visit: Vec<Entity>,
    visit_next: u64,
    kept: Vec<Kept>,
    /// The car he sits in, its item, and whether he was at its wheel; and the
    /// one he just got out of.
    drives: Option<(Entity, Option<Own>, bool)>,
    left: Option<(Entity, Option<Own>, u64)>,
    make: Option<Make>,
    /// Made here for an item of his and driven off.
    away: Vec<(Entity, Own, u64)>,
    seen: u64,
    ids: u32,
    next: u64,
    look: u64,
    /// Since when he is near the house.
    near: Option<u64>,
    /// A save was read: until when the title's own copies are looked for.
    loaded: Option<u64>,
}

/// Where he was last seen, for the map.
static HERE: Mutex<Option<Pos>> = Mutex::new(None);
static STATE: Mutex<State> = Mutex::new(State { driven: Vec::new(), visit: Vec::new(), visit_next: 0, kept: Vec::new(), drives: None, left: None, make: None, away: Vec::new(), seen: 0, ids: 0, next: 0, look: 0, near: None, loaded: None });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// (The first number: the inventory, 0 for a car that is not his.)
fn line(k: &Kept) -> String {
    let who = k.own.map_or_else(|| format!("{:08x}", k.id), |(_, g)| g.map(|x| format!("{x:08x}")).join("-"));
    format!(
        "yard {:08x} {who} {:.3} {:.3} {:.3} {:.2} {:.2} {:.2} {}",
        k.own.map_or(0, |o| o.0), k.at[0], k.at[1], k.at[2], k.turn[0], k.turn[1], k.turn[2], copy::to_line("yard", &k.rec, &[])
    )
}

/// The title gives and takes a turn in radians, so that is what is kept.
/// (Until dev313 the one it gave was turned to radians once more as the car was
/// put back: a car left facing east came back facing north, across the garage.
/// Only what dev313 itself put in the garage was written in degrees.)
fn radians(turn: Pos) -> Pos {
    if turn.iter().any(|v| v.abs() > 6.4) { turn.map(f32::to_radians) } else { turn }
}

fn parse(line: &str) -> Option<Kept> {
    let (head, look) = line.split_once(" lot-rt ")?;
    let w: Vec<&str> = head.split_whitespace().collect();
    if w.len() != 9 || w[0] != "yard" {
        return None;
    }
    let n: Vec<f32> = w[3..].iter().filter_map(|x| x.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
    let inv = u32::from_str_radix(w[1], 16).ok()?;
    let own = if inv == 0 { None } else { Some((inv, w[2].split('-').filter_map(|x| u32::from_str_radix(x, 16).ok()).collect::<Vec<u32>>().try_into().ok()?)) };
    let &[x, y, z, p, r, h] = n.as_slice() else { return None };
    let turn = radians([p, r, h]);
    let (_, rec, _) = copy::from_line(&format!("lot-rt {look}"))?;
    (at_home([x, y, z]) && rec.model != 0).then_some(Kept { id: 0, own, at: [x, y, z], turn, rec, car: None, ours: false, held: false, missing: 0 })
}

pub(crate) fn save_lines() -> Vec<String> {
    state().kept.iter().map(line).collect()
}

/// (The cars of the world before are gone with it.)
pub(crate) fn restore(lines: &[String]) {
    let mut kept: Vec<Kept> = lines.iter().filter_map(|l| parse(l)).collect();
    kept.truncate(MOST);
    for (n, k) in kept.iter_mut().enumerate() {
        k.id = n as u32 + 1;
    }
    if !kept.is_empty() {
        tracing::info!("yard: {} car(s) parked at Jason's house in this save", kept.len());
    }
    let ids = kept.len() as u32;
    let loaded = (!kept.is_empty()).then_some(0);
    *state() = State { driven: Vec::new(), visit: Vec::new(), visit_next: 0, kept, drives: None, left: None, make: None, away: Vec::new(), seen: 0, ids, next: 0, look: 0, near: None, loaded };
}

fn off(a: Pos, b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn at_home(p: Pos) -> bool {
    off(p, HOUSE) < RANGE || at_waning(p) || in_lot(p)
}

fn at_waning(p: Pos) -> bool {
    in_garage(p) || in_drive(p)
}

fn in_lot(p: Pos) -> bool {
    off(p, [LOT[0], LOT[1]]) < LOT_R && (p[2] - LOT[2]).abs() < 2.5
}

/// The game's own icon at the places to park of the homes he owns, while he is
/// about.
pub(crate) fn markers() -> Vec<crate::shopmap::Marker> {
    use crate::shopmap::{Marker, Status, Want};
    let Some(here) = *HERE.lock().unwrap_or_else(|e| e.into_inner()) else { return Vec::new() };
    [(crate::shopentry::WANING_SANDS, DRIVE), (crate::shopentry::KEYS_TRAILER, LOT)]
        .into_iter()
        .enumerate()
        .filter(|(_, (home, at))| off(here, [at[0], at[1]]) < VISIT && crate::shopentry::owned(*home))
        .map(|(n, (_, at))| Marker::new(Want { key: 0x4f42_2000 | n as u32, at: [at[0], at[1], at[2] + 0.5], sprite: crate::shop::joaat(b"blip_parking"), label: 0 }, "Parking", Status::Destination))
        .collect()
}

fn in_drive(p: Pos) -> bool {
    off(p, [DRIVE[0], DRIVE[1]]) < DRIVE_R && (p[2] - DRIVE[2]).abs() < 2.5
}

fn in_garage(p: Pos) -> bool {
    off(p, [GARAGE[0], GARAGE[1]]) < GARAGE_R && (p[2] - GARAGE[2]).abs() < 2.0
}

/// Whether he asked for a car on the phone a moment ago.
fn asked() -> bool {
    match crate::shopphonepage::vehicle_request_ms() {
        0 => false,
        at => crate::shop::now_ms().saturating_sub(at) < ASKED,
    }
}

/// How far a car may be from its place before it is no longer kept there. The
/// one that was called may come only a few metres, to the street.
fn may_be_off(at: Pos, empty: bool, asked: bool) -> f32 {
    if (in_lot(at) || at_waning(at)) && asked { 3.0 } else if empty { 30.0 } else { 5.0 }
}

fn name(k: &Kept) -> String {
    k.own.map_or_else(|| format!("no. {} (not his)", k.id), |(_, g)| format!("no. {} ({:08x}:{:08x})", k.id, g[2], g[3]))
}

/// The item a car is tied to, if there is one.
///
/// # Safety
/// As `call`; it exists.
unsafe fn item(image: usize, e: Entity) -> Option<Own> {
    // SAFETY: by contract.
    let (inv, g) = unsafe { tie(image, e) };
    (inv & 0xf000_0000 == 0xc000_0000 && g != [0; 4] && unsafe { crate::shop::get_item(image, inv, g) }.is_some()).then_some((inv, g))
}

/// The title's again, as any car of the street.
///
/// # Safety
/// As `call`; it exists.
unsafe fn let_go(image: usize, k: &Kept, e: Entity) {
    // SAFETY: by contract.
    unsafe {
        if k.held {
            call(image + FREEZE, &[e[0], e[1], 0]);
            call(image + SET_INVINCIBLE, &[e[0], e[1], 0]);
        }
        let mut h = e;
        call(image + VEHICLE_RELEASE, &[h.as_mut_ptr() as u64]);
    }
}

/// # Safety
/// As `call`.
unsafe fn there(image: usize, e: Entity) -> bool {
    // SAFETY: by contract.
    e != [0; 2] && unsafe { call(image + DOES_EXIST, &e)[0] } & 0xff != 0
}

/// # Safety
/// As `call`; it exists.
unsafe fn pos(image: usize, e: Entity) -> Pos {
    // SAFETY: by contract.
    unplace(&unsafe { call(image + GET_COORDS, &[e[0], e[1], 1]) })
}

/// # Safety
/// As `call`; it exists.
unsafe fn empty(image: usize, e: Entity) -> bool {
    // SAFETY: by contract.
    let d = unsafe { call(image + PED_IN_SEAT, &[e[0], e[1], u64::from(u32::MAX)]) };
    d[0] == 0 && d[1] == 0
}

/// # Safety
/// As `call`; one of those made here, or nobody's.
unsafe fn remove(image: usize, e: Entity) {
    // SAFETY: by contract.
    unsafe {
        call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
        let mut h = e;
        call(image + DELETE_VEHICLE, &[h.as_mut_ptr() as u64]);
    }
}

/// # Safety
/// As `call`; it exists and nobody is in it.
unsafe fn put(image: usize, e: Entity, at: Pos, turn: Pos) {
    let (q, r) = (place(at), place(turn));
    // SAFETY: by contract.
    unsafe {
        call(image + SET_COORDS_NO_OFFSET, &[e[0], e[1], q[0], q[1], 0, 0, 0, 0]);
        call(image + SET_ROTATION, &[e[0], e[1], r[0], r[1], 2, 1]);
    }
}

/// On the rooms' maker thread, each of its ticks.
///
/// # Safety
/// As `call`, on the rooms' maker thread.
pub(in crate::shoprooms) unsafe fn tick(image: usize, native: usize, me: Entity, now: u64) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    if now < s.next || me == [0; 2] || !crate::modsave::ready() || image + GET_ROTATION == 0 || image + SET_ITEM_FOR_ENTITY == 0 {
        return;
    }
    s.next = now + 250;
    // SAFETY: by contract, throughout.
    unsafe {
        let here = pos(image, me);
        sits(image, me, s, now);
        parks(image, me, s, now);
        if now >= s.seen && !(s.kept.is_empty() && s.away.is_empty()) {
            s.seen = now + 1_000;
            seconds(image, here, s, now);
        }
        if s.loaded == Some(0) {
            s.loaded = Some(now + LOADED);
        }
        if s.loaded.is_some_and(|t| now < t) {
            back(image, here, s, now);
        } else {
            s.loaded = None;
        }
        garage(image, here, s, now);
        // (How far he is from the nearest of them.)
        let far = s.kept.iter().map(|k| off(here, [k.at[0], k.at[1]])).fold(f32::INFINITY, f32::min);
        if s.kept.is_empty() || far > GO {
            if let Some(m) = s.make.take_if(|m| m.step != 1) {
                call(image + MODEL_RELEASE, &[s.kept.iter().find(|k| k.id == m.id).map_or(0, |k| k.rec.model)]);
            }
            if s.make.is_none() {
                for k in s.kept.iter_mut().filter(|k| k.ours) {
                    if let Some(e) = k.car.take_if(|e| !there(image, *e) || empty(image, *e)) {
                        if there(image, e) {
                            remove(image, e);
                            tracing::info!("yard: {} put away, he is {far:.0} m off", name(k));
                        }
                        (k.ours, k.held) = (false, false);
                    }
                }
                s.near = None;
                return;
            }
        }
        if s.make.is_some() {
            makes(image, native, s, now);
            return;
        }
        if far > COME {
            return;
        }
        let since = *s.near.get_or_insert(now);
        for k in s.kept.iter_mut().filter(|k| k.held) {
            if let Some(e) = k.car.filter(|_| off(here, [k.at[0], k.at[1]]) < if at_waning(k.at) { 25.0 } else { LOOSE }) {
                call(image + FREEZE, &[e[0], e[1], 0]);
                call(image + SET_INVINCIBLE, &[e[0], e[1], 0]);
                k.held = false;
            }
        }
        if now < s.look {
            return;
        }
        s.look = now + 1_000;
        looks(image, me, s, since, now);
        if now < since + WAIT || crate::shopweather::mission() || s.left.is_some() {
            return;
        }
        let Some(k) = s.kept.iter().find(|k| k.car.is_none() && k.missing == 0 && off(here, [k.at[0], k.at[1]]) < COME) else { return };
        if !super::super::spawn_allowed(image) || !clear(image, k.at, k.turn[2], [0; 2]) {
            return;
        }
        // (One made here for that item is still out in the town.)
        if k.own.is_some_and(|o| s.away.iter().any(|a| a.1 == o)) {
            return;
        }
        call(image + REQUEST_MODEL, &[k.rec.model]);
        s.make = Some(Make { id: k.id, step: 0, since: now, task: 0, pin: [0; 4], car: [0; 2], round: 0, last: (0, 0), stuck: 0, finishes: 0 });
    }
}

/// Just after a load: the title may set the car he had last near the place
/// where it puts him. If that is one of those kept (the same model and plate),
/// it goes to its place instead of a second one.
///
/// # Safety
/// As `tick`.
unsafe fn back(image: usize, here: Pos, s: &mut State, now: u64) {
    // (About once a second.)
    if !(now / 250).is_multiple_of(4) || s.kept.is_empty() {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        for (model, at, entry) in super::super::vehicles_near(image, here, 400.0) {
            if !s.kept.iter().any(|k| k.rec.model == model) {
                continue;
            }
            let h = super::super::entity_handle(image, entry);
            let his = s.drives.is_some_and(|d| d.0 == h) || s.left.is_some_and(|l| l.0 == h);
            if h == [0; 2] || his || s.make.as_ref().is_some_and(|m| m.car == h) || !empty(image, h) {
                continue;
            }
            let own = item(image, h);
            let k = if own.is_some() {
                s.kept.iter_mut().find(|k| k.own == own && !(k.ours && k.car == Some(h)))
            } else if s.kept.iter().any(|k| k.car == Some(h)) {
                None
            } else {
                let Some(rec) = look(image, h) else { continue };
                s.kept.iter_mut().find(|k| k.own.is_none() && k.rec.model == model && k.rec.plate == rec.plate)
            };
            let Some(k) = k else { continue };
            let gap = off(at, [k.at[0], k.at[1]]).max((at[2] - k.at[2]).abs());
            if k.car == Some(h) && gap < 0.5 {
                continue;
            }
            if s.make.as_ref().is_some_and(|m| m.id == k.id) {
                continue;
            }
            if let Some(e) = k.car.filter(|&e| e != h && there(image, e)) {
                if !empty(image, e) {
                    continue;
                }
                remove(image, e);
            }
            if own.is_none() {
                call(image + MISSION_ENTITY, &[h[0], h[1], 1, 1]);
            }
            call(image + FREEZE, &[h[0], h[1], 1]);
            put(image, h, k.at, k.turn);
            (k.car, k.ours, k.held) = (Some(h), own.is_none(), true);
            tracing::info!("yard: after the load the game's own copy of {} stood at {at:.1?}, {gap:.1} m off: put in its place, now at {:.1?}", name(k), pos(image, h));
        }
    }
}

/// The street's cars are kept out of the places to park at his homes.
///
/// # Safety
/// As `tick`.
unsafe fn garage(image: usize, here: Pos, s: &mut State, now: u64) {
    *HERE.lock().unwrap_or_else(|e| e.into_inner()) = Some(here);
    let Some(y) = YARDS.into_iter().find(|y| off(here, [y.at[0], y.at[1]]) <= VISIT && crate::shopentry::owned(y.home)) else {
        s.visit.clear();
        return;
    };
    if now < s.visit_next || crate::shopweather::mission() {
        return;
    }
    s.visit_next = now + 1_000;
    let asked = asked();
    // SAFETY: by contract, throughout.
    unsafe {
        s.visit.retain(|&e| there(image, e));
        for (model, at, entry) in super::super::vehicles_near(image, y.at, 60.0) {
            let h = super::super::entity_handle(image, entry);
            if h == [0; 2] || s.drives.is_some_and(|d| d.0 == h) || s.left.is_some_and(|l| l.0 == h) || s.driven.contains(&h) || s.visit.contains(&h)
                || s.kept.iter().any(|k| k.car == Some(h)) || s.make.as_ref().is_some_and(|m| m.car == h) {
                continue;
            }
            if !empty(image, h) {
                s.visit.push(h);
                continue;
            }
            // (Just asked for: it may be his in a moment.)
            if (y.has)(at) && !asked && item(image, h).is_none() && call(image + IS_MISSION, &h)[0] & 0xff == 0 && tie(image, h).0 & 0xf000_0000 != 0xc000_0000 {
                remove(image, h);
                tracing::info!("garage: a street car ({model:#018x}) at {at:.1?} taken away");
            }
        }
    }
}

/// Another car of an item of his than the one that stands at the house (or
/// was driven off from there) is near him: Scooter Bros has brought it. The
/// old one goes.
///
/// # Safety
/// As `tick`.
unsafe fn seconds(image: usize, here: Pos, s: &mut State, now: u64) {
    let drives = s.drives.map(|d| d.0);
    // SAFETY: by contract, throughout.
    unsafe {
        s.away.retain(|&(e, _, model)| {
            if !there(image, e) {
                return false;
            }
            if Some(e) != drives && off(pos(image, e), [here[0], here[1]]) > LEFT && empty(image, e) {
                remove(image, e);
                tracing::info!("yard: one driven off from the house (model {model:#018x}) stands far behind him: taken away");
                return false;
            }
            true
        });
        // (Just after a load `back` sees to them.)
        if s.loaded.is_some() {
            return;
        }
        for (model, at, entry) in super::super::vehicles_near(image, here, SEEN) {
            if !s.kept.iter().any(|k| k.own.is_some() && k.rec.model == model) && !s.away.iter().any(|a| a.2 == model) {
                continue;
            }
            let h = super::super::entity_handle(image, entry);
            if h == [0; 2] || s.make.as_ref().is_some_and(|m| m.car == h) || s.kept.iter().any(|k| k.car == Some(h)) || s.away.iter().any(|a| a.0 == h) {
                continue;
            }
            // (Of two seen for the first time neither is known to be the old one.)
            let own = item(image, h);
            // (The title may tie it only once it is delivered: then the plate tells.)
            let plate = if own.is_none() { look(image, h).map(|r| r.plate) } else { None };
            let same = |o: Option<Own>, k: &Record| if own.is_some() { o == own } else { o.is_some() && k.model == model && Some(k.plate) == plate };
            if let Some(i) = own.and_then(|o| s.away.iter().position(|a| a.1 == o)) {
                let e = s.away[i].0;
                if Some(e) != drives && empty(image, e) {
                    remove(image, e);
                    s.away.remove(i);
                    tracing::info!("yard: a newer one of the car driven off from the house is at {at:.1?}: the older taken away");
                }
            }
            let Some(i) = s.kept.iter().position(|k| same(k.own, &k.rec)) else { continue };
            let k = &s.kept[i];
            // At the house as he comes, the title's own: `looks` takes it over.
            if at_home(at) && (k.car.is_none() || k.ours) && s.near.is_none_or(|t| now < t + WAIT + 4_000) && empty(image, h) {
                continue;
            }
            if let Some(e) = k.car.filter(|&e| there(image, e)) {
                if Some(e) == drives || !empty(image, e) {
                    continue;
                }
                remove(image, e);
            }
            tracing::info!("yard: another {} is at {at:.1?} (tied {}): the parked one taken away, no longer kept", name(k), own.is_some());
            s.kept.remove(i);
        }
    }
}

/// The car he sits in: one of these goes with him.
///
/// # Safety
/// As `tick`.
unsafe fn sits(image: usize, me: Entity, s: &mut State, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        if call(image + IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0])[0] & 0xff == 0 {
            if let Some((e, own, true)) = s.drives.take() {
                s.left = Some((e, own, now + 1_500));
            }
            return;
        }
        let v = call(image + VEHICLE_USING, &[me[0], me[1], 0]);
        let v = [v[0], v[1]];
        if !there(image, v) {
            return;
        }
        // (The tie is read once for each car he gets in.)
        if s.drives.is_none_or(|d| d.0 != v) {
            (s.drives, s.left) = (Some((v, item(image, v), false)), None);
            if !s.driven.contains(&v) {
                if s.driven.len() >= 32 {
                    s.driven.remove(0);
                }
                s.driven.push(v);
            }
        }
        let Some(d) = s.drives.as_mut() else { return };
        if !d.2 {
            let at_wheel = call(image + PED_IN_SEAT, &[v[0], v[1], u64::from(u32::MAX)]);
            d.2 = [at_wheel[0], at_wheel[1]] == me;
        }
        let own = d.1;
        let Some(i) = s.kept.iter().position(|k| k.car == Some(v) || (own.is_some() && k.own == own)) else { return };
        let k = &mut s.kept[i];
        if k.held && k.car == Some(v) {
            call(image + FREEZE, &[v[0], v[1], 0]);
            call(image + SET_INVINCIBLE, &[v[0], v[1], 0]);
            k.held = false;
        }
        // He sits in another of it than the one that stands there.
        if k.car != Some(v) {
            if let Some(e) = k.car.filter(|&e| there(image, e) && empty(image, e)) {
                remove(image, e);
                tracing::info!("yard: {}: he drives another of it: the parked one taken away", name(k));
            }
            (k.car, k.ours, k.held) = (Some(v), false, false);
        }
        if !at_home(pos(image, v)) {
            let k = s.kept.remove(i);
            match k.own {
                Some(o) if k.ours => s.away.push((v, o, k.rec.model)),
                None => let_go(image, &k, v),
                _ => {}
            }
            tracing::info!("yard: {} drove off: not parked at the house any more", name(&k));
        }
    }
}

/// He got out of a car at the house: it is kept there.
///
/// # Safety
/// As `tick`.
unsafe fn parks(image: usize, me: Entity, s: &mut State, now: u64) {
    let Some((e, _, due)) = s.left else { return };
    if now < due {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        if !there(image, e) {
            s.left = None;
            return;
        }
        let at = pos(image, e);
        if !at_home(at) || !empty(image, e) {
            s.left = None;
            return;
        }
        if f32::from_bits(call(image + SPEED, &e)[0] as u32) > 0.3 && now < due + 10_000 {
            return;
        }
        s.left = None;
        let model = call(image + ENTITY_MODEL, &e)[0];
        let own = item(image, e);
        if own.is_some_and(|o| o.0 != call(image + INVENTORY_OF_PED, &me)[0] as u32) {
            tracing::info!("yard: model {model:#018x} is in someone else's things: not kept");
            return;
        }
        // (A mission's own cars are the mission's.)
        if (own.is_none() && crate::shopweather::mission()) || crate::shopphone::aircraft_model(model) || KINDS.iter().any(|q| call(image + *q, &[model])[0] & 0xff != 0) {
            return;
        }
        if at_waning(at) && !crate::shopentry::owned(crate::shopentry::WANING_SANDS) {
            return;
        }
        if in_lot(at) && !crate::shopentry::owned(crate::shopentry::KEYS_TRAILER) {
            return;
        }
        let Some(rec) = look(image, e) else {
            tracing::warn!("yard: model {model:#018x} could not be read: not kept");
            return;
        };
        let turn = unplace(&call(image + GET_ROTATION, &[e[0], e[1], 2]));
        let was = s.kept.iter().position(|k| k.car == Some(e) || (own.is_some() && k.own == own)).map(|i| s.kept.remove(i));
        if let Some(old) = was.as_ref().and_then(|k| k.car).filter(|&o| o != e && there(image, o) && empty(image, o)) {
            remove(image, old);
            tracing::info!("yard: an older one of it stood there: taken away");
        }
        let out = s.away.iter().position(|a| a.0 == e).map(|i| s.away.remove(i));
        if s.kept.len() >= MOST {
            tracing::info!("yard: full ({MOST}): not kept");
            larp_hle::settings::shop::status("Keys Beach House is full. This car will not stay.");
            return;
        }
        let ours = own.is_none() || out.is_some() || was.as_ref().is_some_and(|k| k.ours && k.car == Some(e));
        let id = was.map_or_else(
            || {
                s.ids += 1;
                s.ids
            },
            |k| k.id,
        );
        if own.is_none() {
            call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
        }
        let k = Kept { id, own, at, turn, rec, car: Some(e), ours, held: false, missing: 0 };
        tracing::info!("yard: {} (model {model:#018x}) parked at {at:.2?} turned {turn:.2?}, {} items; the mod's {ours}, {} at the house", name(&k), k.rec.items.len(), s.kept.len() + 1);
        s.kept.push(k);
        larp_hle::settings::shop::status(if in_garage(at) { "Parked in the garage. This car stays here." } else if in_drive(at) { "Parked in the driveway. This car stays here." } else if in_lot(at) { "Parked by the trailer. This car stays here." } else { "Parked at Keys Beach House. This car stays here." });
    }
}

/// Which of them are there, whose they are, and where they stand.
///
/// # Safety
/// As `tick`.
unsafe fn looks(image: usize, me: Entity, s: &mut State, since: u64, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let drives = s.drives.map(|d| d.0);
        // (Just got out of: `parks` takes its new place.)
        let left = s.left.map(|l| l.0);
        let his = call(image + INVENTORY_OF_PED, &me)[0] as u32;
        let mut gone = false;
        s.kept.retain_mut(|k| {
            if let Some((inv, g)) = k.own {
                k.missing = if crate::shop::get_item(image, inv, g).is_some() { 0 } else { k.missing + 1 };
                // (For a while after a load, or with the other one, his things may not be there.)
                if his != inv || k.missing < 10 {
                    k.missing = k.missing.min(9);
                } else {
                    if let Some(e) = k.car.filter(|&e| k.ours && Some(e) != drives && there(image, e)) {
                        remove(image, e);
                    }
                    tracing::info!("yard: {} is not his any more: not kept", name(k));
                    return false;
                }
            }
            let Some(e) = k.car else { return true };
            if !there(image, e) {
                tracing::info!("yard: {} is gone (the mod's {})", name(k), k.ours);
                (k.car, k.ours, k.held, gone) = (None, false, false, true);
                return true;
            }
            if k.own.is_none() {
                if let Some(o) = item(image, e) {
                    k.own = Some(o);
                    tracing::info!("yard: {} is his own now", name(k));
                }
            }
            // The title took it somewhere, or somebody drives it off for him.
            let moved = off(pos(image, e), [k.at[0], k.at[1]]);
            let empty = empty(image, e);
            if !empty && k.held {
                call(image + FREEZE, &[e[0], e[1], 0]);
                call(image + SET_INVINCIBLE, &[e[0], e[1], 0]);
                k.held = false;
            }
            if Some(e) != drives && Some(e) != left && s.loaded.is_none() && moved > may_be_off(k.at, empty, k.own.is_some() && asked()) {
                if k.ours {
                    let_go(image, k, e);
                }
                tracing::info!("yard: {} was taken {moved:.0} m from its place (empty {empty}): no longer kept", name(k));
                return false;
            }
            true
        });
        if gone {
            // (The game may be about to bring it again.)
            s.near = Some(now);
        }
        // The title brought its own as he came: that one instead of one made here.
        for (model, at, entry) in super::super::vehicles_near(image, [HOUSE[0], HOUSE[1], 0.0], RANGE).into_iter().chain(super::super::vehicles_near(image, GARAGE, GARAGE_R)).chain(super::super::vehicles_near(image, DRIVE, DRIVE_R)).chain(super::super::vehicles_near(image, LOT, LOT_R)) {
            if !s.kept.iter().any(|k| k.own.is_some() && k.rec.model == model) {
                continue;
            }
            let h = super::super::entity_handle(image, entry);
            if h == [0; 2] || s.kept.iter().any(|k| k.car == Some(h)) {
                continue;
            }
            let Some(own) = item(image, h) else { continue };
            let Some(k) = s.kept.iter_mut().find(|k| k.own == Some(own)) else { continue };
            if let Some(e) = k.car {
                if !k.ours || Some(e) == drives || !empty(image, e) {
                    continue;
                }
                remove(image, e);
                tracing::info!("yard: the game brought its own {}: the one made here taken away", name(k));
            }
            (k.car, k.ours, k.held) = (Some(h), false, false);
            let moves = Some(h) != drives && now < since + WAIT + 4_000 && at_home(at) && off(at, [k.at[0], k.at[1]]) > 1.0 && empty(image, h);
            tracing::info!("yard: {} is there, the game's own, {:.1} m from its place; put back {moves}", name(k), off(at, [k.at[0], k.at[1]]));
            if moves {
                put(image, h, k.at, k.turn);
            } else if Some(h) != drives && empty(image, h) {
                // (It stays where it is.)
                (k.at, k.turn) = (at, unplace(&call(image + GET_ROTATION, &[h[0], h[1], 2])));
            }
        }
        // Pushed a little: it stays where it is now.
        for k in s.kept.iter_mut().filter(|k| !k.held && s.loaded.is_none()) {
            let Some(e) = k.car.filter(|&e| Some(e) != drives && empty(image, e)) else { continue };
            let at = pos(image, e);
            let moved = off(at, [k.at[0], k.at[1]]);
            if moved > 0.3 && moved < 30.0 && at_home(at) && f32::from_bits(call(image + SPEED, &e)[0] as u32) < 0.1 {
                k.at = at;
                k.turn = unplace(&call(image + GET_ROTATION, &[e[0], e[1], 2]));
            }
        }
    }
}

/// Whether a car standing at `p` would touch one put at `at`, facing `turn`
/// (radians): two car lengths long, a car and a half wide, whichever way it
/// stands.
fn touches(p: Pos, at: Pos, turn: f32) -> bool {
    let d = [p[0] - at[0], p[1] - at[1]];
    let along = -turn.sin() * d[0] + turn.cos() * d[1];
    let across = turn.cos() * d[0] + turn.sin() * d[1];
    (p[2] - at[2]).abs() < 3.0 && (along.abs() < 5.4 && across.abs() < 2.2 || d[0].hypot(d[1]) < 3.4)
}

/// Whether its place is free ("make sure it doesnt spawn on top of another car",
/// the owner, 2026-12-31); an empty car of the street's is taken away. `it` is
/// the one that is to go there.
///
/// # Safety
/// As `tick`.
unsafe fn clear(image: usize, at: Pos, turn: f32, it: Entity) -> bool {
    // SAFETY: by contract, throughout.
    unsafe {
        super::super::vehicles_near(image, at, 6.0).into_iter().filter(|(_, p, _)| touches(*p, at, turn)).all(|(model, _, entry)| {
            let h = super::super::entity_handle(image, entry);
            if h == [0; 2] || h == it {
                return true;
            }
            if call(image + IS_MISSION, &h)[0] & 0xff != 0 || tie(image, h).0 & 0xf000_0000 == 0xc000_0000 || !empty(image, h) {
                return false;
            }
            remove(image, h);
            tracing::info!("yard: a street car ({model:#018x}) stood in the place: taken away");
            true
        })
    }
}

/// The next step of the car being made.
///
/// # Safety
/// As `tick`.
unsafe fn makes(image: usize, native: usize, s: &mut State, now: u64) {
    let Some(mut m) = s.make.take() else { return };
    let Some(k) = s.kept.iter_mut().find(|k| k.id == m.id) else {
        // (It went from the list meanwhile.)
        // SAFETY: by contract; made here.
        unsafe {
            if m.step == 1 {
                match poll(image, m.task, &mut m.pin, m.since, now) {
                    Some((e, _)) if e != [0; 2] => remove(image, e),
                    Some(_) => {}
                    None => s.make = Some(m),
                }
            } else if there(image, m.car) && s.drives.is_none_or(|d| d.0 != m.car) {
                remove(image, m.car);
            }
        }
        return;
    };
    if now < m.since && m.step > 1 {
        s.make = Some(m);
        return;
    }
    let model = k.rec.model;
    // SAFETY: by contract, throughout.
    unsafe {
        if m.step > 1 && !there(image, m.car) {
            tracing::warn!("yard: {} went while it was made", m.id);
            call(image + MODEL_RELEASE, &[model]);
            (k.car, k.ours, k.held) = (None, false, false);
            s.near = Some(now);
            return;
        }
        match m.step {
            0 => {
                if call(image + HAS_MODEL_LOADED, &[model])[0] & 0xff == 0 && now < m.since + 15_000 {
                    s.make = Some(m);
                    return;
                }
                let Some((task, pin)) = start_vehicle(image, native, model, [k.at[0], k.at[1], k.at[2], k.turn[2].to_degrees()]) else {
                    tracing::warn!("yard: {} was not started", m.id);
                    call(image + MODEL_RELEASE, &[model]);
                    // (Tried again a while later.)
                    s.near = Some(now + 20_000);
                    return;
                };
                (m.task, m.pin, m.since, m.step) = (task, pin, now, 1);
            }
            1 => {
                let Some((e, status)) = poll(image, m.task, &mut m.pin, m.since, now) else {
                    s.make = Some(m);
                    return;
                };
                if e == [0; 2] {
                    tracing::warn!("yard: {} was not made (status {status})", m.id);
                    call(image + MODEL_RELEASE, &[model]);
                    s.near = Some(now + 20_000);
                    return;
                }
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                put(image, e, k.at, k.turn);
                call(image + FREEZE, &[e[0], e[1], 1]);
                call(image + ENGINE_ON, &[e[0], e[1], 0, 1, 0]);
                call(image + SET_INVINCIBLE, &[e[0], e[1], 1]);
                call(image + NEEDS_KEYS, &[e[0], e[1], 0]);
                call(image + SET_OWNED, &[e[0], e[1], 1]);
                call(image + SET_STOLEN, &[e[0], e[1], 0]);
                (k.car, k.ours, k.held) = (Some(e), true, true);
                (m.car, m.since, m.step) = (e, now + 500, 2);
            }
            2 => match copy::restore_round(image, m.car, &k.rec, &mut m.round, &mut m.last, &mut m.stuck) {
                copy::Round::Again => m.since = now + 500,
                copy::Round::Done(_) => m.step = 3,
            },
            _ => {
                copy::finish_pub(image, m.car, &k.rec);
                m.finishes += 1;
                m.since = now + 500;
                let d = look(image, m.car).map(|r| copy::differences(&k.rec, &r)).unwrap_or_default();
                if !d.is_empty() && m.finishes < 40 {
                    s.make = Some(m);
                    return;
                }
                let e = m.car;
                // His item's own car from now on.
                if let Some((inv, g)) = k.own {
                    let key = [g[0], g[1], g[2], g[3], 0, 0, 0, 0];
                    call(image + SET_ITEM_FOR_ENTITY, &[u64::from(inv), e[0], e[1], key.as_ptr() as u64]);
                    call(image + SET_OWNED, &[e[0], e[1], 1]);
                    call(image + SET_STOLEN, &[e[0], e[1], 0]);
                }
                call(image + MODEL_RELEASE, &[model]);
                tracing::info!("yard: {} stands at the house again at {:.2?}, tied {}, {} differences {}", name(k), pos(image, e), k.own == item(image, e), d.len(), d.join("; "));
                return;
            }
        }
        s.make = Some(m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_put_on_top_of_another_car() {
        let turn = 75.3_f32.to_radians();
        let by = |along: f32, across: f32| [LOT[0] - turn.sin() * along + turn.cos() * across, LOT[1] + turn.cos() * along + turn.sin() * across, LOT[2]];
        // In it, half in it from the front or the back, across it.
        for (a, b) in [(0.0, 0.0), (4.5, 0.5), (-4.5, -0.5), (1.0, 3.0)] {
            assert!(touches(by(a, b), LOT, turn), "{a} {b}");
        }
        // Beside it, or a car length on.
        for (a, b) in [(0.0, 3.6), (6.0, 0.0)] {
            assert!(!touches(by(a, b), LOT, turn), "{a} {b}");
        }
    }

    #[test]
    fn the_garage_is_a_place_to_park_the_house_is_not() {
        assert!(at_home([GARAGE[0], GARAGE[1], 3.3]) && !at_home([-10.8, 3508.1, 3.7]) && !at_home([GARAGE[0], GARAGE[1], 9.0]));
    }

    #[test]
    fn a_turn_is_kept_in_radians() {
        assert_eq!(radians([-0.0, 0.0, -1.45]), [-0.0, 0.0, -1.45]);
        assert!((radians([0.0, 0.0, 95.0])[2] - 1.658).abs() < 0.001);
    }

    #[test]
    fn a_car_comes_back_from_its_line() {
        let mut rec = Record::default();
        (rec.model, rec.items, rec.fuel) = (0x1234_5678_9abc_def0, vec![1, 0xffff_0000], 0.5);
        let k = Kept { id: 1, own: Some((0xc000_0003, [1, 2, 0xf32e_5052, 4])), at: [-2340.5, -5540.25, 1.5], turn: [-0.02, 0.01, -1.45], rec, car: Some([1, 2]), ours: true, held: true, missing: 3 };
        restore(&["pete 0".into(), line(&k), "yard broken".into()]);
        let back = save_lines();
        assert_eq!(back, [line(&k)]);
        {
            let s = state();
            let b = &s.kept[0];
            assert_eq!((b.id, b.own, b.at, b.turn, b.car, b.ours), (k.id, k.own, k.at, k.turn, None, false));
            assert_eq!(b.rec, k.rec);
        }
        // One that is not his.
        let other = Kept { own: None, rec: k.rec.clone(), ..k };
        assert!(line(&other).starts_with("yard 00000000 00000001 "));
        assert_eq!(parse(&line(&other)).map(|p| (p.own, p.at)), Some((None, k.at)));
        // Not one from elsewhere.
        assert!(parse(&line(&Kept { at: [0.0; 3], rec: k.rec.clone(), ..k })).is_none());
        restore(&[]);
        assert!(save_lines().is_empty());
    }

    #[test]
    fn the_trailers_spot_is_a_place_to_park() {
        assert!(at_home(LOT) && in_lot([LOT[0] + 2.0, LOT[1], LOT[2] + 0.6]) && !in_lot([LOT[0], LOT[1] - 5.0, LOT[2]]) && !in_garage(LOT));
        // The one that was called may only move a little and still be kept.
        assert_eq!([may_be_off(LOT, true, true), may_be_off(LOT, true, false), may_be_off(GARAGE, true, true), may_be_off(DRIVE, false, false)], [3.0, 30.0, 3.0, 5.0]);
        assert!(YARDS.iter().all(|y| (y.has)(y.at)));
    }

    #[test]
    fn the_drive_and_the_garage_are_two_places() {
        assert!(in_drive(DRIVE) && !in_garage(DRIVE) && in_garage(GARAGE) && !in_drive(GARAGE));
        assert!(at_home(DRIVE) && at_home(GARAGE) && !at_home([DRIVE[0], DRIVE[1] - 10.0, DRIVE[2]]));
        // A car's middle is above the floor.
        assert!(in_drive([DRIVE[0], DRIVE[1], DRIVE[2] + 0.9]));
    }
}
