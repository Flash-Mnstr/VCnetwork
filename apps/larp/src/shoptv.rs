//! A TV of the game, worked as the game does it (the owner, 2026-12-30: "see
//! how the game switches tv look at tv with lt and change channel").
//!
//! The scripts keep one manager of TVs: it has a list of those it knows, each
//! with its channel, its volume and whether it is on, and the channels that
//! run now, drawn on their screens by the title. In Jason's homes a script
//! tells it of the TV. At a house the mod sells none does, so this tells it of
//! that one by the manager's own function, and works it by the others. All of
//! it is read from the scripts of build 1794606036 (shared program 0x08d17348),
//! and called only on a story script's thread (shopcloset.rs `run`).

use crate::modaddr::Addr;
use crate::shop::call;
use crate::shophome::closet::{self, Script, is, objects, run, word};
use crate::shopnames::read_u32;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

type Entity = [u64; 2];

/// The manager's functions: the one of its two kinds that takes a TV in
/// (manager, TV, screen's name, flags); by it the manager's type is known.
const TAKES_IN: [u32; 2] = [0x80_8dac, 0x60_270c];
/// Its TV by the entity, or 0 (manager, TV).
const FIND: u32 = 0x51_239e;
const ON: u32 = 0x80_9629;
const OFF: u32 = 0x51_2a07;
const NEXT: u32 = 0x80_9a3b;
const BACK: u32 = 0x80_9bad;
const LOUDER: u32 = 0x73_ef50;
const QUIETER: u32 = 0x73_f062;
const SET_VOLUME: u32 = 0x05_2b01;
/// Puts a channel on (manager, TV, channel).
const SET_CHANNEL: u32 = 0x7d_6aaa;
/// Puts the running channel's picture on the TV's screen (TV).
const SHOWS: u32 = 0x05_25e6;
/// A press for a channel waits so long after the last change, and longer while
/// the new one's film is not loaded: changed again before that, the screen went
/// black and stayed so (21:18 and 22:56 UTC, each time after quick presses).
const SETTLES: u64 = 1_500;
const LOADS: u64 = 5_000;
/// The map's areas have the lists of channels: the area at a place; the one
/// after a channel in its list, before it, or any (0: it has none).
const AREA_AT: Addr = Addr(0x3e8_4240);
const NEXT_IN: Addr = Addr(0x3e8_e830);
const BACK_IN: Addr = Addr(0x3e8_e8a0);
const ANY_IN: Addr = Addr(0x3e8_e910);
/// Gives a TV's screen one of the running pictures; is one on it; its own show
/// (TV; and the screen's number, the picture's).
const PICTURE: Addr = Addr(0x3c1_7e40);
const HAS_PICTURE: Addr = Addr(0x3c0_8130);
const OWN_SHOW: Addr = Addr(0x3c1_1520);
/// The first of them in the title: it does nothing for a TV that is in a list
/// of the title's (found by reading it; what fills the list isn't known) and
/// says yes all the same. These do the same without that list: the object of
/// an entity, a picture's key, and the putting on.
/// How far a running picture's film is loaded (its slot): 2 is all of it.
const LOADED: Addr = Addr(0x3c0_8cd0);
const OBJECT_OF: Addr = Addr(0x35_0170);
const KEY_OF: Addr = Addr(0xdc_57f0);
const PUT_ON: Addr = Addr(0x1a0_1960);
/// Looks whether a channel has come up on the screen so often, and gives the
/// TV its own show back if it hasn't by the last look: never a black one.
const LOOKS_EACH: u64 = 1_000;
const LOOKS: u32 = 9;
/// Jason's own TV: its area has channels for sure.
const AT_JASONS: [f32; 3] = [-2353.67, -5527.43, 6.4];
/// The name of a TV's screen, as every script of the game's gives it.
const SCREEN: u64 = 98_014_562;
/// Volumes are in dB, -100 is silence; what the game starts one with.
const SILENT: f32 = -45.0;
const HEARD: f32 = -12.0;

