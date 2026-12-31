use super::*;

/// PandaMart's side in a test: the chips as shopchips.rs keeps them.
struct Till {
    m: Money,
    closed: bool,
    asked: Option<i64>,
}

impl House for Till {
    fn buy(&mut self, n: u32) -> bool {
        self.asked = Some(n.into());
        self.m.busy = true;
        true
    }
    fn cash_out(&mut self) -> bool {
        self.asked = Some(-self.m.chips);
        self.m.busy = true;
        true
    }
    fn change(&mut self, by: i64, world: u32) -> bool {
        if world != self.m.world || self.m.chips + by < 0 || !self.m.ready {
            return false;
        }
        self.m.chips += by;
        self.m.bet -= by.min(0);
        true
    }
    fn feed(&mut self, room: usize, bet: i64, _: u32) {
        self.m.pots[room][0] += bet / 100;
    }
    fn take_pot(&mut self, room: usize, pot: usize, _: u32) -> Option<i64> {
        Some(std::mem::replace(&mut self.m.pots[room][pot], NEW[pot] * crate::pot::TIMES[room]))
    }
    fn close(&mut self) {
        self.closed = true;
    }
    fn log(&mut self, _: &str) {}
}

impl Till {
    fn settle(&mut self) {
        if let Some(n) = self.asked.take() {
            self.m.cash -= n;
            self.m.chips += n;
            self.m.busy = false;
            self.m.ended += 1;
            self.m.result = 1;
        }
    }
}

const NEW: [i64; 3] = [100_000, 40_000, 15_000];

fn start(chips: i64) -> (App, Till, Instant) {
    let mut app = App::new(Rng::from_seed(5));
    let mut till = Till { m: Money { ready: true, world: 1, cash: 50_000, chips, pots: crate::pot::TIMES.map(|k| NEW.map(|p| p * k)), ..Money::default() }, closed: false, asked: None };
    let now = Instant::now();
    app.opened();
    app.money(till.m, &mut till, now);
    (app, till, now)
}

fn run(app: &mut App, till: &mut Till, now: &mut Instant, ms: u64) {
    for _ in 0..ms / 40 {
        *now += Duration::from_millis(40);
        app.money(till.m, till, *now);
        app.step(*now);
    }
}

#[test]
fn chips_are_bought_played_and_cashed_out() {
    let (mut app, mut till, mut now) = start(0);
    // Slots with no chips leads to the cashier, and back again.
    app.press(A, &mut till, now);
    app.press(A, &mut till, now);
    assert_eq!(app.page, Page::Cashier);
    app.press(DOWN, &mut till, now);
    app.press(A, &mut till, now);
    assert_eq!(till.asked, Some(1000));
    app.press(A, &mut till, now);
    till.settle();
    run(&mut app, &mut till, &mut now, 100);
    assert_eq!((till.m.cash, till.m.chips), (49_000, 1000));
    app.press(B, &mut till, now);
    assert_eq!(app.page, Page::Slots);
    app.press(A, &mut till, now);
    assert!(app.spin.is_some() && till.m.chips >= 900);
    run(&mut app, &mut till, &mut now, 2400);
    assert!(app.spin.is_none() && app.won.is_some() && app.hidden == 0);
    for _ in 0..3 {
        app.press(B, &mut till, now);
    }
    assert!(till.closed);
}

