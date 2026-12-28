//! Vice Millions' pages (pot.rs): the reels under the five jackpots, the
//! wheel, the jackpot won. Laid out in pixels of the picture, as the
//! backdrops were drawn; `u` turns them into the canvas' units.

use super::*;
use crate::pot::{self, PRIZES, Prize, ROWS};

const REELS: usize = pot::REELS;
const STOPS: usize = pot::STOPS;
/// The first reel stops after this, the others so much later each; one that
/// can bring the third coin keeps him waiting.
const FIRST: f32 = 0.95;
const NEXT: f32 = 0.32;
const HOPE: f32 = 1.6;
/// Stops a second while they turn.
const SPEED: f32 = 17.0;
const BOUNCE: f32 = 0.2;
/// The wheel turns this long; by itself when he waits too long.
const WHEEL_TURNS: f32 = 7.0;
const WHEEL_WAITS: f32 = 8.0;
/// The wheel stands on the slice before the jackpot's page.
const WHEEL_STANDS: f32 = 1.6;
/// How long wins move and coins fall.
const PARTY: f32 = 10.0;

const LEFT_EDGE: f32 = 26.0;
const TOP: f32 = 462.0;
const WIDE: f32 = 92.0;
const HIGH: f32 = 112.0;
/// Where each jackpot's amount is: right end (or middle), foot, size, room.
const BOARD: [(f32, f32, f32, f32); 5] = [(309.0, 69.5, 50.0, 320.0), (432.0, 266.0, 36.0, 200.0), (406.0, 325.6, 30.0, 170.0), (380.0, 376.8, 26.0, 150.0), (358.0, 422.4, 22.4, 110.0)];
const HUB: (f32, f32) = (256.0, 716.0);

const YELLOW: u32 = 0xffd23a;
const NIGHT_BLUE: u32 = 0x05031a;
const PALE: u32 = 0xd9cdf5;

fn u(px: f32) -> f32 {
    px / 1.6
}

struct Turn {
    since: Instant,
    from: [usize; REELS],
    turns: [f32; REELS],
    stop_at: [f32; REELS],
    /// What the lines pay.
    lines: i64,
    wheel: Option<Wheel>,
}

/// The wheel was opened: where it ends is known, not shown.
#[derive(Clone, Copy)]
struct Wheel {
    unit: usize,
    /// Off the middle of that unit, in degrees.
    off: f32,
    prize: Prize,
    pays: i64,
    /// Turned to at rest, before it is spun.
    rest: f32,
    /// On the page since, spun since.
    up: Instant,
    spun: Option<Instant>,
}

impl Wheel {
    /// How far it is turned; slows down to its end.
    fn turned(&self, now: Instant) -> f32 {
        let Some(since) = self.spun else {
            return self.rest;
        };
        let end = -(self.unit as f32 * 6.0 + 3.0 + self.off);
        let whole = (end - self.rest).rem_euclid(360.0) + 360.0 * 5.0;
        let k = (now.saturating_duration_since(since).as_secs_f32() / WHEEL_TURNS).min(1.0);
        self.rest + whole * (1.0 - (1.0 - k).powi(3))
    }
}

struct Won {
    prize: Prize,
    pays: i64,
}

pub(super) struct Millions {
    pub(super) bet: usize,
    stops: [usize; REELS],
    turn: Option<Turn>,
    wheel: Option<Wheel>,
    /// In the High Roller room (1) or on the main floor (0).
    room: usize,
    /// The jackpot whose page is up.
    won_pot: Option<Won>,
    /// What the last spin paid so far.
    won: Option<i64>,
    /// The jackpots as they were before the spin, till it is over.
    board: Option<[i64; 3]>,
    shown_at: Instant,
    heard: (usize, usize),
    pub(super) pays_up: bool,
}

fn seconds(now: Instant, since: Instant) -> f32 {
    now.saturating_duration_since(since).as_secs_f32()
}

/// An amount counted up from nothing: larger ones take longer.
fn counted(all: i64, bet: i64, s: f32) -> i64 {
    let long = match all / bet.max(1) {
        0..=1 => 0.4,
        2..=9 => 1.0,
        10..=39 => 2.0,
        _ => 4.0,
    };
    if s >= long { all } else { (all as f64 * f64::from(s / long)) as i64 }
}

