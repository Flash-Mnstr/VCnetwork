//! Wholesale (the owner, 2026-12-29: "work out how the other labs can sell at
//! key lento maybe under empire tab, you pick sell whole sale and a bag spawns
//! in la casita or meth or acid lab, you go pick it up then sell it"): a button
//! on the page of each place where he makes something puts its stock in a bag
//! there. He picks that up with a held Y, into his own Stash Bag, and the buyer
//! in Key Lento takes it like anything else in it. For crack and meth the button
//! is Silk Alley's (the owner, the same day: "add option to sell wholesale here",
//! "remove from empire"); the acid isn't sold there, so its lab keeps its own.

use super::*;
use crate::shoprooms::{alley, casita, flight, trap};
use std::sync::atomic::AtomicU32;

/// The action's number among an operation's (`key`).
pub(super) const ACTION: usize = 8;
/// The skimmed brick of cocaine: the game has no crack, so this stands for 5 g
/// of it (an operation made it once: the item and its price, $900, are known).
pub(super) const BRICK: usize = 6;
/// What the meth brings here against a gram to a buyer of his own: all at once
/// and no risk of a bad buyer, so less.
const METH_SHARE: i64 = 50;
const ACID_SHARE: i64 = 70;
pub(crate) const PLACES: usize = 3;
const BAG: &str = "prop_am_con_bag_player_duffle_01a";
const SITE: u32 = 0x5748_4f00;
const SHOWN: f32 = 40.0;
const REACH: f32 = 1.3;

struct Place {
    name: &'static str,
    /// Whose item (`PRODUCT_ITEMS`), how many grams each is (0: sheets), of what.
    op: usize,
    grams: u32,
    what: &'static str,
    /// The bag on the floor, and how it is turned (degrees).
    at: [f32; 3],
    heading: f32,
    /// Where he works there, and the way he looks then (radians): the bag's
    /// line is not there while he does.
    works: [f32; 3],
}

const ALL: [Place; PLACES] = [
    // Behind him when he is at the bench.
    Place { name: trap::HOUSE, op: BRICK, grams: 5, what: "crack", at: [-2867.4, -3350.2, 6.64], heading: 80.0, works: [-2867.75, -3352.05, std::f32::consts::PI] },
    // On the camper's floor, behind the bags from the stove.
    Place { name: "the meth lab", op: LAB, grams: METH_BAG, what: "meth", at: [-3839.0, -4954.95, LAB_FLOOR], heading: 90.0, works: [-3840.40, -4955.20, 1.66] },
    // Between the bench and the sheets on the floor.
    Place { name: "the Acid Lab", op: ACID, grams: 0, what: "acid", at: [-2950.0, -6366.6, ACID_FLOOR], heading: 30.0, works: [-2950.66, -6365.53, 4.739] },
];

fn place_of(op: usize) -> Option<usize> {
    ALL.iter().position(|p| p.op == op)
}

/// "250g of crack", "12 sheets of acid".
pub(crate) fn amount(w: usize, n: u32) -> String {
    let p = &ALL[w];
    if p.grams > 0 { format!("{}g of {}", n * p.grams, p.what) } else { units(p.op, n) }
}

/// A unit's price here, against the operation's own.
pub(super) fn share(op: usize, price: i64) -> i64 {
    price * match op { LAB => METH_SHARE, ACID => ACID_SHARE, _ => 100 } / 100
}

pub(crate) fn worth(w: usize, n: u32) -> i64 {
    i64::from(n) * crate::shopfence::pays(crate::shopbag::PRODUCT_ITEMS[ALL[w].op])
}

/// How many units could go in a bag at `w` now: nothing a buyer of his waits for.
fn ready(w: usize, acid: u32) -> u32 {
    match ALL[w].op {
        BRICK if trap::owned() => alley::crack_free() / ALL[w].grams,
        LAB => alley::meth_free() / ALL[w].grams,
        ACID => acid,
        _ => 0,
    }
    .min(crate::shopbag::CARRY_MOST)
}

/// For Silk Alley, whose state can't wait for this one: the units in the bags
/// at La Casita and at the meth lab, whether the lab is his, and the grams of
/// meth on its floor and on him.
static TOLD: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

pub(crate) fn meth_lab() -> bool {
    TOLD[2].load(Ordering::Relaxed) != 0
}

