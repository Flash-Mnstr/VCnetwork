//! The game's own wardrobe, opened where he stands in one of the mod's homes
//! (the owner, 2026-12-30: "the wardrobe menu" as in Jason's own house).
//!
//! The story's script keeps one wardrobe controller from the moment a save is
//! loaded; its safehouses only tell it where. This finds that controller in
//! the script heap and calls the script function which starts a session, with
//! his place. How (the objects, the function and its arguments) is from
//! Kerosene by ACDevkit and its contributors (MIT, src/native_wardrobe.cpp,
//! here_script.cpp, here_clothes.cpp; the first form by Solilord), written
//! anew here. All of it is for build 1794606036 and compared before it is
//! used: with what does not match it is not opened.

use crate::modaddr::Addr;
use crate::shop::call;
use crate::shopnames::{read_u32, read_u64};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const SCRIPT_CALL: Addr = Addr(0x3de_1f10);
const SCRIPT_CALL_HEAD: [u8; 21] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x30, 0x48, 0x8b, 0x41, 0x08, 0x48, 0x89, 0xce];
/// The scripts' programs by name: the shared one, and two the story has.
const SHARED: u32 = 0x08d1_7348;
const STORY: u32 = 0xc360_7fd5;
const STORY_HAS: [u32; 2] = [0x17ca_1d94, 0x0e8e_47d1];
/// The controller's type, and that of the story's object that holds it.
const CONTROLLER: (u32, u64) = (0x1bff, 0x3eda_3a7a_bd00_45d0);
const HOLDER: (u32, u64) = (0x41a, 0xe9b5_d96a_49b8_4556);
const HOLDS_AT: usize = 0x88;
/// Two script functions: makes the lists' provider ready; starts a session.
const PREPARE: u32 = 0x65_ccb5;
const START: u32 = 0x16_7c57;
/// In the controller: the session, the one loading, the provider.
const SESSION: usize = 0x68;
const LOADING: usize = 0x130;
const PROVIDER: usize = 0x128;
/// The session's request beside the place and who he is: which of the menu's
/// scenes, what for, and where its camera looks to (turn, tilt). Those traced
/// in the game's own homes (0xa5b6815e, .., 2.712, -0.351) are one home's; in
/// ours his hair was lit pink. With none the script takes its scene "generic"
/// and a camera before him, as for a wardrobe with nothing told.
const REQUEST: [u32; 5] = [0, 0x2e2f_e61d, 0, 0, 0];
const TYPE_BITS: u64 = 0x00ff_ffff_ffff_ffff;
const BUDGET: usize = 32 << 20;

/// Numbers in the shared program while a wardrobe loads (at, the game's,
/// ours): a full one takes about the 7 s the game allows, then it is dropped;
/// and how much of the lists is made in one frame.
const LIMITS: [(usize, u32, u32); 3] = [(0x5_a877, 7000, 25_000), (0x6b_1be9, 400, 1200), (0x5e_9e75, 400, 1200)];

/// No script of the story's came by for so long.
const NO_SCRIPT: u64 = 1500;
/// A start the game drops leaves nothing; it is seen by then.
const DROPPED: u64 = 2500;
const LOADS: u64 = 26_000;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Shut,
    Asked,
    Loading,
    Open,
    /// It did not come.
    Failed,
}

/// Where he stands for it (None: where he is) and the way he faces, radians.
#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub at: Option<[f32; 3]>,
    pub facing: f32,
}

struct Closet {
    stage: Stage,
    pose: Pose,
    since: u64,
    look: u64,
    controller: usize,
    kind: u64,
    /// The program's code while the limits in it are ours.
    limits: Option<usize>,
}

static CLOSET: Mutex<Closet> = Mutex::new(Closet { stage: Stage::Shut, pose: Pose { at: None, facing: 0.0 }, since: 0, look: 0, controller: 0, kind: 0, limits: None });
/// Something to do at the next script that comes by.
static WORK: AtomicBool = AtomicBool::new(false);
/// Not tried again until the next start.
static OFF: AtomicBool = AtomicBool::new(false);

