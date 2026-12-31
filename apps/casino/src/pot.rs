//! Vice Millions: five reels of 32 stops, three rows, ten lines paid from the
//! left, and five jackpots (the owner, 2026-12-26: progressive slots, "like a
//! real casino"). Three JACKPOT coins open a wheel that always pays one of
//! them. Mega, Grand and Major grow by a part of every bet and by what other
//! players of the state put in; they are kept with the save (shopchips.rs)
//! and can be won at the largest bet only. Minor and Mini go by the bet.
//! The High Roller room's machine takes that room's bets and has jackpots of
//! its own, as many times larger as its largest bet (`TIMES`).
//!
//! Each stop is as likely as another and each unit of the wheel too, so the
//! odds follow from the tables here; the tests work them out. The machine
//! gives back less than it takes however full the jackpots are.

use crate::rng::Rng;
use Symbol::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Coin,
    Wild,
    Diamond,
    Bars,
    Boat,
    Palm,
    Drink,
    Ace,
    King,
    Queen,
    Jack,
    Ten,
}

pub const REELS: usize = 5;
pub const ROWS: usize = 3;
pub const STOPS: usize = 32;
/// None twice in one window; WILD on the three in the middle.
#[rustfmt::skip]
pub const REEL: [[Symbol; STOPS]; REELS] = [
    [Palm, Boat, King, Queen, Jack, King, Boat, Palm, Queen, Ten, Ace, Palm, Ten, Queen, Jack, Drink, Ace, Boat, Diamond, Ten, King, Diamond, Coin, Drink, Jack, Bars, Ten, Drink, Queen, Bars, Jack, Ace],
    [Drink, Boat, Palm, King, Drink, Diamond, Palm, King, Coin, Queen, Palm, Jack, Ten, Wild, Bars, Ten, King, Queen, Drink, Bars, Ten, Queen, Ace, Jack, Coin, Boat, Ace, Diamond, Jack, Ten, Wild, Ace],
    [Coin, Drink, Ace, Palm, Queen, King, Ten, Queen, Bars, Ten, Ace, Jack, Boat, Wild, Drink, Ten, Palm, Jack, King, Bars, Boat, Wild, Diamond, Jack, Boat, Ace, Ten, Palm, King, Jack, Drink, Queen],
    [Bars, Boat, King, Jack, Palm, Ace, Diamond, Drink, Palm, Ace, Wild, Queen, Ten, Ace, Jack, King, Ten, Drink, Boat, Jack, Diamond, Ten, Palm, Queen, Ten, Bars, Drink, Wild, Queen, Coin, King, Queen],
    [Drink, Ace, Coin, Diamond, Jack, Ace, Palm, King, Ten, Drink, Ace, Bars, Diamond, Queen, Jack, Ten, Palm, Coin, King, Boat, Bars, King, Boat, Queen, Jack, Ten, Queen, Jack, Drink, Ten, Queen, Palm],
];
/// The row of each reel on each line, 0 the top.
pub const LINES: [[usize; REELS]; 10] = [
    [1, 1, 1, 1, 1], [0, 0, 0, 0, 0], [2, 2, 2, 2, 2], [0, 1, 2, 1, 0], [2, 1, 0, 1, 2],
    [0, 0, 1, 2, 2], [2, 2, 1, 0, 0], [1, 0, 0, 0, 1], [1, 2, 2, 2, 1], [1, 0, 1, 2, 1],
];
/// On the main floor and in the High Roller room.
pub const BETS: [&[i64]; 2] = [&[100, 250, 500, 1_000, 2_500], &[10_000, 25_000, 50_000, 100_000]];

/// Only a room's largest bet can win Major, Grand and Mega.
pub const fn full_bet(room: usize) -> i64 {
    BETS[room][BETS[room].len() - 1]
}

/// The jackpots of each room to those of the main floor.
#[cfg(test)]
pub const TIMES: [i64; 2] = [1, full_bet(1) / full_bet(0)];

/// What three, four and five from the left pay, in tenths of the whole bet.
pub const PAYS: [(Symbol, [i64; 3]); 10] = [
    (Diamond, [100, 400, 1000]),
    (Bars, [60, 250, 750]),
    (Boat, [45, 150, 500]),
    (Palm, [30, 100, 400]),
    (Drink, [25, 80, 300]),
    (Ace, [15, 50, 200]),
    (King, [15, 50, 200]),
    (Queen, [10, 30, 100]),
    (Jack, [10, 30, 100]),
    (Ten, [8, 25, 80]),
];

