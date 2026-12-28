//! Chips for another mod's app on the phone (guest.rs): bought with the
//! player's cash and paid back in cash. The title takes a few seconds for
//! each payment, so an app that takes many small bets holds chips between.
//!
//! The chips are kept with the state of each save (modsave.rs), so a load
//! has the chips that go with that save's cash. Chips are only out while
//! the app is open: with it closed, or gone from the mods folder, whatever
//! is left is paid back by itself.

use crate::modaddr::Addr;
use crate::shopmoney::{self, Ask};
use larp_hle::settings::shop::{self as menu, guest};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
/// The most chips one player can hold.
pub(crate) const MOST: i64 = 1_000_000_000;
/// The app has this long after it closes to settle a hand.
const SETTLE: Duration = Duration::from_secs(3);
const RETRY: Duration = Duration::from_secs(10);
/// How long a purchase waits for another payment to end.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Want {
    Buy(u32),
    Out(u32),
}

/// The day in the game, for an app whose games are of a day.
static DAY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
use std::sync::atomic::Ordering;

pub(crate) fn day() -> u32 {
    DAY.load(Ordering::Relaxed)
}

/// Vice Millions' jackpots that grow (the casino's pot.rs): Mega, Grand,
/// Major. What each starts at, and where it stops growing.
pub(crate) const POT_NEW: [i64; 3] = [100_000, 40_000, 15_000];
pub(crate) const POT_FULL: [i64; 3] = [1_000_000, 120_000, 35_000];
/// The High Roller room's are its own, as many times larger as the bet that
/// can win them (the casino's pot::TIMES).
const POT_TIMES: [i64; 2] = [1, 40];
const POTS: [&str; 2] = ["jackpots", "highjackpots"];
/// Of each $10,000 bet there, and by the state's other players in an hour of
/// the game.
const POT_BET: [i64; 3] = [100, 60, 40];
const POT_HOUR: [i64; 3] = [780, 240, 90];
/// Hours counted at once: a night slept through, not a week skipped.
const HOURS: i64 = 12;

struct State {
    /// Vice Millions' jackpots of each room, in cents: small bets count too.
    pots: [[i64; 3]; 2],
    /// The game's time (seconds) up to which others have played.
    played: i64,
    /// Counts the loads: a bet from before one is not taken after it.
    world: u32,
    chips: i64,
    /// All bets of this save together.
    bet: i64,
    asked: Option<(Want, Instant)>,
    job: Option<(u64, Want)>,
    /// Payments ended, and how the last did: 1 done, 2 not enough money,
    /// 3 refused.
    ended: u32,
    result: u32,
    closed: Option<Instant>,
    wait: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State { pots: [new_pots(0), new_pots(1)], played: 0, world: 0, chips: 0, bet: 0, asked: None, job: None, ended: 0, result: 0, closed: None, wait: None });

/// A room's jackpots as they start, in cents.
const fn new_pots(room: usize) -> [i64; 3] {
    let k = POT_TIMES[room] * 100;
    [POT_NEW[0] * k, POT_NEW[1] * k, POT_NEW[2] * k]
}

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the app may know.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Seen {
    pub(crate) ready: bool,
    pub(crate) world: u32,
    pub(crate) cash: i64,
    pub(crate) chips: i64,
    pub(crate) busy: bool,
    pub(crate) ended: u32,
    pub(crate) result: u32,
    pub(crate) bet: i64,
    pub(crate) pots: [[i64; 3]; 2],
}

pub(crate) fn seen() -> Seen {
    let cash = menu::money_now();
    let s = state();
    Seen { ready: crate::modsave::ready() && cash.is_some(), world: s.world, cash: cash.unwrap_or(0), chips: s.chips, busy: s.asked.is_some() || s.job.is_some(), ended: s.ended, result: s.result, bet: s.bet, pots: s.pots.map(|r| r.map(|p| p / 100)) }
}