fn closet() -> std::sync::MutexGuard<'static, Closet> {
    CLOSET.lock().unwrap_or_else(|e| e.into_inner())
}

/// He asked for the wardrobe. False when the game's cannot be had.
pub(super) fn ask(now: u64, pose: Pose) -> bool {
    if OFF.load(Ordering::Relaxed) || cfg!(target_os = "linux") {
        return false;
    }
    let mut c = closet();
    (c.stage, c.pose, c.since, c.look) = (Stage::Asked, pose, now, 0);
    WORK.store(true, Ordering::Release);
    true
}

/// True while the game's wardrobe has him.
pub(crate) fn busy() -> bool {
    matches!(closet().stage, Stage::Asked | Stage::Loading | Stage::Open)
}

/// Whether the last one asked for did not come (told once).
pub(super) fn failed() -> bool {
    let mut c = closet();
    let failed = c.stage == Stage::Failed;
    if failed {
        c.stage = Stage::Shut;
    }
    failed
}

/// A load: the session went with the save.
pub(super) fn reset() {
    let mut c = closet();
    if c.stage != Stage::Shut {
        c.stage = Stage::Shut;
        tracing::info!("closet: a load ends it");
    }
    limits_back(&mut c);
}

pub(crate) fn word(at: usize) -> usize {
    read_u64(at).unwrap_or(0) as usize
}

/// The program `name` among those of `root`, itself included.
fn program(root: usize, name: u32) -> Option<usize> {
    if read_u32(root + 0x10)? == name {
        return Some(root);
    }
    let (table, count) = (word(root + 0x148), read_u32(root + 0x144)?);
    (count <= 512 && table != 0)
        .then(|| (0..count as usize).map(|i| table + 24 * i).find(|&e| read_u32(e + 8) == Some(name)))
        .flatten()
        .map(word)
        .filter(|&p| read_u32(p + 0x10) == Some(name))
}

/// The record of type `(index, hash)` in `program`.
pub(crate) fn type_of(program: usize, (index, hash): (u32, u64)) -> Option<u64> {
    let at = word(program + 0x30) + 0x88 * index as usize;
    (read_u32(program + 0x28)? > index && read_u64(at + 0x10)? == hash && read_u32(at + 0x1c)? == index && word(at + 0x50) == program).then_some(at as u64)
}

/// A script of the story's: its thread, the shared program, the story's.
#[derive(Clone, Copy)]
pub(crate) struct Script {
    thread: usize,
    pub(crate) shared: usize,
    story: usize,
}

/// The calling script, if it is one of the story's.
#[cfg(windows)]
pub(crate) fn script() -> Option<Script> {
    let slots: usize;
    // SAFETY: reads the thread's own pointer to its slots (gs:[0x58]).
    unsafe { std::arch::asm!("mov {}, gs:[0x58]", out(reg) slots, options(nostack, readonly, preserves_flags)) };
    (0..128).find_map(|i| {
        let block = word(slots + i * 8);
        let thread = word(block.checked_add(0x1478)?);
        let root = word(thread.checked_add(0x20)?);
        let shared = program(root, SHARED)?;
        let right = read_u32(shared + 0x24)? == 0x07af_8090 && read_u32(shared + 0xf8)? == 0x009d_2547 && STORY_HAS.iter().all(|&n| program(root, n).is_some());
        right.then_some(Script { thread, shared, story: program(root, STORY)? })
    })
}
#[cfg(not(windows))]
pub(crate) fn script() -> Option<Script> {
    None
}