#[test]
fn many_rounds_never_make_or_lose_a_chip_but_by_the_rules() {
    let (mut app, mut till, mut now) = start(10_000_000);
    app.page = Page::Blackjack;
    let mut keys = Rng::from_seed(9);
    let mut sides_won = 0;
    for _ in 0..4000 {
        // Any of the side bets, or none.
        for act in [UP, DOWN] {
            for _ in 0..keys.below(4) {
                app.press(act, &mut till, now);
            }
        }
        let before = till.m.chips;
        app.press(A, &mut till, now);
        while !app.table.over {
            app.press(A, &mut till, now);
            if app.queue.is_empty() && !app.table.over {
                for _ in 0..keys.below(4) {
                    app.press(RIGHT, &mut till, now);
                }
            }
        }
        run(&mut app, &mut till, &mut now, 40);
        while !app.queue.is_empty() {
            app.press(A, &mut till, now);
        }
        let staked: i64 = app.table.hands.iter().map(|h| h.bet).sum();
        let sides: i64 = (0..2).map(|i| app.table.side_back(i) - app.table.side[i]).sum();
        sides_won += u32::from(sides > 0);
        assert_eq!(till.m.chips - before, app.table.back - staked + sides);
        assert_eq!((app.hidden, app.owed, app.money.chips), (0, 0, till.m.chips));
        // The page shows the very cards of the table.
        assert_eq!(app.hands.iter().map(|h| (h.cards.clone(), h.bet)).collect::<Vec<_>>(), app.table.hands.iter().map(|h| (h.cards.clone(), h.bet)).collect::<Vec<_>>());
        assert_eq!(app.dealer, app.table.dealer.iter().map(|&c| Some(c)).collect::<Vec<_>>());
    }
    assert!(sides_won > 200, "{sides_won}");
}

#[test]
fn a_hand_left_or_a_save_loaded_is_settled_once() {
    let mut seen = 0;
    for _ in 0..40 {
        let (mut app, mut till, now) = start(1000);
        app.rng = Rng::from_seed(seen * 7 + 1);
        app.page = Page::Blackjack;
        app.press(A, &mut till, now);
        if app.table.over {
            seen += 1;
            continue;
        }
        app.closed(&mut till);
        assert!(app.table.over);
        assert_eq!(till.m.chips, 900 + app.table.back);
        let chips = till.m.chips;
        app.closed(&mut till);
        app.opened();
        assert_eq!(till.m.chips, chips);
        seen += 1;
    }
    let (mut app, mut till, now) = start(1000);
    app.page = Page::Blackjack;
    app.press(A, &mut till, now);
    (till.m.world, till.m.chips) = (2, 300);
    app.money(till.m, &mut till, now);
    app.closed(&mut till);
    assert_eq!((till.m.chips, app.owed), (300, 0));
}

#[test]
fn races_pay_by_the_odds_and_leaving_one_loses_nothing() {
    let (mut app, mut till, mut now) = start(10_000_000);
    app.page = Page::Races;
    let (mut won, mut left) = (0, 0);
    for n in 0..400 {
        let before = till.m.chips;
        app.press(A, &mut till, now);
        let shown = app.money.chips + app.owed - app.hidden;
        // Nothing gives the end away while they run.
        assert_eq!(shown, before - 100);
        if n % 3 == 0 {
            app.closed(&mut till);
            app.opened();
            app.page = Page::Races;
            left += 1;
        } else {
            app.press(A, &mut till, now);
            app.press(DOWN, &mut till, now);
            app.press(A, &mut till, now);
        }
        let got = till.m.chips - before;
        assert!(got == -100 || (100..=2_500).contains(&got), "{got}");
        won += usize::from(got > 0);
        assert_eq!((app.hidden, app.owed, app.money.chips), (0, 0, till.m.chips));
    }
    assert!(won > 40 && left > 100, "{won}");
    // One watched to its end by itself, and heard.
    app.sounds.clear();
    app.press(A, &mut till, now);
    run(&mut app, &mut till, &mut now, track::WHOLE.as_millis() as u64);
    assert!(app.hidden == 0 && app.sounds.iter().filter(|s| **s == Sound::Hoof).count() > 50);
    assert!([Sound::Post, Sound::Off, Sound::Crowd].iter().all(|s| app.sounds.contains(s)));
}