// Fields (an object's own word goes before them).
const PICKER: usize = 8 + 0x18;
const PLAYER: usize = 8 + 0x10;
const TVS: usize = 8 + 0x20;
const SHUT: usize = 8 + 0x58;
const SLOT: usize = 8 + 0x10;
const CHANNEL: usize = 8 + 0x14;
const IS_ON: usize = 8 + 0x1c;
const VOLUME: usize = 8 + 0x24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Ask {
    On,
    Off,
    Next,
    Back,
    Louder,
    Quieter,
}

impl Ask {
    const fn at(self) -> u32 {
        match self {
            Ask::On => ON,
            Ask::Off => OFF,
            Ask::Next => NEXT,
            Ask::Back => BACK,
            Ask::Louder => LOUDER,
            Ask::Quieter => QUIETER,
        }
    }
}

struct State {
    asks: Vec<(Entity, Ask, u64)>,
    /// The shared program, and the manager's types in it.
    types: Option<(usize, Vec<(u64, u32)>)>,
    manager: Option<(usize, u64, u32)>,
    look: u64,
    /// It was turned on here (so it is turned off again).
    ours: bool,
    changed: u64,
    /// The last press that has to wait.
    later: Option<(Entity, Ask)>,
    said: u32,
    /// The TV whose picture is looked for: when next, and how often it was.
    check: Option<(Entity, u64, u32)>,
}
static STATE: Mutex<State> = Mutex::new(State { asks: Vec::new(), types: None, manager: None, look: 0, ours: false, changed: 0, later: None, said: 0, check: None });
static WORK: AtomicBool = AtomicBool::new(false);
/// No script of the story's came by for so long: the press is dropped.
const LAPSES: u64 = 4_000;

pub(super) fn ask(tv: Entity, what: Ask, now: u64) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.asks.len() < 8 {
        s.asks.push((tv, what, now));
        WORK.store(true, Ordering::Release);
    }
}

/// The types whose list of functions has one of TAKES_IN, and which.
fn types(shared: usize) -> Vec<(u64, u32)> {
    const RECORD: usize = 0x88;
    // (How many functions it has; the TV's own type has 4, as its list does.)
    const FUNCTIONS: usize = 0x7e;
    let (at, count) = (word(shared + 0x30), read_u32(shared + 0x28).unwrap_or(0) as usize);
    if at == 0 || count == 0 || count > 40_000 {
        return Vec::new();
    }
    let Some(all) = super::read(at, count * RECORD) else { return Vec::new() };
    // (Where its functions are, and how many.)
    let of = |i: usize| (super::u64_at(&all, i * RECORD + 0x58) as usize, usize::from(u16::from_le_bytes([all[i * RECORD + FUNCTIONS], all[i * RECORD + FUNCTIONS + 1]])));
    let tables: Vec<_> = (0..count).map(of).collect();
    let (Some(from), Some(to)) = (tables.iter().filter(|t| t.0 != 0 && t.1 > 0).map(|t| t.0).min(), tables.iter().filter(|t| t.0 != 0 && t.1 > 0).map(|t| t.0 + t.1 * 8).max()) else { return Vec::new() };
    // (In one read if they lie together, else each by itself.)
    let bytes = if to - from <= 0x40_0000 { super::read(from, to - from) } else { None };
    if bytes.is_none() {
        tracing::info!("tv: the types' functions are read one by one ({} KB apart)", (to - from) >> 10);
    }
    tables
        .iter()
        .enumerate()
        .filter_map(|(i, &(t, n))| {
            let mine = match &bytes {
                Some(b) => b.get(t.checked_sub(from)?..t - from + n * 8)?.to_vec(),
                None => super::read(t, n * 8)?,
            };
            let takes = mine.chunks_exact(8).map(|w| u64::from_le_bytes(w.try_into().unwrap_or_default())).find_map(|w| TAKES_IN.into_iter().find(|f| u64::from(*f) == w))?;
            Some(((at + i * RECORD) as u64, takes))
        })
        .collect()
}