/// The objects in the script heap whose first word is one of `kinds`; none if
/// not all of it could be read.
#[cfg(windows)]
pub(crate) fn objects(image: usize, kinds: [u64; 2]) -> Option<[Vec<usize>; 2]> {
    use crate::shoppopup::{OLD, YOUNG};
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_READWRITE, VirtualQuery};
    const PART: usize = 256 << 10;
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
    }
    let region = |at: usize| {
        // SAFETY: a query of our own address space into a local.
        unsafe {
            let mut m: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            (at != 0 && VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) != 0).then_some(m)
        }
    };
    let mut heaps: Vec<usize> = [OLD, YOUNG].iter().filter_map(|&a| Some(region(word(image + a))?.AllocationBase as usize)).collect();
    heaps.dedup();
    let (mut found, mut left) = ([Vec::new(), Vec::new()], BUDGET);
    let mut part = vec![0u64; PART / 8];
    for heap in heaps {
        let mut at = heap;
        while let Some(m) = region(at).filter(|m| m.AllocationBase as usize == heap) {
            let end = m.BaseAddress as usize + m.RegionSize;
            if m.State == MEM_COMMIT && m.Protect == PAGE_READWRITE {
                while at < end {
                    let len = (end - at).min(PART);
                    left = left.checked_sub(len)?;
                    let mut got = 0;
                    // SAFETY: writes at most `len` bytes, the size of `part`;
                    // fails, not faults, on memory that cannot be read.
                    if unsafe { ReadProcessMemory(GetCurrentProcess(), at, part.as_mut_ptr().cast(), len, &mut got) } == 0 {
                        return None;
                    }
                    for (i, v) in part[..got / 8].iter().enumerate() {
                        for (k, kind) in kinds.iter().enumerate() {
                            if v & TYPE_BITS == *kind {
                                found[k].push(at + i * 8);
                            }
                        }
                    }
                    at += len;
                }
            }
            if end <= at && m.RegionSize == 0 {
                break;
            }
            at = end;
        }
    }
    Some(found)
}
#[cfg(not(windows))]
pub(crate) fn objects(_image: usize, _kinds: [u64; 2]) -> Option<[Vec<usize>; 2]> {
    None
}

pub(crate) fn is(at: usize, kind: u64) -> bool {
    read_u64(at).is_some_and(|v| v & TYPE_BITS == kind)
}

/// The story's wardrobe controller and its type.
fn controller(image: usize, s: Script) -> Option<(usize, u64)> {
    let (kind, holder) = (type_of(s.shared, CONTROLLER)?, type_of(s.story, HOLDER)?);
    let [all, holders] = objects(image, [kind, holder])?;
    let held: Vec<usize> = holders.iter().map(|h| word(h + HOLDS_AT)).filter(|&c| is(c, kind)).collect();
    tracing::info!("closet: {} controllers, {} of the story's", all.len(), held.len());
    match held[..] {
        [one] => Some((one, kind)),
        _ => None,
    }
}

/// Calls the function at `at` of the shared program on the script's own
/// thread, as the game's natives call back into scripts. None if it did not
/// come back as it should: then no other is made until the next start.
///
/// # Safety
/// On that script's thread, inside a native call; `args` as the function has
/// them.
pub(crate) unsafe fn run(image: usize, s: Script, at: u32, args: &[u64]) -> Option<u64> {
    #[repr(C)]
    struct Function {
        at: u64,
        program: usize,
    }
    type Call = extern "win64" fn(usize, *const Function, u32, *const u64, *mut u64, u32);
    let function = Function { at: u64::from(at), program: s.shared };
    let mut result = [0u64; 4];
    // SAFETY: by contract. The thread's state byte (+0x10) is 1 for the call,
    // 2 after it, and then as it was; the cells above the script's stack
    // (+0x90) may hold what the native around us gives back, so they are kept.
    unsafe {
        let call: Call = std::mem::transmute(image + SCRIPT_CALL);
        let state = (s.thread + 0x10) as *mut u8;
        let stack = word(s.thread + 0x90) as *mut [u64; 16];
        if stack.is_null() {
            return None;
        }
        let (was, cells) = (state.read_volatile(), stack.read());
        state.write_volatile(1);
        call(s.thread, &function, args.len() as u32, args.as_ptr(), result.as_mut_ptr(), 1);
        let came = state.read_volatile() == 2;
        state.write_volatile(was);
        stack.write(cells);
        if !came {
            OFF.store(true, Ordering::Relaxed);
            tracing::warn!("closet: the script did not come back as it should: off until the next start");
        }
        came.then_some(result[0])
    }
}