#[test]
fn roulette_pays_by_the_number_and_takes_all_chips_once() {
    let (mut app, mut till, mut now) = start(10_000_000);
    app.page = Page::Roulette;
    let mut won = 0;
    for n in 0..600 {
        let before = till.m.chips;
        // Red, 1st 12 and seventeen, then the wheel.
        for s in [42, 37, 17] {
            app.layout.spots[s] = 100;
        }
        assert_eq!(till.m.chips, before);
        app.turn(&mut till, now);
        assert_eq!(app.money.chips + app.owed - app.hidden, before - 300);
        if n % 3 == 0 {
            app.closed(&mut till);
            app.opened();
            app.page = Page::Roulette;
        } else {
            app.press(A, &mut till, now);
            let (n, win) = app.layout.ended.unwrap();
            assert_eq!(till.m.chips - before, win - 300);
            assert_eq!(win, 100 * (roulette::back(42, n) + roulette::back(37, n) + roulette::back(17, n)));
            app.press(B, &mut till, now);
        }
        won += usize::from(till.m.chips > before);
        assert_eq!((app.hidden, app.owed, app.money.chips), (0, 0, till.m.chips));
    }
    assert!((100..400).contains(&won), "{won}");
    // One watched and heard to its end; no more than the room's most on a spot.
    app.sounds.clear();
    for _ in 0..200 {
        app.press(A, &mut till, now);
    }
    assert_eq!(app.layout.spots[42], 10_000);
    app.turn(&mut till, now);
    run(&mut app, &mut till, &mut now, 7_000);
    assert!(app.layout.ended.is_some() && app.hidden == 0);
    assert!(app.sounds.contains(&Sound::Stop) && app.sounds.iter().filter(|s| **s == Sound::Tick).count() > 20);
}

/// A stop of each reel that shows a coin in the middle, or none at all.
fn coin_stops(which: [bool; 5]) -> [usize; 5] {
    std::array::from_fn(|r| (0..crate::pot::STOPS).find(|s| if which[r] { crate::pot::REEL[r][*s] == crate::pot::Symbol::Coin } else { crate::pot::coin(r, *s).is_none() }).unwrap())
}

#[test]
fn vice_millions_never_makes_or_loses_a_chip_but_by_the_rules() {
    let (mut app, mut till, mut now) = start(10_000_000);
    app.page = Page::Millions;
    let mut wheels = 0;
    for n in 0..900 {
        app.pot.bet = n % 5;
        let bet = crate::pot::BETS[0][n % 5];
        let (before, pots) = (till.m.chips, till.m.pots[0]);
        app.press(A, &mut till, now);
        assert_eq!(app.money.chips + app.owed - app.hidden, before - bet, "nothing gives the end away");
        match n % 3 {
            // Left while it turns: what it won is his.
            0 => {
                app.closed(&mut till);
                app.opened();
                app.page = Page::Millions;
            }
            1 => {
                app.press(A, &mut till, now);
                run(&mut app, &mut till, &mut now, 20_000);
            }
            _ => run(&mut app, &mut till, &mut now, 28_000),
        }
        wheels += usize::from(app.pot.jackpot_up());
        now += Duration::from_secs(2);
        app.press(B, &mut till, now);
        app.page = Page::Millions;
        app.money(till.m, &mut till, now);
        assert!(till.m.chips >= before - bet);
        assert!(bet == crate::pot::full_bet(0) || till.m.pots[0] == [pots[0] + bet / 100, pots[1], pots[2]]);
        assert_eq!((app.hidden, app.owed, app.money.chips), (0, 0, till.m.chips));
    }
    assert!((3..30).contains(&wheels), "{wheels}");
}

#[test]
fn the_mega_jackpot_is_won_once_at_the_full_bet_only() {
    let (mut app, mut till, mut now) = start(10_000_000);
    app.page = Page::Millions;
    let stops = coin_stops([true, true, false, false, true]);
    let lines = crate::pot::total(stops);
    // The Mega slice (unit 0) on a small bet: Minor.
    (till.m.pots[0][0], app.pot.bet) = (400_000, 3);
    app.money(till.m, &mut till, now);
    let before = till.m.chips;
    app.turn_to(stops, 0, &mut till, now);
    assert_eq!((till.m.chips - before, till.m.pots[0][0]), (5_000 + lines * 100, 400_010));
    run(&mut app, &mut till, &mut now, 25_000);
    app.press(A, &mut till, now);
    // At the full bet: all of it, his own part too, and it starts anew.
    app.press(UP, &mut till, now);
    app.money(till.m, &mut till, now);
    let before = till.m.chips;
    app.sounds.clear();
    app.turn_to(stops, 0, &mut till, now);
    app.money(till.m, &mut till, now);
    assert_eq!(app.money.chips + app.owed - app.hidden, before, "nothing gives it away");
    run(&mut app, &mut till, &mut now, 7_000);
    assert_eq!(app.money.chips - app.hidden, before + lines * 250, "nor before the wheel stands");
    assert!(app.sounds.contains(&Sound::Wheel) && !app.sounds.contains(&Sound::Jackpot));
    app.press(A, &mut till, now);
    run(&mut app, &mut till, &mut now, 9_000);
    assert_eq!((till.m.chips - before, till.m.pots[0][0]), (400_035 + lines * 250, 100_000));
    assert!(app.sounds.contains(&Sound::Jackpot) && app.hidden == 0);
    assert!(app.sounds.iter().filter(|s| **s == Sound::Peg).count() > 30);
    // The page stands still in the end.
    run(&mut app, &mut till, &mut now, 12_000);
    assert!(!app.step(now));
}

