//! The buttons beside a bed he lies in, as the game shows them in Jason's own:
//! first "Sleep" and "Get Up", then "Alarm", "Sleep until Morning" and "Back".
//!
//! The game's bed (its shared script program) makes one prompt group on the
//! player and gives it a prompt for each key below; the game picks the button
//! and draws it. The keys, the words and the order are its own. This only asks
//! for the same prompts and says which was pressed; what then happens is
//! shophome.rs's. Made, changed and removed on shophud.rs's one script.

use crate::shop::call;
use crate::shophud::{ADD_ACTION_FLAG, COMPLETED, CREATE_PROMPT, DEFINITION, GET_ACTION, REMOVE_PROMPT, SET_ACTION_TEXT, object, with_text};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Key {
    Sleep,
    /// "Get Up", then "Back".
    Back,
    Alarm,
    Until,
}

impl Key {
    /// The game's prompt for it.
    const fn prompt(self) -> u64 {
        match self {
            Key::Sleep => 0xe3f6_3a64,
            Key::Back => 0x7576_ae41,
            Key::Alarm => 0x10e2_0ab0,
            Key::Until => 0x4c05_9837,
        }
    }
}

/// What the game's bed marks its prompts with (the middle one PRIORITY_HIGH).
const MARKS: [u64; 3] = [0xc1f3_cfa4, 0x64bc_5360, 0x0176_e28b];
/// Presses this soon after the prompts changed are the last one's.
const CALM: Duration = Duration::from_millis(300);

type Want = Vec<(Key, String)>;

struct One {
    key: Key,
    id: u32,
    text: String,
    done: bool,
}

struct Shown {
    him: [u64; 2],
    group: u32,
    all: Vec<One>,
    at: Instant,
}

struct State {
    want: Want,
    shown: Option<Shown>,
    pressed: Option<Key>,
    /// The game had taken one up (it draws it bright and reads its button).
    taken: bool,
    failed: bool,
}

static STATE: Mutex<State> = Mutex::new(State { want: Vec::new(), shown: None, pressed: None, taken: false, failed: false });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Shows these from now on; none takes them away.
pub(crate) fn want(what: Want) {
    let mut s = state();
    if what.is_empty() {
        (s.pressed, s.taken, s.failed) = (None, false, false);
    }
    if s.want != what {
        s.want = what;
    }
}

/// The one pressed since the last call.
pub(crate) fn take() -> Option<Key> {
    state().pressed.take()
}

/// Whether the game has the prompts, so that its buttons work.
pub(crate) fn works() -> bool {
    let s = state();
    s.taken && !s.failed
}

/// # Safety
/// As `call`, always on the same script's thread (shophud.rs `step`); `me` the
/// player.
pub(crate) unsafe fn step(image: usize, me: [u64; 2]) {
    let mut s = state();
    if s.want.is_empty() && s.shown.is_none() || s.failed && s.shown.is_none() {
        return;
    }
    // SAFETY: by contract, throughout; the natives were checked by shophud.rs.
    unsafe {
        let other = |a: &Shown, w: &Want| !a.all.iter().map(|o| o.key).eq(w.iter().map(|w| w.0));
        if s.shown.as_ref().is_some_and(|a| s.want.is_empty() || a.him != me || other(a, &s.want) || a.all.iter().any(|o| object(image, o.id).is_none())) {
            if let Some(a) = s.shown.take() {
                call(image + REMOVE_PROMPT.0, &[u64::from(a.group)]);
            }
        }
        if s.want.is_empty() || s.failed {
            return;
        }
        if s.shown.is_none() {
            let group = call(image + CREATE_PROMPT.0, &[DEFINITION, 0, 0, me[0], me[1], 0, 0, 1, 0, 0, 0, 0])[0] as u32;
            let all: Vec<One> = if group == 0 { Vec::new() } else {
                s.want.iter().map(|(key, text)| One { key: *key, id: call(image + GET_ACTION.0, &[u64::from(group), key.prompt()])[0] as u32, text: text.clone(), done: true }).collect()
            };
            if all.is_empty() || all.iter().any(|o| object(image, o.id).is_none()) {
                tracing::warn!("bed prompt: not made (group {group:#x})");
                if group != 0 {
                    call(image + REMOVE_PROMPT.0, &[u64::from(group)]);
                }
                s.failed = true;
                return;
            }
            for o in &all {
                for mark in MARKS {
                    call(image + ADD_ACTION_FLAG.0, &[u64::from(o.id), mark]);
                }
                with_text(&larp_i18n::tr(&o.text), |v| call(image + SET_ACTION_TEXT.0, &[u64::from(o.id), v]));
            }
            tracing::info!("bed prompt: {:?} on him ({group:#x})", all.iter().map(|o| o.text.as_str()).collect::<Vec<_>>());
            s.shown = Some(Shown { him: me, group, all, at: Instant::now() });
        }
        let State { want, shown, pressed, taken, .. } = &mut *s;
        let Some(a) = shown.as_mut() else { return };
        let calm = a.at.elapsed() >= CALM;
        for (o, (_, text)) in a.all.iter_mut().zip(want.iter()) {
            if o.text != *text {
                o.text.clone_from(text);
                with_text(&larp_i18n::tr(text), |v| call(image + SET_ACTION_TEXT.0, &[u64::from(o.id), v]));
            }
            if !*taken && object(image, o.id).and_then(|at| crate::shopnames::read_u64(at + 0x1f0)).is_some_and(|with| with != 0) {
                *taken = true;
                tracing::info!("bed prompt: the game has them");
            }
            // (Told once for each press, and not for one that began before.)
            let done = call(image + COMPLETED.0, &[u64::from(o.id)])[0] & 0xff != 0;
            if done && !o.done && calm {
                tracing::info!("bed prompt: {:?} pressed", o.key);
                *pressed = Some(o.key);
                *taken = true;
            }
            o.done = done;
        }
    }
}

/// When he gets up: the game's four times, each with its hour.
pub(crate) const TIMES: [(&str, u32); 4] = [("Morning", 6), ("Noon", 12), ("Evening", 18), ("Night", 0)];

/// The one the game offers first at this hour.
pub(crate) fn first_time(hour: u32) -> usize {
    match hour {
        15..18 => 3,
        9..15 => 2,
        3..9 => 1,
        _ => 0,
    }
}

#[test]
fn the_first_time_is_the_games_and_never_the_hour_it_is() {
    assert_eq!([0, 3, 9, 15, 18, 23].map(first_time), [0, 1, 2, 3, 0, 0]);
    for h in 0..24 {
        assert_ne!(TIMES[first_time(h)].1, h);
    }
}
