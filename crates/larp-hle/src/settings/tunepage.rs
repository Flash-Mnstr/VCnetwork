//! The Settings app ("add settings on vc network which can edit police and
//! other things in the mod", "a detailed professional settings page", "details
//! in information wise": the owner, 2026-12-31). The kinds first, then one
//! kind's settings; left and right change the chosen one.

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, UP, money, shop, tr, tr_args};
use larp_gpu::phonescreen::{Kind, Tune, Tunes};
use shop::tunelist::{self, Setting, Words};
use std::time::Instant;

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    kind: usize,
    inside: bool,
    at: usize,
    /// The reset was pressed once: the next press does it.
    sure: bool,
}

pub(super) fn open(a: &mut App) {
    a.tunes = Browser { open: true, ..Browser::default() };
}

#[derive(Debug, PartialEq, Eq)]
enum Does {
    Nothing,
    /// One step of setting `.0`, up or down.
    Step(usize, bool),
    /// A on setting `.0`: a switch flips, a number goes back to its own.
    Press(usize),
    AskReset,
    /// The settings of the open kind, or of all.
    Reset(bool),
}

fn round(at: usize, n: usize, back: bool) -> usize {
    (at + if back { n - 1 } else { 1 }) % n
}

impl Browser {
    /// `counts`: how many settings each kind has. (After them comes a row that
    /// puts them all back, and after the kinds one for everything.)
    fn input(&mut self, counts: &[usize], act: u32) -> Does {
        let n = counts.len();
        let sure = std::mem::take(&mut self.sure);
        if act & BACK != 0 {
            if self.inside { self.inside = false } else { self.open = false }
            return Does::Nothing;
        }
        if n == 0 {
            return Does::Nothing;
        }
        if !self.inside {
            let was = self.kind;
            if act & (UP | DOWN) != 0 {
                self.kind = round(self.kind, n + 1, act & UP != 0);
            } else if act & CONFIRM != 0 && self.kind == n {
                if sure {
                    return Does::Reset(true);
                }
                self.sure = true;
                return Does::AskReset;
            } else if act & (CONFIRM | RIGHT) != 0 && self.kind < n {
                self.inside = true;
            }
            if self.kind != was {
                self.at = 0;
            }
            return Does::Nothing;
        }
        let rows = counts[self.kind.min(n - 1)];
        self.at = self.at.min(rows);
        if act & (UP | DOWN) != 0 {
            self.at = round(self.at, rows + 1, act & UP != 0);
        } else if act & (PREV_PAGE | NEXT_PAGE) != 0 {
            (self.kind, self.at) = (round(self.kind, n, act & PREV_PAGE != 0), 0);
        } else if self.at == rows {
            if act & CONFIRM != 0 {
                if sure {
                    return Does::Reset(false);
                }
                self.sure = true;
                return Does::AskReset;
            }
        } else if act & (LEFT | RIGHT) != 0 {
            return Does::Step(self.at, act & RIGHT != 0);
        } else if act & CONFIRM != 0 {
            return Does::Press(self.at);
        }
        Does::Nothing
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.tunes.open {
        return false;
    }
    let counts: Vec<usize> = tunelist::all().iter().map(|k| k.settings.len()).collect();
    let does = a.tunes.input(&counts, act);
    let kind = a.tunes.kind;
    let of = |i: usize| tunelist::all().get(kind).and_then(|k| k.settings.get(i).cloned());
    let say = |a: &mut App, line: &str| {
        a.notice_refused = false;
        a.notice = Some((tr(line), Instant::now()));
    };
    let put = |i: usize, to: Option<i64>| to.is_some_and(|to| tunelist::change(kind, i, to));
    let later = match does {
        Does::Nothing => false,
        Does::Step(i, up) => put(i, of(i).map(|s| s.stepped(up))) && of(i).is_some_and(|s| s.later),
        Does::Press(i) => put(i, of(i).map(|s| if s.words == Words::Switch { 1 - s.value } else { s.own })) && of(i).is_some_and(|s| s.later),
        Does::AskReset => {
            say(a, "Are you sure? Press it once more.");
            false
        }
        Does::Reset(all) => {
            let mut later = false;
            for (k, &n) in counts.iter().enumerate().filter(|(k, _)| all || *k == kind) {
                for i in 0..n {
                    let (own, late) = { let s = &tunelist::all()[k].settings[i]; (s.own, s.later) };
                    later |= tunelist::change(k, i, own) && late;
                }
            }
            say(a, if later { "All back to default. Restart the game too." } else { "All back to default." });
            false
        }
    };
    if later {
        say(a, "Saved. Restart the game for this one.");
    }
    true
}

/// `v` in the words of `s`.
fn words(s: &Setting, v: i64) -> String {
    if v == 0 && !s.zero.is_empty() {
        return tr(s.zero);
    }
    let n = larp_i18n::num(v.max(0) as u64);
    match s.words {
        Words::Switch => tr(if v != 0 { "On" } else { "Off" }),
        Words::Percent => format!("{n}%"),
        Words::More => format!("+{n}%"),
        Words::Dollars => money(v.max(0) as u64),
        Words::With(w) => tr_args(w, &[n.as_str()]),
        Words::Count(one, many) => tr_args(if v == 1 { one } else { many }, &[n.as_str()]),
    }
}

fn row(s: &Setting) -> Tune {
    let part = |v: i64| (v - s.least) as f32 / (s.most - s.least).max(1) as f32;
    let switch = s.words == Words::Switch;
    Tune {
        name: tr(s.name),
        value: if switch { String::new() } else { words(s, s.value) },
        on: switch.then_some(s.value != 0),
        part: part(s.value),
        own: part(s.own),
        changed: s.value != s.own,
        about: tr(s.about),
        tip: tr(s.tip),
        facts: [tr_args("Default: {0}", &[&words(s, s.own)]), if switch { String::new() } else { tr_args("{0} to {1}", &[&words(s, s.least), &words(s, s.most)]) }],
        when: tr(if s.later { "Counts after you restart the game" } else { "Counts right away" }),
        later: s.later,
        press: false,
    }
}

fn reset(name: &str, about: &str) -> Tune {
    Tune { name: tr(name), about: tr(about), press: true, ..Tune::default() }
}

pub(super) fn page(a: &App, notice: Option<String>) -> Page {
    drawn(&a.tunes, notice)
}

/// The page of kind `kind` with the cursor at `at` (the shop's tests look at them all).
pub fn look(kind: usize, at: usize) -> Page {
    drawn(&Browser { open: true, kind, inside: true, at, sure: false }, None)
}

fn drawn(b: &Browser, notice: Option<String>) -> Page {
    let all = tunelist::all();
    let changed = |k: &tunelist::Kind| k.settings.iter().filter(|s| s.value != s.own).count();
    let mut kinds: Vec<Kind> = all.iter().map(|k| Kind { icon: k.icon, name: tr(k.name), about: tr(k.about), changed: changed(k) }).collect();
    kinds.push(Kind { icon: super::AppIcon::Settings, name: tr("Reset everything"), about: tr("Put every setting back to default"), changed: 0 });
    let rows: Vec<Tune> = match all.get(b.kind) {
        Some(k) => k.settings.iter().map(row).chain([reset("Reset this page", "Puts every setting on this page back to default. Your money and the things you own stay as they are.")]).collect(),
        None => vec![reset("Reset everything", "Puts every setting in this app back to default. Your money and the things you own stay as they are.")],
    };
    let at = b.at.min(rows.len() - 1);
    let sure = if b.sure { "A  Yes, reset" } else { "A  Reset" };
    let hints = match (b.inside, rows.get(at)) {
        (false, _) if b.kind == all.len() => [tr(sure), String::new(), tr("B  Back")],
        (false, _) => [tr("A  Open"), String::new(), tr("B  Back")],
        (true, Some(r)) if r.press => [tr(sure), tr("LB RB  Page"), tr("B  Back")],
        (true, Some(r)) if r.on.is_some() => [tr("A  Switch"), tr("LB RB  Page"), tr("B  Back")],
        _ => [tr("< >  Change"), tr("A  Default"), tr("B  Back")],
    };
    Page { tunes: Some(Tunes { kinds, kind: b.kind, rows, at, inside: b.inside, hints, notice: notice.clone() }), notice, ..Page::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(words: Words, step: i64, least: i64, most: i64, value: i64) -> Setting {
        Setting { id: 0, name: "n", about: "a", tip: "", words, zero: "", step, least, most, own: value, value, later: false }
    }

    #[test]
    fn a_value_goes_by_its_steps_and_stays_in_its_range() {
        let s = |v| setting(Words::Percent, 25, 100, 500, v);
        assert_eq!([s(200).stepped(true), s(200).stepped(false), s(500).stepped(true), s(100).stepped(false)], [225, 175, 500, 100]);
        // One that somebody wrote into the file: to the next place.
        assert_eq!([s(210).stepped(true), s(210).stepped(false)], [225, 200]);
        let on = setting(Words::Switch, 1, 0, 1, 0);
        assert_eq!([on.stepped(true), on.stepped(false)], [1, 0]);
    }

    #[test]
    fn the_cursor_reaches_every_setting_and_a_reset_asks_first() {
        let counts = [2, 1];
        let mut b = Browser { open: true, ..Browser::default() };
        assert_eq!((b.input(&counts, CONFIRM), b.inside), (Does::Nothing, true));
        assert_eq!([b.input(&counts, RIGHT), b.input(&counts, LEFT), b.input(&counts, CONFIRM)], [Does::Step(0, true), Does::Step(0, false), Does::Press(0)]);
        b.input(&counts, DOWN);
        b.input(&counts, DOWN);
        assert_eq!([b.input(&counts, RIGHT), b.input(&counts, CONFIRM), b.input(&counts, CONFIRM)], [Does::Nothing, Does::AskReset, Does::Reset(false)]);
        // Another key in between: asked again.
        assert_eq!(b.input(&counts, CONFIRM), Does::AskReset);
        b.input(&counts, UP);
        b.input(&counts, DOWN);
        assert_eq!(b.input(&counts, CONFIRM), Does::AskReset);
        b.input(&counts, NEXT_PAGE);
        assert_eq!((b.kind, b.at), (1, 0));
        b.input(&counts, BACK);
        assert!(b.open && !b.inside);
        b.input(&counts, DOWN);
        assert_eq!([b.input(&counts, CONFIRM), b.input(&counts, CONFIRM)], [Does::AskReset, Does::Reset(true)]);
        b.input(&counts, BACK);
        assert!(!b.open);
        assert_eq!(b.input(&[], CONFIRM), Does::Nothing);
    }

    #[test]
    fn values_are_told_in_words() {
        let s = |words, zero| Setting { zero, ..setting(words, 1, 0, 100_000, 0) };
        assert_eq!(words(&s(Words::Count("{0} minute", "{0} minutes"), "Never"), 0), "Never");
        assert_eq!(words(&s(Words::Count("{0} minute", "{0} minutes"), ""), 1), "1 minute");
        assert_eq!(words(&s(Words::With("{0} mph over"), ""), 20), "20 mph over");
        assert_eq!((words(&s(Words::More, ""), 40), words(&s(Words::Dollars, "Free"), 25_000)), ("+40%".into(), "$25,000".into()));
    }
}
