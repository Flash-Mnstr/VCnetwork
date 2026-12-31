//! The title's clock for the mod's businesses and empire (one helper for
//! both; merge of 2026-12-11). The title counts its date and time in
//! seconds since 1970 (VI_GET_CLOCK_EPOCH_SECONDS 0x3cd3220 [D:
//! FUN_140762fd0]) and runs 5,000 ms a game minute here [M, run 180], so the
//! epoch moves about 12 in-game seconds a real second while the game runs,
//! and stands still in its pause menu [M, run 106].
//!
//! Test switch (with `LARP_SHOP=1`; times as `shopgoto::moment`: seconds
//! after the hook's first call, or `w<s>` after the world began):
//! - `LARP_CLOCK_ADVANCE=<hours>@<t>|...`: ADD_TO_CLOCK_TIME(hours, 0, 0) at
//!   that time. The older names still work: `LARP_BUSINESS_CLOCK=<t>:<hours>|...`
//!   and `LARP_EMPIRE_ADVANCE=<hours>@<t>|...`.

use crate::modaddr::Addr;
use std::sync::Mutex;
use std::time::Instant;

use crate::shop::call;
use larp_hle::settings::shop::wait;

/// VI_GET_CLOCK_EPOCH_SECONDS, GET_CLOCK_HOURS / _MINUTES / _DAY_OF_MONTH,
/// GET_MILLISECONDS_PER_GAME_MINUTE (no argument), ADD_TO_CLOCK_TIME (h, m,
/// s: three u32 cells) [D, M runs 104 and 180: the add moves the epoch
/// exactly].
const CLOCK_EPOCH: Addr = Addr(0x3cd_3220);
const CLOCK_HOURS: Addr = Addr(0x3cd_0e10);
const CLOCK_MINUTES: Addr = Addr(0x3cd_0e60);
const CLOCK_DAY: Addr = Addr(0x3cd_0d70);
const MS_PER_MINUTE: Addr = Addr(0x3cd_24f0);
const ADD_TO_CLOCK: Addr = Addr(0x3cc_d6d0);
/// _SET_MILLISECONDS_PER_GAME_MINUTE (i32), VI_RESET_ of it (back to 5,000),
/// VI_IS_CLOCK_PAUSED.
const SET_MS_PER_MINUTE: Addr = Addr(0x3cd_7780);
const RESET_MS_PER_MINUTE: Addr = Addr(0x3cd_62d0);
const IS_CLOCK_PAUSED: Addr = Addr(0x3cd_3e10);

/// Real time (a switch in Weather & Time, kept with the save, tag `clock`):
/// the title's clock shows the computer's time and goes as fast as it. What
/// the mod itself does by the hour (takings, labs, buyers, rents) goes on at
/// the title's normal speed: its own count, [`epoch`], runs ahead by `lead`.
struct Pace {
    on: bool,
    /// The title's clock goes at the computer's speed now.
    slow: bool,
    lead: i64,
    /// Parts of a second not in `lead` yet.
    part: f64,
    last: Option<i64>,
    /// The time does not match: since when. And until when a mission has its own.
    off_since: Option<Instant>,
    mission: Option<Instant>,
    next: u64,
}

static PACE: Mutex<Pace> = Mutex::new(Pace { on: false, slow: false, lead: 0, part: 0.0, last: None, off_since: None, mission: None, next: 0 });
/// Seconds in one step of the clock that are its running, not a skip.
const STEP: i64 = 5;
const DAY: i64 = 86_400;
/// So far ahead of the computer it waits for it; else it goes on to the next day.
const WAITS: i64 = 600;

impl Pace {
    /// The mod's own count at the title's `raw`.
    fn count(&mut self, raw: i64, minute_ms: u32) -> i64 {
        if let Some(d) = self.last.replace(raw).map(|l| raw - l)
            && self.slow && (1..=STEP).contains(&d)
        {
            self.part += d as f64 * (60_000.0 / f64::from(minute_ms.max(1_000)) - 1.0);
            self.lead += self.part.trunc() as i64;
            self.part = self.part.fract();
        }
        raw + self.lead
    }

    /// The clock is moved on by `d` to match: no time for the mod.
    fn moved(&mut self, d: i64) {
        self.lead -= d;
        self.last = self.last.map(|l| l + d);
    }
}