impl Millions {
    pub(super) fn new() -> Millions {
        Millions { bet: 1, room: 0, stops: [3, 9, 14, 21, 6], turn: None, wheel: None, won_pot: None, won: None, board: None, shown_at: Instant::now(), heard: (REELS, 0), pays_up: false }
    }

    pub(super) fn leave(&mut self) {
        (self.turn, self.wheel, self.won_pot, self.won, self.board, self.pays_up) = (None, None, None, None, None, false);
    }

    /// The machine of a room, on its lowest bet but one (there, its lowest).
    pub(super) fn enter(&mut self, room: usize) {
        self.leave();
        (self.room, self.bet) = (room, usize::from(room == 0));
    }

    #[cfg(test)]
    pub(super) fn jackpot_up(&self) -> bool {
        self.won_pot.is_some()
    }

    fn bet_now(&self) -> i64 {
        pot::BETS[self.room][self.bet]
    }

    fn full_bet(&self) -> i64 {
        pot::full_bet(self.room)
    }

    /// The largest bet is on: the jackpots that grow can be won.
    fn full(&self) -> bool {
        self.bet_now() == self.full_bet()
    }

    /// Where a reel is, in stops: an even speed, then past its place and back.
    fn place(t: &Turn, reel: usize, s: f32) -> f32 {
        let end = t.from[reel] as f32 + t.turns[reel];
        let at = t.stop_at[reel];
        if s < at {
            return t.from[reel] as f32 + t.turns[reel] * s / at;
        }
        let k = (s - at) / BOUNCE;
        if k < 1.0 { end + 0.16 * (std::f32::consts::PI * k).sin() } else { end }
    }

    /// A reel that can bring the third coin while it is the next to stop.
    fn hopes(stops: [usize; REELS], reel: usize) -> bool {
        (0..reel).filter(|r| pot::coin(*r, stops[*r]).is_some()).count() == pot::COINS - 1
    }
}

impl App {
    pub(super) fn millions(&mut self, act: u32, house: &mut dyn House, now: Instant) {
        if self.pot.turn.is_some() {
            // A again stops the reels at once.
            if act & A != 0 {
                self.stop_turn(now);
            }
            return;
        }
        if let Some(w) = &mut self.pot.wheel {
            if act & A != 0 && w.spun.is_none() {
                w.spun = Some(now);
                self.play(Sound::Pick);
            }
            return;
        }
        if self.pot.won_pot.is_some() {
            // Not at once: he is pressing A for the wheel.
            if act & (A | B) != 0 && seconds(now, self.pot.shown_at) > 1.2 {
                self.pot.won_pot = None;
                self.pot.board = None;
            }
            return;
        }
        if act & (LEFT | RIGHT | UP) != 0 {
            let last = pot::BETS[self.pot.room].len() - 1;
            self.pot.bet = if act & UP != 0 { last } else if act & LEFT != 0 { self.pot.bet.saturating_sub(1) } else { (self.pot.bet + 1).min(last) };
            self.pot.won = None;
        } else if act & DOWN != 0 {
            self.pot.pays_up = !self.pot.pays_up;
            self.play(Sound::Pick);
        } else if act & B != 0 && self.pot.pays_up {
            self.pot.pays_up = false;
        } else if act & B != 0 {
            self.pot.won = None;
            (self.page, self.at) = (Page::Lobby, MILLIONS);
        } else if act & A != 0 && self.stake(self.pot.bet_now(), house, now) {
            let stops = pot::spin(&mut self.rng);
            let unit = self.rng.below(pot::UNITS as u32) as usize;
            self.turn_to(stops, unit, house, now);
        }
    }

