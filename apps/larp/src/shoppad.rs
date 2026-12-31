//! The title's own button prompts (its _UI_PROMPT natives), for a press that
//! belongs to no place: a button's picture and a few words where the title
//! shows its own. For display only: what is pressed is read by
//! whoever wants it (`settings::shop::chord`).
//!
//! The natives' argument blocks were read in the title's code: BEGIN takes
//! none and gives the prompt; every other one takes the prompt in the first
//! cell and its value in the second. The text is a label's hash (0x450bfb0,
//! which has no public name), and shoppopup.rs has labels of our own.
//! Prompts belong to the script that made them, so all of it runs on
//! shophud.rs's one.

use crate::modaddr::Addr;
use crate::shop::{call, joaat};
use std::sync::Mutex;

const BEGIN: Addr = Addr(0x44f_bad0);
const CONTROL: Addr = Addr(0x450_b7c0);
const TEXT: Addr = Addr(0x450_bfb0);
const ENABLED: Addr = Addr(0x450_b8e0);
const VISIBLE: Addr = Addr(0x450_c0f0);
const STANDARD: Addr = Addr(0x450_bec0);
const HOLD_ON: Addr = Addr(0x450_b980);
const END: Addr = Addr(0x450_aed0);
const DELETE: Addr = Addr(0x450_ae80);
const VALID: Addr = Addr(0x450_b100);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pad {
    /// The left trigger, to be held.
    Trigger,
    /// Y, a press.
    Y,
}

impl Pad {
    /// The title's names for the buttons as such, whatever they do.
    const fn control(self) -> u32 {
        match self {
            Pad::Trigger => joaat(b"INPUT_CONTEXT_LT"),
            Pad::Y => joaat(b"INPUT_CONTEXT_Y"),
        }
    }
}

type Text = &'static str;
/// The trigger's words and Y's, each if it is to show.
pub(crate) type Want = [Option<Text>; 2];
const PADS: [Pad; 2] = [Pad::Trigger, Pad::Y];

struct State {
    want: Want,
    /// The trigger's words at the couch (shopcouch.rs): they go first.
    couch: Option<Text>,
    shown: [Option<(Text, u32)>; 2],
    /// One that could not be made is not tried again.
    failed: bool,
}

static STATE: Mutex<State> = Mutex::new(State { want: [None; 2], couch: None, shown: [None; 2], failed: false });

/// Shows these from now on.
pub(crate) fn want(what: Want) {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).want = what;
}

/// Shows the trigger's at the couch, or no longer.
pub(crate) fn want_couch(text: Option<Text>) {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).couch = text;
}

/// Whether the prompts can't be shown (then a line has to tell him).
pub(crate) fn failed() -> bool {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).failed
}

/// # Safety
/// As `call`, always on the same script's thread (shophud.rs `step`).
pub(crate) unsafe fn step(image: usize) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.failed || s.want == [None; 2] && s.couch.is_none() && s.shown == [None; 2] {
        return;
    }
    if [BEGIN, CONTROL, TEXT, ENABLED, VISIBLE, STANDARD, HOLD_ON, END, DELETE, VALID].into_iter().any(|f| image + f < 0x1_0000) {
        tracing::warn!("pad prompt: another build of the game");
        s.failed = true;
        return;
    }
    let want = if s.couch.is_some() { [s.couch, None] } else { s.want };
    for (i, pad) in PADS.into_iter().enumerate() {
        // SAFETY: by contract; the blocks as told above.
        unsafe {
            if let Some((text, prompt)) = s.shown[i] {
                // (A load takes the script's prompts with it.)
                let there = call(image + VALID, &[u64::from(prompt)])[0] & 0xff != 0;
                if there && want[i] == Some(text) {
                    continue;
                }
                if there {
                    call(image + ENABLED, &[u64::from(prompt), 0]);
                    call(image + VISIBLE, &[u64::from(prompt), 0]);
                    call(image + DELETE, &[u64::from(prompt)]);
                }
                s.shown[i] = None;
            }
            let Some(text) = want[i] else { continue };
            match make(image, pad, text) {
                Some(prompt) => s.shown[i] = Some((text, prompt)),
                None => s.failed = true,
            }
        }
    }
}

/// # Safety
/// As `step`, with the natives there.
unsafe fn make(image: usize, pad: Pad, text: Text) -> Option<u32> {
    // SAFETY: by contract.
    unsafe {
        let label = crate::shoppopup::own_label(image, &larp_i18n::tr(text));
        let prompt = if label.is_some() { call(image + BEGIN, &[])[0] as u32 } else { 0 };
        let Some(label) = label.filter(|_| prompt.wrapping_add(1) > 1) else {
            tracing::warn!("pad prompt: not made ({prompt:#x}, label {label:x?})");
            return None;
        };
        let set = |f: Addr, v: u32| {
            call(image + f, &[u64::from(prompt), u64::from(v)]);
        };
        set(CONTROL, pad.control());
        set(TEXT, label);
        match pad {
            // (With the ring round it, as the title's own.)
            Pad::Trigger => _ = call(image + HOLD_ON, &[u64::from(prompt)]),
            Pad::Y => set(STANDARD, 0),
        }
        set(ENABLED, 1);
        set(VISIBLE, 1);
        call(image + END, &[u64::from(prompt)]);
        static TOLD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if TOLD.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 6 {
            tracing::info!("pad prompt: {pad:?} \"{text}\" shows ({prompt:#x})");
        }
        Some(prompt)
    }
}

#[test]
fn the_buttons_are_the_games_names() {
    assert_eq!((Pad::Trigger.control(), Pad::Y.control()), (0xc13a_6564, 0xd51b_784f));
}
