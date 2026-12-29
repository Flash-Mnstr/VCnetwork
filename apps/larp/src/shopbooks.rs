//! The Accountant in Messages (the owner's words, 2026-12-29: "one text a day
//! sounds good", "name the contact Accountant"): each morning of the game one
//! text with what every business paid into the bank since the last one.
//! Kept with the save as `books` lines.

use larp_hle::settings::shop::chat::{Contact, Line, Sticker, Who};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

const NAME: &str = "Accountant";
const DAY: i64 = 24 * 3600;
/// The hour he writes at.
const MORNING: i64 = 9 * 3600;
/// Texts kept.
const LOG: usize = 5;

/// The businesses' keys and what each paid.
type Sums = Vec<(u32, u32)>;

struct State {
    /// Paid since his last text.
    pot: Sums,
    /// The morning of his last text (0: none yet).
    wrote: i64,
    log: Vec<Sums>,
    unread: u32,
    next: u64,
    photo: Option<Option<PathBuf>>,
}

const NONE: State = State { pot: Vec::new(), wrote: 0, log: Vec::new(), unread: 0, next: 0, photo: None };
static STATE: Mutex<State> = Mutex::new(NONE);

/// (Asks nothing of the businesses' state while it is held: they call `paid`
/// with theirs locked.)
fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn add(pot: &mut Sums, key: u32, amount: u32) {
    match pot.iter_mut().find(|p| p.0 == key) {
        Some(p) => p.1 = p.1.saturating_add(amount),
        None => pot.push((key, amount)),
    }
}

/// Business `key` paid `amount` into the bank.
pub(crate) fn paid(key: u32, amount: u32) {
    if amount > 0 {
        add(&mut state().pot, key, amount);
    }
}

fn words(sums: &Sums) -> String {
    let money = |n: u64| larp_i18n::money(n as i64);
    let mut by: Vec<_> = sums.iter().filter_map(|&(k, n)| Some((crate::business::name_of(k)?, n))).collect();
    // (The best first.)
    by.sort_by_key(|b| std::cmp::Reverse(b.1));
    let total = by.iter().map(|b| u64::from(b.1)).sum();
    if let [(name, _)] = by[..] {
        return format!("Morning. {name} made {}. It's in your bank.", money(total));
    }
    let each: Vec<_> = by.iter().map(|b| format!("{} {}", b.0, money(b.1.into()))).collect();
    format!("Morning. Your businesses made {}, it's in your bank. {}.", money(total), each.join(", "))
}

impl State {
    /// His text of this morning, if there is one to write.
    fn writes(&mut self, epoch: i64) -> Option<String> {
        let morning = (epoch - MORNING).div_euclid(DAY);
        // (The clock can be behind after an older save: then from there on.)
        // (The first one comes the next morning, and a morning with nothing to
        // tell is over too: else he wrote at the hour of the first payment.)
        self.wrote = if self.wrote == 0 { morning } else { self.wrote.min(morning) };
        if morning == self.wrote {
            return None;
        }
        self.wrote = morning;
        if self.pot.is_empty() {
            return None;
        }
        let sums = std::mem::take(&mut self.pot);
        let text = words(&sums);
        self.log.push(sums);
        let over = self.log.len().saturating_sub(LOG);
        self.log.drain(..over);
        self.unread = (self.unread + 1).min(LOG as u32);
        Some(text)
    }

    fn lines(&self) -> Vec<String> {
        let sums = |s: &Sums| s.iter().map(|(k, n)| format!(" {k:08x}:{n}")).collect::<String>();
        let mut v = Vec::new();
        if self.wrote != 0 {
            v.push(format!("books at {} {}", self.wrote, self.unread));
        }
        if !self.pot.is_empty() {
            v.push(format!("books pot{}", sums(&self.pot)));
        }
        // (Numbered: two days can be the same.)
        v.extend(self.log.iter().enumerate().map(|(i, s)| format!("books text {i}{}", sums(s))));
        v
    }

    fn read(lines: &[String]) -> State {
        let sums = |w: &[&str]| w.iter().filter_map(|p| {
            let (k, n) = p.split_once(':')?;
            Some((u32::from_str_radix(k, 16).ok()?, n.parse().ok()?))
        }).collect::<Sums>();
        let mut s = NONE;
        for w in crate::modsave::tagged(lines, "books") {
            match w[..] {
                ["at", at, unread] => (s.wrote, s.unread) = (at.parse().unwrap_or(0), unread.parse().unwrap_or(0)),
                ["pot", ref rest @ ..] => s.pot = sums(rest),
                ["text", _, ref rest @ ..] if s.log.len() < LOG => s.log.push(sums(rest)),
                _ => {}
            }
        }
        s
    }
}