#[test]
fn the_high_roller_machine_has_bets_and_jackpots_of_its_own() {
    let (mut app, mut till, mut now) = start(10_000_000);
    till.m.bet = HIGH_ROLLER;
    app.money(till.m, &mut till, now);
    app.enter(1);
    app.page = Page::Millions;
    let stops = coin_stops([true, true, false, false, true]);
    let lines = crate::pot::total(stops);
    for (up, pays, left) in [(false, 5 * 10_000 + lines * 1_000, 4_000_100), (true, 4_001_100 + lines * 10_000, 4_000_000)] {
        if up { app.press(UP, &mut till, now); }
        let before = till.m.chips;
        app.turn_to(stops, 0, &mut till, now);
        app.money(till.m, &mut till, now);
        assert_eq!((till.m.chips - before, till.m.pots), (pays, [NEW, [left, 1_600_000, 600_000]]));
        run(&mut app, &mut till, &mut now, 25_000);
        app.press(A, &mut till, now);
    }
    let before = till.m.chips;
    app.press(A, &mut till, now);
    assert!(app.money.chips + app.owed - app.hidden == before - 100_000);
    // Back on the main floor: its own bets again.
    app.enter(0);
    assert_eq!(app.pot.bet, 1);
}

#[test]
fn a_sport_takes_one_bet_a_day_and_pays_by_the_odds() {
    let (mut app, mut till, mut now) = start(10_000_000);
    let (mut won, mut paid, mut staked) = (0, 0, 0);
    for day in 1..=400 {
        till.m.day = day;
        app.money(till.m, &mut till, now);
        app.page = Page::Sports;
        for sport in 0..4 {
            while app.book.cursor() != sport * 2 + (day as usize + sport) % 2 {
                app.press(DOWN, &mut till, now);
            }
            let (before, hidden) = (till.m.chips, app.hidden);
            app.press(A, &mut till, now);
            staked += 100;
            assert_eq!(app.money.chips + app.owed - app.hidden, before - hidden - 100, "nothing gives the end away");
            if day % 3 > 0 {
                app.press(A, &mut till, now);
                assert_eq!(app.hidden, 0);
            }
            paid += till.m.chips - before + 100;
            won += usize::from(till.m.chips > before);
        }
        if day % 3 == 0 {
            run(&mut app, &mut till, &mut now, 15_000);
        }
        assert_eq!((app.hidden, app.owed, app.money.chips), (0, 0, till.m.chips));
        // No second bet that day.
        let before = till.m.chips;
        app.press(A, &mut till, now);
        assert_eq!(till.m.chips, before);
        app.press(B, &mut till, now);
    }
    assert!((600..1000).contains(&won), "{won}");
    assert!((0.82..1.06).contains(&(paid as f64 / staked as f64)), "{paid} of {staked}");
    // Left in the middle of a game: shown, and nothing lost.
    till.m.day = 900;
    app.money(till.m, &mut till, now);
    app.page = Page::Sports;
    app.press(A, &mut till, now);
    app.closed(&mut till);
    app.opened();
    assert_eq!((app.hidden, app.money.chips), (0, till.m.chips));
}

#[test]
fn a_win_waits_for_the_house() {
    let (mut app, mut till, now) = start(0);
    till.m.ready = false;
    app.win(500, &mut till);
    assert_eq!((app.owed, till.m.chips), (500, 0));
    till.m.ready = true;
    app.money(till.m, &mut till, now);
    app.money(till.m, &mut till, now);
    assert_eq!((app.owed, till.m.chips), (0, 500));
}