/// Crack (0) or meth (1) sold wholesale, as Silk Alley shows it: what is on
/// its button, whether it can be pressed, about what a gram brings. `free` and
/// `all`, the grams in the stock no buyer waits for, and with those.
pub(crate) fn way(w: usize, free: u32, all: u32) -> (String, bool, u32) {
    let lies = if w == 0 { casita::tray() } else { 0 };
    let (tag, can) = word(w, TOLD[w].load(Ordering::Relaxed), free + lies, all + lies);
    (tag, can, (worth(w, 1) / i64::from(ALL[w].grams)).clamp(0, 100_000) as u32)
}

/// The same for a flight north (shopflight.rs).
pub(crate) fn way_north(w: usize, free: u32) -> (String, bool, u32) {
    let lies = if w == 0 { casita::tray() } else { 0 };
    let n = ((free + lies) / ALL[w].grams).min(crate::shopbag::CARRY_MOST);
    let (tag, can) = flight::word(w, (n > 0).then(|| format!("{}g", n * ALL[w].grams)));
    (tag, can, (flight::pays(worth(w, 1)) / i64::from(ALL[w].grams)).clamp(0, 100_000) as u32)
}

fn word(w: usize, waits: u32, free: u32, all: u32) -> (String, bool) {
    let g = ALL[w].grams;
    match (waits, (free / g).min(crate::shopbag::CARRY_MOST)) {
        (1.., _) => ("Put it back".into(), true),
        (0, 0) => (if all >= g { "Held" } else { "No stock" }.into(), false),
        (0, n) => (format!("Sell {}g", n * g), true),
    }
}

/// The action's number for `lists`.
pub(super) const LISTS: usize = 9;

/// The button that puts his meth in Silk Alley's stock ("okay now how we sell
/// that in silk alley", the owner, 2026-12-29: it was in his Stash Bag).
pub(crate) fn adds() -> (String, bool) {
    match TOLD[3].load(Ordering::Relaxed) {
        0 => ("No meth".into(), false),
        n => (format!("Add {n}g"), true),
    }
}

pub(crate) fn add() {
    ask(key(LAB, LISTS));
}

/// The meth on the lab's floor and in his bag goes in Silk Alley's stock.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn lists(image: usize, inventory: u32, e: &mut Empire) -> String {
    if e.bag.is_some() || e.job.is_some() || e.drop.is_some() || e.wears.is_some() {
        return "Try again in a moment.".to_owned();
    }
    let Some((floor, _)) = alley::takes_meth(e.ops[LAB].stock, METH_BAG, true) else { return "Try again in a moment.".to_owned() };
    e.ops[LAB].stock -= floor;
    let asked = e.goods[LAB].min(alley::meth_room() / METH_BAG);
    if asked > 0 {
        // SAFETY: by contract.
        match unsafe { crate::shopbag::sell(image, inventory, crate::shopbag::PRODUCT_ITEMS[LAB], asked) } {
            Ok(t) => {
                e.bag = Some((t, BagJob::List { asked, floor }));
                return "Adding your meth to Silk Alley.".to_owned();
            }
            Err(why) if floor == 0 => return format!("Not added: {why}"),
            Err(_) => {}
        }
    }
    listed(floor)
}

/// `moved` bags of the `asked` came out of his Stash Bag.
pub(super) fn lands(e: &mut Empire, moved: u32, floor: u32) -> String {
    let got = alley::takes_meth(moved, METH_BAG, true).map_or(0, |t| t.0);
    // (Silk Alley was busy: in the bag at the lab, not lost.)
    e.waits[1] += moved - got;
    if got < moved { format!("{} at the meth lab. Try again there.", amount(1, moved - got)) } else { listed(floor + got) }
}

fn listed(n: u32) -> String {
    if n == 0 { "Your meth stock is full. Sell some first.".to_owned() } else { format!("{} added to Silk Alley. Buyers will text you.", amount(1, n)) }
}

/// Pressed there.
pub(crate) fn asked(w: usize) {
    ask(key(ALL[w].op, ACTION));
}

/// The action's number for a flight north.
pub(super) const NORTH: usize = 10;

pub(crate) fn asked_north(w: usize) {
    ask(key(ALL[w].op, NORTH));
}

/// The acid lab's.
fn button_north(ready: u32) -> menu::Live {
    let (tag, can) = flight::word(2, (ready > 0).then(|| format!("{ready} sheets")));
    let price = if can && ready > 0 { money(flight::pays(worth(2, ready))) } else { tag.clone() };
    menu::Live { button: Some(if can { tag } else { "Fly it north".to_owned() }), tag: (!can).then(|| price.clone()), price: Some(price), disabled: !can, ..Default::default() }
}

