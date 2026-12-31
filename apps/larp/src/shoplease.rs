//! Homes he can rent: Bayside Apartment, the Pegassi Penthouse and the suite in
//! the Y Hotel (their pages under Homes). The suite is only for rent (the owner,
//! 2026-12-28): the button of its own page rents it, and its price is a game
//! day's, paid as the day begins, with no deposit.
//!
//! The penthouse is bought as any home, by the title's own deed (its three
//! garage bays come with that); here it is only rented, and given back. Rent
//! is that of the dearest condo let in Miami-Dade in 2024, and its price that
//! of a real tower penthouse with room for eleven cars.
//!
//! Bayside is his by this state, kept with the save (tag `lease`), and paid for
//! from his bank (shopbank.rs), where its sale and the deposit go too.
//!
//! The price is that of a one-bedroom condo in Edgewater, Miami, in 2026
//! (pandamart.ini `bayside_apartment`); a month's rent follows from it, and is
//! paid by the title's day, a thirtieth each. Three days without it and the
//! lease ends, the deposit kept. Nothing changes hands while he is in or near
//! the apartment: its door locks with it.

use crate::modaddr::Addr;
use crate::shopentry::{BAYSIDE, HOTEL, PENTHOUSE};
use crate::shopmoney::money;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const ROWS: u32 = 0x4c45_5300;
/// What a row does; the row is this, its place's number and ROWS.
const RENT: u32 = 1;
const LEAVE: u32 = 2;
const SELL: u32 = 3;
const AHEAD: u32 = 4;

struct Place {
    key: u32,
    name: &'static str,
    price: crate::shopconfig::K,
    /// A month's rent, in hundredths of a percent of the price (10_000: the
    /// price is a day's rent, with no deposit, and it is not for sale).
    share: i64,
    /// In the save, before the rest of its line.
    tag: &'static str,
    /// In the bank's list.
    rent: &'static str,
    deposit: &'static str,
}

const PLACES: [Place; 3] = [
    Place { key: BAYSIDE, name: "Bayside Apartment", price: crate::shopconfig::K::HOME_BAYSIDE_APARTMENT, share: 58, tag: "", rent: "Bayside rent", deposit: "Bayside deposit" },
    Place { key: PENTHOUSE, name: "Pegassi Penthouse", price: crate::shopconfig::K::HOME_PEGASSI_PENTHOUSE, share: 54, tag: "pegassi", rent: "Penthouse rent", deposit: "Penthouse deposit" },
    Place { key: HOTEL, name: "Y Hotel", price: crate::shopconfig::K::RENT_Y_HOTEL, share: ONLY_RENT, tag: "hotel", rent: "Y Hotel rent", deposit: "Y Hotel deposit" },
];
const TOWER: usize = 1;
const ONLY_RENT: i64 = 10_000;

fn row(place: usize, what: u32) -> u32 {
    ROWS | (place as u32) << 4 | what
}

/// The place and what is to be done, by the key pressed (the page of Bayside or
/// the hotel itself: 0, it is bought or, the hotel, rented).
fn meant(key: u32) -> Option<(usize, u32)> {
    if is_page(key) {
        return PLACES.iter().position(|p| p.key == key).map(|i| (i, if PLACES[i].share == ONLY_RENT { RENT } else { 0 }));
    }
    let place = (key >> 4 & 0xf) as usize;
    (is_ours(key) && place < PLACES.len()).then_some((place, key & 0xf))
}
/// A home whose own page is a button of ours (the penthouse's is the shop's).
pub(crate) fn is_page(key: u32) -> bool {
    matches!(key, BAYSIDE | HOTEL)
}

/// Days paid at a press ahead of time, and the most of them.
const WEEK: i64 = 7;
const MOST_AHEAD: i64 = 28;
const DAY: i64 = 86_400;
const MONTH: i64 = 30;
/// Days owed that end the lease.
const PATIENCE: i64 = 3;
/// A clock that jumped costs this many days at most.
const MOST_DAYS: i64 = 30;
const SURE_FOR: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Hold {
    #[default]
    Not,
    /// The last day paid or owed (later than today: paid ahead), the deposit,
    /// what is owed.
    Rented { day: i64, deposit: i64, owed: i64 },
    Bought { paid: i64 },
}

#[derive(Clone, Copy)]
struct State {
    hold: Hold,
    /// The title's day, once read.
    today: i64,
    /// A sale or leaving asked once: it takes a second press.
    sure: Option<(u32, Instant)>,
}

