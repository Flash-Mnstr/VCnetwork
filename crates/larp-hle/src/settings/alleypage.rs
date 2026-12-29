//! Silk Alley: his stash and who wants some of it. (He stocks up by texts
//! with Juan Gomez: crewpage.rs.)

use super::{App, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, Page, RIGHT, UP, money, moved, shop, tr, tr_args};
use larp_gpu::phonescreen::{Alley, AlleyLine, AlleyOrder};
use shop::alleylist::{self, Ask, Order, Press, View};

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    orders: bool,
    at: usize,
    /// The drug whose ways to sell it he looks at.
    ways: Option<usize>,
    /// The order looked at.
    order: Option<u32>,
}

pub(super) fn open(a: &mut App) {
    let orders = !alleylist::view().orders.is_empty();
    a.alley = Browser { open: true, orders, ..Browser::default() };
}

/// He goes to them; those who want crack come to him.
fn yes(o: &Order) -> &'static str {
    if o.here { "Come by La Casita" } else { "On my way" }
}

fn choices(o: &Order) -> Vec<(&'static str, Ask)> {
    if o.going { vec![("Call it off", Ask::Drop)] } else { vec![(yes(o), Ask::Go), ("Not today", Ask::Drop)] }
}

impl Browser {
    fn input(&mut self, v: &View, act: u32) -> Option<Press> {
        if let Some(id) = self.order {
            let Some(o) = v.orders.iter().find(|o| o.id == id) else {
                (self.order, self.at) = (None, 0);
                return None;
            };
            let all = choices(o);
            self.at = self.at.min(all.len() - 1);
            if act & BACK != 0 {
                (self.order, self.at) = (None, 0);
            } else if act & (UP | DOWN) != 0 {
                self.at = moved(self.at, all.len(), act & (UP | DOWN));
            } else if act & CONFIRM != 0 {
                let ask = all[self.at].1;
                self.at = 0;
                if ask == Ask::Drop {
                    self.order = None;
                }
                return Some(Press::Order(id, ask));
            }
            return None;
        }
        if let Some(i) = self.ways {
            let Some(d) = v.stash.iter().find(|d| d.at == i && !d.ways.is_empty()) else {
                (self.ways, self.at) = (None, 0);
                return None;
            };
            self.at = self.at.min(d.ways.len() - 1);
            if act & BACK != 0 {
                (self.ways, self.at) = (None, v.stash.iter().position(|x| x.at == i).unwrap_or(0));
            } else if act & (UP | DOWN) != 0 {
                self.at = moved(self.at, d.ways.len(), act & (UP | DOWN));
            } else if act & CONFIRM != 0 {
                return Some(Press::Way(i, self.at));
            }
            return None;
        }
        let n = if self.orders { v.orders.len() } else { v.stash.len() };
        self.at = self.at.min(n.saturating_sub(1));
        if act & BACK != 0 {
            self.open = false;
        } else if act & (PREV_PAGE | NEXT_PAGE) != 0 || self.orders && act & LEFT != 0 || !self.orders && act & RIGHT != 0 && (self.at % 2 == 1 || self.at + 1 >= n) {
            (self.orders, self.at) = (!self.orders, 0);
        } else if self.orders && act & (UP | DOWN) != 0 {
            self.at = moved(self.at, n, act & (UP | DOWN));
        } else if act & (UP | DOWN | LEFT | RIGHT) != 0 {
            // (His things stand two beside each other.)
            self.at = match self.at {
                at if act & UP != 0 => if at >= 2 { at - 2 } else { at },
                at if act & DOWN != 0 => if at / 2 < n.saturating_sub(1) / 2 { (at + 2).min(n - 1) } else { at },
                at if act & LEFT != 0 => at / 2 * 2,
                at => at + 1,
            };
        } else if act & CONFIRM != 0 {
            if self.orders {
                if let Some(o) = v.orders.get(self.at) {
                    (self.order, self.at) = (Some(o.id), 0);
                }
            } else {
                let d = v.stash.get(self.at)?;
                if d.ways.is_empty() {
                    return Some(Press::Switch(d.at));
                }
                (self.ways, self.at) = (Some(d.at), 0);
            }
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.alley.open {
        return false;
    }
    if let Some(press) = a.alley.input(&alleylist::view(), act) {
        alleylist::ask(press);
        tracing::info!("phone shop: Silk Alley: {press:?}");
    }
    true
}

pub(super) fn page(a: &App, notice: Option<String>) -> Page {
    Page { alley: Some(draw(&a.alley, &alleylist::view(), notice)), ..Page::default() }
}

/// What those who bought say of him; the last two by how many there were.
const REVIEWS: &[&str] = &[
    "5/5  \"real one. dont short nobody\"", "4/5  \"good stuff. seller was sweating a lot\"", "5/5  \"in and out. no small talk\"", "5/5  \"my cousin saw god\"", "3/5  \"told me to stop calling him bro\"",
    "5/5  \"weight was right for once\"", "4/5  \"fire but why he bring a boat\"", "5/5  \"best alley in leonida\"", "2/5  \"cops everywhere. good price tho\"", "5/5  \"tell him big mike sent you\"",
];

fn reviews(deals: u32) -> Vec<String> {
    let deals = deals as usize;
    (0..deals.min(2)).map(|k| tr(REVIEWS[(deals - 1 - k) % REVIEWS.len()])).collect()
}

/// "Sell 85g": the grams stay out of the words to translate.
fn tag(t: &str) -> String {
    match t.strip_prefix("Sell ") {
        Some(n) => tr_args("Sell {0}", &[n]),
        None => tr(t),
    }
}

fn draw(b: &Browser, v: &View, notice: Option<String>) -> Alley {
    let line = |name: String, under: String, right: String, on, pic| AlleyLine { name, under, right, on, pic, tag: None };
    let worth: u64 = v.stash.iter().map(|d| d.worth).sum();
    let deals = if v.deals == 1 { tr("1 deal") } else { tr_args("{0} deals", &[&v.deals.to_string()]) };
    let tabs = [tr("My shop"), if v.orders.is_empty() { tr("Orders") } else { tr_args("Orders ({0})", &[&v.orders.len().to_string()]) }];
    let base = Alley { seller: [deals, money(worth)], tabs, tab: usize::from(b.orders), title: tr("Silk Alley"), chosen: b.at, notice, ..Alley::default() };
    if let Some(o) = b.order.and_then(|id| v.orders.iter().find(|o| o.id == id)) {
        let mut said: Vec<(bool, String)> = o.said.iter().map(|t| (false, tr(t))).collect();
        if o.going {
            said.extend([(true, tr(yes(o))), (false, tr(&o.coming))]);
        }
        return Alley {
            order: Some(AlleyOrder { said, want: tr(&o.what), pay: money(o.pay.into()), place: tr_args("{0}, {1}", &[&tr(o.area), &o.away]) }),
            acts: choices(o).iter().map(|c| tr(c.0)).collect(),
            hints: [tr("A  Choose"), tr("B  Back")],
            ..base
        };
    }
    if let Some(d) = b.ways.and_then(|i| v.stash.iter().find(|d| d.at == i)) {
        return Alley {
            thing: Some(line(tr(d.name.split(" (").next().unwrap_or(d.name)), tr(match d.at { 9 => "Cooked at your meth lab", 8 => "Cooked at La Casita", _ => "From Juan Gomez" }), d.have.clone(), None, d.at)),
            note: tr("Who you sell to"),
            reviews: reviews(v.deals),
            lines: d.ways.iter().map(|w| AlleyLine { tag: w.tag.as_deref().map(tag), ..line(tr(w.name), tr(w.what), tr_args(if d.piece { "{0} each" } else { "{0} a gram" }, &[&money(w.each.into())]), Some(w.on), d.at) }).collect(),
            hints: [tr(if d.ways.get(b.at).is_some_and(|w| w.tag.is_some()) { "A  Choose" } else { "A  Sell or stop" }), tr("B  Back")],
            ..base
        };
    }
    if b.orders {
        return Alley {
            note: match v.orders.len() {
                0 => tr("Nobody wants anything right now"),
                1 => tr("1 person wants something"),
                n => tr_args("{0} people want something", &[&n.to_string()]),
            },
            lines: v.orders.iter().map(|o| line(tr(o.what.split(" (").next().unwrap_or(&o.what)), if o.here { tr("Comes to La Casita") } else if o.going { tr_args("{0}, on your map", &[&o.away]) } else { tr_args("{0}, {1}", &[&tr(o.area), &o.away]) }, money(o.pay.into()), None, o.kind)).collect(),
            empty: [tr("No messages yet."), tr("Sell something from your shop and wait.")],
            hints: [tr("A  Open"), tr("B  Back")],
            ..base
        };
    }
    Alley {
        lines: v.stash.iter().map(|d| {
            let each = money(d.each.into());
            let best = d.ways.iter().map(|w| w.each).max();
            let right = if let Some(best) = best.filter(|_| d.at >= 8) { tr_args("up to {0} a gram", &[&money(best.into())]) } else if d.piece { tr_args("{0} each", &[&each]) } else { tr_args("{0} a gram", &[&each]) };
            line(tr(d.name), d.have.clone(), right, Some(d.on), d.at)
        }).collect(),
        empty: [tr("Your shop is empty."), tr("Text Juan Gomez to stock up.")],
        hints: [if v.stash.get(b.at).is_some_and(|d| !d.ways.is_empty()) { tr("A  Who you sell to") } else { tr("A  Sell or stop") }, tr("B  Back")],
        ..base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shop::alleylist::{Drug, Way};

    fn view() -> View {
        let d = |at, name, have: &str, each, on| Drug { at, name, have: have.into(), each, piece: name == "Pills", on, worth: 23_000, ways: if name.starts_with("Crack") { vec![Way { name: "Tyrone", what: "He sells it for you", each: 120, on: true, tag: None }, Way { name: "Front door", what: "They come to La Casita", each: 280, on: false, tag: None }, Way { name: "Distribute", what: "You bring it to buyers", each: 410, on: true, tag: None }, Way { name: "Wholesale", what: "A bag for Key Lento", each: 100, on: true, tag: Some("Sell 220g".into()) }, Way { name: "Fly it north", what: "Your plane, from Southpoint", each: 140, on: true, tag: Some("Fly 220g".into()) }] } else { vec![] } };
        let o = |id, what: &str, kind, pay, area, going| Order { id, what: what.into(), kind, pay, area, away: if going { "350 ft".into() } else { "1.4 mi".into() }, here: false, going, said: ["yo you the one selling on the alley?".into(), format!("need {what}. i got cash")], coming: "bet. hurry up its hot out here".into() };
        View {
            ready: true,
            stash: vec![d(6, "Crystal", "368g", 170, true), d(0, "Weed", "113g", 40, true), d(3, "Pills", "100 pills", 50, false), d(7, "Cocaine", "28g", 210, false), d(8, "Crack (La Casita)", "223g", 350, true)],
            orders: vec![o(1, "57g of crystal", 6, 9_690, "Little Cuba", false), o(2, "28g of weed", 0, 1_120, "Vice Beach", true)],
            deals: 37,
        }
    }

    #[test]
    fn he_orders_lists_and_answers() {
        let v = view();
        let mut b = Browser { open: true, ..Browser::default() };
        // Five things, two beside each other; past the right edge are the orders.
        let mut go = |act| { b.input(&v, act); (b.at, b.orders) };
        assert_eq!([go(DOWN), go(RIGHT), go(DOWN), go(DOWN), go(UP), go(UP), go(UP)], [(2, false), (3, false), (4, false), (4, false), (2, false), (0, false), (0, false)]);
        assert_eq!([go(RIGHT), go(LEFT), go(RIGHT), go(RIGHT), go(LEFT), go(RIGHT)], [(1, false), (0, false), (1, false), (0, true), (0, false), (1, false)]);
        assert_eq!(b.input(&v, CONFIRM), Some(Press::Switch(0)));
        b.input(&v, NEXT_PAGE);
        assert_eq!((b.input(&v, CONFIRM), b.order), (None, Some(1)));
        assert_eq!((b.input(&v, CONFIRM), b.order), (Some(Press::Order(1, Ask::Go)), Some(1)));
        b.input(&v, DOWN);
        assert_eq!((b.input(&v, CONFIRM), b.order), (Some(Press::Order(1, Ask::Drop)), None));
        // Crack has ways: each on or off by itself.
        let mut c = Browser { open: true, at: 4, ..Browser::default() };
        assert_eq!((c.input(&v, CONFIRM), c.ways, c.at), (None, Some(8), 0));
        c.input(&v, UP);
        assert_eq!(c.input(&v, CONFIRM), Some(Press::Way(8, 4)));
        c.input(&v, BACK);
        assert_eq!((c.ways, c.at, c.open), (None, 4, true));
        // One that went away while he looked.
        b.order = Some(77);
        assert_eq!((b.input(&v, CONFIRM), b.order, b.open), (None, None, true));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn alley_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let show = |name: &str, b: Browser, v: &View| {
            let p = Page { alley: Some(draw(&b, v, None)), ..Page::default() };
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&p, 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("alley-{name}.raw")), raw).unwrap();
        };
        let v = view();
        let open = || Browser { open: true, ..Browser::default() };
        show("2", open(), &v);
        show("3", Browser { orders: true, ..open() }, &v);
        show("4", Browser { order: Some(1), ..open() }, &v);
        show("5", Browser { order: Some(2), ..open() }, &v);
        show("6", open(), &View::default());
        show("7", Browser { ways: Some(8), at: 4, ..open() }, &v);
        let mut many = view();
        many.stash = (0..10).map(|i| Drug { at: i, name: ["Weed", "Purple Dank", "Shrooms", "Pills", "Acid", "Molly", "Crystal", "Cocaine", "Crack (La Casita)", "Meth (Cottonmouth)"][i], ..many.stash[i % 5].clone() }).collect();
        show("8", Browser { at: 8, ..open() }, &many);
        let mut home = view();
        (home.orders[0].here, home.orders[0].kind, home.orders[0].what) = (true, 8, "3.5g of crack (8-ball)".into());
        let mut pills = view();
        pills.stash[2].ways = vec![Way { name: "Distribute", what: "You bring it to buyers", each: 50, on: true, tag: None }, Way { name: "Fly it north", what: "Your plane, from Southpoint", each: 42, on: true, tag: Some("Fly 500 pills".into()) }];
        show("10", Browser { ways: Some(3), at: 1, ..open() }, &pills);
        show("9", Browser { orders: true, ..open() }, &home);
    }
}