/// A number as the scripts' code holds it.
fn coded(v: u32) -> u32 {
    const KEY: [u8; 4] = [0x85, 0x94, 0xa7, 0xb6];
    let mut b = v.to_le_bytes();
    for (b, k) in b.iter_mut().zip(KEY) {
        *b = b.wrapping_mul(0x65) ^ k;
    }
    u32::from_le_bytes(b)
}

#[cfg(windows)]
fn put_code(at: usize, v: u32) -> bool {
    use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
    let mut was = 0;
    // SAFETY: four bytes of the program's code that were just read and
    // compared; the page gets its protection back.
    unsafe {
        if VirtualProtect(at as *const _, 4, PAGE_READWRITE, &mut was) == 0 {
            return false;
        }
        (at as *mut u32).write_unaligned(v);
        VirtualProtect(at as *const _, 4, was, &mut was);
    }
    true
}
#[cfg(not(windows))]
fn put_code(_at: usize, _v: u32) -> bool {
    false
}

fn limits_on(c: &mut Closet, shared: usize) {
    limits_back(c);
    let code = word(shared + 0xe8);
    if code == 0 || LIMITS.iter().any(|l| read_u32(code + l.0) != Some(coded(l.1))) {
        tracing::info!("closet: the load limits are not the known ones: left alone");
        return;
    }
    c.limits = Some(code);
    for l in LIMITS {
        put_code(code + l.0, coded(l.2));
    }
}

fn limits_back(c: &mut Closet) {
    let Some(code) = c.limits.take() else { return };
    for l in LIMITS {
        if read_u32(code + l.0) == Some(coded(l.2)) {
            put_code(code + l.0, coded(l.1));
        }
    }
}

/// The way he is best turned (radians): the wardrobe's camera stands 3.2 m
/// before him, so the first with that much room, from the way given (his back
/// to the closet) on. And the room there.
fn best_turn(heading: f32, room: impl Fn(f32) -> f32) -> (f32, f32) {
    let mut best = (heading, -1.0);
    for turn in [0.0f32, 30.0, -30.0, 60.0, -60.0, 90.0, -90.0, 120.0, -120.0, 150.0, -150.0, 180.0] {
        let h = heading + turn.to_radians();
        let r = room(h);
        if r > best.1 + 0.05 {
            best = (h, r);
        }
        if r >= CAMERA {
            break;
        }
    }
    best
}
const CAMERA: f32 = 3.4;

/// The session's place and who it is for, as the six cells the function has.
fn request(at: [f32; 3], heading: f32, who: u32) -> [u64; 6] {
    let [x, y, z] = at.map(f32::to_bits);
    let w = [x, y, z, x, heading.to_bits(), 0x52, who, REQUEST[0], REQUEST[1], REQUEST[2], REQUEST[3], REQUEST[4]];
    std::array::from_fn(|i| u64::from(w[i * 2]) | u64::from(w[i * 2 + 1]) << 32)
}

/// Whether the script call is the one this was written for.
pub(crate) fn known(image: usize) -> bool {
    [0usize, 8].iter().all(|&o| read_u64(image + SCRIPT_CALL + o) == Some(u64::from_le_bytes(std::array::from_fn(|i| SCRIPT_CALL_HEAD[o + i]))))
}

