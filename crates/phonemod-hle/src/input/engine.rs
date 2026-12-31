//! The pad and the keys of a loader that gives them to the game's engine
//! itself, with no GameInput behind them: VODKA Continued's Native renderer
//! (`native/crates/hustler-input/src/engine.rs` there). It replaces the
//! engine's functions that asked the console's library, so the wrapped
//! readings in `gameinput.rs` are never asked for and the phone page got no
//! press at all, from arrow keys or a controller (a player's report,
//! 2026-12-31).
//!
//! Its two functions stay as they are. Ours runs after each and passes what
//! it left in the engine's pad through `give`, as for GameInput. Nothing is
//! done unless the functions are found replaced in that loader's way: its
//! jump, then traps over the rest of the first 19 bytes.

use super::{A, B, DOWN, GamepadState, LEFT, LEFT_SHOULDER, LEFT_STICK, RIGHT, RIGHT_SHOULDER, UP, Y};

const MENU: u32 = 0x1;
const VIEW: u32 = 0x2;
const X: u32 = 0x10;
const RIGHT_STICK: u32 = 0x2000;

/// The whole instructions the replaced functions began with.
const ENTRY: usize = 19;

/// The engine's number for each button.
const BUTTONS: [(u32, u32); 14] = [
    (2, LEFT_SHOULDER),
    (3, RIGHT_SHOULDER),
    (4, Y),
    (5, B),
    (6, A),
    (7, X),
    (8, VIEW),
    (9, LEFT_STICK),
    (0xa, RIGHT_STICK),
    (0xb, MENU),
    (0xc, UP),
    (0xd, RIGHT),
    (0xe, DOWN),
    (0xf, LEFT),
];

/// What the engine's pad object holds of one reading: a bit for each button
/// number, how far each is down (0 and 1 are the triggers), and the sticks
/// left x, left y, right x, right y with down positive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct EnginePad {
    bits: u32,
    down: [f32; 16],
    sticks: [f32; 4],
}

impl EnginePad {
    fn state(&self) -> GamepadState {
        let buttons = BUTTONS.iter().filter(|(n, _)| self.bits & 1 << n != 0).fold(0, |all, (_, b)| all | b);
        let [left_x, left_y, right_x, right_y] = self.sticks;
        GamepadState { buttons, left_trigger: self.down[0], right_trigger: self.down[1], left_x, left_y: -left_y, right_x, right_y: -right_y }
    }

    /// The same pad with what the page left of the reading.
    fn with(&self, s: &GamepadState) -> Self {
        let mut pad = *self;
        for (n, button) in BUTTONS {
            let held = s.buttons & button != 0;
            if held != (self.bits & 1 << n != 0) {
                pad.bits ^= 1 << n;
                pad.down[n as usize] = f32::from(u8::from(held));
            }
        }
        (pad.down[0], pad.down[1]) = (s.left_trigger, s.right_trigger);
        pad.sticks = [s.left_x, -s.left_y, s.right_x, -s.right_y];
        pad
    }
}

/// Where the function of a replaced entry at `at` goes; `None` for any other code.
fn replaced(at: usize, entry: &[u8; ENTRY]) -> Option<usize> {
    let [0xe9, a, b, c, d, rest @ ..] = entry else { return None };
    rest.iter().all(|&b| b == 0xcc).then(|| (at + 5).wrapping_add_signed(i32::from_le_bytes([*a, *b, *c, *d]) as isize))
}

#[cfg(windows)]
pub(super) use hook::watch;

#[cfg(windows)]
mod hook {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_READWRITE, VirtualAlloc, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    use super::{ENTRY, EnginePad, replaced};
    use crate::input::{give, note_walk};
    use crate::settings::menu;
    use crate::title;

    /// A pad object reads its pad, once a frame.
    const UPDATE_PAD: usize = 0x7a_4150;
    /// The keyboards are read, the first thing of a frame.
    const READ_KEYS: usize = 0x43a_1c30;
    /// Two key tables of 256 bytes, and which of them holds.
    const KEY_TABLES: usize = 0x9ab_17e8;
    const KEY_TABLE: usize = 0x9ab_1ae8;

    // The pad object's fields.
    const SLOT: usize = 0x2c;
    const BITS: usize = 0x30;
    const STICKS: usize = 0x38;
    const DOWN: usize = 0x48;
    const THERE: usize = 0x45c;
    const RAW_STICKS: usize = 0x498;
    const PRESSED: usize = 0x4a8;