static STATE: Mutex<[State; 3]> = Mutex::new([State { hold: Hold::Not, today: 0, sure: None }; 3]);
static AWAY: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
/// The penthouse is his by the title's deed; it is to be taken back.
static DEED: AtomicBool = AtomicBool::new(false);
static GIVES_UP: AtomicBool = AtomicBool::new(false);

fn state() -> std::sync::MutexGuard<'static, [State; 3]> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn price(p: &Place) -> i64 {
    i64::from(crate::shopconfig::money(p.price))
}

/// A month's rent at a price, to the next $50. The penthouse's is nothing with
/// `pegassi_free_rent` on; such a lease has no deposit, so its days cost nothing.
fn month(p: &Place, price: i64) -> i64 {
    month_at(p, price, crate::shopconfig::int(crate::shopconfig::K::PEGASSI_FREE_RENT) == 1)
}

fn month_at(p: &Place, price: i64, free: bool) -> i64 {
    if free && p.key == PENTHOUSE {
        return 0;
    }
    (price * p.share / 10_000 + 25) / 50 * 50
}

/// A day's rent.
fn a_day(p: &Place, price: i64, deposit: i64) -> i64 {
    if p.share == ONLY_RENT { price } else { deposit / MONTH }
}

/// What he pays to buy at a price (less while homes are at the test price).
fn asked(price: i64) -> i64 {
    u32::try_from(price).map_or(price, |p| i64::from(crate::shop::home_asked(p)))
}

/// What his home is worth: never more than he paid, so one had cheaply is not
/// sold at the full price. (An old save may not know what he paid: 0.)
fn worth(price: i64, paid: i64) -> i64 {
    if paid > 0 { price.min(paid) } else { price }
}

/// What a sale brings: 5 % goes to the agent.
fn sale(price: i64) -> i64 {
    price - price / 20
}

pub(crate) fn lives(key: u32) -> bool {
    PLACES.iter().position(|p| p.key == key).is_some_and(|i| state()[i].hold != Hold::Not)
}

/// Another mod (The World Is Yours) lends a renter the penthouse's deed, so the
/// title opens its own lift for him; this mark of its own is on meanwhile.
const LENT: u32 = crate::shop::joaat(b"TheWorldIsYoursTowerLent");
const HAS_TAG: Addr = Addr(0x3cc_f7c0);
const MARK_OFF: Addr = Addr(0x3cc_f6a0);

/// The other mod asked for the deed to lend. (Its own way, the story's award, made the
/// game put him before Jason's house: the owner, 2026-12-30.)
static WANTS_DEED: AtomicBool = AtomicBool::new(false);

/// From the other mod: the penthouse's deed, to be lent to him. It comes on the next
/// tick, the way a bought one does, if he rents it and has none.
pub(crate) fn lend_deed() -> bool {
    let rents = lives(PENTHOUSE);
    WANTS_DEED.store(rents, Ordering::Release);
    rents
}

/// # Safety
/// On the script thread.
unsafe fn lent(image: usize) -> bool {
    // SAFETY: by contract.
    image + HAS_TAG != 0 && unsafe { crate::shop::call(image + HAS_TAG, &[u64::from(LENT)]) }[0] & 0xff != 0
}

/// Of `count` deeds of `key` among his things, those he bought.
///
/// # Safety
/// As `lent`.
pub(crate) unsafe fn bought(image: usize, key: u32, count: i64) -> i64 {
    // SAFETY: by contract.
    if key == PENTHOUSE && count > 0 { his_own(count, unsafe { lent(image) }) }
    // (The condo is sold as the hotel's property: not the one we gave with the suite.)
    else if key == crate::shopentry::VICE_SEVEN_CONDO { his_own(count, crate::shopestate::hotel::gave()) }
    else { count }
}

fn his_own(count: i64, lent: bool) -> i64 {
    count - i64::from(lent && count > 0)
}

/// He has paid for the penthouse: a deed lent to him is his from now on.
/// Whether there was one.
///
/// # Safety
/// As `lent`.
pub(crate) unsafe fn no_longer_lent(image: usize) -> bool {
    // SAFETY: by contract.
    unsafe {
        if !lent(image) || image + MARK_OFF == 0 {
            return false;
        }
        crate::shop::call(image + MARK_OFF, &[u64::from(LENT)]);
        let done = !lent(image);
        tracing::info!("lease: the penthouse's lent deed is his now: {done}");
        done
    }
}

/// Once: he gave the penthouse's deed back (shopentry.rs takes it).
pub(crate) fn gives_up() -> bool {
    GIVES_UP.swap(false, Ordering::AcqRel)
}

