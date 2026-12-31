//! The blackjack page (blackjack.rs has the rules): the neon table "Vice
//! Nights" with a real deck, chips for the bet and two side bets. Laid out in
//! pixels of the picture, as its backdrop was drawn; `u` turns them into the
//! canvas' units.

use super::*;
use crate::blackjack::{SIDES, side_name};

const PINK: u32 = 0xff2f92;
const SKY: u32 = 0x38e8ff;
const YELLOW: u32 = 0xffd23a;
const PALE: u32 = 0xd9cdf5;
const DEEP: u32 = 0x0b0322;
/// A card comes from here, and takes so long; the dealer's second one so
/// long to turn over.
const SHOE: (f32, f32) = (560.0, -90.0);
const FLIES: f32 = 0.28;
const TURNS: f32 = 0.32;
/// How long coins fall after a blackjack.
const PARTY: f32 = 2.6;
/// The parts of the bet a side bet can be, in tenths.
const PARTS: [i64; 4] = [0, 1, 2, 5];
/// Where the side bets lie: Pair, 21+3.
const SPOTS: [(f32, f32); SIDES] = [(48.0, 548.0), (464.0, 548.0)];

fn u(px: f32) -> f32 {
    px / 1.6
}

fn seconds(now: Instant, since: Instant) -> f32 {
    now.saturating_duration_since(since).as_secs_f32()
}

/// How far a move is after `s` of `long` seconds: quick, then slower.
fn eased(s: f32, long: f32) -> f32 {
    1.0 - (1.0 - (s / long).clamp(0.0, 1.0)).powi(3)
}

