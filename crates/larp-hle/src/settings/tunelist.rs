//! What the Settings app shows and changes: given by the shop's side
//! (shopsettings.rs), which keeps the numbers and the file they are in.

use larp_gpu::phonescreen::AppIcon;
use std::sync::{Mutex, MutexGuard, OnceLock};

/// How a number is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Words {
    Switch,
    Percent,
    /// "+40%".
    More,
    Dollars,
    /// "20 mph over": the number with this after it (`{0}` is the number).
    With(&'static str),
    /// The same, with other words for one.
    Count(&'static str, &'static str),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Setting {
    /// Its place in the shop's table.
    pub id: usize,
    pub name: &'static str,
    pub about: &'static str,
    pub tip: &'static str,
    pub words: Words,
    /// What 0 is called; empty: 0.
    pub zero: &'static str,
    pub step: i64,
    pub least: i64,
    pub most: i64,
    pub own: i64,
    pub value: i64,
    /// Only counts once the game is started again.
    pub later: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Kind {
    pub icon: AppIcon,
    pub name: &'static str,
    pub about: &'static str,
    pub settings: Vec<Setting>,
}

static ALL: Mutex<Vec<Kind>> = Mutex::new(Vec::new());
/// Takes a change: the setting's id and its value.
static TAKES: OnceLock<fn(usize, i64)> = OnceLock::new();

pub fn offer(kinds: Vec<Kind>, takes: fn(usize, i64)) {
    let _ = TAKES.set(takes);
    *all() = kinds;
}

pub(crate) fn all() -> MutexGuard<'static, Vec<Kind>> {
    ALL.lock().unwrap_or_else(|e| e.into_inner())
}

impl Setting {
    /// One step down or up from `v`, on the steps' own places.
    pub(crate) fn stepped(&self, up: bool) -> i64 {
        if self.words == Words::Switch {
            return i64::from(up);
        }
        let (v, s) = (self.value, self.step.max(1));
        let to = if up { v.div_euclid(s) * s + s } else { (v - 1).div_euclid(s) * s };
        to.clamp(self.least, self.most)
    }
}

pub(crate) fn change(kind: usize, at: usize, to: i64) -> bool {
    let mut all = all();
    let Some(s) = all.get_mut(kind).and_then(|k| k.settings.get_mut(at)) else { return false };
    let to = to.clamp(s.least, s.most);
    if s.value == to {
        return false;
    }
    s.value = to;
    let id = s.id;
    drop(all);
    if let Some(takes) = TAKES.get() {
        takes(id, to);
    }
    true
}