/// The acid lab's.
fn button(waits: u32, ready: u32) -> menu::Live {
    let (button, price, disabled) = match (waits, ready) {
        (1.., _) => ("Put the bag back".to_owned(), format!("{waits} sheets"), false),
        (0, 0) => ("Sell wholesale".to_owned(), "No stock".to_owned(), true),
        _ => (format!("Sell {ready} wholesale"), money(worth(2, ready)), false),
    };
    menu::Live { button: Some(button), tag: disabled.then(|| price.clone()), price: Some(price), disabled, ..Default::default() }
}

/// The buttons as they stand, and those not shown; None while the state is busy.
pub(crate) fn live() -> Option<(Vec<(u32, menu::Live)>, Vec<u32>)> {
    let guard = STATE.try_lock().ok()?;
    let e = guard.as_ref()?;
    let (k, north, stock) = (key(ACID, ACTION), key(ACID, NORTH), e.ops[ACID].stock);
    Some(if e.ops[ACID].owned { (vec![(k, button(e.waits[2], ready(2, stock))), (north, button_north(ready(2, stock)))], vec![]) } else { (vec![], vec![k, north]) })
}

/// `n` units back in the stock of `op`: how many went; None while it is busy.
fn put_back(e: &mut Empire, op: usize, n: u32) -> Option<u32> {
    match op {
        BRICK => alley::takes_crack(n, ALL[0].grams),
        LAB => alley::takes_meth(n, ALL[1].grams, true).map(|t| t.0),
        _ => {
            e.ops[ACID].stock += n;
            Some(n)
        }
    }
}

/// All that can go out of the stock of place `w`: how many units, or why not.
fn take_out(e: &mut Empire, w: usize) -> Result<u32, String> {
    let p = &ALL[w];
    // What he cooked and left lying is his to sell too.
    if p.op == BRICK && !casita::clears_tray() {
        return Err("Try again in a moment.".to_owned());
    }
    let n = ready(w, e.ops[ACID].stock);
    let took = n > 0 && match p.op {
        BRICK => alley::sells_crack(n * p.grams),
        LAB => alley::sells_meth(n * p.grams),
        _ => {
            e.ops[ACID].stock -= n;
            e.ops[ACID].full_since = 0;
            true
        }
    };
    if took { Ok(n) } else { Err(format!("No stock to sell at {}.", p.name)) }
}

/// "Fly it north": the stock to Southpoint (shopflight.rs), or back from there.
pub(super) fn north(e: &mut Empire, op: usize) -> String {
    let Some(w) = place_of(op) else { return "Nothing to fly here.".to_owned() };
    let n = flight::waits(w);
    if n > 0 {
        let Some(back) = put_back(e, op, n) else { return "Try again in a moment.".to_owned() };
        flight::takes_back(back);
        return if back == 0 { "Your stock is full. Fly it instead.".to_owned() } else { format!("{} back in your stock.", amount(w, back)) };
    }
    if let Some(why) = flight::refuses() {
        return why.to_owned();
    }
    match take_out(e, w) {
        Ok(n) => {
            flight::puts(w, n);
            format!("{} is at Southpoint Airfield. Put your plane on the runway and load it.", amount(w, n))
        }
        Err(why) => why,
    }
}

/// The button of operation `op`'s place: its text.
pub(super) fn press(e: &mut Empire, op: usize) -> String {
    let Some(w) = place_of(op) else { return "Nothing to sell here.".to_owned() };
    let p = &ALL[w];
    if e.bag.is_some() {
        return "Try again in a moment.".to_owned();
    }
    let n = e.waits[w];
    if n > 0 {
        let Some(back) = put_back(e, op, n) else { return "Try again in a moment.".to_owned() };
        e.waits[w] -= back;
        return match (back, e.waits[w]) {
            (0, _) => format!("Your stock is full. Pick it up at {} instead.", p.name),
            (_, 0) => format!("{} back in your stock.", amount(w, back)),
            (_, left) => format!("{} back in your stock, which is full now. {} is still there.", amount(w, back), amount(w, left)),
        };
    }
    let n = match take_out(e, w) {
        Ok(n) => n,
        Err(why) => return why,
    };
    e.waits[w] = n;
    format!("Your bag is at {}: {}. Pick it up and take it to Key Lento.", p.name, amount(w, n))
}