pub(crate) fn is_ours(key: u32) -> bool {
    key & !0xff == ROWS
}

pub(crate) fn rows() -> Vec<menu::Entry> {
    PLACES.iter().enumerate().filter(|(_, p)| crate::shopentry::in_settings(p.key)).flat_map(|(i, p)| {
        [(RENT, "rent"), (LEAVE, "move out"), (SELL, "sell"), (AHEAD, "pay rent early")].map(|(what, name)| menu::Entry { key: row(i, what), name: format!("{}: {name}", p.name) })
    }).collect()
}

/// The home whose page a row is a button of, and its text.
pub(crate) fn detail(key: u32) -> Option<(u32, String, String)> {
    let p = &PLACES[meant(key).filter(|_| is_ours(key))?.0];
    Some((p.key, p.name.to_owned(), "Paid from your Bank of Hialeah account.".to_owned()))
}

fn offered(key: u32) -> bool {
    crate::shopentry::in_settings(key) && !crate::shopentry::story::shut(key)
}

/// The penthouse's lease ends where the tower isn't in this mod any more
/// (shopstory.rs): deposit and days ahead back, no rent for the days since.
pub(crate) fn tower_gone() {
    let s = &mut state()[TOWER];
    let Hold::Rented { day, .. } = s.hold else { return };
    if s.today == 0 {
        return;
    }
    let returned = back(&PLACES[TOWER], s.hold, price(&PLACES[TOWER]), day.min(s.today));
    tracing::info!("lease: the penthouse isn't let without The World Is Yours: {} back", money(returned));
    crate::shopbank::put(returned, "Deposit back");
    s.hold = Hold::Not;
    menu::status(format!("The Pegassi Penthouse is only for rent with the mod The World Is Yours. {} is back in your bank.", money(returned)));
}

/// The homes' pages and their buttons, and the rows to hide.
pub(crate) fn live() -> (Vec<(u32, menu::Live)>, Vec<u32>) {
    let (mut all, mut hidden) = (Vec::new(), Vec::new());
    let states = *state();
    for (i, (p, s)) in PLACES.iter().zip(&states).enumerate() {
        let (page, shown) = if offered(p.key) { shows(i, p, s, crate::shopbank::balance(), i == TOWER && DEED.load(Ordering::Relaxed)) } else { (None, Vec::new()) };
        hidden.extend([RENT, LEAVE, SELL, AHEAD].into_iter().filter(|w| !shown.iter().any(|x| x.0 == *w)).map(|w| row(i, w)));
        all.extend(page.map(|l| (p.key, l)));
        all.extend(shown.into_iter().map(|(w, l)| (row(i, w), l)));
    }
    (all, hidden)
}

/// The penthouse's page is the shop's own; these are its words here.
pub(crate) fn dress(live: &mut Vec<(u32, menu::Live)>) {
    let s = state()[TOWER];
    if !offered(PENTHOUSE) || DEED.load(Ordering::Relaxed) {
        return;
    }
    let p = &PLACES[TOWER];
    let mut lines = match s.hold {
        Hold::Rented { day, deposit, owed } => rented(p, &s, day, deposit, owed),
        _ => {
            let rent = month(p, price(p));
            vec![format!("Rent: {} a month.", money(rent)), format!("Deposit to rent: {}.", money(rent))]
        }
    };
    lines.push(format!("In your bank: {}.", money(crate::shopbank::balance())));
    let at = live.iter().position(|l| l.0 == PENTHOUSE).unwrap_or_else(|| {
        live.push((PENTHOUSE, menu::Live::default()));
        live.len() - 1
    });
    if s.hold != Hold::Not {
        live[at].1.tag = Some("Rented".into());
    }
    live[at].1.lines.splice(0..0, lines);
}

fn rented(p: &Place, s: &State, day: i64, deposit: i64, owed: i64) -> Vec<String> {
    let ahead = (day - s.today).max(0);
    let mut lines = vec![format!("Rent each day: {}.", money(a_day(p, price(p), deposit)))];
    if deposit > 0 {
        lines.push(format!("Your deposit: {}.", money(deposit)));
    }
    if owed > 0 {
        lines.insert(0, format!("Rent you owe: {}.", money(owed)));
    } else if ahead > 0 && s.today > 0 {
        lines.insert(0, format!("Paid ahead: {ahead} {}.", if ahead == 1 { "day" } else { "days" }));
    }
    lines
}

