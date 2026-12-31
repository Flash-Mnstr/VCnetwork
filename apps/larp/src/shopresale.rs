//! Selling the houses of the map he bought (the owner, 2026-12-30: "add an
//! option to sell the house"): a button on the owned house's page. It brings
//! what the house costs now less the agent's 5 %, as Bayside does, into his
//! bank. Asked twice, and only once he is away from it: its doors lock.

use crate::shopentry::{self, KEYS_TRAILER, MAP_HOMES};
use crate::shopmoney::money;
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const ROWS: u32 = 0x5245_5300;
const SURE_FOR: Duration = Duration::from_secs(10);
/// The house's doors are this near, and a bit.
const AWAY: f32 = 45.0;

static SURE: Mutex<Option<(u32, Instant)>> = Mutex::new(None);
/// Where he was last seen (shopcouch.rs tells it twice a second).
static HE_IS: Mutex<Option<([f32; 3], Instant)>> = Mutex::new(None);

pub(crate) fn he_is(at: [f32; 3]) {
    *HE_IS.lock().unwrap_or_else(|e| e.into_inner()) = Some((at, Instant::now()));
}

pub(crate) fn is_ours(key: u32) -> bool {
    home(key).is_some()
}

/// All that can be sold here, in the order of their buttons: the houses of the
/// map, Donnie's trailer, Jason's house.
fn homes() -> impl Iterator<Item = u32> {
    MAP_HOMES.into_iter().chain([KEYS_TRAILER, shopentry::jasons::KEY])
}

fn home(key: u32) -> Option<u32> {
    (key & !0xff == ROWS).then(|| homes().nth((key & 0xff) as usize)).flatten()
}

/// The trailer stays while it is the only home he has.
fn last_home(key: u32) -> bool {
    key == KEYS_TRAILER && !shopentry::other_home()
}

fn name(key: u32) -> &'static str {
    if key == shopentry::jasons::KEY {
        return shopentry::jasons::NAME;
    }
    shopentry::WAYS.iter().find(|w| w.key == key).map_or("The house", |w| w.name)
}

pub(crate) fn rows() -> Vec<menu::Entry> {
    homes().enumerate().filter(|(_, k)| shopentry::in_settings(*k)).map(|(i, k)| menu::Entry { key: ROWS | i as u32, name: format!("{}: sell", name(k)) }).collect()
}

/// The house whose page a row is a button of, its name, and its text.
pub(crate) fn detail(key: u32) -> Option<(u32, String, String)> {
    let k = home(key)?;
    Some((k, name(k).to_owned(), "The money goes to your Bank of Hialeah account.".to_owned()))
}

/// What a sale brings: 5 % goes to the agent.
fn sale(price: i64) -> i64 {
    price - price / 20
}

fn worth(key: u32) -> i64 {
    sale(crate::shop::home_price(key).map_or(0, i64::from))
}

fn sure(key: u32) -> bool {
    SURE.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|x| x.0 == key && x.1.elapsed() < SURE_FOR)
}

/// The buttons on the pages of the houses he owns, and the rows to hide.
pub(crate) fn live() -> (Vec<(u32, menu::Live)>, Vec<u32>) {
    let (mut shown, mut hidden) = (Vec::new(), Vec::new());
    for (i, k) in homes().enumerate() {
        let key = ROWS | i as u32;
        if shopentry::owned(k) && last_home(k) {
            shown.push((key, menu::Live { button: Some("Buy another home to sell this one".into()), price: Some("Your only home".into()), disabled: true, ..Default::default() }));
        } else if shopentry::owned(k) {
            let text = format!("{} for {}", if sure(key) { "Press again to sell" } else { "Sell" }, money(worth(k)));
            shown.push((key, menu::Live { button: Some(text), price: Some("No charge".into()), ..Default::default() }));
        } else {
            hidden.push(key);
        }
    }
    (shown, hidden)
}

/// The button, on the script thread.
pub(crate) fn ask(key: u32) {
    let Some(k) = home(key) else { return };
    if !crate::modsave::ready() {
        menu::status("Wait for your save to load.");
        return;
    }
    if !shopentry::owned(k) {
        return;
    }
    if last_home(k) {
        menu::status("It is the only home you have. Buy another one first.");
        return;
    }
    let he = HE_IS.lock().unwrap_or_else(|e| e.into_inner()).filter(|h| h.1.elapsed() < Duration::from_secs(5)).map(|h| h.0);
    let away = he.zip(shopentry::sale_place(k)).is_some_and(|(p, c)| (p[0] - c[0]).hypot(p[1] - c[1]) > AWAY);
    if !away {
        menu::status("Leave the place first. The doors lock behind you.");
        return;
    }
    if !sure(key) {
        *SURE.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, Instant::now()));
        menu::status("Are you sure? Press it once more.");
        return;
    }
    *SURE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let got = worth(k);
    if shopentry::sell_deed(k) {
        crate::shoprooms::spawn::forget(k);
        crate::shopbank::put(got, "House sold");
        tracing::info!("shop house: {} ({k:08x}) sold for {got}", name(k));
        menu::status(format!("{} sold. {} is in your bank.", name(k), money(got)));
    }
}

#[test]
fn every_house_of_the_map_has_a_button_and_no_other_key_is_one() {
    for (i, k) in homes().enumerate() {
        assert_eq!(home(ROWS | i as u32), Some(k));
        assert!(shopentry::sale_place(k).is_some() && crate::shop::home_price(k).is_some());
        assert!(!is_ours(k) && !crate::shoplease::is_ours(ROWS | i as u32) && !shopentry::is_deed(ROWS | i as u32));
    }
    assert!(!is_ours(ROWS | homes().count() as u32));
    assert_eq!((sale(140_000), sale(0)), (133_000, 0));
}