    /// The bet is taken: the reels go to `stops`, the wheel to `unit` if the
    /// coins open it, and all of it is his now (only not shown yet).
    pub(super) fn turn_to(&mut self, stops: [usize; REELS], unit: usize, house: &mut dyn House, now: Instant) {
        let bet = self.pot.bet_now();
        self.pot.board = Some(self.money.pots[self.pot.room]);
        house.feed(self.pot.room, bet, self.money.world);
        let lines = pot::total(stops) * bet / 10;
        let wheel = (pot::coins(stops) >= pot::COINS).then(|| {
            let mut prize = pot::prize(unit, self.pot.full());
            let pays = match prize.grows() {
                Some(k) => house.take_pot(self.pot.room, k, self.money.world).unwrap_or_else(|| {
                    prize = Prize::Minor;
                    prize.fixed(bet)
                }),
                None => prize.fixed(bet),
            };
            Wheel { unit, off: self.rng.below(41) as f32 / 10.0 - 2.0, prize, pays, rest: self.rng.below(360) as f32, up: now, spun: None }
        });
        house.log(&format!("vice millions: bet {}, lines won {}{}", dollars(bet), dollars(lines), wheel.map_or(String::new(), |w| format!(", the wheel: {:?} {}", w.prize, dollars(w.pays)))));
        let (mut stop_at, mut at) = ([0.0; REELS], FIRST);
        for (r, s) in stop_at.iter_mut().enumerate() {
            if r > 0 {
                at += if Millions::hopes(stops, r) { HOPE } else { NEXT };
            }
            *s = at;
        }
        let turns = std::array::from_fn(|r| {
            let on = (stops[r] + STOPS - self.pot.stops[r]) % STOPS;
            let rounds = ((stop_at[r] * SPEED - on as f32) / STOPS as f32).round().max(if on < 8 { 1.0 } else { 0.0 });
            on as f32 + rounds * STOPS as f32
        });
        self.pot.turn = Some(Turn { since: now, from: self.pot.stops, turns, stop_at, lines, wheel });
        (self.pot.stops, self.pot.heard, self.pot.won, self.pot.pays_up) = (stops, (0, 0), None, false);
        self.said = None;
        let win = lines + wheel.map_or(0, |w| w.pays);
        self.hidden += win;
        self.win(win, house);
    }

    pub(super) fn stop_turn(&mut self, now: Instant) {
        let Some(t) = self.pot.turn.take() else { return };
        (self.pot.won, self.pot.shown_at) = (Some(t.lines), now);
        self.hidden -= t.lines;
        self.play(Sound::Stop);
        self.dirty = true;
        if let Some(w) = t.wheel {
            self.pot.wheel = Some(Wheel { up: now, ..w });
            self.play(Sound::Wheel);
            return;
        }
        self.pot.board = None;
        match t.lines * 10 / self.pot.bet_now() {
            0 => {}
            1..=10 => self.play(Sound::Even),
            11..=99 => self.play(Sound::Win),
            _ => self.play(Sound::Big),
        }
    }

    fn end_wheel(&mut self, now: Instant) {
        let Some(w) = self.pot.wheel.take() else { return };
        self.hidden -= w.pays;
        self.pot.won = Some(self.pot.won.unwrap_or(0) + w.pays);
        self.pot.won_pot = Some(Won { prize: w.prize, pays: w.pays });
        self.pot.shown_at = now;
        self.play(match w.prize {
            Prize::Mini | Prize::Minor => Sound::Big,
            _ => Sound::Jackpot,
        });
        self.dirty = true;
    }

    pub(super) fn step_turn_of_millions(&mut self, now: Instant) {
        let may_tick = now.saturating_duration_since(self.ticked) >= Duration::from_millis(55);
        if let Some(t) = &self.pot.turn {
            self.dirty = true;
            let s = seconds(now, t.since);
            let stopped = t.stop_at.iter().filter(|at| s >= **at).count();
            let passed = Millions::place(t, REELS - 1, s) as usize;
            let over = s >= t.stop_at[REELS - 1] + BOUNCE;
            let before = self.pot.heard.0;
            if over {
                self.stop_turn(now);
            } else if stopped > before {
                let stops = self.pot.stops;
                self.play(Sound::Stop);
                if (before..stopped).any(|r| pot::coin(r, stops[r]).is_some()) {
                    self.play(Sound::Coin);
                }
                if stopped < REELS && Millions::hopes(stops, stopped) {
                    self.play(Sound::Hope);
                }
            } else if passed != self.pot.heard.1 && may_tick && stopped < REELS {
                self.ticked = now;
                self.play(Sound::Tick);
            }
            self.pot.heard = (stopped, passed);
            return;
        }
        if let Some(w) = &mut self.pot.wheel {
            self.dirty = true;
            if w.spun.is_none() && seconds(now, w.up) > WHEEL_WAITS {
                w.spun = Some(now);
            }
            // A peg every 12 degrees.
            let peg = (w.turned(now) / 12.0) as usize;
            let ended = w.spun.is_some_and(|s| seconds(now, s) > WHEEL_TURNS + WHEEL_STANDS);
            let spun = w.spun.is_some();
            if ended {
                self.end_wheel(now);
            } else if spun && peg != self.pot.heard.1 && may_tick {
                self.ticked = now;
                self.play(Sound::Peg);
            }
            self.pot.heard.1 = peg;
            return;
        }
        let won = self.pot.won.unwrap_or(0);
        if self.page == Page::Millions && won > 0 && !self.pot.pays_up {
            let since = seconds(now, self.pot.shown_at);
            let all = self.pot.won_pot.as_ref().map_or(won, |w| w.pays);
            if since < PARTY {
                self.dirty = true;
            }
            if counted(all, self.pot.bet_now(), since) < all && now.saturating_duration_since(self.ticked) >= Duration::from_millis(70) {
                self.ticked = now;
                self.play(Sound::Count);
            }
        }
    }