/// One place: its page (not the penthouse's) and the buttons shown on it.
fn shows(i: usize, p: &Place, s: &State, bank: i64, deed: bool) -> (Option<menu::Live>, Vec<(u32, menu::Live)>) {
    let price = price(p);
    let sure = |what| s.sure.is_some_and(|x| x.0 == row(i, what) && x.1.elapsed() < SURE_FOR);
    let button = |text: String| menu::Live { button: Some(text), price: Some("No charge".into()), ..Default::default() };
    let in_bank = format!("In your bank: {}.", money(bank));
    let own = |page| (i != TOWER).then_some(page);
    match s.hold {
        Hold::Not if deed => {
            let text = if sure(LEAVE) { "Press again to give it back" } else { "Give it back" };
            (None, vec![(LEAVE, button(text.into()))])
        }
        Hold::Not if p.share == ONLY_RENT => {
            let rent = money(price);
            let page = menu::Live {
                button: Some(format!("Rent for {rent} a day")),
                price: Some(rent.clone()),
                lines: vec![format!("Rent each day: {rent}."), in_bank],
                ..Default::default()
            };
            (own(page), Vec::new())
        }
        Hold::Not => {
            let rent = month(p, price);
            let page = menu::Live {
                button: Some(format!("Buy for {}", money(asked(price)))),
                price: Some(money(asked(price))),
                lines: vec![format!("Rent: {} a month.", money(rent)), format!("Deposit to rent: {}.", money(rent)), in_bank],
                ..Default::default()
            };
            (own(page), vec![(RENT, button(if rent == 0 { "Rent for free".into() } else { format!("Rent for {} a month", money(rent)) }))])
        }
        Hold::Rented { day, deposit, owed } => {
            let ahead = (day - s.today).max(0);
            let mut lines = rented(p, s, day, deposit, owed);
            lines.push(in_bank);
            let only = p.share == ONLY_RENT;
            let page = menu::Live { tag: Some("Rented".into()), button: Some(if only { "Rented".into() } else { format!("Buy it for {}", money(asked(price))) }), price: Some("Rented".into()), disabled: only, lines, ..Default::default() };
            let leave = if sure(LEAVE) { "Press again to move out".into() } else { "Move out".into() };
            let pay = if !only && deposit == 0 {
                menu::Live { button: Some("No rent to pay".into()), disabled: true, ..Default::default() }
            } else if ahead + WEEK > MOST_AHEAD {
                menu::Live { button: Some("Rent paid ahead".into()), tag: Some(format!("{ahead} days")), disabled: true, ..Default::default() }
            } else {
                button(format!("Pay {WEEK} days early for {}", money(a_day(p, price, deposit) * WEEK)))
            };
            (own(page), vec![(AHEAD, pay), (LEAVE, button(leave))])
        }
        Hold::Bought { paid } => {
            let price = worth(price, paid);
            let page = menu::Live {
                tag: Some("Owned".into()), button: Some("Owned".into()), price: Some("Owned".into()), disabled: true,
                lines: vec![format!("You paid: {}.", money(paid)), format!("Agent's fee if sold: {}.", money(price / 20)), in_bank],
                ..Default::default()
            };
            let sell = format!("{} for {}", if sure(SELL) { "Press again to sell" } else { "Sell" }, money(sale(price)));
            (own(page), vec![(SELL, button(sell))])
        }
    }
}

/// What comes back to him as he goes: the deposit and the days paid ahead,
/// less what he owes.
fn back(p: &Place, hold: Hold, price: i64, today: i64) -> i64 {
    match hold {
        Hold::Rented { day, deposit, owed } => (deposit + (day - today).max(0) * a_day(p, price, deposit) - owed).max(0),
        _ => 0,
    }
}