/// The bags in the world.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn show(image: usize, e: &Empire) {
    let lab = &e.ops[LAB];
    for (to, n) in TOLD.iter().zip([e.waits[0], e.waits[1], u32::from(lab.owned), (lab.stock + e.goods[LAB]) * METH_BAG]) {
        to.store(n, Ordering::Relaxed);
    }
    for (w, p) in ALL.iter().enumerate() {
        let k = SITE | w as u32;
        crate::shoprooms::set_site(k, p.at, if e.waits[w] > 0 { SHOWN } else { 0.0 });
        // SAFETY: by contract.
        let prop = if e.waits[w] > 0 { unsafe { casita::true_size(image, BAG) }.ok().flatten().map(|s| casita::put(BAG, s, p.at, p.heading)) } else { None };
        crate::shoprooms::set_site_extras(k, prop.into_iter().collect());
    }
}

/// He is at his work there and looks at it (within 70 degrees): its line, not
/// the bag's. They were a step apart and jumped from one to the other ("the
/// prompts are hard to choose they are too close", the owner, 2026-12-29); now
/// he turns to the one he wants.
fn at_work(p: &Place, pos: [f32; 3], looks: f32) -> bool {
    let [x, y, way] = p.works;
    (pos[0] - x).hypot(pos[1] - y) < 1.3 && (looks - way).cos() > 0.34
}

/// The bag he stands at.
pub(super) fn at(e: &Empire, pos: [f32; 3], looks: f32) -> Option<(usize, f32)> {
    (0..PLACES).filter(|&w| e.waits[w] > 0).map(|w| (w, (pos[0] - ALL[w].at[0]).hypot(pos[1] - ALL[w].at[1]))).find(|&(w, d)| d < REACH && !at_work(&ALL[w], pos, looks) && (-0.5..2.2).contains(&(pos[2] - ALL[w].at[2])))
}

pub(super) fn lies_at(w: usize) -> [f32; 3] {
    ALL[w].at
}

pub(super) fn line(e: &Empire, w: usize) -> String {
    if e.wears.is_some() || matches!(e.bag, Some((_, BagJob::Whole { .. }))) { "Picking up the bag.".to_owned() } else { format!("Hold Y   Pick up the bag ({})", amount(w, e.waits[w])) }
}

/// He picks it up. With no bag on him the game's duffle goes on his back
/// first (shopworn.rs), then the goods in it.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn takes(image: usize, me: [u64; 2], inventory: u32, e: &mut Empire, w: usize, now: u64) {
    use crate::shoprooms::worn;
    // SAFETY: by contract.
    let bare = unsafe { crate::shopfence::worn(image, inventory).is_empty() && crate::shopfence::on_back(image, me).is_empty() };
    if bare && !worn::refused() && e.goods[ALL[w].op] < crate::shopbag::CARRY_MOST {
        worn::ask();
        e.wears = Some((w, now));
        return;
    }
    // SAFETY: by contract.
    unsafe { loads(image, inventory, e, w, now) }
}

/// The duffle is on his back, or won't come: the goods.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn wears(image: usize, inventory: u32, e: &mut Empire, now: u64) {
    use crate::shoprooms::worn;
    let Some((w, since)) = e.wears else { return };
    if e.bag.is_some() || worn::works() && now < since + 12_000 {
        return;
    }
    if worn::works() {
        worn::refuse("it took too long");
    }
    e.wears = None;
    e.wore = now + 10_000;
    // SAFETY: by contract.
    unsafe { loads(image, inventory, e, w, now) }
}

/// Into the bag he has, a new one if he has none.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn loads(image: usize, inventory: u32, e: &mut Empire, w: usize, now: u64) {
    // (No more than he has room for beside what he carries of it already.)
    let asked = e.waits[w].min(crate::shopbag::CARRY_MOST.saturating_sub(e.goods[ALL[w].op]));
    if asked == 0 {
        e.tell(now, "You carry as much of it as fits. Take that to Key Lento first.");
        return;
    }
    // SAFETY: by contract.
    match unsafe { crate::shopbag::load(image, inventory, crate::shopbag::PRODUCT_ITEMS[ALL[w].op], asked) } {
        Ok(t) => {
            tracing::info!("wholesale: he picks up {} at {}", amount(w, asked), ALL[w].name);
            e.bag = Some((t, BagJob::Whole { w }));
        }
        Err(why) => e.tell(now, &format!("Not picked up: {why}")),
    }
}

