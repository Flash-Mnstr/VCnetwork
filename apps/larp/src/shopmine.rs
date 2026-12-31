//! His own car on the map. The game follows ONE car as Jason's and puts the
//! icon on that car itself (its scripts pick the icon's style by the entity).
//! What this mod sells never tells it to follow another: a sold Comet kept its
//! icon while the Dominator called next had none (the owner, 2026-12-31).
//! - Sold: the car itself goes too, out of his sight, and its icon with it.
//! - Called and without an icon of the game's: one of ours, in the game's own
//!   style, till the game has one there or he sits in it.

use super::alley::{DOES_EXIST, GET_COORDS, MISSION_ENTITY};
use super::{call, dist, entity_handle, lot, unplace, vehicles_near};
use crate::modaddr::Addr;
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];
type Pos = [f32; 3];
type Guid = [u32; 4];

const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);
const VEHICLE_USING: Addr = Addr(0x4bf_5050);
const ENTITY_MODEL: Addr = Addr(0x3c0_a460);
const PED_IN_SEAT: Addr = Addr(0x4a8_5110);

/// The game gets this long to put its own icon on a car that came.
const ITS_OWN_MS: u64 = 6_000;
/// Out of his sight, more or less.
const AWAY_M: f32 = 60.0;
const SWEEP_MS: u64 = 15_000;
const EVERYWHERE_M: f32 = 100_000.0;

struct Car {
    inventory: u32,
    spec: u32,
    guid: Guid,
    handle: Entity,
    model: u64,
    since: u64,
    /// Where it was last, while an icon of ours is due.
    at: Option<Pos>,
    /// The game had its own icon on it: then it looks after it.
    its_own: bool,
}

#[derive(Clone, Copy)]
struct Sold {
    inventory: u32,
    spec: u32,
    guid: Guid,
    body: Entity,
    model: u64,
}

struct State {
    generation: u64,
    next: u64,
    car: Option<Car>,
    selling: Option<Sold>,
    sold: Vec<Sold>,
    /// The next look at every car there is, and one of no item at the last.
    sweep: u64,
    ghost: Entity,
}

static STATE: Mutex<State> = Mutex::new(State { generation: 0, next: 0, car: None, selling: None, sold: Vec::new(), sweep: 0, ghost: [0; 2] });

fn state(generation: u64) -> MutexGuard<'static, State> {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.generation != generation {
        *s = State { generation, next: 0, car: None, selling: None, sold: Vec::new(), sweep: 0, ghost: [0; 2] };
    }
    s
}

/// The same item, whatever its first two words are (they differ on an entity).
fn same(a: Guid, b: Guid) -> bool {
    a[2..] == b[2..] && a[2..] != [0; 2]
}

/// A car of his the mod sold him, out of the garage and near him.
pub(crate) fn seen(generation: u64, inventory: u32, spec: u32, guid: Guid, handle: Entity, model: u64) {
    let mut s = state(generation);
    if let Some(c) = s.car.as_mut().filter(|c| c.guid == guid && c.inventory == inventory) {
        if c.handle != handle {
            (c.handle, c.its_own, c.since) = (handle, false, crate::shop::now_ms());
        }
        return;
    }
    s.car = Some(Car { inventory, spec, guid, handle, model, since: crate::shop::now_ms(), at: None, its_own: false });
}

/// The place and kind (a boat) of the car an icon of ours is due for.
pub(crate) fn marker() -> Option<(Pos, bool)> {
    let s = STATE.try_lock().ok()?;
    if s.generation != crate::modsave::generation() {
        return None;
    }
    let c = s.car.as_ref()?;
    Some((c.at?, super::yacht::water::boat_spec(c.spec)))
}

/// Just before the item goes: which car in the world is it?
///
/// # Safety
/// On a script thread inside a native call.
pub(crate) unsafe fn selling(image: usize, inventory: u32, spec: u32, guid: Guid) {
    let model = crate::shopvalet::vehicle_model(spec).unwrap_or(0);
    // SAFETY: by contract; live entries of the title's pool.
    let body = unsafe { find(image, inventory, guid) };
    tracing::info!("his car: selling {spec:08x}, in the world {}, the game's icon on it {}", body != [0; 2], body != [0; 2] && unsafe { crate::shopmap::already_marked(image, body) });
    state(crate::modsave::generation()).selling = Some(Sold { inventory, spec, guid, body, model });
}

pub(crate) fn sale_over(done: bool) {
    let mut s = state(crate::modsave::generation());
    let Some(it) = s.selling.take().filter(|_| done) else { return };
    if s.car.as_ref().is_some_and(|c| same(c.guid, it.guid)) {
        s.car = None;
    }
    if s.sold.len() >= 8 {
        s.sold.remove(0);
    }
    s.sold.push(it);
}

/// # Safety
/// On a script thread inside a native call.
unsafe fn find(image: usize, inventory: u32, guid: Guid) -> Entity {
    // SAFETY: by contract; live entries of the title's pool, read now.
    unsafe {
        for (_, _, entry) in vehicles_near(image, [0.0; 3], EVERYWHERE_M) {
            let h = entity_handle(image, entry);
            if h != [0; 2] {
                let (owner, item) = lot::tie(image, h);
                if owner == inventory && same(item, guid) {
                    return h;
                }
            }
        }
    }
    [0; 2]
}