    // ------------------------------------------------------------ the look

    pub(super) fn draw_millions(&self, c: &mut Canvas, now: Instant) {
        let m = &self.pot;
        if let Some(w) = &m.won_pot {
            return self.draw_won_pot(c, w, seconds(now, m.shown_at).min(PARTY));
        }
        if m.pays_up {
            return self.draw_pays_of_millions(c);
        }
        c.screen(if m.wheel.is_some() { VM_WHEEL } else { VM_BACK });
        let bet = m.bet_now();
        let pots = m.board.unwrap_or(self.money.pots[m.room]);
        for (i, (x, y, size, room)) in BOARD.into_iter().enumerate() {
            let amount = if i < 3 { pots[i] } else { PRIZES[i].fixed(bet) };
            c.figures(x, y, size, i == 0, &dollars(amount), room, if i == 0 { 1 } else { 2 });
        }
        match &m.wheel {
            Some(w) => self.draw_wheel_of_millions(c, w, now),
            None => self.draw_reels_of_millions(c, now),
        }
    }

    fn draw_reels_of_millions(&self, c: &mut Canvas, now: Instant) {
        let m = &self.pot;
        let since = seconds(now, m.shown_at).min(PARTY);
        let wins = if m.turn.is_none() && m.won.is_some_and(|w| w > 0) { pot::wins(m.stops) } else { Vec::new() };
        // All winning lines first, then one after another.
        let one = (since > 1.2 && since < PARTY && !wins.is_empty()).then(|| ((since - 1.2) / 1.1) as usize % wins.len());
        let lit = |reel: usize, row: usize| wins.iter().enumerate().any(|(i, w)| one.is_none_or(|o| o == i) && reel < w.1 && pot::LINES[w.0][reel] == row);
        let elapsed = m.turn.as_ref().map(|t| (t, seconds(now, t.since)));
        c.clip(u(TOP), u(TOP + HIGH * ROWS as f32));
        for r in 0..REELS {
            let left = LEFT_EDGE + r as f32 * WIDE;
            let x = left + WIDE / 2.0;
            if let Some((t, s)) = elapsed {
                // The reel he hopes for.
                if s < t.stop_at[r] && r > 0 && s >= t.stop_at[r - 1] && Millions::hopes(m.stops, r) {
                    c.rect(u(left), u(TOP), u(WIDE), u(HIGH * 3.0), 0.0, YELLOW, 0.22 + 0.12 * (s * 14.0).sin());
                }
            }
            let place = elapsed.map_or(m.stops[r] as f32, |(t, s)| Millions::place(t, r, s));
            let (whole, part) = (place.floor() as usize, place.fract());
            let standing = elapsed.is_none_or(|(t, s)| s >= t.stop_at[r]);
            for k in 0..5usize {
                // The next stops come in from the top.
                let symbol = pot::REEL[r][(whole + STOPS + k - 1) % STOPS];
                let y = TOP + HIGH * (2.5 - k as f32 + part);
                let on = m.turn.is_none() && (1..=3).contains(&(k + 1)) && lit(r, 2usize.wrapping_sub(k));
                if on {
                    c.rect(u(left + 3.0), u(y - HIGH / 2.0 + 3.0), u(WIDE - 6.0), u(HIGH - 6.0), u(9.0), YELLOW, 0.28);
                    self.box_round(c, left + 4.0, y - HIGH / 2.0 + 4.0);
                }
                let beat = if on { 4.0 * (since * 9.0).sin() } else if standing && symbol == pot::Symbol::Coin && elapsed.is_some() { 5.0 * (elapsed.map_or(0.0, |e| e.1) * 12.0).sin() } else { 0.0 };
                c.sprite(&self.art.vm[symbol as usize], u(x), u(y), u(88.0 + beat));
            }
            for k in 0..20 {
                let dark = 0.85 * (1.0 - k as f32 / 20.0).powi(2);
                c.rect(u(left), u(TOP + k as f32 * 2.0), u(WIDE), u(2.0), 0.0, NIGHT_BLUE, dark);
                c.rect(u(left), u(TOP + HIGH * 3.0 - (k + 1) as f32 * 2.0), u(WIDE), u(2.0), 0.0, NIGHT_BLUE, dark);
            }
        }
        c.unclip();
        let won = m.won.unwrap_or(0);
        self.meters_of_millions(c, if m.turn.is_some() { 0 } else { counted(won, m.bet_now(), since) });
        if let Some(i) = one {
            let (line, n, pay) = wins[i];
            self.note_of_millions(c, &format!("Line {}: {n} of a kind pays {}", line + 1, dollars(pay * m.bet_now() / 10)));
        } else if m.turn.is_none() && won == 0 && !m.full() {
            self.note_of_millions(c, &format!("Bet {} to play for Mega, Grand and Major", dollars(m.full_bet())));
        }
    }