/// The story's manager of TVs: the one most made ready.
fn manager(image: usize, s: &mut State, shared: usize) -> Option<(usize, u64, u32)> {
    if let Some(m) = s.manager.filter(|m| is(m.0, m.1)) {
        return Some(m);
    }
    s.manager = None;
    if s.types.as_ref().is_none_or(|t| t.0 != shared) {
        let found = types(shared);
        tracing::info!("tv: {} kinds of manager in the scripts", found.len());
        s.types = Some((shared, found));
    }
    let mut all = Vec::new();
    for pair in s.types.as_ref()?.1.chunks(2) {
        let kinds = [pair[0].0, pair.get(1).map_or(u64::MAX, |p| p.0)];
        let found = objects(image, kinds)?;
        for (p, list) in pair.iter().zip(found) {
            all.extend(list.into_iter().map(|at| (at, p.0, p.1)));
        }
    }
    let ready = |at: usize| [PICKER, PLAYER, TVS].iter().filter(|&&f| word(at + f) != 0).count();
    tracing::info!("tv: managers: {:x?}", all.iter().map(|m| (m.0, m.2, ready(m.0))).collect::<Vec<_>>());
    s.manager = all.into_iter().filter(|m| word(m.0 + PICKER) != 0).max_by_key(|m| ready(m.0));
    s.manager
}

fn told(tv: usize) -> String {
    let n = |f: usize| read_u32(tv + f).unwrap_or(0);
    format!("channel {:#010x}, slot {}, on {}, volume {:.0}", n(CHANNEL), n(SLOT) as i32, n(IS_ON) & 0xff, f32::from_bits(n(VOLUME)))
}

/// What was asked for, once a script of the story's comes by.
///
/// # Safety
/// On a script thread, inside a native call.
pub(crate) unsafe fn tick(image: usize, now: u64) {
    if !WORK.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    if now < s.look || closet::off() {
        return;
    }
    let Some(script) = closet::script() else {
        let clock = crate::shop::now_ms();
        s.asks.retain(|a| clock < a.2 + LAPSES);
        WORK.store(!s.asks.is_empty() || s.check.is_some() || s.later.is_some(), Ordering::Release);
        return;
    };
    let clock = crate::shop::now_ms();
    let due = s.later.is_some() && clock >= s.changed + SETTLES;
    if s.asks.is_empty() && !due && s.check.is_none_or(|c| clock < c.1) {
        return;
    }
    let mut asks = std::mem::take(&mut s.asks);
    if due && let Some((tv, what)) = s.later.take() {
        asks.insert(0, (tv, what, clock));
    }
    for (tv, what, _) in asks {
        // SAFETY: by contract; the script was just found to be the story's.
        let done = unsafe { act(image, s, script, tv, what) };
        s.said += 1;
        match done {
            // (It waits.)
            Ok(line) if line.is_empty() => s.said -= 1,
            Ok(line) if s.said <= 40 => tracing::info!("tv: {what:?}: {line}"),
            Ok(_) => {}
            Err(why) => {
                tracing::warn!("tv: {what:?} not done: {why}");
                s.look = now + 1_000;
            }
        }
    }
    if let Some((tv, _, looks)) = s.check.filter(|c| clock >= c.1) {
        // SAFETY: as above.
        let done = unsafe { looks_at(image, s, script, tv, looks) };
        s.check = (!done).then_some((tv, clock + LOOKS_EACH, looks + 1));
    }
    WORK.store(s.check.is_some() || s.later.is_some(), Ordering::Release);
}