/// A car with the game's icon, tied to an item that isn't in his inventory any
/// more, at two looks in a row: sold before (his Comet, in a save made since).
///
/// # Safety
/// As `find`.
unsafe fn ghosts(image: usize, me: Entity, s: &mut State) {
    if image + super::bribes::INVENTORY_ID_FROM_PED == 0 {
        return;
    }
    // SAFETY: by contract; reads only.
    unsafe {
        let inventory = call(image + super::bribes::INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if inventory & 0xf000_0000 != 0xc000_0000 {
            return;
        }
        let mut found = [0; 2];
        for (model, _, entry) in vehicles_near(image, [0.0; 3], EVERYWHERE_M) {
            let h = entity_handle(image, entry);
            if h == [0; 2] || s.sold.iter().any(|v| v.body == h) {
                continue;
            }
            let (owner, item) = lot::tie(image, h);
            if owner != inventory || item[2..] == [0; 2] || !crate::shopmap::already_marked(image, h)
                || [item, [0x8000_0000, 0, item[2], item[3]]].iter().any(|&g| crate::shop::get_item(image, inventory, g).is_some())
            {
                continue;
            }
            found = h;
            if s.ghost == h && s.sold.len() < 8 {
                tracing::info!("his car: {model:016x} has the game's icon but {:08x}:{:08x} is not his any more", item[2], item[3]);
                s.sold.push(Sold { inventory, spec: 0, guid: item, body: h, model });
            }
            break;
        }
        s.ghost = found;
    }
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, me: Entity, now: u64) {
    let generation = crate::modsave::generation();
    let mut s = state(generation);
    if now < s.next || !crate::modsave::ready() || [DOES_EXIST, GET_COORDS, VEHICLE_USING, ENTITY_MODEL, PED_IN_SEAT, MISSION_ENTITY, DELETE_VEHICLE, crate::shop::GET_ITEM].iter().any(|&a| image + a == 0) {
        return;
    }
    s.next = now + 700;
    let sweep = now >= s.sweep;
    if sweep {
        s.sweep = now + SWEEP_MS;
        if !super::police::in_mission() {
            // SAFETY: by contract.
            unsafe { ghosts(image, me, &mut s) };
        }
    }
    if s.car.is_none() && s.sold.is_empty() {
        return;
    }
    // SAFETY: by contract, throughout; every handle is checked before use.
    unsafe {
        let there = |h: Entity, model: u64| h != [0; 2] && call(image + DOES_EXIST, &h)[0] & 0xff != 0 && call(image + ENTITY_MODEL, &h)[0] == model;
        let using = call(image + VEHICLE_USING, &[me[0], me[1], 0]);
        let using = [using[0], using[1]];
        let him = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        if let Some(c) = s.car.as_mut() {
            // (Back in a garage, or sold: no longer out.)
            let storage = crate::shop::personal_storage();
            let out = crate::shop::get_item(image, c.inventory, c.guid).is_some_and(|i| i.parent == storage);
            if !out {
                s.car = None;
            } else if there(c.handle, c.model) {
                if using == c.handle {
                    (c.at, c.since) = (None, crate::shop::now_ms());
                } else if crate::shopmap::already_marked(image, c.handle) {
                    c.its_own = true;
                    c.at = None;
                } else if crate::shop::now_ms() >= c.since + ITS_OWN_MS {
                    if c.at.is_none() {
                        tracing::info!("his car: {:08x} has no icon of the game's: ours", c.spec);
                    }
                    c.its_own = false;
                    c.at = Some(unplace(&call(image + GET_COORDS, &[c.handle[0], c.handle[1], 1]))).filter(|p| p.iter().all(|v| v.is_finite()));
                }
            }
            // (Too far away to be there: the icon stays where it was.)
        }
        // What was sold: gone from the world too, but never under him.
        let mut i = 0;
        while i < s.sold.len() && !super::police::in_mission() {
            let mut it = s.sold[i];
            if sweep && !there(it.body, it.model) {
                it.body = find(image, it.inventory, it.guid);
                s.sold[i].body = it.body;
            }
            if !there(it.body, it.model) || using == it.body {
                i += 1;
                continue;
            }
            let at = unplace(&call(image + GET_COORDS, &[it.body[0], it.body[1], 1]));
            let taken = (-1..8i32).any(|seat| call(image + PED_IN_SEAT, &[it.body[0], it.body[1], u64::from(seat as u32)])[..2] != [0; 2]);
            if dist(at, him) < AWAY_M || taken {
                i += 1;
                continue;
            }
            let marked = crate::shopmap::already_marked(image, it.body);
            let mut h = it.body;
            call(image + MISSION_ENTITY, &[h[0], h[1], 1, 1]);
            call(image + DELETE_VEHICLE, &[h.as_mut_ptr() as u64]);
            tracing::info!("his car: the sold {:08x} was still out, {:.0} m away, the game's icon on it {marked}: taken away {}", it.spec, dist(at, him), !there(it.body, it.model));
            s.sold[i].body = [0; 2];
            i += 1;
        }
    }
}

#[test]
fn an_item_is_known_by_its_serial_words_only() {
    assert!(same([0x8000_0000, 0, 5, 6], [1, 2, 5, 6]) && !same([0; 4], [0; 4]) && !same([0, 0, 5, 6], [0, 0, 5, 7]));
}