fn pace() -> std::sync::MutexGuard<'static, Pace> {
    PACE.lock().unwrap_or_else(|x| x.into_inner())
}

/// Whether Real time is on.
pub(crate) fn real() -> bool {
    pace().on
}

pub(crate) fn save_lines() -> Vec<String> {
    let p = pace();
    let mut lines = Vec::new();
    if p.on {
        lines.push("clock real".to_owned());
    }
    if p.lead != 0 {
        lines.push(format!("clock lead {}", p.lead));
    }
    lines
}

pub(crate) fn restore(lines: &[String]) {
    let mut p = pace();
    (p.on, p.lead, p.part, p.last, p.off_since) = (false, 0, 0.0, None, None);
    for w in crate::modsave::tagged(lines, "clock") {
        match w[..] {
            ["real"] => p.on = true,
            ["lead", n] => p.lead = n.parse().unwrap_or(0),
            _ => {}
        }
    }
    wait::set_real(p.on);
}

/// Seconds of the day by the computer's clock.
fn computer() -> i64 {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(to: *mut [u16; 8]);
        }
        let mut t = [0u16; 8];
        // SAFETY: a SYSTEMTIME is eight u16.
        unsafe { GetLocalTime(&mut t) };
        i64::from(t[4]) * 3_600 + i64::from(t[5]) * 60 + i64::from(t[6])
    }
    #[cfg(not(windows))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 % DAY)
    }
}

/// What is to be added to a clock at `clock` (seconds of the day) to show `wants`.
fn behind(clock: i64, wants: i64) -> i64 {
    match (wants - clock).rem_euclid(DAY) {
        d if d > DAY - WAITS => 0,
        d => d,
    }
}

/// Real time's own step: the switch, the clock's speed, and the time itself.
/// Never in a mission, which has its own.
///
/// # Safety
/// As [`epoch`].
unsafe fn follow(image: usize, now_ms: u64) {
    let asked = wait::take_real();
    {
        let mut p = pace();
        if !asked && !p.on && !p.slow {
            return;
        }
        if !asked && now_ms < p.next || !crate::modsave::ready() {
            return;
        }
        p.next = now_ms + 500;
        if asked {
            p.on = !p.on;
            (p.off_since, p.mission) = (None, None);
            wait::set_real(p.on);
            tracing::info!("clock: real time {}", p.on);
        }
    }
    // (Not while PACE is held: the weather asks for the time under its own lock.)
    let mission = crate::shopweather::mission();
    let at = Instant::now();
    let mut p = pace();
    if mission {
        p.mission = Some(at);
    }
    let rests = !p.on || p.mission.is_some_and(|t| at - t < std::time::Duration::from_secs(20));
    // SAFETY: by contract, throughout; natives of plain numbers.
    unsafe {
        if rests {
            if std::mem::take(&mut p.slow) {
                call(image + RESET_MS_PER_MINUTE, &[]);
                tracing::info!("clock: back at the game's speed, {} ms a minute", ms_per_minute(image));
            }
            p.off_since = None;
            return;
        }
        if call(image + IS_CLOCK_PAUSED, &[])[0] & 0xff != 0 {
            return;
        }
        if ms_per_minute(image) != 60_000 {
            call(image + SET_MS_PER_MINUTE, &[60_000]);
            tracing::info!("clock: at the computer's speed, {} ms a minute", ms_per_minute(image));
        }
        p.slow = true;
        let raw = raw_epoch(image);
        p.count(raw, minute_ms());
        if standing_for(2_500) {
            return;
        }
        let clock = i64::from(call(image + CLOCK_HOURS, &[])[0] as i32) * 3_600 + i64::from(call(image + CLOCK_MINUTES, &[])[0] as i32) * 60 + raw.rem_euclid(60);
        let d = behind(clock, computer());
        // (Seconds don't stay: 12 were added and 8 s later they were gone, over
        // and over, which cost the mod's own time. So whole minutes only.)
        let d = d - d % 60;
        if d == 0 {
            p.off_since = None;
            return;
        }
        // (He slept, or came out of the pause menu: a moment later. Switched on: now.)
        let since = *p.off_since.get_or_insert(at);
        if asked || at - since > std::time::Duration::from_secs(8) {
            p.off_since = None;
            call(image + ADD_TO_CLOCK, &[(d / 3_600) as u64, (d / 60 % 60) as u64, 0]);
            let after = raw_epoch(image);
            p.moved(after - raw);
            tracing::info!("clock: moved on {d} s to match the computer ({raw} -> {after}, lead {})", p.lead);
        }
    }
}