impl State {
    fn ask(&mut self, want: Want) -> bool {
        let fits = match want {
            Want::Buy(n) => n > 0 && self.chips + i64::from(n) <= MOST,
            Want::Out(n) => n > 0 && i64::from(n) <= self.chips,
        };
        if !fits || self.asked.is_some() || self.job.is_some() {
            return false;
        }
        self.asked = Some((want, Instant::now()));
        true
    }

    /// A bet (less) or winnings (more); false changes nothing. No bet while
    /// chips are being paid out; winnings always arrive.
    fn change(&mut self, by: i64, world: u32) -> bool {
        let out = matches!(self.asked, Some((Want::Out(_), _))) || matches!(self.job, Some((_, Want::Out(_))));
        let after = self.chips.saturating_add(by);
        if world != self.world || after < 0 || (by < 0 && out) {
            return false;
        }
        self.chips = after.min(MOST);
        self.bet = self.bet.saturating_add(by.min(0).saturating_neg());
        true
    }

    /// A payment ended with the cash changed by `delta`: the chips follow
    /// the cash that really moved.
    fn settle(&mut self, want: Want, delta: i64, poor: bool) {
        let done = match want {
            Want::Buy(n) => {
                let paid = (-delta).clamp(0, i64::from(n));
                self.chips = (self.chips + paid).min(MOST);
                paid == i64::from(n)
            }
            Want::Out(n) => {
                let got = delta.clamp(0, i64::from(n));
                self.chips = (self.chips - got).max(0);
                got == i64::from(n)
            }
        };
        self.finish(if done { 1 } else if poor { 2 } else { 3 });
        if !done {
            self.wait = Some(Instant::now() + RETRY);
        }
    }

    fn grow(&mut self, room: usize, cents: [i64; 3]) {
        for i in 0..3 {
            self.pots[room][i] = (self.pots[room][i] + cents[i].max(0)).min(POT_FULL[i] * POT_TIMES[room] * 100);
        }
    }

    /// A bet of his at Vice Millions.
    fn feed(&mut self, room: usize, bet: i64, world: u32) {
        if room < 2 && world == self.world && bet > 0 {
            self.grow(room, POT_BET.map(|p| bet * p / 100));
        }
    }

    /// The others play while the game's time goes on.
    fn others(&mut self, epoch: i64) {
        let gone = epoch - self.played;
        if self.played <= 0 || gone < 0 {
            self.played = epoch.max(0);
        } else if gone >= 60 {
            for room in 0..2 {
                self.grow(room, POT_HOUR.map(|p| p * POT_TIMES[room] * 100 * gone.min(HOURS * 3600) / 3600));
            }
            self.played = epoch;
        }
    }

    /// He won it: what was in it, and it starts anew.
    fn take_pot(&mut self, room: usize, pot: usize, world: u32) -> Option<i64> {
        let at = self.pots.get_mut(room)?.get_mut(pot).filter(|_| world == self.world)?;
        Some(std::mem::replace(at, POT_NEW[pot] * POT_TIMES[room] * 100) / 100)
    }

    fn finish(&mut self, result: u32) {
        self.ended = self.ended.wrapping_add(1);
        self.result = result;
    }
}

fn all_of(chips: i64) -> Want {
    Want::Out(chips.clamp(0, MOST) as u32)
}

pub(crate) fn buy(dollars: u32) -> bool {
    crate::modsave::ready() && state().ask(Want::Buy(dollars))
}

pub(crate) fn cash_out() -> bool {
    let mut s = state();
    let want = all_of(s.chips);
    crate::modsave::ready() && s.ask(want)
}

pub(crate) fn change(by: i64, world: u32) -> bool {
    crate::modsave::ready() && state().change(by, world)
}

pub(crate) fn feed(room: usize, bet: i64, world: u32) {
    state().feed(room, bet, world);
}

pub(crate) fn take_pot(room: usize, pot: usize, world: u32) -> Option<i64> {
    if crate::modsave::ready() { state().take_pot(room, pot, world) } else { None }
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    let mut lines = vec![format!("chips {} bet {}", s.chips, s.bet)];
    lines.extend(POTS.iter().zip(s.pots).map(|(tag, [mega, grand, major])| format!("{tag} mega {mega} grand {grand} major {major}")));
    lines
}