#[test]
fn the_high_roller_room_opens_by_what_was_bet() {
    let (mut app, mut till, mut now) = start(5_000_000);
    app.at = ROOM;
    app.press(A, &mut till, now);
    assert_eq!((app.room, app.bet_now()), (0, 100));
    app.page = Page::Slots;
    app.bet = 6;
    for spins in 1..=25 {
        app.sounds.clear();
        app.press(A, &mut till, now);
        app.press(A, &mut till, now);
        app.money(till.m, &mut till, now);
        assert_eq!(app.sounds.contains(&Sound::Unlock), spins == 25);
    }
    (app.page, app.at) = (Page::Lobby, ROOM);
    app.press(A, &mut till, now);
    assert_eq!((app.room, app.bet_now()), (1, 10_000));
    app.press(A, &mut till, now);
    for _ in 0..9 {
        app.press(RIGHT, &mut till, now);
    }
    assert_eq!(app.bet_now(), 100_000);
    app.press(A, &mut till, now);
    assert_eq!(till.m.bet, 350_000);
    app.stop_reels();
    // A save from before it was earned: out of the room.
    (till.m.world, till.m.bet) = (9, 400);
    app.money(till.m, &mut till, now);
    assert_eq!((app.room, app.bet_now()), (0, 100));
    now += Duration::from_secs(1);
    app.step(now);
}

#[test]
fn large_pays_are_short_and_exact() {
    assert_eq!([100_000_000, 2_500_000, 300_000, 5_000, 1_000_000].map(short), ["$100M", "$2.5M", "$300K", "$5K", "$1M"]);
    for bet in BETS.concat().into_iter().filter(|b| *b >= 5_000) {
        for p in slots::PAYS.iter().flat_map(|p| p.1) {
            let n = p * bet;
            assert_eq!(n % if n >= 1_000_000 { 100_000 } else { 100 }, 0);
        }
    }
}

#[test]
fn a_spin_is_heard_and_can_be_silenced() {
    let (mut app, mut till, mut now) = start(1000);
    app.page = Page::Slots;
    app.press(A, &mut till, now);
    assert_eq!(app.sounds, [Sound::Chips]);
    run(&mut app, &mut till, &mut now, 2400);
    assert_eq!(app.sounds.iter().filter(|s| **s == Sound::Stop).count(), 5);
    assert!(app.sounds.iter().filter(|s| **s == Sound::Tick).count() > 8);
    app.sounds.clear();
    (app.page, app.at) = (Page::Lobby, SOUND);
    app.press(A, &mut till, now);
    app.press(UP, &mut till, now);
    assert!(!app.sound_on && app.sounds.is_empty());
}

