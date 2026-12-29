//! Lucia in Messages, beside The World Is Yours only (the owner's words,
//! 2026-12-28): there Jason is on his own. He has one text for her, she
//! answers it, and he blocks her. Kept with the save as `lucia 1`.

use larp_hle::settings::shop::chat::{Contact, Line, Sticker, Who};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

const NAME: &str = "Lucia";
const HIS: &str = "Dang Lu you gained a lot of weight eating honeybuns in prison, I dont think i can do this anymore take care of Little Tomato for me.";
const HERS: &str = "WTF ARE YOU SERIOUS!!!!!!";
const BLOCKED: &str = "You blocked Lucia";
/// The one text he can send; its row is short, the text is not.
const BREAK_UP: u8 = 0;
const ROW: &str = "Break up with Lucia";
/// After his text, in ms.
const ANSWERS: u64 = 3_000;
const BLOCKS: u64 = 7_000;

struct State {
    step: Step,
    unread: u32,
    photo: Option<Option<PathBuf>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Before,
    /// Sent at this time.
    Sent(u64),
    Answered(u64),
    Blocked,
}

impl Step {
    fn at(self, now: u64) -> Step {
        match self {
            Step::Sent(t) if now >= t + ANSWERS => Step::Answered(t),
            Step::Answered(t) if now >= t + BLOCKS => Step::Blocked,
            s => s,
        }
    }

    fn lines(self) -> Vec<Line> {
        let l = |who, text| Line { who, text, sticker: Sticker::None };
        let all = [l(Who::Me, HIS), l(Who::Friend, HERS), l(Who::Note, BLOCKED)];
        let n = match self {
            Step::Before => 0,
            Step::Sent(_) => 1,
            Step::Answered(_) => 2,
            Step::Blocked => 3,
        };
        all.into_iter().take(n).collect()
    }
}

static STATE: Mutex<State> = Mutex::new(State { step: Step::Before, unread: 0, photo: None });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// He sent `reply`, from the messages page.
pub(crate) fn sent(reply: u8) {
    let mut s = state();
    if reply == BREAK_UP && s.step == Step::Before {
        s.step = Step::Sent(crate::shop::now_ms());
        tracing::info!("chat: Lucia: he broke up with her");
    }
}

/// The contact, with `shown`: her thread is on the screen. None without The
/// World Is Yours.
pub(crate) fn contact(shown: bool) -> Option<Contact> {
    if !crate::shopentry::story::tower_here() {
        return None;
    }
    let mut s = state();
    let next = s.step.at(crate::shop::now_ms());
    if next != s.step {
        if matches!(next, Step::Answered(_)) {
            s.unread = 1;
            // (No picture of hers here is the game's.)
            crate::shoppopup::text(NAME, crate::shopcontacts::portrait("lucia"), HERS);
        }
        s.step = next;
    }
    if shown {
        s.unread = 0;
    }
    let photo = s.photo.get_or_insert_with(|| Some(crate::shopphone::pictures().join("guards").join("lucia.png")).filter(|p| p.is_file())).clone();
    Some(Contact {
        name: NAME,
        photo,
        status: if s.step == Step::Blocked { "Blocked" } else { "Available" },
        near: false,
        lines: s.step.lines(),
        replies: if s.step == Step::Before { vec![(BREAK_UP, ROW)] } else { vec![] },
        unread: s.unread,
        typing: matches!(s.step, Step::Sent(_)),
    })
}

pub(crate) fn save_lines() -> Vec<String> {
    if state().step == Step::Before { vec![] } else { vec!["lucia 1".into()] }
}

pub(crate) fn restore(lines: &[String]) {
    let over = crate::modsave::tagged(lines, "lucia").next().is_some();
    let mut s = state();
    (s.step, s.unread) = (if over { Step::Blocked } else { Step::Before }, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_answers_once_and_is_blocked() {
        let sent = Step::Sent(1_000);
        assert_eq!((Step::Before.at(9_999_999), sent.at(3_999)), (Step::Before, sent));
        let answered = sent.at(4_000);
        assert_eq!((answered, answered.at(7_999), answered.at(8_000)), (Step::Answered(1_000), answered, Step::Blocked));
        assert_eq!(Step::Blocked.lines().iter().map(|l| l.text).collect::<Vec<_>>(), [HIS, HERS, BLOCKED]);
    }

    #[test]
    fn it_is_kept_with_the_save() {
        restore(&[]);
        assert!(save_lines().is_empty());
        restore(&["lucia 1".into()]);
        let step = state().step;
        assert_eq!((step, save_lines()), (Step::Blocked, vec!["lucia 1".to_owned()]));
        restore(&[]);
    }
}