/// A call into the scripts went wrong once: no more until the next start.
pub(crate) fn off() -> bool {
    OFF.load(Ordering::Relaxed)
}

/// # Safety
/// On a script of the story's, inside a native call; `me` the player, on foot.
unsafe fn open(image: usize, s: Script, me: [u64; 2]) -> Result<(usize, u64), &'static str> {
    const FLAGS: u64 = 1 | 16;
    // SAFETY: by contract, throughout.
    unsafe {
        if !known(image) {
            return Err("the script call is not the known one");
        }
        let who = call(image + super::wardrobe::CHARACTER, &[0])[0] as u32;
        if !matches!(who, 0x072b_3ff4 | 0xd058_819f) {
            return Err("not Jason or Lucia");
        }
        let (mut at, kind) = controller(image, s).ok_or("no controller")?;
        if word(at + SESSION) != 0 || word(at + LOADING) != 0 {
            return Err("one is open");
        }
        let mut pos = super::unplace_cells(&call(image + super::GET_ENTITY_COORDS, &[me[0], me[1], 1]));
        if !pos.iter().all(|v| v.is_finite()) {
            return Err("no place");
        }
        let pose = closet().pose;
        let (turned, room) = if let Some(at) = pose.at {
            // (One step at most: the prompt is only there.)
            let floor = super::place(at);
            call(image + super::SET_ENTITY_COORDS, &[me[0], me[1], floor[0], floor[1], 0, 0, 0, 0, 0]);
            pos = [at[0], at[1], at[2] + 1.03];
            (pose.facing, CAMERA)
        } else {
            best_turn(pose.facing, |h| {
                [-0.3f32, 0.4].iter().map(|up| {
                    let a = [pos[0], pos[1], pos[2] + up];
                    let b = [pos[0] - h.sin() * CAMERA, pos[1] + h.cos() * CAMERA, a[2]];
                    crate::shoprooms::ray(image, a, b, FLAGS).map_or(CAMERA, |r| r.0)
                }).fold(CAMERA, f32::min)
            })
        };
        // (The floor, not his middle: its figure stood a metre up else.)
        let floor = crate::shoprooms::ray(image, pos, [pos[0], pos[1], pos[2] - 2.0], FLAGS).map_or(pos[2] - 1.03, |r| r.1[2]);
        if word(at + PROVIDER) == 0 {
            let ready = run(image, s, PREPARE, &[at as u64, 1]).ok_or("the script call failed")?;
            // (It makes objects: the controller may have been moved.)
            at = controller(image, s).ok_or("no controller")?.0;
            if ready & 0xff == 0 || word(at + PROVIDER) == 0 {
                return Err("its lists are not ready");
            }
        }
        call(image + super::SET_ENTITY_HEADING, &[me[0], me[1], u64::from(turned.to_bits())]);
        let cells = request([pos[0], pos[1], floor], turned, who);
        let args = [at as u64, 2, cells[0], cells[1], cells[2], cells[3], cells[4], cells[5], 0];
        limits_on(&mut closet(), s.shared);
        run(image, s, START, &args).ok_or("the script call failed")?;
        tracing::info!("closet: the game's wardrobe asked for at ({:.2} {:.2} {floor:.2}), turned to {turned:.2}, {room:.1} m of room", pos[0], pos[1]);
        Ok((at, kind))
    }
}