/// `CASINO_PICTURES=<folder>`: each page as a file, to look at.
#[test]
fn every_page_draws() {
    let to = std::env::var_os("CASINO_PICTURES").map(std::path::PathBuf::from);
    let mut c = Canvas::new();
    let mut save = |app: &App, name: &str, now: Instant| {
        app.draw(&mut c, now);
        let p = c.picture();
        assert_eq!(p.len(), WIDTH * HEIGHT);
        if let Some(to) = &to {
            let mut out = format!("P6 {WIDTH} {HEIGHT} 255\n").into_bytes();
            out.extend(p.iter().flat_map(|p| [p[0], p[1], p[2]]));
            std::fs::write(to.join(format!("{name}.ppm")), out).unwrap();
        }
    };
    let (mut app, mut till, mut now) = start(12_500);
    save(&app, "1-lobby", now);
    app.page = Page::Cashier;
    app.say("Your chips are ready. Good luck!", now);
    save(&app, "2-cashier", now);
    app.said = None;
    app.page = Page::Slots;
    save(&app, "3-slots", now);
    app.press(A, &mut till, now);
    save(&app, "4-spinning", now + Duration::from_millis(1100));
    app.stop_reels();
    // Flamingo, seven, seven, seven: a line of four, and more.
    app.stops = [0, 18, 25, 18, 4];
    app.won = Some(slots::total(app.stops) * 100);
    app.shown_at = now;
    save(&app, "5-won", now + Duration::from_millis(170));
    app.pays_up = true;
    save(&app, "5b-pays", now);
    app.pays_up = false;
    app.page = Page::Millions;
    (app.money.pots[0], app.pot.bet) = ([347_218, 83_450, 21_900], 4);
    save(&app, "5g-millions", now);
    app.press(DOWN, &mut till, now);
    save(&app, "5h-millions-pays", now);
    app.press(LEFT, &mut till, now);
    save(&app, "5h-millions-pays-small", now);
    app.press(DOWN, &mut till, now);
    save(&app, "5g-millions-small", now);
    app.press(RIGHT, &mut till, now);
    till.m.chips = 900_000;
    app.money.chips = 900_000;
    app.turn_to(coin_stops([true, true, false, false, true]), 0, &mut till, now);
    for (name, ms) in [("5i-millions-spin", 500), ("5i-millions-hope", 2200)] {
        save(&app, name, now + Duration::from_millis(ms));
    }
    run(&mut app, &mut till, &mut now, 7_600);
    save(&app, "5j-millions-wheel", now);
    app.press(A, &mut till, now);
    run(&mut app, &mut till, &mut now, 2_000);
    save(&app, "5j-millions-wheel-turns", now);
    run(&mut app, &mut till, &mut now, 5_600);
    save(&app, "5j-millions-wheel-stands", now);
    run(&mut app, &mut till, &mut now, 2_600);
    save(&app, "5k-millions-jackpot-counts", now);
    run(&mut app, &mut till, &mut now, 3_600);
    save(&app, "5k-millions-jackpot", now);
    app.press(A, &mut till, now);
    let best = (0..200_000u64).map(|k| crate::pot::spin(&mut Rng::from_seed(k))).find(|s| crate::pot::wins(*s).len() == 2 && crate::pot::total(*s) >= 100).unwrap();
    app.turn_to(best, 1, &mut till, now);
    run(&mut app, &mut till, &mut now, 6_000);
    save(&app, "5l-millions-won", now);
    (app.money.pots[0][0], till.m.pots[0][0]) = (347_218, 347_218);
    app.pot.leave();
    app.page = Page::Roulette;
    app.layout.clear();
    for (s, on) in [(17, 100), (37, 100), (42, 500), (0, 5_000), (30, 10_000)] {
        app.layout.spots[s] = on;
    }
    save(&app, "5c-roulette", now);
    app.layout.clear();
    (app.layout.spots[17], app.layout.spots[43]) = (100, 500);
    (till.m.chips, app.money.chips) = (12_500, 12_500);
    app.turn(&mut till, now);
    for (name, ms) in [("5d-ball", 1500), ("5e-drop", 4600)] {
        save(&app, name, now + Duration::from_millis(ms));
    }
    app.end_turn();
    app.layout.ended = Some((17, 4_600));
    save(&app, "5f-landed", now);
    app.bet = 3;
    app.page = Page::Sports;
    app.money.day = 12;
    app.press(DOWN, &mut till, now);
    app.press(DOWN, &mut till, now);
    app.press(A, &mut till, now);
    app.press(DOWN, &mut till, now);
    app.press(DOWN, &mut till, now);
    app.press(A, &mut till, now);
    app.press(A, &mut till, now);
    app.press(DOWN, &mut till, now);
    app.press(DOWN, &mut till, now);
    save(&app, "5g-sports", now + Duration::from_millis(7000));
    app.end_games();
    app.bet = 2;
    app.page = Page::Blackjack;
    (till.m.chips, app.money.chips) = (12_500, 12_500);
    app.bet = 3;
    save(&app, "6-bet", now);
    app.press(UP, &mut till, now);
    app.press(DOWN, &mut till, now);
    app.press(DOWN, &mut till, now);
    save(&app, "6-bet-sides", now);
    // Eight, three against a king; doubled with a ten, he draws to 17.
    let mut hand = |name: &str, cards: &[Card], acts: &[Act], at: &[u64]| {
        app.table = Table::stacked(cards);
        app.press(A, &mut till, now);
        for (k, act) in acts.iter().enumerate() {
            run(&mut app, &mut till, &mut now, 3_000);
            assert!(!app.table.over);
            app.choice = app.acts().iter().position(|a| a == act).unwrap();
            if k + 1 == acts.len() {
                save(&app, &format!("7-{name}-turn"), now);
            }
            app.press(A, &mut till, now);
        }
        let mut gone = 0;
        for ms in at {
            run(&mut app, &mut till, &mut now, ms - gone);
            gone = *ms;
            save(&app, &format!("7-{name}-{ms}"), now);
        }
        run(&mut app, &mut till, &mut now, 9_000);
        save(&app, &format!("7-{name}-over"), now);
        assert!(app.table.over && app.queue.is_empty() && app.hidden == 0);
        assert_eq!(app.money.chips, till.m.chips);
    };
    hand("double", &[7, 25, 41, 6, 48], &[Act::Double], &[120, 440, 1_200]);
    hand("blackjack", &[0, 35, 25, 20], &[], &[160, 480, 1_000, 2_800]);
    hand("sides", &[20, 7, 46, 9, 3], &[Act::Stand], &[]);
    hand("suited", &[17, 18, 19, 9, 1, 2, 27], &[Act::Hit, Act::Hit, Act::Hit, Act::Stand], &[]);
    hand("bust", &[9, 8, 22, 9, 12], &[Act::Hit], &[]);
    hand("push", &[9, 10, 22, 23], &[Act::Stand], &[]);
    hand("dealer", &[9, 8, 6, 23], &[Act::Stand], &[]);
    hand("split", &[7, 25, 20, 5, 9, 2, 9, 30], &[Act::Split, Act::Stand, Act::Double], &[200]);
    hand("ace", &[0, 25, 18, 5], &[Act::Stand], &[]);
    hand("four", &[7, 25, 20, 5, 33, 46, 1, 2, 3, 4], &[Act::Split, Act::Split, Act::Stand, Act::Split, Act::Hit, Act::Stand, Act::Stand], &[]);
    now += Duration::from_secs(1);
    app.step(now);
    app.said = None;
    app.money.bet = 142_500;
    (app.page, app.at) = (Page::Lobby, ROOM);
    save(&app, "a-lobby-locked", now);
    (app.money.bet, till.m.bet) = (300_000, 300_000);
    app.enter(1);
    app.at = 0;
    save(&app, "b-lobby-vip", now);
    app.page = Page::Millions;
    app.money.pots[1] = [13_888_720, 3_338_000, 876_000];
    save(&app, "c-millions-vip-small", now);
    app.pot.bet = 3;
    (app.money.chips, till.m.chips) = (12_345_600, 12_345_600);
    save(&app, "c-millions-vip", now);
    app.press(DOWN, &mut till, now);
    save(&app, "d-millions-vip-pays", now);
    app.press(DOWN, &mut till, now);
    app.turn_to(coin_stops([true, true, false, false, true]), 0, &mut till, now);
    run(&mut app, &mut till, &mut now, 25_000);
    save(&app, "e-millions-vip-jackpot", now);
    app.pot.leave();
    app.page = Page::Slots;
    app.bet = 3;
    save(&app, "c-slots-vip", now);
    app.table = Table::new();
    app.clear_table();
    app.table.deal(50_000, [0; 2], &mut Rng::from_seed(2));
    app.queue.append(&mut app.table.events);
    app.settled = false;
    while !app.queue.is_empty() {
        app.show_next(now);
    }
    now += Duration::from_secs(1);
    app.page = Page::Blackjack;
    save(&app, "d-blackjack-vip", now);
    app.enter(0);
    (app.page, app.at) = (Page::Lobby, HORSES);
    save(&app, "e-lobby-races", now);
    app.page = Page::Races;
    app.press(DOWN, &mut till, now);
    save(&app, "f-field", now);
    app.press(A, &mut till, now);
    for (name, ms) in [("g-post", 200), ("h-off", 2100), ("i-race", 7000), ("j-stretch", 12_700), ("k-line", 13_700)] {
        save(&app, name, now + Duration::from_millis(ms));
    }
    app.press(A, &mut till, now);
    save(&app, "l-result", now);
}