/// Whether a channel's picture came up on the screen; helps it there, and in
/// the end gives the TV its own show back. True: nothing more to do.
///
/// # Safety
/// As `act`.
unsafe fn looks_at(image: usize, s: &mut State, script: Script, tv: Entity, looks: u32) -> bool {
    // SAFETY: by contract, throughout; PUT_ON is called as the title's own
    // wrapper (0x1a01820) does.
    unsafe {
        let Some((m, _, _)) = manager(image, s, script.shared) else { return true };
        let Some(it) = run(image, script, FIND, &[m as u64, tv[0], tv[1]]).map(|v| v as usize).filter(|v| *v != 0) else { return true };
        if read_u32(it + IS_ON).unwrap_or(0) & 0xff == 0 {
            return true;
        }
        let has = || call(image + HAS_PICTURE, &[tv[0], tv[1], 0])[0] as u8 != 0;
        let slot = read_u32(it + SLOT).unwrap_or(u32::MAX) as i32;
        if (0..=7).contains(&slot) {
            if has() {
                tracing::info!("tv: the picture is on the screen (look {looks}): {}, its film loaded {}", told(it), call(image + LOADED, &[slot as u64])[0] as i32);
                return true;
            }
            call(image + PICTURE, &[tv[0], tv[1], 0, slot as u64]);
            let mut by = "the usual way";
            if !has() && looks >= 1 {
                by = "past the title's list";
                let object: extern "win64" fn(*const Entity) -> usize = std::mem::transmute(image + OBJECT_OF);
                let key_of: extern "win64" fn(*mut u32, i32) = std::mem::transmute(image + KEY_OF);
                let put: extern "win64" fn(usize, u32, u8, u32, u8, *mut u32, u8) = std::mem::transmute(image + PUT_ON);
                let (at, mut key, mut out) = (object(&tv), 0u32, 0u32);
                key_of(&mut key, slot);
                if at > 0x1_0000 && key != 0 {
                    put(at, key, 1, 0, 0, &mut out, 0);
                }
            }
            tracing::info!("tv: no picture on the screen (look {looks}), put on {by}: {}; {}", has(), told(it));
        }
        if looks + 1 < LOOKS {
            return false;
        }
        run(image, script, OFF, &[m as u64, it as u64, 0]);
        call(image + OWN_SHOW, &tv);
        tracing::warn!("tv: the channel didn't come up, its own show is put back: {}", told(it));
        true
    }
}