    static BASE: AtomicUsize = AtomicUsize::new(0);
    static PAD_WAS: AtomicUsize = AtomicUsize::new(0);
    static KEYS_WAS: AtomicUsize = AtomicUsize::new(0);
    /// Pad reads that came through GameInput: with any, that is the way in.
    pub(in crate::input) static GAMEINPUT: AtomicU64 = AtomicU64::new(0);

    fn elsewhere() -> bool {
        GAMEINPUT.load(Ordering::Relaxed) != 0
    }

    /// Microseconds, as GameInput's clock counts.
    fn now() -> u64 {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_micros() as u64 + 1
    }

    unsafe extern "system" fn update_pad(pad: *mut u8) {
        // SAFETY: the loader's function with its own argument; the fields are
        // the engine's own, on its thread for them, just written by it.
        unsafe {
            std::mem::transmute::<usize, unsafe extern "system" fn(*mut u8)>(PAD_WAS.load(Ordering::Acquire))(pad);
            if elsewhere() {
                return;
            }
            if pad.add(THERE).read() != 1 {
                if pad.add(SLOT).cast::<u32>().read() == 0 {
                    note_walk(None);
                }
                return;
            }
            let was = EnginePad { bits: pad.add(BITS).cast::<u32>().read(), down: pad.add(DOWN).cast::<[f32; 16]>().read(), sticks: pad.add(STICKS).cast::<[f32; 4]>().read() };
            let read = was.state();
            let mut left = read;
            let _ = give(&mut left, now(), 0);
            let is = was.with(&left);
            if is != was {
                pad.add(BITS).cast::<u32>().write(is.bits);
                pad.add(PRESSED).cast::<u32>().write(is.bits);
                pad.add(DOWN).cast::<[f32; 16]>().write(is.down);
                pad.add(STICKS).cast::<[f32; 4]>().write(is.sticks);
                pad.add(RAW_STICKS).cast::<[f32; 4]>().write(is.sticks);
            }
        }
    }

    /// Keys are the pad's buttons too; while the page owns the phone the game gets neither.
    unsafe extern "system" fn read_keys() {
        // SAFETY: the loader's function; then the engine's own table that
        // holds, on its one thread that writes it.
        unsafe {
            std::mem::transmute::<usize, unsafe extern "system" fn()>(KEYS_WAS.load(Ordering::Acquire))();
            if !elsewhere() && menu::phone_owns_keys() {
                let base = BASE.load(Ordering::Relaxed);
                let holds = ((base + KEY_TABLE) as *const u32).read_volatile() & 1;
                ((base + KEY_TABLES) as *mut [u8; 256]).add(holds as usize).write([0; 256]);
            }
        }
    }

    fn entry(base: usize, rva: usize) -> Option<usize> {
        let at = base + rva;
        // SAFETY: checked readable first.
        title::readable(at, ENTRY).then(|| unsafe { (at as *const [u8; ENTRY]).read_volatile() }).and_then(|code| replaced(at, &code))
    }

    /// A page of ours within a 32-bit jump of `near`, with a jump to each function.
    fn relays(near: usize, to: [usize; 2]) -> Option<[usize; 2]> {
        const STEP: usize = 0x1_0000;
        let below = near & !(STEP - 1);
        let page = (1..0x7000usize).find_map(|n| {
            let at = below.checked_sub(n * STEP)?;
            // SAFETY: asks for free memory at that place; nothing else is touched.
            let page = unsafe { VirtualAlloc(at as *const c_void, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) };
            (!page.is_null()).then_some(page as usize)
        })?;
        for (i, to) in to.iter().enumerate() {
            let mut jump = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            jump[6..].copy_from_slice(&(*to as u64).to_le_bytes());
            // SAFETY: our page.
            unsafe { ((page + i * 16) as *mut [u8; 14]).write_unaligned(jump) };
        }
        let mut old = 0;
        // SAFETY: our page, done being written.
        unsafe {
            if VirtualProtect(page as *const c_void, 0x1000, PAGE_EXECUTE_READ, &mut old) == 0 {
                return None;
            }
            FlushInstructionCache(GetCurrentProcess(), page as *const c_void, 32);
        }
        Some([page, page + 16])
    }