fn pots_of(lines: &[String], room: usize) -> [i64; 3] {
    let line = crate::modsave::tagged(lines, POTS[room]).next().unwrap_or_default();
    let all = ["mega", "grand", "major"].map(|n| crate::modsave::field::<i64>(&line, n).unwrap_or(0));
    std::array::from_fn(|i| all[i].clamp(POT_NEW[i] * POT_TIMES[room] * 100, POT_FULL[i] * POT_TIMES[room] * 100))
}

pub(crate) fn restore(lines: &[String]) {
    let line = crate::modsave::tagged(lines, "chips").next().unwrap_or_default();
    let chips = line.get(1).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0).clamp(0, MOST);
    let bet = crate::modsave::field::<i64>(&line, "bet").unwrap_or(0).max(0);
    let pots = [pots_of(lines, 0), pots_of(lines, 1)];
    let mut s = state();
    *s = State { pots, played: 0, world: s.world.wrapping_add(1), chips, bet, asked: None, job: None, ended: s.ended, result: 0, closed: None, wait: None };
}

/// # Safety
/// On the script thread, `original` the handler that gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    // SAFETY: by contract.
    let epoch = unsafe { crate::shopclock::epoch(image) };
    DAY.store(epoch.div_euclid(86_400) as u32, Ordering::Relaxed);
    if !crate::modsave::ready() {
        return;
    }
    let mut s = state();
    s.others(epoch);
    if let Some((ticket, want)) = s.job {
        let Some(o) = shopmoney::take(ticket) else { return };
        s.job = None;
        s.settle(want, o.delta(), o.insufficient_funds());
        tracing::info!("chips: {want:?} ended {}: cash {} -> {}, chips {}", s.result, o.before, o.after, s.chips);
        return;
    }
    // Chips left with the app closed go back to cash.
    if guest::is_open() {
        s.closed = None;
    } else if s.asked.is_none() && s.chips > 0 {
        let since = *s.closed.get_or_insert_with(Instant::now);
        if since.elapsed() >= SETTLE && s.wait.is_none_or(|t| Instant::now() >= t) {
            let want = all_of(s.chips);
            s.ask(want);
        }
    }
    let Some((want, since)) = s.asked else { return };
    if !shopmoney::idle() {
        if since.elapsed() > PATIENCE {
            s.asked = None;
            s.wait = Some(Instant::now() + RETRY);
            s.finish(3);
        }
        return;
    }
    s.asked = None;
    // SAFETY: by contract; a native with no argument, then one with the ped.
    let started = unsafe {
        let me = crate::shop::call(original, &[]);
        let inventory = crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        let ask = match want {
            Want::Buy(n) => Ask::Charge(n),
            Want::Out(n) => Ask::Income(n),
        };
        shopmoney::start(image, inventory, ask, "casino chips")
    };
    match started {
        Ok(ticket) => s.job = Some((ticket, want)),
        Err(e) => {
            tracing::info!("chips: {want:?} not started: {e}");
            s.wait = Some(Instant::now() + RETRY);
            let poor = matches!(want, Want::Buy(n) if menu::money_now().is_some_and(|m| m < i64::from(n)));
            s.finish(if poor { 2 } else { 3 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(chips: i64) -> State {
        State { pots: [new_pots(0), new_pots(1)], played: 0, world: 4, chips, bet: 0, asked: None, job: None, ended: 0, result: 0, closed: None, wait: None }
    }

    #[test]
    fn chips_follow_only_the_cash_that_moved() {
        let mut s = with(0);
        s.settle(Want::Buy(1000), -1000, false);
        assert_eq!((s.chips, s.result), (1000, 1));
        s.settle(Want::Buy(1000), 0, true);
        assert_eq!((s.chips, s.result), (1000, 2));
        s.settle(Want::Buy(1000), -300, false);
        assert_eq!((s.chips, s.result), (1300, 3));
        // Cash that came from elsewhere meanwhile never makes chips.
        s.settle(Want::Buy(1000), 500, false);
        assert_eq!(s.chips, 1300);
        s.settle(Want::Out(1300), 400, false);
        assert_eq!((s.chips, s.result), (900, 3));
        s.settle(Want::Out(900), 5000, false);
        assert_eq!((s.chips, s.result), (0, 1));
    }

    #[test]
    fn a_bet_needs_the_chips_and_the_same_world() {
        let mut s = with(100);
        assert!(!s.change(-101, 4) && !s.change(-10, 3) && !s.change(50, 3));
        assert!(s.change(-100, 4) && s.change(250, 4));
        assert_eq!((s.chips, s.bet), (250, 100));
        assert!(s.ask(Want::Out(250)));
        // Being paid out: they cannot be bet as well, but a win still counts.
        assert!(!s.change(-10, 4) && s.change(10, 4));
        assert!(!s.ask(Want::Buy(10)));
        s.asked = None;
        s.settle(Want::Out(250), 250, false);
        assert_eq!(s.chips, 10);
    }

    #[test]
    fn nothing_is_asked_for_more_than_there_is() {
        let mut s = with(0);
        assert!(!s.ask(Want::Out(0)) && !s.ask(Want::Out(5)) && !s.ask(Want::Buy(0)));
        s.chips = MOST;
        assert!(!s.ask(Want::Buy(10)) && s.ask(all_of(MOST)));
    }

    #[test]
    fn jackpots_grow_are_won_once_and_kept() {
        let mut s = with(0);
        s.feed(0, 2_500, 4);
        s.feed(0, 100, 3);
        assert_eq!(s.pots, [[10_002_500, 4_001_500, 1_501_000], new_pots(1)]);
        // The clock: nothing at the first look, back in time or a week at once.
        s.others(1_000_000);
        s.others(1_000_030);
        s.others(900_000);
        assert_eq!(s.pots[0][0], 10_002_500);
        s.others(903_600);
        assert_eq!(s.pots, [[10_080_500, 4_025_500, 1_510_000], [403_120_000, 160_960_000, 60_360_000]]);
        s.others(903_600 + 7 * 86_400);
        assert_eq!(s.pots[0][0], 10_080_500 + 12 * 78_000);
        assert_eq!((s.take_pot(0, 0, 3), s.take_pot(0, 3, 4), s.take_pot(2, 0, 4)), (None, None, None));
        assert_eq!((s.take_pot(0, 0, 4), s.take_pot(0, 0, 4)), (Some(110_165), Some(100_000)));
        for _ in 0..90_000 {
            s.feed(0, 2_500, 4);
        }
        assert_eq!(s.pots[0].map(|p| p / 100), POT_FULL);
        // The High Roller room's: 40 times as much, and only its own.
        let floor = s.pots[0];
        s.pots[1] = new_pots(1);
        s.feed(1, 100_000, 4);
        assert_eq!((s.take_pot(1, 0, 4), s.take_pot(1, 0, 4), s.pots[0]), (Some(4_001_000), Some(4_000_000), floor));
        let kept = |l: &str| pots_of(&[l.to_owned()], 0);
        assert_eq!(kept("jackpots mega 34721850 grand 5000000 major 1600000"), [34_721_850, 5_000_000, 1_600_000]);
        assert_eq!(kept("jackpots mega 999999999999 grand -5 major x"), [100_000_000, 4_000_000, 1_500_000]);
        assert_eq!(kept("chips 5 bet 6"), new_pots(0));
        // A save from before the room had its own.
        let old = ["jackpots mega 34721850 grand 5000000 major 1600000".to_owned()];
        assert_eq!((pots_of(&old, 0)[0], pots_of(&old, 1)), (34_721_850, new_pots(1)));
        assert_eq!(pots_of(&["highjackpots mega 500000000 grand 0 major 99999999999".to_owned()], 1), [500_000_000, 160_000_000, 140_000_000]);
    }
}