/// What a press does: money to the bank (less than 0: from it) under a name,
/// how it is held then, and the line for him.
fn press(p: &Place, what: u32, hold: Hold, price: i64, today: i64) -> Option<(Vec<(i64, &'static str)>, Hold, String)> {
    let (rent, name) = (month(p, price), p.name);
    let returned = back(p, hold, price, today);
    Some(match (what, hold) {
        (0, Hold::Not | Hold::Rented { .. }) => {
            let price = asked(price);
            let mut pay = vec![(-price, name)];
            if returned > 0 {
                pay.push((returned, "Deposit back"));
            }
            (pay, Hold::Bought { paid: price }, format!("{name} is yours, for {}.", money(price)))
        }
        (RENT, Hold::Not) if p.share == ONLY_RENT => (vec![(-price, p.rent)], Hold::Rented { day: today, deposit: 0, owed: 0 }, format!("You are renting {name}. {} a day comes out of your bank.", money(price))),
        (RENT, Hold::Not) if rent == 0 => (Vec::new(), Hold::Rented { day: today, deposit: 0, owed: 0 }, format!("You are renting {name} for free.")),
        (RENT, Hold::Not) => (vec![(-rent, p.deposit)], Hold::Rented { day: today, deposit: rent, owed: 0 }, format!("You are renting {name}. {} a day comes out of your bank.", money(rent / MONTH))),
        (AHEAD, Hold::Rented { day, deposit, owed }) => {
            let paid = day.max(today) + WEEK;
            if paid - today > MOST_AHEAD {
                return None;
            }
            let cost = a_day(p, price, deposit) * WEEK + owed;
            (vec![(-cost, p.rent)], Hold::Rented { day: paid, deposit, owed: 0 }, format!("Rent paid. You are {} days ahead at {name}.", paid - today))
        }
        (LEAVE, Hold::Rented { .. }) if returned == 0 => (Vec::new(), Hold::Not, format!("You moved out of {name}.")),
        (LEAVE, Hold::Rented { deposit: 0, .. }) => (vec![(returned, "Rent back")], Hold::Not, format!("You moved out of {name}. {} is back in your bank.", money(returned))),
        (LEAVE, Hold::Rented { .. }) => (vec![(returned, "Deposit back")], Hold::Not, format!("You moved out of {name}. {} is back in your bank.", money(returned))),
        (SELL, Hold::Bought { paid }) => {
            let got = sale(worth(price, paid));
            (vec![(got, "Sold: Bayside Apartment")], Hold::Not, format!("{name} sold. {} is in your bank.", money(got)))
        }
        _ => return None,
    })
}

/// A button of the pages, on the script thread.
pub(crate) fn ask(key: u32) {
    let Some((i, what)) = meant(key) else { return };
    let p = &PLACES[i];
    if p.key == HOTEL && !offered(HOTEL) {
        menu::status("The Y Hotel isn't for rent yet.");
        return;
    }
    if !crate::modsave::ready() {
        menu::status("Wait for your save to load.");
        return;
    }
    let mut all = state();
    let s = &mut all[i];
    if s.today == 0 {
        menu::status("Try again in a moment.");
        return;
    }
    let deed = i == TOWER && DEED.load(Ordering::Relaxed);
    if deed && what != LEAVE {
        menu::status("You already own it.");
        return;
    }
    let next = if deed { None } else { press(p, what, s.hold, price(p), s.today) };
    if next.is_none() && !deed {
        return;
    }
    if matches!(what, LEAVE | SELL) {
        if !AWAY[i].load(Ordering::Relaxed) {
            menu::status("Leave the place first. The door locks behind you.");
            return;
        }
        if !s.sure.take().is_some_and(|x| x.0 == key && x.1.elapsed() < SURE_FOR) {
            s.sure = Some((key, Instant::now()));
            menu::status(if deed { "You get nothing back for it. Press it once more to be sure." } else { "Are you sure? Press it once more." });
            return;
        }
    }
    s.sure = None;
    let Some((pay, hold, line)) = next else {
        GIVES_UP.store(true, Ordering::Release);
        return;
    };
    let cost: i64 = -pay.iter().map(|p| p.0).filter(|n| *n < 0).sum::<i64>();
    let short = cost - crate::shopbank::balance();
    if short > 0 {
        menu::status(format!("You need {} more in the Bank of Hialeah. Deposit it there first.", money(short)));
        return;
    }
    for (amount, what) in pay {
        if amount < 0 { crate::shopbank::charge(-amount, what); } else { crate::shopbank::put(amount, what); }
    }
    tracing::info!("lease: {} {:?} -> {hold:?}", p.name, s.hold);
    s.hold = hold;
    menu::status(line);
}

/// The days since the last look: how much is to be paid now, all of it owed
/// until it is.
fn days(p: &Place, hold: &mut Hold, price: i64, today: i64) -> i64 {
    let Hold::Rented { day, deposit, owed } = hold else { return 0 };
    if today > *day {
        *owed += (today - *day).min(MOST_DAYS) * a_day(p, price, *deposit);
        *day = today;
    }
    *owed
}

/// # Safety
/// On the script thread, now and then; `away` whether he is well clear of
/// each place, `deed` whether the penthouse is bought.
pub(crate) unsafe fn tick(image: usize, away: [bool; 3], deed: bool) {
    AWAY.iter().zip(away).for_each(|(a, v)| a.store(v, Ordering::Relaxed));
    if !crate::modsave::ready() {
        return;
    }
    DEED.store(deed, Ordering::Relaxed);
    // SAFETY: by contract.
    let clock = unsafe { crate::shopclock::epoch(image) };
    if clock <= 0 {
        return;
    }
    // (Only under the other mod's mark: without it the deed would pass for bought.)
    // SAFETY: by contract.
    if WANTS_DEED.swap(false, Ordering::AcqRel) && lives(PENTHOUSE) && !deed && unsafe { lent(image) } {
        // SAFETY: by contract.
        let asked = unsafe { crate::shop::deed_for_nothing(image, PENTHOUSE) };
        tracing::info!("lease: the penthouse's deed to lend him asked for: {asked}");
    }
    let today = clock.div_euclid(DAY);
    for (i, s) in state().iter_mut().enumerate() {
        // Bought while he rented it: the deposit comes back.
        if i == TOWER && deed && s.hold != Hold::Not {
            let returned = back(&PLACES[i], s.hold, price(&PLACES[i]), today);
            tracing::info!("lease: the penthouse is bought, {} back", money(returned));
            crate::shopbank::put(returned, "Deposit back");
            s.hold = Hold::Not;
        }
        if i == TOWER && !crate::shopentry::story::tower_here() {
            s.today = today;
            continue;
        }
        day(&PLACES[i], s, today, away[i]);
    }
}

fn day(p: &Place, s: &mut State, today: i64, away: bool) {
    let new_day = s.today != today;
    s.today = today;
    let due = days(p, &mut s.hold, price(p), today);
    let Hold::Rented { deposit, owed, .. } = &mut s.hold else { return };
    if due == 0 {
        return;
    }
    let paid = due.min(crate::shopbank::balance());
    if paid > 0 {
        crate::shopbank::charge(paid, p.rent);
        *owed -= paid;
        tracing::info!("lease: {}: {} rent paid, {} owed", p.name, money(paid), money(*owed));
    }
    let (left, day_rent) = (*owed, a_day(p, price(p), *deposit));
    if left > 0 && left > day_rent * PATIENCE && away {
        s.hold = Hold::Not;
        tracing::info!("lease: {} ended, {} owed", p.name, money(left));
        menu::status(if p.share == ONLY_RENT { format!("You lost your room at the {}. The rent was not paid.", p.name) }
            else { format!("You were evicted from {}. The rent was not paid, so the landlord kept your deposit.", p.name) });
    } else if left > 0 && new_day {
        menu::status(format!("Rent is late at {}. You owe {}. Put money in the Bank of Hialeah.", p.name, money(left)));
    }
}

pub(crate) fn save_lines() -> Vec<String> {
    PLACES.iter().zip(state().iter()).filter_map(|(p, s)| {
        let line = match s.hold {
            Hold::Not => return None,
            Hold::Rented { day, deposit, owed } => format!("rent day {day} deposit {deposit} owed {owed}"),
            Hold::Bought { paid } => format!("own paid {paid}"),
        };
        Some(if p.tag.is_empty() { format!("lease {line}") } else { format!("lease {} {line}", p.tag) })
    }).collect()
}

pub(crate) fn restore(lines: &[String]) {
    let mut holds = [Hold::Not; 3];
    for w in crate::modsave::tagged(lines, "lease") {
        let i = PLACES.iter().position(|p| w.first() == Some(&p.tag)).unwrap_or(0);
        let w = &w[usize::from(i > 0)..];
        let w = w.to_vec();
        let n = |name| crate::modsave::field::<i64>(&w, name).map(|v| v.max(0));
        match w.first().copied() {
            Some("rent") => if let (Some(day), Some(deposit)) = (n("day"), n("deposit")) {
                holds[i] = Hold::Rented { day, deposit, owed: n("owed").unwrap_or(0) };
            },
            // (The penthouse is owned by its deed alone, the hotel never.)
            Some("own") if i == 0 => holds[i] = Hold::Bought { paid: n("paid").unwrap_or(0) },
            _ => {}
        }
    }
    for (s, hold) in state().iter_mut().zip(holds) {
        *s = State { hold, today: 0, sure: None };
    }
    DEED.store(false, Ordering::Relaxed);
    WANTS_DEED.store(false, Ordering::Release);
    GIVES_UP.store(false, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: &Place = &PLACES[0];

    #[test]
    fn it_is_rented_bought_and_sold_through_the_bank() {
        let p = 465_000;
        assert_eq!((month(B, p), month(B, p) / MONTH, sale(p)), (2_700, 90, 441_750));
        let (pay, rented, _) = press(B, RENT, Hold::Not, p, 100).unwrap();
        assert_eq!((pay, rented), (vec![(-2_700, "Bayside deposit")], Hold::Rented { day: 100, deposit: 2_700, owed: 0 }));
        // Bought while he rents it: the deposit comes back, less what he owes.
        let late = Hold::Rented { day: 100, deposit: 2_700, owed: 200 };
        let (pay, own, _) = press(B, 0, late, p, 101).unwrap();
        assert_eq!((pay, own), (vec![(-p, "Bayside Apartment"), (2_500, "Deposit back")], Hold::Bought { paid: p }));
        assert_eq!(press(B, SELL, own, p, 101).unwrap().0, [(441_750, "Sold: Bayside Apartment")]);
        assert_eq!(press(B, LEAVE, late, p, 101).unwrap().1, Hold::Not);
        // A week early, up to four; what is left of it comes back.
        let mut h = rented;
        for n in 1..=4 {
            let (pay, next, _) = press(B, AHEAD, h, p, 100).unwrap();
            assert_eq!((pay, next), (vec![(-630, "Bayside rent")], Hold::Rented { day: 100 + 7 * n, deposit: 2_700, owed: 0 }));
            h = next;
        }
        assert!(press(B, AHEAD, h, p, 100).is_none());
        assert_eq!((days(B, &mut h, 465_000, 128), days(B, &mut h, 465_000, 129)), (0, 90));
        let early = Hold::Rented { day: 107, deposit: 2_700, owed: 0 };
        assert_eq!(press(B, LEAVE, early, p, 102).unwrap().0, [(2_700 + 450, "Deposit back")]);
        assert_eq!(press(B, AHEAD, late, p, 101).unwrap().0, [(-830, "Bayside rent")]);
        for (key, hold) in [(AHEAD, own), (AHEAD, Hold::Not), (SELL, Hold::Not), (SELL, rented), (LEAVE, Hold::Not), (LEAVE, own), (RENT, own), (RENT, rented), (0, own)] {
            assert!(press(B, key, hold, p, 1).is_none(), "{key:x} {hold:?}");
        }
    }

    #[test]
    fn the_hotel_is_only_for_rent() {
        let (i, p) = PLACES.iter().enumerate().find(|(_, p)| p.key == HOTEL).unwrap();
        assert_eq!((meant(HOTEL), meant(row(i, LEAVE))), (Some((i, RENT)), Some((i, LEAVE))));
        assert_eq!(detail(row(i, AHEAD)).unwrap().0, HOTEL);
        // By the day, the first one now, no deposit.
        let (pay, mut hold, _) = press(p, RENT, Hold::Not, 500, 50).unwrap();
        assert_eq!((pay, hold), (vec![(-500, "Y Hotel rent")], Hold::Rented { day: 50, deposit: 0, owed: 0 }));
        assert_eq!((days(p, &mut hold.clone(), 500, 50), days(p, &mut hold.clone(), 500, 52)), (0, 1_000));
        assert_eq!(press(p, LEAVE, hold, 500, 50).unwrap().0, []);
        let (pay, ahead, _) = press(p, AHEAD, hold, 500, 50).unwrap();
        assert_eq!((pay, press(p, LEAVE, ahead, 500, 52).unwrap().0), (vec![(-3_500, "Y Hotel rent")], vec![(2_500, "Rent back")]));
        assert_eq!(days(p, &mut ahead.clone(), 500, 57), 0);
        // Rented on dev243, which took a deposit: it comes back.
        assert_eq!(press(p, LEAVE, Hold::Rented { day: 50, deposit: 7_200, owed: 0 }, 500, 50).unwrap().0, [(7_200, "Deposit back")]);
        // Its page's button again: nothing.
        assert!(press(p, RENT, hold, 500, 50).is_none());
        let s = |hold| State { hold, today: 50, sure: None };
        let shown = |hold| { let (page, rows) = shows(i, p, &s(hold), 0, false); (page.unwrap(), rows.iter().map(|x| x.0).collect::<Vec<_>>()) };
        let (page, rows) = shown(Hold::Not);
        assert_eq!((page.button.as_deref(), page.disabled, rows), (Some("Rent for $3,000 a day"), false, vec![]));
        let (page, rows) = shown(hold);
        assert_eq!((page.button.as_deref(), page.disabled, rows), (Some("Rented"), true, vec![AHEAD, LEAVE]));
        assert!(!page.lines.iter().any(|l| l.contains("deposit")));
        days(p, &mut hold, 500, 51);
        let line = "lease hotel rent day 51 deposit 0 owed 500";
        restore(&[line.to_owned()]);
        assert!(lives(HOTEL) && !lives(BAYSIDE) && !lives(PENTHOUSE));
        assert_eq!(save_lines(), [line]);
        restore(&["lease hotel own paid 1".to_owned()]);
        assert!(!lives(HOTEL));
        restore(&[]);
    }

    #[test]
    fn rent_is_owed_once_for_each_day() {
        let mut h = Hold::Rented { day: 100, deposit: 2_700, owed: 0 };
        assert_eq!((days(B, &mut h, 465_000, 100), days(B, &mut h, 465_000, 101), days(B, &mut h, 465_000, 101)), (0, 90, 90));
        assert_eq!(days(B, &mut h, 465_000, 103), 270);
        // The clock jumped a year: a month at most. Back: nothing.
        assert_eq!(days(B, &mut h, 465_000, 500), 270 + 2_700);
        assert_eq!(days(B, &mut h, 465_000, 400), 2_970);
        assert_eq!(days(B, &mut Hold::Bought { paid: 1 }, 465_000, 9), 0);
    }

    #[test]
    fn it_is_kept_with_the_save() {
        for line in ["lease rent day 18145 deposit 2700 owed 90", "lease own paid 465000"] {
            restore(&[line.to_owned()]);
            assert!(lives(BAYSIDE));
            assert_eq!(save_lines(), [line]);
        }
        restore(&[]);
        assert!(!lives(BAYSIDE) && save_lines().is_empty());
    }

    #[test]
    fn the_penthouse_is_rented_beside_the_apartment() {
        let p = &PLACES[TOWER];
        assert_eq!((month(p, 25_000_000), month(p, 25_000_000) / MONTH), (135_000, 4_500));
        assert_eq!((meant(row(TOWER, RENT)), meant(row(0, SELL)), meant(BAYSIDE), meant(PENTHOUSE)), (Some((TOWER, RENT)), Some((0, SELL)), Some((0, 0)), None));
        assert_eq!(detail(row(TOWER, AHEAD)).unwrap().0, PENTHOUSE);
        let (pay, hold, _) = press(p, RENT, Hold::Not, 25_000_000, 50).unwrap();
        assert_eq!((pay, back(p, hold, 25_000_000, 50)), (vec![(-135_000, "Penthouse deposit")], 135_000));
        let lines = ["lease own paid 465000", "lease pegassi rent day 50 deposit 135000 owed 4500"].map(String::from);
        restore(&lines);
        assert!(lives(BAYSIDE) && lives(PENTHOUSE));
        assert_eq!(save_lines(), lines);
        // By its deed: nothing to rent, only to give back.
        let s = State { hold: Hold::Not, today: 50, sure: None };
        let shown = |s: &State, deed| shows(TOWER, p, s, 0, deed).1.iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!((shown(&s, true), shown(&s, false), shown(&State { hold, ..s }, false)), (vec![LEAVE], vec![RENT], vec![AHEAD, LEAVE]));
        restore(&[]);
    }
}

#[test]
fn a_free_lease_costs_nothing_and_lasts() {
    let (p, price) = (&PLACES[TOWER], 25_000_000);
    assert_eq!([month_at(p, price, true), month_at(p, price, false), month_at(&PLACES[0], 465_000, true)], [0, 135_000, 2_700]);
    let mut hold = Hold::Rented { day: 50, deposit: 0, owed: 0 };
    assert_eq!((days(p, &mut hold, price, 400), back(p, hold, price, 400)), (0, 0));
    assert_eq!(press(p, LEAVE, hold, price, 400).unwrap().1, Hold::Not);
    // Bought while rented for nothing: at its own price.
    assert_eq!(press(p, 0, hold, price, 400).unwrap().0, vec![(-price, "Pegassi Penthouse")]);
}

#[test]
fn a_home_had_for_a_dollar_is_not_sold_at_the_full_price() {
    assert_eq!([sale(worth(465_000, 1)), sale(worth(465_000, 465_000)), sale(worth(465_000, 0)), sale(worth(300_000, 465_000))], [1, 441_750, 441_750, 285_000]);
    let gone = press(&PLACES[0], SELL, Hold::Bought { paid: 1 }, 465_000, 5).unwrap();
    assert_eq!((gone.0, gone.1), (vec![(1, "Sold: Bayside Apartment")], Hold::Not));
}

#[test]
fn a_lent_deed_is_not_a_bought_one() {
    assert_eq!([his_own(0, true), his_own(1, true), his_own(2, true), his_own(1, false), his_own(0, false)], [0, 0, 1, 1, 0]);
}