/// On every call of the shop's hook, before anything else at home.
///
/// # Safety
/// On a script thread, inside a native call; `handler` PLAYER_PED_ID's.
pub(super) unsafe fn tick(image: usize, handler: usize, now: u64) {
    if !WORK.load(Ordering::Acquire) {
        return;
    }
    let (stage, since) = {
        let c = closet();
        if now < c.look {
            return;
        }
        (c.stage, c.since)
    };
    let fail = |why: &str| {
        tracing::warn!("closet: the game's wardrobe did not open ({why})");
        let mut c = closet();
        c.stage = Stage::Failed;
        limits_back(&mut c);
        WORK.store(false, Ordering::Release);
    };
    match stage {
        Stage::Asked => {
            let Some(s) = script() else {
                if now > since + NO_SCRIPT {
                    fail("no script of the story's came by");
                }
                return;
            };
            // SAFETY: by contract; the script was just found to be the story's.
            let made = unsafe { open(image, s, { let m = call(handler, &[]); [m[0], m[1]] }) };
            match made {
                Ok((at, kind)) => {
                    let mut c = closet();
                    (c.stage, c.since, c.controller, c.kind) = (Stage::Loading, now, at, kind);
                }
                Err(why) => fail(why),
            }
        }
        Stage::Loading | Stage::Open => {
            let mut c = closet();
            c.look = now + 200;
            if !is(c.controller, c.kind) {
                // The collector moved it.
                let Some(s) = script() else { return };
                match controller(image, s) {
                    Some((at, kind)) => (c.controller, c.kind) = (at, kind),
                    None => {
                        c.look = now + 2000;
                        if now > since + LOADS {
                            drop(c);
                            fail("the controller is gone");
                        }
                        return;
                    }
                }
            }
            let (session, loading) = (word(c.controller + SESSION) != 0, word(c.controller + LOADING) != 0);
            match (stage, session, loading) {
                (Stage::Loading, true, _) => {
                    c.stage = Stage::Open;
                    limits_back(&mut c);
                    tracing::info!("closet: the game's wardrobe is there after {} ms", now - since);
                }
                (Stage::Loading, false, true) if now < since + LOADS => {}
                (Stage::Loading, false, false) if now < since + DROPPED => {}
                (Stage::Loading, ..) => {
                    drop(c);
                    fail(if loading { "it did not load" } else { "the game dropped it" });
                }
                (_, false, false) => {
                    c.stage = Stage::Shut;
                    limits_back(&mut c);
                    WORK.store(false, Ordering::Release);
                    tracing::info!("closet: the game's wardrobe is closed");
                }
                _ => {}
            }
        }
        Stage::Shut | Stage::Failed => WORK.store(false, Ordering::Release),
    }
}

#[cfg(test)]
mod tests {
    use super::{CAMERA, best_turn, coded, request};

    #[test]
    fn the_request_holds_the_place_as_the_game_lays_it_out() {
        let c = request([1.0, 2.0, 3.0], 0.5, 0x072b_3ff4);
        let w: Vec<u32> = c.iter().flat_map(|v| [*v as u32, (*v >> 32) as u32]).collect();
        assert_eq!(w[..7], [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits(), 1.0f32.to_bits(), 0.5f32.to_bits(), 0x52, 0x072b_3ff4]);
        assert_eq!(w[7..], [0, 0x2e2f_e61d, 0, 0, 0]);
    }

    #[test]
    fn numbers_are_coded_as_in_the_scripts() {
        // 0x6d undoes 0x65.
        let b = coded(7000).to_le_bytes();
        let back: Vec<u8> = b.iter().zip([0x85u8, 0x94, 0xa7, 0xb6]).map(|(b, k)| (b ^ k).wrapping_mul(0x6d)).collect();
        assert_eq!(u32::from_le_bytes(back.try_into().unwrap()), 7000);
    }

    #[test]
    fn he_turns_only_when_there_is_no_room_ahead() {
        assert_eq!(best_turn(1.0, |_| CAMERA).0, 1.0);
        let (h, r) = best_turn(0.0, |h| if (h - 1.0).abs() < 0.1 { 3.4 } else { 1.0 });
        assert!((h - 60f32.to_radians()).abs() < 1e-4 && r == 3.4);
        // No way is good: the roomiest.
        assert!((best_turn(0.0, |h| 1.0 + h.abs() * 0.2).1 - (1.0 + std::f32::consts::PI * 0.2)).abs() < 1e-3);
    }
}
