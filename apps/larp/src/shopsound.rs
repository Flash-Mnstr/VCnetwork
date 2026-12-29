//! The phone's own sounds: when the cursor moves on VC Network's apps, and
//! when a text shows as a bubble (shoppopup.rs). The game
//! keeps its phone's sounds in one bank, `Phone_SoundSet_Default`. Nothing is
//! played from a file of ours.
//!
//! The bank, its natives and the options block were worked out by VISE
//! (letilav0, MIT: core/src/game_ui.cpp, game_ui_phone_sound).

use crate::modaddr::Addr;
use crate::shop::call;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const BANK_CREATE: Addr = Addr(0x4bf_1e60);
const BANK_HAS: Addr = Addr(0x4bf_1db0);
const BANK_CLEANUP: Addr = Addr(0x4bf_1e10);
const CREATE: Addr = Addr(0x4bf_1fc0);
const PREPARE: Addr = Addr(0x4bf_21f0);
const PLAY: Addr = Addr(0x4bf_2140);
const STOP: Addr = Addr(0x4bf_2340);
const CLEANUP: Addr = Addr(0x4bf_1f70);

const PHONE: u32 = joaat("Phone_SoundSet_Default");
/// The bank and its voice are given back this long after the last move.
const KEEP: u64 = 1_500;
/// (The chime of a text is longer.)
const KEEP_CHIME: u64 = 3_000;
/// The bank's sound for a text that comes in.
const CHIME: &str = "notification";
static CHIME_ASKED: AtomicBool = AtomicBool::new(false);

/// A text shows: its sound at the next tick.
pub(crate) fn chime() {
    CHIME_ASKED.store(true, Ordering::Release);
}

/// The bank's text tone, one after the other: a warning.
const BEEP: &str = "Text_Arrive_Tone";
static BEEP_ASKED: AtomicBool = AtomicBool::new(false);

/// One beep at the next tick; it cuts the last one short.
pub(crate) fn beep() {
    BEEP_ASKED.store(true, Ordering::Release);
}

/// What the move may be called in the bank, the likeliest first: the names
/// the phone's bank of the game before this one had, then plain ones.
const MOVES: &[&str] = &[
    "Menu_Navigate", "navigate", "nav", "scroll", "menu_scroll", "app_scroll", "app_navigate", "navigate_app", "nav_generic",
    "nav_up_down", "nav_left_right", "move", "focus", "highlight", "select_change", "swipe", "tick", "Phone_Generic_Key_02", "Phone_Generic_Key_03",
];
/// Others only looked for, once, so that the log says what the bank holds.
const OTHERS: &[&str] = &[
    "Menu_Accept", "Menu_Back", "select", "accept", "back", "cancel", "error", "tap", "click", "open", "close", "app_open", "app_close", "open_app", "close_app",
    "launch_app", "put_away", "take_out", "pull_out", "raise", "lower", "unlock", "lock", "home", "Click_Link", "Click_Back", "Click_Fail", "Click_Special",
    "Camera_Shoot", "Background_Sound", "Dial_and_Remote_Ring", "Remote_Ring", "Remote_Engaged", "Hang_Up", "Text_Arrive_Tone", "notification", "phone_default_ring",
    "message_sent", "message_received", "text_sent", "text_received", "send", "typing", "key_press", "keypress", "like", "page_change", "tab_change",
];

const fn joaat(name: &str) -> u32 {
    let b = name.as_bytes();
    let (mut h, mut i) = (0u32, 0);
    while i < b.len() {
        h = h.wrapping_add(b[i].to_ascii_lowercase() as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

#[derive(Default)]
struct State {
    /// The move's name in the bank: not looked for yet, or not there.
    name: Option<Option<&'static str>>,
    /// The bank, its voice, and when to give them back.
    held: Option<(u32, Option<u32>, u64)>,
}

static STATE: Mutex<State> = Mutex::new(State { name: None, held: None });

/// CREATE and PLAY read a block behind an eight byte header, and PLAY reads
/// it as a vector: the block itself has to lie on sixteen bytes.
#[repr(align(16))]
struct Options([u64; 12]);

/// Gives the voice and its bank back.
///
/// # Safety
/// As [`call`].
unsafe fn release(image: usize, bank: u32, voice: Option<u32>) {
    // SAFETY: by contract; handles this file was given.
    unsafe {
        if let Some(v) = voice {
            call(image + STOP, &[u64::from(v), 0]);
            call(image + CLEANUP, &[u64::from(v)]);
        }
        call(image + BANK_CLEANUP, &[u64::from(bank)]);
    }
}

/// On the script thread, every tick.
///
/// # Safety
/// As [`call`]: inside a script's call of a native, on its thread.
pub(crate) unsafe fn tick(image: usize, now: u64) {
    let (moved, beep) = (menu::moved_taken(), BEEP_ASKED.swap(false, Ordering::AcqRel));
    let chime = CHIME_ASKED.swap(false, Ordering::AcqRel) || beep;
    let asked = moved || chime;
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((bank, voice, at)) = s.held
        && (asked || now > at)
    {
        s.held = None;
        // SAFETY: by contract.
        unsafe { release(image, bank, voice) };
    }
    if !asked || (s.name == Some(None) && !chime) || [BANK_CREATE, BANK_HAS, BANK_CLEANUP, CREATE, PREPARE, PLAY, STOP, CLEANUP].iter().any(|&a| image + a < 0x1_0000) {
        return;
    }
    // SAFETY: by contract; the natives' own argument lists.
    unsafe {
        let bank = call(image + BANK_CREATE, &[u64::from(PHONE), 0])[0] as u32;
        if bank as i32 <= -1 {
            return;
        }
        let has = |name: &str| call(image + BANK_HAS, &[u64::from(bank), u64::from(joaat(name))])[0] & 0xff != 0;
        if !chime && s.name.is_none() {
            let there: Vec<&str> = MOVES.iter().chain(OTHERS).copied().filter(|n| has(n)).collect();
            // None at all: the bank is not loaded yet, asked again next move.
            if !there.is_empty() {
                let found = MOVES.iter().copied().find(|n| there.contains(n));
                tracing::info!("phone sound: moving on the apps plays {found:?}; in the phone's bank: {there:?}");
                s.name = Some(found);
            }
        }
        let name = if beep { Some(BEEP) } else if chime { Some(CHIME) } else { s.name.flatten() };
        let voice = name.and_then(|name| {
            let options = Options([0; 12]);
            let at = &raw const options.0[1] as u64;
            let v = call(image + CREATE, &[u64::from(bank), u64::from(joaat(name)), at])[0] as u32;
            if v as i32 <= -1 {
                return None;
            }
            call(image + PREPARE, &[u64::from(v)]);
            call(image + PLAY, &[u64::from(v), at]);
            Some(v)
        });
        s.held = Some((bank, voice, now + if chime { KEEP_CHIME } else { KEEP }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_hash_as_the_game_does() {
        // As VISE saw them play, and the bank's own name.
        assert_eq!([PHONE, joaat("notification"), joaat("hang_up"), joaat("phone_default_ring")], [0x028c_8633, 0x175d_347a, 0xc458_24e7, 0xe078_da14]);
    }

    #[test]
    fn the_options_block_lies_on_sixteen_bytes() {
        let o = Options([0; 12]);
        // The header is eight bytes, PLAY reads sixteen at the block's 0x20.
        let block = &raw const o.0[1] as usize + 8;
        assert!(block % 16 == 0 && block + 0x20 + 16 <= &raw const o as usize + size_of::<Options>());
    }
}