/// # Safety
/// As `tick`, on the story script's thread.
unsafe fn act(image: usize, s: &mut State, script: Script, tv: Entity, what: Ask) -> Result<String, &'static str> {
    // SAFETY: by contract, throughout.
    unsafe {
        closet::known(image).then_some(()).ok_or("the script call is not the known one")?;
        let lost = "the script call failed";
        let (mut m, kind, takes_in) = manager(image, s, script.shared).ok_or("no manager")?;
        let find = |m: usize| run(image, script, FIND, &[m as u64, tv[0], tv[1]]).map(|v| v as usize);
        let mut it = find(m).ok_or(lost)?;
        let fresh = it == 0;
        if fresh {
            // (Its own show stays till another channel is asked for.)
            if !matches!(what, Ask::Next | Ask::Back) {
                return Ok("its own show is left as it is".into());
            }
            run(image, script, takes_in, &[m as u64, tv[0], tv[1], SCREEN, 0]).ok_or(lost)?;
            // (It makes objects: the manager may have been moved.)
            if !is(m, kind) {
                s.manager = None;
                m = manager(image, s, script.shared).ok_or("no manager")?.0;
            }
            it = find(m).ok_or(lost)?;
            tracing::info!("tv: told the game of it: {}", if it == 0 { format!("refused (shut {:#x})", read_u32(m + SHUT).unwrap_or(0)) } else { told(it) });
            if it == 0 {
                return Err("the game doesn't take it in");
            }
        }
        if fresh {
            // (It comes with a channel: that is the first one.)
            if read_u32(it + CHANNEL).is_some_and(|c| c != 0) {
                if read_u32(it + IS_ON).unwrap_or(0) & 0xff == 0 {
                    run(image, script, ON, &[m as u64, it as u64, 0]).ok_or(lost)?;
                    it = find(m).filter(|v| *v != 0).ok_or("it is gone")?;
                }
                run(image, script, SET_VOLUME, &[it as u64, u64::from(HEARD.to_bits()), 0]).ok_or(lost)?;
                let clock = crate::shop::now_ms();
                (s.changed, s.check) = (clock, Some((tv, clock + LOOKS_EACH, 0)));
                return Ok(format!("the first channel: {}", told(it)));
            }
        }
        let on = read_u32(it + IS_ON).unwrap_or(0) & 0xff != 0;
        let was = read_u32(it + CHANNEL).unwrap_or(0);
        let turns = matches!(what, Ask::Next | Ask::Back);
        if turns {
            let clock = crate::shop::now_ms();
            let since = clock.saturating_sub(s.changed);
            let slot = read_u32(it + SLOT).unwrap_or(u32::MAX);
            if since < SETTLES || since < LOADS && (slot > 7 || call(image + LOADED, &[u64::from(slot)])[0] as i32 != 2) {
                s.later = Some((tv, what));
                return Ok(String::new());
            }
            s.changed = clock;
        }
        match what {
            Ask::On if on => _ = run(image, script, SHOWS, &[it as u64]).ok_or(lost)?,
            Ask::On => {
                run(image, script, ON, &[m as u64, it as u64, 0]).ok_or(lost)?;
                s.ours = true;
            }
            Ask::Off if !std::mem::take(&mut s.ours) => return Ok("it was on before him: left on".into()),
            Ask::Off => _ = run(image, script, OFF, &[m as u64, it as u64, 1]).ok_or(lost)?,
            _ => _ = run(image, script, what.at(), &[m as u64, tv[0], tv[1]]).ok_or(lost)?,
        }
        it = find(m).filter(|v| *v != 0).ok_or("it is gone")?;
        if what == Ask::On && f32::from_bits(read_u32(it + VOLUME).unwrap_or(0)) <= SILENT {
            run(image, script, SET_VOLUME, &[it as u64, u64::from(HEARD.to_bits()), 0]).ok_or(lost)?;
            it = find(m).filter(|v| *v != 0).ok_or("it is gone")?;
        }
        let has = read_u32(it + CHANNEL).unwrap_or(0);
        if turns && has == was || has == 0 {
            // The house's own area has no list of channels, or one only: those
            // at Jason's house.
            let q = super::place(AT_JASONS);
            let area = call(image + AREA_AT, &q)[0] as u32;
            let by = |f: Addr, args: &[u64]| call(image + f, args)[0] as u32;
            let mut new = if has == 0 { 0 } else { by(if what == Ask::Back { BACK_IN } else { NEXT_IN }, &[u64::from(area), u64::from(has)]) };
            for _ in 0..4 {
                if new == 0 || new == has {
                    new = by(ANY_IN, &[u64::from(area)]);
                }
            }
            tracing::info!("tv: the channel stayed {has:#010x}; by the area {area:#010x} at Jason's: {new:#010x}");
            if new != 0 && new != has {
                run(image, script, SET_CHANNEL, &[m as u64, it as u64, u64::from(new)]).ok_or(lost)?;
                it = find(m).filter(|v| *v != 0).ok_or("it is gone")?;
            }
        }
        if turns || what == Ask::On {
            s.check = Some((tv, crate::shop::now_ms() + LOOKS_EACH, 0));
        }
        Ok(format!("{} (was {was:#010x})", told(it)))
    }
}

/// A load: the scripts' objects are new ones.
pub(super) fn reset() {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    (s.manager, s.ours, s.types, s.changed, s.check) = (None, false, None, 0, None);
    s.later = None;
    s.asks.clear();
    WORK.store(false, Ordering::Release);
}

#[test]
fn each_ask_is_a_function_of_its_own() {
    let all = [Ask::On, Ask::Off, Ask::Next, Ask::Back, Ask::Louder, Ask::Quieter].map(Ask::at);
    let own: std::collections::HashSet<_> = all.iter().chain(&TAKES_IN).chain(&[FIND, SET_VOLUME, SET_CHANNEL, SHOWS]).collect();
    assert_eq!(own.len(), 12);
    // (Its fields fit the TV's 0x40 bytes, and SILENT is what the scripts mute at.)
    assert!([SLOT, CHANNEL, IS_ON, VOLUME].iter().all(|f| f + 4 <= 0x40) && HEARD > SILENT);
}