/// The in-game time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock {
    /// Seconds since 1970 by the title's clock.
    pub(crate) epoch: i64,
    pub(crate) hours: i64,
    pub(crate) minutes: i64,
    pub(crate) day: i64,
}

/// The epoch last read and when it last changed (for [`standing`]).
static SEEN: Mutex<Option<(i64, Instant)>> = Mutex::new(None);

/// The mod's time in seconds since 1970: the title's clock, or with Real time
/// what it would have come to at its normal speed.
///
/// # Safety
/// As [`raw_epoch`].
pub(crate) unsafe fn epoch(image: usize) -> i64 {
    // SAFETY: by contract.
    let raw = unsafe { raw_epoch(image) };
    if raw <= 0 { raw } else { pace().count(raw, minute_ms()) }
}

/// The title's clock in seconds since 1970.
///
/// # Safety
/// On a script thread of the title, inside a native call (as `shop::call`).
pub(crate) unsafe fn raw_epoch(image: usize) -> i64 {
    // SAFETY: by contract; a native with no argument.
    let e = i64::from(unsafe { call(image + CLOCK_EPOCH, &[]) }[0] as i32);
    let mut seen = SEEN.lock().unwrap_or_else(|x| x.into_inner());
    if seen.is_none_or(|s| s.0 != e) {
        *seen = Some((e, Instant::now()));
    }
    e
}

/// How long an in-game minute takes on this machine, in ms: 5,000 in the
/// first measurements, 7,100 in the owner's game (2026-12-24). Learned as it runs.
static MINUTE_MS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(7_100);