/// The jackpots; the first three are the ones that grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prize {
    Mega,
    Grand,
    Major,
    Minor,
    Mini,
}

pub const PRIZES: [Prize; 5] = [Prize::Mega, Prize::Grand, Prize::Major, Prize::Minor, Prize::Mini];
/// Coins that open the wheel.
pub const COINS: usize = 3;
/// The wheel, clockwise from the top: a slice as wide as its chance is large.
pub const UNITS: usize = 60;
pub const WHEEL: [(Prize, usize); 15] = [
    (Prize::Mega, 1), (Prize::Mini, 6), (Prize::Minor, 4), (Prize::Mini, 6), (Prize::Grand, 1), (Prize::Mini, 5), (Prize::Major, 3), (Prize::Minor, 5),
    (Prize::Mini, 6), (Prize::Grand, 1), (Prize::Minor, 4), (Prize::Mini, 6), (Prize::Major, 3), (Prize::Mini, 5), (Prize::Minor, 4),
];

impl Prize {
    /// Its place among the ones that grow.
    pub fn grows(self) -> Option<usize> {
        [Prize::Mega, Prize::Grand, Prize::Major].iter().position(|p| *p == self)
    }

    /// What it pays when it does not grow.
    pub fn fixed(self, bet: i64) -> i64 {
        if self == Prize::Mini { 2 * bet } else { 5 * bet }
    }
}

/// The prize on a unit of the wheel, at the largest bet or not: the ones
/// that grow are Minor below it.
pub fn prize(unit: usize, full: bool) -> Prize {
    let mut left = unit % UNITS;
    let at = WHEEL.iter().find(|(_, wide)| {
        let here = left < *wide;
        left = left.saturating_sub(*wide);
        here
    });
    let p = at.map_or(Prize::Mini, |w| w.0);
    if !full && p.grows().is_some() { Prize::Minor } else { p }
}

pub fn spin(rng: &mut Rng) -> [usize; REELS] {
    std::array::from_fn(|_| rng.below(STOPS as u32) as usize)
}

/// A reel's symbol in a row (0 the top) when `stop` is in the middle.
pub fn seen(reel: usize, stop: usize, row: usize) -> Symbol {
    REEL[reel][(stop + STOPS + 1 - row) % STOPS]
}

/// The row of a reel's coin, if it shows one.
pub fn coin(reel: usize, stop: usize) -> Option<usize> {
    (0..ROWS).find(|r| seen(reel, stop, *r) == Coin)
}

pub fn coins(stops: [usize; REELS]) -> usize {
    (0..REELS).filter(|r| coin(*r, stops[*r]).is_some()).count()
}

/// What one line pays in tenths of the bet, and how many symbols from the left.
fn line(l: [Symbol; REELS]) -> (i64, usize) {
    // The first reel has no WILD: it says which symbol the line is of.
    let n = l.iter().take_while(|s| **s == l[0] || **s == Wild).count();
    match PAYS.iter().find(|p| p.0 == l[0]) {
        Some(p) if n >= 3 => (p.1[n - 3], n),
        _ => (0, 0),
    }
}

/// The lines that win: which, how many symbols, tenths of the bet.
pub fn wins(stops: [usize; REELS]) -> Vec<(usize, usize, i64)> {
    LINES.iter().enumerate().filter_map(|(i, rows)| {
        let (pay, n) = line(std::array::from_fn(|r| seen(r, stops[r], rows[r])));
        (pay > 0).then_some((i, n, pay))
    }).collect()
}