    /// A line of text on a small sign at the top of the reels.
    fn note_of_millions(&self, c: &mut Canvas, line: &str) {
        c.rect(u(66.0), u(437.0), u(380.0), u(29.0), u(14.0), 0xe59a12, 1.0);
        c.rect(u(68.5), u(439.5), u(375.0), u(24.0), u(12.0), 0x150833, 1.0);
        c.label(u(256.0), u(452.0), 11.0, 0xffffff, line, 222.0, 1);
    }

    /// The gold box round a winning symbol.
    fn box_round(&self, c: &mut Canvas, x: f32, y: f32) {
        c.frame(u(x), u(y), u(WIDE - 8.0), u(HIGH - 8.0), 2.0, 0xffe27a);
    }

    fn meters_of_millions(&self, c: &mut Canvas, win: i64) {
        let chips = (self.money.chips + self.owed - self.hidden).max(0);
        c.figures(107.0, 871.0, 27.0, false, &dollars(chips), 150.0, 1);
        c.figures(273.0, 871.0, 27.0, true, &dollars(win), 108.0, 1);
        c.figures(422.0, 871.0, 27.0, false, &dollars(self.pot.bet_now()), 120.0, 1);
    }

    fn draw_wheel_of_millions(&self, c: &mut Canvas, w: &Wheel, now: Instant) {
        const R: f32 = 226.0;
        c.jackpot_wheel(HUB.0, HUB.1, w.turned(now), self.pot.full());
        let s = seconds(now, w.up);
        for k in 0..30usize {
            let a = (k as f32 * 12.0).to_radians();
            let on = (k + (s * 6.0) as usize).is_multiple_of(2);
            c.disc(u(HUB.0 + (R + 8.5) * a.sin()), u(HUB.1 - (R + 8.5) * a.cos()), u(3.8), if on { 0xfffbe0 } else { 0xff9d2b }, 1.0);
        }
        c.sprite(&self.art.hub[0], u(HUB.0), u(HUB.1), u(96.0));
        c.pointer(HUB.0 - 28.0, HUB.1 - R - 34.0);
        let landed = w.spun.is_some_and(|t| seconds(now, t) >= WHEEL_TURNS);
        let line = if landed { format!("{} JACKPOT!", format!("{:?}", w.prize).to_uppercase()) } else if w.spun.is_some() { "GOOD LUCK!".to_owned() } else { "A   SPIN THE WHEEL".to_owned() };
        if w.spun.is_none() && (s * 2.0) as usize % 4 == 3 {
            return;
        }
        c.label(u(256.0), u(994.0), if landed { 19.0 } else { 16.0 }, YELLOW, &line, 290.0, 1);
    }