    /// Turns the jump at `at` to `to`. Its four bytes lie in one line of the
    /// processor's, so a thread that runs it sees the old way or the new.
    unsafe fn turn(at: usize, to: usize) -> bool {
        let Ok(jump) = i32::try_from(to as i64 - (at + 5) as i64) else { return false };
        let mut old = 0;
        // SAFETY: by contract a jump of five bytes at `at`.
        unsafe {
            if VirtualProtect(at as *const c_void, 5, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                return false;
            }
            ((at + 1) as *mut i32).write_unaligned(jump);
            VirtualProtect(at as *const c_void, 5, old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), at as *const c_void, 5);
        }
        true
    }

    fn install(base: usize) -> Result<(), &'static str> {
        let (Some(pad), Some(keys)) = (entry(base, UPDATE_PAD), entry(base, READ_KEYS)) else {
            return Err("the loader's functions changed");
        };
        BASE.store(base, Ordering::Release);
        PAD_WAS.store(pad, Ordering::Release);
        KEYS_WAS.store(keys, Ordering::Release);
        let [pad, keys] = relays(base, [update_pad as *const () as usize, read_keys as *const () as usize]).ok_or("no room near the game")?;
        // SAFETY: both are jumps, checked above; ours have the functions' signatures.
        unsafe {
            if !turn(base + UPDATE_PAD, pad) {
                return Err("the pad's jump could not be turned");
            }
            if !turn(base + READ_KEYS, keys) {
                tracing::warn!("input: native renderer: keys also reach the game while the page is open");
            }
        }
        Ok(())
    }

    /// Waits for the loader to put its functions in. Ends as soon as a pad
    /// is read through GameInput: then this isn't that loader.
    pub(in crate::input) fn watch(base: usize) {
        std::thread::spawn(move || {
            for _ in 0..6000 {
                if elsewhere() {
                    return;
                }
                if entry(base, UPDATE_PAD).is_some() && entry(base, READ_KEYS).is_some() {
                    // (The loader gives the pages their protection back.)
                    std::thread::sleep(Duration::from_millis(200));
                    match install(base) {
                        Ok(()) => tracing::info!("input: native renderer: its pad and keys reach the phone page first"),
                        Err(e) => tracing::warn!("input: native renderer: {e}; the phone page gets no buttons"),
                    }
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    }
}

#[cfg(windows)]
pub(super) fn gameinput_read() {
    hook::GAMEINPUT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

#[test]
fn an_arrow_key_is_the_engines_button_and_back() {
    let mut pad = EnginePad { bits: 1 << 0xe | 1 << 6, sticks: [0.5, -1.0, 0.0, 0.25], ..EnginePad::default() };
    (pad.down[0xe], pad.down[6], pad.down[1]) = (1.0, 1.0, 0.75);
    let s = pad.state();
    assert_eq!((s.buttons, s.right_trigger, s.left_x, s.left_y, s.right_y), (DOWN | A, 0.75, 0.5, 1.0, -0.25));
    assert_eq!(pad.with(&s), pad);
    let nothing = pad.with(&GamepadState::default());
    assert_eq!((nothing.bits, nothing.down, nothing.sticks), (0, [0.0; 16], [0.0; 4]));
    let up = pad.with(&GamepadState { buttons: UP, ..GamepadState::default() });
    assert_eq!((up.bits, up.down[0xc], up.down[0xe]), (1 << 0xc, 1.0, 0.0));
}

#[test]
fn every_button_goes_there_and_back() {
    let all = (0..14).fold(0, |all, n| all | 1 << n);
    let pad = EnginePad::default().with(&GamepadState { buttons: all, ..GamepadState::default() });
    assert_eq!((pad.bits, pad.state().buttons), (0xfffc, all));
}

#[test]
fn only_that_loaders_replacement_is_taken() {
    let mut code = [0xcc; ENTRY];
    code[..5].copy_from_slice(&[0xe9, 0xfb, 0xff, 0xff, 0xff]);
    assert_eq!(replaced(0x1000, &code), Some(0x1000));
    // Another mod's detour, and the game's own code.
    code[7] = 0x90;
    assert_eq!(replaced(0x1000, &code), None);
    assert_eq!(replaced(0x1000, b"\x41\x57\x41\x56\x41\x55\x41\x54\x56\x57\x55\x53\x48\x81\xEC\xF8\x00\x00\x00"), None);
}