pub(crate) fn minute_ms() -> u32 {
    MINUTE_MS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The epoch `e` read at `now` (ms): measured over an in-game minute at a time.
pub(crate) fn learn(e: i64, now: u64) {
    if pace().slow {
        return;
    }
    static FROM: Mutex<Option<(i64, u64)>> = Mutex::new(None);
    let mut from = FROM.lock().unwrap_or_else(|x| x.into_inner());
    match *from {
        Some((e0, t0)) if (0..60).contains(&(e - e0)) && now >= t0 => {}
        Some((e0, t0)) => {
            if let Some(ms) = measured(e - e0, now.saturating_sub(t0)) {
                let old = minute_ms();
                MINUTE_MS.store((old * 3 + ms) / 4, std::sync::atomic::Ordering::Relaxed);
            }
            *from = Some((e, now));
        }
        None => *from = Some((e, now)),
    }
}

/// None for a skip (he slept) and for a pause.
fn measured(seconds: i64, ms: u64) -> Option<u32> {
    let seconds = u64::try_from(seconds).ok().filter(|s| (60..600).contains(s))?;
    u32::try_from(ms * 60 / seconds).ok().filter(|ms| (3_000..=9_500).contains(ms))
}

/// The in-game date and time.
///
/// # Safety
/// As [`epoch`].
pub(crate) unsafe fn now(image: usize) -> Clock {
    // SAFETY: by contract; natives with no argument.
    unsafe {
        Clock {
            epoch: epoch(image),
            hours: i64::from(call(image + CLOCK_HOURS, &[])[0] as i32),
            minutes: i64::from(call(image + CLOCK_MINUTES, &[])[0] as i32),
            day: i64::from(call(image + CLOCK_DAY, &[])[0] as i32),
        }
    }
}

/// Real milliseconds per game minute (5,000 here).
///
/// # Safety
/// As [`epoch`].
pub(crate) unsafe fn ms_per_minute(image: usize) -> i64 {
    // SAFETY: by contract; a native with no argument.
    i64::from(unsafe { call(image + MS_PER_MINUTE, &[]) }[0] as i32)
}

/// Whether the clock has stood still for 1.5 s while being read (the
/// title's pause menu): the mod shows no line then and takes no Y.
pub(crate) fn standing() -> bool {
    // (With Real time a second of it takes one, or a little more.)
    let slow = pace().slow;
    standing_for(if slow { 2_500 } else { 1_500 })
}

fn standing_for(ms: u128) -> bool {
    SEEN.lock().unwrap_or_else(|x| x.into_inner()).is_some_and(|s| s.1.elapsed().as_millis() > ms)
}

/// Moves the title's clock on `hours` (a test's time advance); logged.
///
/// # Safety
/// As [`epoch`].
pub(crate) unsafe fn advance(image: usize, hours: i64, why: &str) {
    // SAFETY: by contract; ADD_TO_CLOCK_TIME with its three cells.
    unsafe {
        let before = now(image);
        call(image + ADD_TO_CLOCK, &[hours.clamp(0, 96) as u64, 0, 0]);
        let after = now(image);
        tracing::info!(
            "clock: moved on {hours} h ({why}): epoch {} -> {}, {:02}:{:02} day {} -> {:02}:{:02} day {}",
            before.epoch,
            after.epoch,
            before.hours,
            before.minutes,
            before.day,
            after.hours,
            after.minutes,
            after.day
        );
    }
}

/// The test advances asked for: (hours, moment, done).
static ADVANCES: Mutex<Option<Vec<(i64, u64, bool)>>> = Mutex::new(None);

fn advances() -> Vec<(i64, u64, bool)> {
    let var = |n: &str| std::env::var(n).ok().filter(|v| !v.trim().is_empty());
    let mut v = Vec::new();
    // <hours>@<t>|...
    for name in ["LARP_CLOCK_ADVANCE", "LARP_EMPIRE_ADVANCE"] {
        for t in var(name).iter().flat_map(|s| s.split('|')) {
            if let Some((h, at)) = t.trim().split_once('@') {
                if let (Ok(h), Some(at)) = (h.trim().parse::<i64>(), crate::shopgoto::moment(at)) {
                    v.push((h, at, false));
                }
            }
        }
    }
    // <t>:<hours>|... (the businesses' older switch)
    for t in var("LARP_BUSINESS_CLOCK").iter().flat_map(|s| s.split('|')) {
        if let Some((at, h)) = t.trim().split_once(':') {
            if let (Ok(h), Some(at)) = (h.trim().parse::<i64>(), crate::shopgoto::moment(at)) {
                v.push((h, at, false));
            }
        }
    }
    v
}

/// On the hook's calls: the test advances that are due.
///
/// # Safety
/// As [`epoch`].
pub(crate) unsafe fn tick(image: usize, now_ms: u64) {
    // SAFETY: by contract.
    unsafe { follow(image, now_ms) };
    let mut guard = ADVANCES.lock().unwrap_or_else(|x| x.into_inner());
    let list = guard.get_or_insert_with(|| {
        let v = advances();
        if !v.is_empty() {
            tracing::info!("clock: {} test advances asked for", v.len());
        }
        v
    });
    for a in list.iter_mut().filter(|a| !a.2 && crate::shopgoto::due(a.1, now_ms)) {
        a.2 = true;
        // SAFETY: by contract.
        unsafe { advance(image, a.0, "test") };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_time_leaves_the_mods_own_time_as_fast_as_ever() {
        let mut p = Pace { on: true, slow: true, lead: 0, part: 0.0, last: None, off_since: None, mission: None, next: 0 };
        p.count(1_000, 7_100);
        // A minute of the computer's: 507 seconds at the title's speed.
        let mut at = 0;
        for s in 1..=60 {
            at = p.count(1_000 + s, 7_100);
        }
        assert!((506..=508).contains(&(at - 1_000)), "{at}");
        // The clock put right is no time, a night's sleep is what it was.
        p.moved(3_600);
        assert_eq!(p.count(1_060 + 3_600, 7_100), at);
        assert_eq!(p.count(1_060 + 3_600 + 28_800, 7_100), at + 28_800);
        // Off again: second by second, and never back.
        p.slow = false;
        assert_eq!(p.count(1_060 + 3_600 + 28_803, 7_100), at + 28_803);
        assert_eq!([behind(10, 13), behind(13, 10), behind(80_000, 3_600), behind(3_600, 3_600)], [3, 0, 10_000, 0]);
    }

    #[test]
    fn a_pause_or_a_nights_sleep_does_not_count_for_the_minute() {
        assert_eq!(measured(60, 7_100), Some(7_100));
        assert_eq!([measured(60, 40_000), measured(28_800, 9_000), measured(-60, 7_000)], [None; 3]);
    }
}