/// # Safety
/// On the hook's script thread.
pub(crate) unsafe fn tick(image: usize) {
    if !crate::modsave::ready() {
        return;
    }
    let now = crate::shop::now_ms();
    let Ok(mut s) = STATE.try_lock() else { return };
    if now < s.next {
        return;
    }
    s.next = now + 2_000;
    if s.pot.is_empty() && s.wrote == 0 {
        return;
    }
    // SAFETY: by contract.
    let epoch = unsafe { crate::shopclock::epoch(image) };
    if epoch <= 0 || crate::shopclock::standing() {
        return;
    }
    if let Some(text) = s.writes(epoch) {
        tracing::info!("books: the Accountant writes at {epoch}: {text}");
        crate::shoppopup::text(NAME, crate::shopcontacts::portrait("accountant"), &text);
    }
}

/// The contact, with `shown`: his thread is on the screen. None before the
/// first business.
pub(crate) fn contact(shown: bool) -> Option<Contact> {
    if !crate::business::owns_any() {
        return None;
    }
    let mut s = state();
    if shown {
        s.unread = 0;
    }
    let photo = s.photo.get_or_insert_with(|| Some(crate::shopphone::pictures().join("guards").join("accountant.png")).filter(|p| p.is_file())).clone();
    let line = |text: String| Line { who: Who::Friend, text: crate::shoprooms::alley::kept(text), sticker: Sticker::None };
    let mut lines: Vec<_> = s.log.iter().map(|sums| line(words(sums))).collect();
    if lines.is_empty() {
        lines.push(line("I keep your books. Every morning I'll text you what your businesses made.".into()));
    }
    Some(Contact { name: NAME, photo, status: "Keeps your books", near: false, lines, replies: vec![], unread: s.unread, typing: false })
}

pub(crate) fn save_lines() -> Vec<String> {
    state().lines()
}

pub(crate) fn restore(lines: &[String]) {
    let mut s = state();
    let photo = s.photo.take();
    *s = State::read(lines);
    s.photo = photo;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(i: usize) -> u32 {
        crate::business::BUSINESSES[i].key
    }

    #[test]
    fn one_text_a_day_with_what_each_made() {
        let mut s = NONE;
        let at = |day: i64, hour: i64| day * DAY + hour * 3600;
        assert_eq!(s.writes(at(99, 12)), None);
        // (Bought at two, paid at two: he writes in the morning.)
        assert_eq!(s.writes(at(100, 9)), None);
        add(&mut s.pot, key(0), 1_000);
        add(&mut s.pot, key(1), 5_000);
        add(&mut s.pot, key(0), 500);
        assert_eq!(s.writes(at(100, 14)), None);
        let t = s.writes(at(101, 9)).unwrap();
        assert!(t.contains("$6,500"), "{t}");
        let place = |i: usize| t.find(crate::business::BUSINESSES[i].name).unwrap();
        assert!(place(1) < place(0) && t.contains("$1,500"), "{t}");
        // No second one that day, nor in the night after it.
        add(&mut s.pot, key(0), 700);
        assert_eq!((s.writes(at(101, 23)), s.writes(at(102, 8))), (None, None));
        let t = s.writes(at(102, 9)).unwrap();
        assert!(t.contains("made $700"), "{t}");
        assert_eq!((s.unread, s.log.len(), s.pot.len()), (2, 2, 0));
        // An older save: the clock is behind, he still writes the next day.
        add(&mut s.pot, key(0), 700);
        assert_eq!(s.writes(at(50, 12)), None);
        assert!(s.writes(at(51, 12)).is_some());
        for day in 52..70 {
            add(&mut s.pot, key(0), 1);
            assert!(s.writes(at(day, 12)).is_some());
        }
        assert_eq!((s.log.len(), s.unread), (LOG, LOG as u32));
    }

    #[test]
    fn the_books_come_back_from_a_save() {
        let mut s = NONE;
        assert!(s.lines().is_empty());
        s.writes(MORNING + DAY);
        for day in 2..5 {
            add(&mut s.pot, key(0), 900);
            add(&mut s.pot, larp_hle::settings::shop::PANDAMART, 40);
            s.writes(day * DAY + MORNING);
        }
        add(&mut s.pot, key(2), 30);
        let lines = s.lines();
        let back = State::read(&lines);
        assert_eq!((back.lines(), back.log.len(), back.unread), (lines, 3, 3));
        assert!(State::read(&["books at x".into(), "books pot zz".into(), "books".into()]).lines().is_empty());
    }

    /// A bubble shows at most 250 bytes: the total is in them with every
    /// business there is.
    #[test]
    fn the_total_comes_first() {
        let all: Sums = crate::business::BUSINESSES.iter().map(|b| (b.key, 99_999)).collect();
        let t = words(&all);
        assert!(t.find("in your bank").unwrap() < 100, "{t}");
    }
}