/// All lines together in tenths of the bet.
pub fn total(stops: [usize; REELS]) -> i64 {
    wins(stops).iter().map(|w| w.2).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(reel: usize, s: Symbol) -> f64 {
        REEL[reel].iter().filter(|x| **x == s).count() as f64
    }

    /// How often the wheel opens: every way the coins can lie.
    fn wheel() -> f64 {
        let p: [f64; REELS] = std::array::from_fn(|r| count(r, Coin) * ROWS as f64 / STOPS as f64);
        (0..32usize).filter(|m| m.count_ones() as usize >= COINS).map(|m| (0..REELS).map(|r| if m >> r & 1 == 1 { p[r] } else { 1.0 - p[r] }).product::<f64>()).sum()
    }

    /// The ten lines, each of which sees every stop as often as another.
    fn lines() -> f64 {
        PAYS.iter().map(|(s, pay)| {
            let p: [f64; REELS] = std::array::from_fn(|r| (count(r, *s) + count(r, Wild)) / STOPS as f64);
            let three = p[0] * p[1] * p[2];
            three * ((1.0 - p[3]) * pay[0] as f64 + p[3] * ((1.0 - p[4]) * pay[1] as f64 + p[4] * pay[2] as f64))
        }).sum::<f64>() / 10.0 * LINES.len() as f64
    }

    fn back(room: usize, bet: i64, pots: [f64; 3]) -> f64 {
        let one: f64 = (0..UNITS).map(|u| {
            let p = prize(u, bet == full_bet(room));
            p.grows().map_or(p.fixed(bet) as f64, |k| pots[k])
        }).sum::<f64>() / UNITS as f64;
        lines() + wheel() * one / bet as f64
    }

    #[test]
    fn it_never_gives_back_more_than_it_takes() {
        for room in 0..2 {
            let times = |pots: [f64; 3]| pots.map(|p| p * TIMES[room] as f64);
            let (low, new, full) = (back(room, BETS[room][0], [0.0; 3]), back(room, full_bet(room), times([100_000.0, 40_000.0, 15_000.0])), back(room, full_bet(room), times([1_000_000.0, 120_000.0, 35_000.0])));
            println!("vice millions, room {room}: lines {:.2} %, small bets {:.2} %, full bet {:.2} % to {:.2} %; wheel 1 in {:.1}, mega 1 in {:.0}", lines() * 100.0, low * 100.0, new * 100.0, full * 100.0, 1.0 / wheel(), 60.0 / wheel());
            assert!((0.78..0.84).contains(&low) && new > low && full < 0.965);
        }
        assert!((50.0..70.0).contains(&(1.0 / wheel())));
    }

    #[test]
    fn many_spins_agree_with_the_sums() {
        let mut rng = Rng::from_seed(77);
        const N: usize = 2_000_000;
        let (mut paid, mut hit, mut open) = (0i64, 0, 0);
        for _ in 0..N {
            let s = spin(&mut rng);
            let t = total(s);
            paid += t;
            hit += usize::from(t > 0);
            open += usize::from(coins(s) >= COINS);
        }
        let (got, often) = (paid as f64 / 10.0 / N as f64, hit as f64 / N as f64);
        println!("vice millions: {got:.4} back by lines, a win in 1 of {:.2}", 1.0 / often);
        assert!((got - lines()).abs() < 0.015, "{got} {}", lines());
        assert!((open as f64 / N as f64 - wheel()).abs() < 0.0006);
        assert!((0.12..0.30).contains(&often), "{often}");
    }

    #[test]
    fn a_reel_shows_none_twice() {
        for r in 0..REELS {
            for i in 0..STOPS {
                assert!((0..ROWS).all(|a| (0..a).all(|b| seen(r, i, a) != seen(r, i, b))), "{r} {i}");
            }
        }
        assert_eq!((count(0, Wild), count(4, Wild)), (0.0, 0.0));
    }

    #[test]
    fn the_wheel_is_whole_and_small_bets_win_no_big_one() {
        assert_eq!(WHEEL.iter().map(|w| w.1).sum::<usize>(), UNITS);
        let of = |bet, p| (0..UNITS).filter(|u| prize(*u, bet) == p).count();
        assert_eq!(PRIZES.map(|p| of(true, p)), [1, 2, 6, 17, 34]);
        assert_eq!(PRIZES.map(|p| of(false, p)), [0, 0, 0, 26, 34]);
        assert_eq!((prize(0, true), prize(1, true), prize(59, true)), (Prize::Mega, Prize::Mini, Prize::Minor));
    }

    #[test]
    fn lines_pay_from_the_left() {
        assert_eq!(line([Bars, Wild, Bars, Bars, Coin]), (250, 4));
        assert_eq!(line([Bars, Wild, Wild, Wild, Bars]), (750, 5));
        assert_eq!(line([Ace, Bars, Bars, Bars, Bars]), (0, 0));
        assert_eq!(line([Coin, Wild, Wild, Bars, Bars]), (0, 0));
        assert!(PAYS.iter().all(|p| p.1.iter().all(|n| BETS.concat().iter().all(|b| n * b % 10 == 0))));
    }
}