/// `moved` units of it are in his bag now: what did not fit waits on.
pub(super) fn taken(e: &mut Empire, w: usize, moved: u32) -> String {
    let got = moved.min(e.waits[w]);
    e.waits[w] -= got;
    match (got, e.waits[w]) {
        (0, _) => "Your Stash Bag is full or away from you. The bag stays here.".to_owned(),
        (_, 0) => format!("You have {}. Take it to the garage in Key Lento for {}.", amount(w, got), money(worth(w, got))),
        (_, left) => format!("Your Stash Bag is full. You have {}, {} stays here.", amount(w, got), amount(w, left)),
    }
}

pub(super) fn save_line(e: &Empire) -> Option<String> {
    let [a, b, c] = e.waits;
    (a + b + c > 0).then(|| format!("e wholesale casita {a} meth {b} acid {c}"))
}

pub(super) fn restore(w: &[&str]) -> [u32; PLACES] {
    ["casita", "meth", "acid"].map(|n| crate::modsave::field::<u32>(w, n).unwrap_or(0).min(crate::shopbag::CARRY_MOST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acid_goes_in_a_bag_and_back_and_with_him() {
        let mut e = Empire::new();
        e.ops[ACID] = OpState { owned: true, stock: 12, ..OpState::default() };
        assert!(press(&mut e, ACID).contains("12 sheets of acid"));
        assert_eq!((e.ops[ACID].stock, e.waits), (0, [0, 0, 12]));
        assert_eq!(save_line(&e).unwrap(), "e wholesale casita 0 meth 0 acid 12");
        assert_eq!(restore(&["wholesale", "casita", "3", "meth", "4", "acid", "500"]), [3, 4, 99]);
        // Pressed again: back in the stock.
        press(&mut e, ACID);
        assert_eq!((e.ops[ACID].stock, e.waits), (12, [0; 3]));
        press(&mut e, ACID);
        // What did not fit waits on.
        assert!(taken(&mut e, 2, 5).contains("7 sheets of acid stays"));
        assert!(taken(&mut e, 2, 7).contains("Key Lento") && e.waits == [0; 3]);
        assert!(press(&mut e, ACID).starts_with("No stock"));
    }

    #[test]
    fn the_words_and_the_prices() {
        assert_eq!((amount(0, 50), amount(1, 4), amount(2, 1)), ("250g of crack".into(), "40g of meth".into(), "1 sheet of acid".into()));
        // (The least of all ways, for all of it at once: the owner, 2026-12-29,
        // "wholesale should sell cheaper", "adjust for all labs".) Crack: $100 a
        // gram, under Tyrone's 120.
        assert_eq!(worth(0, 1), 500);
        assert_eq!((share(LAB, 1_500), share(ACID, 1_100)), (750, 770));
        assert!(button(0, 0).disabled && !button(3, 0).disabled);
        assert_eq!(button(0, 10).button.as_deref(), Some("Sell 10 wholesale"));
        // Silk Alley's: three bags on the tray and 3.6 g in the stock.
        assert_eq!(word(0, 0, 3 + 84, 3 + 84), ("Sell 85g".into(), true));
        assert_eq!([word(0, 0, 3, 3), word(0, 0, 2, 40), word(1, 4, 0, 0)], [("No stock".into(), false), ("Held".into(), false), ("Put it back".into(), true)]);
        assert_eq!(word(1, 0, 5_000, 5_000).0, "Sell 990g");
    }

    #[test]
    fn the_bag_is_picked_up_where_it_lies() {
        let mut e = Empire::new();
        assert!(at(&e, [-3839.3, -4955.0, 3.4], 0.0).is_none());
        e.waits = [1, 1, 1];
        for (w, p) in ALL.iter().enumerate() {
            assert_eq!(at(&e, [p.at[0] + 0.5, p.at[1], p.at[2] + 1.0], p.works[2] + 3.0).map(|x| x.0), Some(w));
        }
        // The meth on the lab's floor is the game's to pick up: no bag of ours.
        let mut e2 = Empire::new();
        e2.ops[LAB] = OpState { owned: true, stock: 4, ..OpState::default() };
        assert!(at(&e2, ALL[1].at, 0.0).is_none());
        // Between the two in the camper: the one he looks at.
        let between = [-3839.4, -4955.0, 3.4];
        assert!(at(&e, between, 1.66).is_none() && at(&e, between, 1.66 + 3.0).is_some());
        // At the stove and the flask their own lines stay.
        for i in [LAB, ACID] {
            let s = OPS[i].spot;
            assert!(at(&e, [s[0], s[1], s[2]], s[3]).is_none());
        }
    }
}