fn between(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// What the page knows of the table besides the cards.
pub(super) struct Felt {
    /// When each of the dealer's cards came, and when the second was turned.
    dealt: Vec<Instant>,
    turned: Option<Instant>,
    /// When the round was over, and until when something moves.
    ended: Instant,
    until: Option<Instant>,
    /// Which of PARTS each side bet is.
    pub(super) side: [usize; SIDES],
    /// What each side bet came to: how many times it pays, 0 lost.
    told: [Option<i64>; SIDES],
}

impl Felt {
    pub(super) fn new() -> Felt {
        Felt { dealt: Vec::new(), turned: None, ended: Instant::now(), until: None, side: [0; SIDES], told: [None; SIDES] }
    }

    pub(super) fn clear(&mut self) {
        self.dealt.clear();
        (self.turned, self.until, self.told) = (None, None, [None; SIDES]);
    }

    fn moves(&mut self, now: Instant, long: f32) {
        self.until = Some(now + Duration::from_secs_f32(long));
    }
}

/// A place on the table: the middle, how wide the card is, how it is turned.
#[derive(Clone, Copy)]
struct Place {
    x: f32,
    y: f32,
    w: f32,
    tilt: f32,
}

/// Card `i` of `n` round (x, y), closer together when there are many.
fn place(i: usize, n: usize, at: Place, room: f32) -> Place {
    // (The dealer's lie straight, side by side.)
    let most = if at.tilt == 0.0 && at.w > 110.0 { 1.05 } else { 0.9 };
    if n < 2 {
        return Place { tilt: 0.0, ..at };
    }
    let gap = ((room - at.w) / (n as f32 - 1.0)).min(at.w * most);
    let k = i as f32 - (n as f32 - 1.0) / 2.0;
    Place { x: at.x + gap * k, tilt: at.tilt * k / ((n as f32 - 1.0) / 2.0), ..at }
}

/// Where card `i` of `n` is while the newest is `age` seconds old: it comes
/// from the shoe and the others make room.
fn dealt_to(i: usize, n: usize, at: Place, room: f32, age: f32) -> Place {
    let k = eased(age, FLIES);
    let end = place(i, n, at, room);
    let from = if i + 1 < n { place(i, n - 1, at, room) } else { Place { x: SHOE.0, y: SHOE.1, w: at.w, tilt: 50.0 } };
    Place { x: between(from.x, end.x, k), y: between(from.y, end.y, k), w: end.w, tilt: between(from.tilt, end.tilt, k) }
}

impl App {
    /// A side bet in chips, by the bet that is on now.
    fn side_bet(&self, i: usize) -> i64 {
        self.bet_now() * PARTS[self.felt.side[i]] / 10
    }

    pub(super) fn blackjack(&mut self, act: u32, house: &mut dyn House, now: Instant) {
        if !self.queue.is_empty() {
            // A again shows the rest at once.
            if act & A != 0 {
                while !self.queue.is_empty() {
                    self.show_next(now);
                }
                // One card's sound for all of them, then how it ended.
                let end = self.sounds.last().copied().filter(|s| *s != Sound::Card);
                self.sounds.clear();
                self.play(Sound::Card);
                if let Some(end) = end {
                    self.play(end);
                }
            }
            return;
        }
        if self.table.over {
            self.change_bet(act);
            if act & (UP | DOWN) != 0 {
                let i = usize::from(act & UP == 0);
                self.felt.side[i] = (self.felt.side[i] + 1) % PARTS.len();
                self.felt.told = [None; SIDES];
                self.play(if self.felt.side[i] == 0 { Sound::Move } else { Sound::Chips });
            } else if act & B != 0 {
                (self.page, self.at) = (Page::Lobby, CARDS);
            } else if act & A != 0 {
                let side = std::array::from_fn(|i| self.side_bet(i));
                if self.stake(self.bet_now() + side.iter().sum::<i64>(), house, now) {
                    self.said = None;
                    self.clear_table();
                    self.settled = false;
                    self.table.deal(self.bet_now(), side, &mut self.rng);
                    self.pay_sides(house);
                    self.after_act(house, now);
                }
            }
            return;
        }
        let acts = self.acts();
        self.choice = self.choice.min(acts.len() - 1);
        if act & (LEFT | UP) != 0 {
            self.choice = self.choice.saturating_sub(1);
        } else if act & (RIGHT | DOWN) != 0 {
            self.choice = (self.choice + 1).min(acts.len() - 1);
        } else if act & B != 0 {
            self.say("Finish your hand first.", now);
        } else if act & A != 0 {
            let what = acts[self.choice];
            if matches!(what, Act::Double | Act::Split) {
                let more = self.table.hands[self.table.at].bet;
                let spare = self.money.chips;
                if !self.stake(more, house, now) {
                    return;
                }
                self.table.act(what, spare);
            } else {
                self.table.act(what, 0);
            }
            self.said = None;
            self.choice = 0;
            self.after_act(house, now);
        }
    }

    /// The side bets are settled by the first cards: his at once, shown when
    /// those cards lie there.
    fn pay_sides(&mut self, house: &mut dyn House) {
        for i in 0..SIDES {
            let (bet, back) = (self.table.side[i], self.table.side_back(i));
            if bet > 0 {
                house.log(&format!("blackjack: {} on {}, {} back", dollars(bet), side_name(i), dollars(back)));
            }
            if back > 0 {
                self.hidden += back;
                self.win(back, house);
            }
        }
    }

    fn after_act(&mut self, house: &mut dyn House, now: Instant) {
        self.queue.append(&mut self.table.events);
        self.next_card = now;
        if self.table.over {
            self.pay_table(house);
        }
    }

    pub(super) fn show_next(&mut self, now: Instant) {
        if self.queue.is_empty() {
            return;
        }
        self.dirty = true;
        let bet = self.bet_now();
        let hand = |hands: &mut Vec<Shown>, i: usize| {
            while hands.len() <= i {
                hands.push(Shown { cards: Vec::new(), bet, newest: now });
            }
        };
        let next = self.queue.remove(0);
        if matches!(next, Event::Player(..) | Event::Dealer(_) | Event::Hole | Event::Turn(_) | Event::Split(_)) {
            self.play(Sound::Card);
            self.felt.moves(now, TURNS + 0.05);
        }
        match next {
            Event::Player(i, c) => {
                hand(&mut self.hands, i);
                self.hands[i].cards.push(c);
                self.hands[i].newest = now;
            }
            Event::Dealer(c) => {
                self.dealer.push(Some(c));
                self.felt.dealt.push(now);
            }
            Event::Hole => {
                self.dealer.push(None);
                self.felt.dealt.push(now);
            }
            Event::Turn(c) => {
                if let Some(h) = self.dealer.get_mut(1) {
                    *h = Some(c);
                }
                self.felt.turned = Some(now);
            }
            Event::Split(i) => {
                let card = self.hands[i].cards.pop();
                self.hands.push(Shown { cards: card.into_iter().collect(), bet: self.hands[i].bet, newest: now });
            }
            Event::Doubled(i) => {
                self.hands[i].bet *= 2;
                self.play(Sound::Chips);
            }
            Event::Now(i) => self.playing = i,
            Event::Side(i, pays) => {
                self.felt.told[i] = Some(pays);
                if pays > 0 {
                    self.hidden -= self.table.side_back(i);
                    self.play(if pays >= 10 { Sound::Big } else { Sound::Win });
                }
            }
            Event::Over => {
                self.settled = true;
                self.hidden = 0;
                self.felt.ended = now;
                let net = self.table.back - self.table.hands.iter().map(|h| h.bet).sum::<i64>();
                let best = self.table.hands.iter().any(|h| h.end == Some(End::Blackjack));
                self.felt.moves(now, if best { PARTY } else { 0.5 });
                self.play(match net {
                    0 => Sound::Even,
                    n if n < 0 => Sound::Lose,
                    n if best || n >= 2 * self.table.hands[0].bet => Sound::Big,
                    _ => Sound::Win,
                });
            }
        }
    }

    pub(super) fn step_table(&mut self, now: Instant) {
        if let Some(until) = self.felt.until {
            // (Once more when it is over, for the last picture.)
            self.dirty = true;
            if now >= until {
                self.felt.until = None;
            }
        }
        if !self.queue.is_empty() && now >= self.next_card {
            let quiet = matches!(self.queue[0], Event::Now(_) | Event::Doubled(_) | Event::Side(_, 0));
            // The dealer's own cards come slower, and what came of it last.
            let slow = matches!(self.queue[0], Event::Turn(_) | Event::Side(..)) || (matches!(self.queue[0], Event::Dealer(_)) && self.dealer.len() > 1);
            self.show_next(now);
            self.next_card = if quiet { now } else if slow { now + 2 * CARD_EVERY } else { now + CARD_EVERY };
        }
    }

    // ------------------------------------------------------------ the look

    pub(super) fn draw_table(&self, c: &mut Canvas, now: Instant) {
        c.screen(BJ_BACK[self.room]);
        c.figures(406.0, 75.0, 28.0, true, &dollars((self.money.chips + self.owed - self.hidden).max(0)), 158.0, 1);
        self.draw_dealer(c, now);
        self.draw_sides(c);
        if self.hands.is_empty() {
            let bet = self.bet_now();
            c.chips(256.0, 650.0, 1.25, bet);
            c.label(u(256.0), u(724.0), 17.0, 0xffffff, "Place your bet", 200.0, 1);
        }
        match self.hands.len() {
            0 => {}
            1 => self.draw_one_hand(c, now),
            _ => self.draw_hands(c, now),
        }
        let over = self.table.over && self.queue.is_empty();
        if self.settled && !self.hands.is_empty() {
            self.draw_end(c, now);
        }
        if over {
            c.wide_key(4.0, 825.0, 0);
            c.wide_key(250.0, 825.0, 1);
            c.figures(480.0, 886.0, 29.0, true, &dollars(self.bet_now()), 140.0, 2);
            c.label(u(256.0), u(942.0), 11.0, PALE, "Side bets: Pair pays up to 25 to 1, 21+3 up to 100 to 1", 300.0, 1);
            self.keys(c, &[("A", "Deal"), ("\u{25c4}", "Bet"), ("\u{25b2}", "Pair"), ("\u{25bc}", "21+3"), ("B", "Back")]);
            return;
        }
        let acts = self.acts();
        let chosen = acts.get(self.choice.min(acts.len().saturating_sub(1))).copied();
        for (i, act) in [Act::Hit, Act::Stand, Act::Double, Act::Split].into_iter().enumerate() {
            let on = chosen == Some(act);
            c.table_key(4.0 + i as f32 * 124.7, 825.0, i, on, if on || acts.contains(&act) { 1.0 } else { 0.35 });
        }
        if let Some(act) = chosen {
            let more = dollars(self.table.hands[self.table.at].bet);
            let line = match act {
                Act::Hit => "Hit: take one more card".to_owned(),
                Act::Stand => "Stand: keep what you have".to_owned(),
                Act::Double => format!("Double: bet {more} more, take one card"),
                Act::Split => format!("Split: bet {more} more, play two hands"),
            };
            c.label(u(256.0), u(942.0), 12.0, PALE, &line, 300.0, 1);
            self.keys(c, &[("\u{25c4}", "Choose"), ("A", "Play")]);
        }
    }

    fn draw_dealer(&self, c: &mut Canvas, now: Instant) {
        let n = self.dealer.len();
        let at = Place { x: 256.0, y: 216.0, w: 124.0, tilt: 0.0 };
        let age = self.felt.dealt.last().map_or(9.0, |t| seconds(now, *t));
        for (i, card) in self.dealer.iter().enumerate() {
            let p = dealt_to(i, n, at, 440.0, age);
            let turn = if i == 1 { self.felt.turned.map_or(1.0, |t| seconds(now, t) / TURNS).min(1.0) } else { 1.0 };
            // Turned over: narrower, then wide again with its face.
            let shown = if turn < 0.5 { None } else { *card };
            self.draw_card(c, p, shown, (1.0 - 2.0 * turn).abs().max(0.03), [SKY, YELLOW][self.room], 0.75);
        }
        // Counted when it is seen: not while it flies or is turned over.
        let seen = |i: usize| {
            let since = if i == 1 { self.felt.turned } else { self.felt.dealt.get(i).copied() };
            since.is_none_or(|t| seconds(now, t) >= FLIES * 0.7)
        };
        let up: Vec<Card> = self.dealer.iter().enumerate().filter(|(i, _)| seen(*i)).filter_map(|(_, c)| *c).collect();
        if !up.is_empty() {
            self.pill(c, 256.0, 333.0, 100.0, 34.0, DEEP, [SKY, YELLOW][self.room], &total(&up).0.to_string());
        }
    }

    fn draw_card(&self, c: &mut Canvas, p: Place, card: Option<Card>, flip: f32, glow: u32, strong: f32) {
        c.glow([p.x + 1.0, p.y + 8.0], p.w * flip, p.tilt, 0x000000, 12.0, 0.5);
        c.glow([p.x, p.y], p.w * flip, p.tilt, glow, 16.0, strong);
        c.playing_card(card.map_or(52, usize::from), [p.x, p.y], p.w, p.tilt, flip);
    }

    /// The glow of a hand by how it stands.
    fn glow_of(&self, i: usize, now: Instant) -> (u32, f32) {
        let end = self.table.hands.get(i).and_then(|h| h.end).filter(|_| self.settled);
        match end {
            Some(End::Blackjack) => (YELLOW, 0.8 + 0.2 * (seconds(now, self.felt.ended).min(PARTY) * 7.0).sin()),
            Some(End::Win) => (YELLOW, 0.85),
            Some(End::Push) => (SKY, 0.7),
            Some(_) => (0x5a3d9c, 0.45),
            None if self.hands.len() == 1 || i == self.playing => (PINK, 0.85),
            None => (0x5a3d9c, 0.35),
        }
    }

    fn total_of(&self, i: usize, now: Instant) -> String {
        let h = &self.hands[i];
        // (Without the one that is still on its way.)
        let lie = h.cards.len() - usize::from(h.cards.len() > 1 && seconds(now, h.newest) < FLIES * 0.7);
        let (sum, soft) = total(&h.cards[..lie]);
        let ended = self.settled || self.table.over;
        if soft && sum < 21 && !ended { format!("{}/{sum}", sum - 10) } else { sum.to_string() }
    }

    fn draw_one_hand(&self, c: &mut Canvas, now: Instant) {
        let h = &self.hands[0];
        let (glow, strong) = self.glow_of(0, now);
        let at = Place { x: 256.0, y: 640.0, w: 152.0, tilt: 4.0 };
        for (i, card) in h.cards.iter().enumerate() {
            let p = dealt_to(i, h.cards.len(), at, 298.0, seconds(now, h.newest));
            self.draw_card(c, p, Some(*card), 1.0, glow, strong);
        }
        c.chips(52.0, 716.0, 1.0, h.bet);
        c.figures(52.0, 780.0, 23.0, true, &dollars(h.bet), 88.0, 1);
        if h.cards.is_empty() {
            return;
        }
        let y = if self.settled { 748.0 } else { 772.0 };
        self.pill(c, 256.0, y, 88.0, 44.0, if self.settled { DEEP } else { PINK }, 0xffffff, &self.total_of(0, now));
    }

    /// Two hands side by side, three or four in two rows.
    fn draw_hands(&self, c: &mut Canvas, now: Instant) {
        let two = self.hands.len() == 2;
        for (i, h) in self.hands.iter().enumerate() {
            let (col, row) = ((i % 2) as f32, (i / 2) as f32);
            let at = if two { Place { x: 132.0 + 248.0 * col, y: 672.0, w: 104.0, tilt: 3.0 } } else { Place { x: 90.0 + 248.0 * col, y: 645.0 + 116.0 * row, w: 70.0, tilt: 0.0 } };
            let (glow, strong) = self.glow_of(i, now);
            for (k, card) in h.cards.iter().enumerate() {
                let p = dealt_to(k, h.cards.len(), at, if two { 226.0 } else { 150.0 }, seconds(now, h.newest));
                self.draw_card(c, p, Some(*card), 1.0, glow, strong);
            }
            let end = self.table.hands.get(i).and_then(|h| h.end).filter(|_| self.settled);
            let (word, ink) = match end {
                Some(End::Win | End::Blackjack) => ("Win", YELLOW),
                Some(End::Push) => ("Push", 0xffffff),
                Some(End::Lose) => ("Lose", 0xc3a8ff),
                Some(End::Bust) => ("Bust", 0xc3a8ff),
                None => ("", 0xffffff),
            };
            let (fill, edge) = if !self.settled && i == self.playing { (PINK, 0xffffff) } else { (DEEP, ink) };
            let sum = self.total_of(i, now);
            if two {
                self.pill(c, at.x - 58.0, 776.0, 84.0, 36.0, fill, edge, &sum);
                if word.is_empty() {
                    c.figures(at.x + 48.0, 786.0, 24.0, true, &dollars(h.bet), 110.0, 1);
                } else {
                    c.label(u(at.x + 48.0), u(776.0), 17.0, ink, word, 66.0, 1);
                }
            } else {
                self.pill(c, at.x + 122.0, at.y - 18.0, 76.0, 34.0, fill, edge, &sum);
                if word.is_empty() {
                    c.figures(at.x + 122.0, at.y + 32.0, 20.0, true, &dollars(h.bet), 78.0, 1);
                } else {
                    c.label(u(at.x + 122.0), u(at.y + 22.0), 14.0, ink, word, 48.0, 1);
                }
            }
        }
    }

    fn draw_sides(&self, c: &mut Canvas) {
        for (i, (x, y)) in SPOTS.into_iter().enumerate() {
            // Those of the round while its cards lie there, else the next ones.
            let round = !self.table.over || !self.queue.is_empty() || self.felt.told[i].is_some();
            let bet = if round { self.table.side[i] } else { self.side_bet(i) };
            let told = self.felt.told[i].filter(|_| bet > 0);
            if bet == 0 || told == Some(0) {
                continue;
            }
            c.chips(x, y, 0.8, bet);
            if let Some(pays) = told.filter(|_| self.hands.len() > 1) {
                // (Two or more hands lie under the spots: beside them.)
                let to = if x < 256.0 { 114.0 } else { -114.0 };
                self.pill(c, x + to, y + 25.0, 138.0, 28.0, 0x7a4a00, YELLOW, &format!("{pays} to 1: {}", dollars(bet * pays)));
            } else if let Some(pays) = told {
                self.pill(c, x, y + 54.0, 86.0, 28.0, 0x7a4a00, YELLOW, &format!("{pays} to 1"));
                c.figures(x, y + 92.0, 21.0, true, &dollars(bet * pays), 86.0, 1);
            } else {
                c.figures(x, y + 62.0, 19.0, true, &dollars(bet), 84.0, 1);
            }
        }
    }

    /// The banner and what the round brought.
    fn draw_end(&self, c: &mut Canvas, now: Instant) {
        let since = seconds(now, self.felt.ended);
        let ends: Vec<End> = self.table.hands.iter().filter_map(|h| h.end).collect();
        let net = self.table.back - self.table.hands.iter().map(|h| h.bet).sum::<i64>();
        let best = ends.contains(&End::Blackjack);
        if best && since < PARTY {
            for k in 0..26 {
                let k = k as f32;
                let y = (k * 131.3) % 560.0 - 600.0 + since * (560.0 + (k * 37.0) % 190.0);
                c.sprite(&self.art.coin[0], u((k * 73.7) % 512.0 + 10.0 * (since * 3.0 + k).sin()), u(y), u(24.0 + (k * 11.0) % 22.0));
            }
        }
        let which = match net {
            _ if best => 0,
            n if n > 0 => 1,
            0 => 2,
            _ if ends.iter().all(|e| *e == End::Bust) => 3,
            _ => 4,
        };
        c.banner(256.0, 449.0, which, 0.7 + 0.3 * eased(since, 0.25));
        let (word, amount) = match net {
            0 => (2, String::new()),
            n => (usize::from(n < 0), dollars(n.abs())),
        };
        let (y, size) = match self.hands.len() {
            0..=1 => (772.0, 1.0),
            2 => (794.0, 0.72),
            // (Their rows go down to the keys.)
            _ => (514.0, 0.72),
        };
        c.result(256.0, y, word, &amount, size);
    }

    /// A round sign with a number in it, its middle at (x, y).
    #[allow(clippy::too_many_arguments)]
    fn pill(&self, c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, fill: u32, edge: u32, line: &str) {
        c.rect(u(x - w / 2.0), u(y - h / 2.0), u(w), u(h), u(h / 2.0), edge, 1.0);
        c.rect(u(x - w / 2.0 + 2.5), u(y - h / 2.0 + 2.5), u(w - 5.0), u(h - 5.0), u(h / 2.0 - 2.5), fill, 1.0);
        c.label(u(x), u(y), u(h * 0.72), 0xffffff, line, u(w - 14.0), 1);
    }
}