    fn draw_won_pot(&self, c: &mut Canvas, w: &Won, since: f32) {
        c.screen(VM_PARTY);
        let place = PRIZES.iter().position(|p| *p == w.prize).unwrap_or(4);
        let coins = [90, 70, 50, 26, 16][place];
        if since < PARTY {
            for k in 0..coins {
                let k = k as f32;
                // Falling, each at its own speed, turning as it goes.
                let y = (k * 131.3) % 1100.0 + since * (230.0 + (k * 37.0) % 190.0);
                if since > PARTY - 3.0 && y > 1100.0 * ((since * 300.0 / 1100.0).floor() + 1.0) {
                    continue;
                }
                c.sprite(&self.art.coin[0], u((k * 73.7) % 512.0 + 10.0 * (since * 3.0 + k).sin()), u(y % 1100.0 - 40.0), u(26.0 + (k * 11.0) % 26.0));
            }
        }
        // The panel's middle again: no coin lies on the words.
        c.rect(u(29.0), u(377.0), u(454.0), u(196.0), u(24.0), 0x2a0630, 1.0);
        c.jackpot_words(256.0, 386.0, place, 1.0);
        let beat = if since < PARTY { 1.0 + 0.03 * (since * 7.0).sin() } else { 1.0 };
        c.figures(256.0, 541.0, 86.0 * beat, true, &dollars(counted(w.pays, self.pot.bet_now(), since)), 420.0, 1);
        c.label(u(256.0), u(660.0), 15.0, 0xffffff, "The chips are yours.", 280.0, 1);
        if since > 1.2 {
            c.label(u(256.0), u(994.0), 14.0, PALE, "A   Play on", 280.0, 1);
        }
    }

    fn draw_pays_of_millions(&self, c: &mut Canvas) {
        let bet = self.pot.bet_now();
        c.screen(VM_PAYS);
        c.label(u(256.0), u(100.0), 11.5, PALE, &format!("On a bet of {}, ten lines, from the left", dollars(bet)), 280.0, 1);
        for (k, n) in ["3", "4", "5"].into_iter().enumerate() {
            c.label(u(282.0 + k as f32 * 96.0), u(128.0), 12.0, YELLOW, n, 40.0, 2);
        }
        let mut y = 164.0;
        for at in [&[0usize][..], &[1], &[2], &[3], &[4], &[5, 6], &[7, 8], &[9]] {
            c.rect(u(30.0), u(y - 25.0), u(452.0), u(50.0), 5.0, 0x24124f, 1.0);
            for (k, i) in at.iter().enumerate() {
                c.sprite(&self.art.vm[pot::PAYS[*i].0 as usize], u(66.0 + k as f32 * 52.0), u(y), u(48.0));
            }
            for (k, pay) in pot::PAYS[at[0]].1.into_iter().enumerate() {
                c.figures(284.0 + k as f32 * 96.0, y + 8.0, 22.0, k == 2, &dollars(pay * bet / 10), 84.0, 2);
            }
            y += 55.0;
        }
        c.sprite(&self.art.vm[pot::Symbol::Wild as usize], u(62.0), u(y + 2.0), u(48.0));
        c.label(u(96.0), u(y + 2.0), 12.0, 0xffffff, "stands for any but the coin, reels 2 to 4", 238.0, 0);
        y += 52.0;
        c.sprite(&self.art.vm[0], u(62.0), u(y + 6.0), u(52.0));
        c.label(u(96.0), u(y - 6.0), 12.0, 0xffffff, "3 or more anywhere open the jackpot wheel,", 238.0, 0);
        c.label(u(96.0), u(y + 18.0), 12.0, 0xffffff, "about once in 59 spins.", 238.0, 0);
        y += 66.0;
        let full = self.pot.full();
        let odds: [&str; 5] = if full { ["1 in 60", "1 in 30", "1 in 10", "17 in 60", "34 in 60"] } else { ["-", "-", "-", "26 in 60", "34 in 60"] };
        for (i, (p, ink)) in PRIZES.into_iter().zip([0xffd23a, 0xff5a6e, 0xc07bff, 0x6cb8ff, 0x5fe08d]).enumerate() {
            c.label(u(44.0), u(y), 13.0, ink, &format!("{p:?}"), 80.0, 0);
            c.label(u(238.0), u(y), 12.0, PALE, odds[i], 90.0, 2);
            let line = match p.grows() {
                Some(k) if full => dollars(self.money.pots[self.pot.room][k]),
                Some(_) => format!("bet {}", dollars(self.pot.full_bet())),
                None => dollars(p.fixed(bet)),
            };
            c.label(u(470.0), u(y), 13.0, 0xffffff, &line, 130.0, 2);
            y += 29.0;
        }
        self.keys(c, &[("\u{25c4}", "Bet"), ("B", "Close")]);
    }
}
