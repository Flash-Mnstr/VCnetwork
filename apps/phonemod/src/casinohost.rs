//! The casino's phone and money: the app comes with the mod since dev196 (it
//! was casino.dll before) and uses the same place on the phone as another
//! mod's app (guest.rs) and the same chips (shopchips.rs).

use std::path::Path;

use casino::{Money, Phone, Seen};
use larp_gpu::phonescreen::GuestIcon;
use larp_hle::settings::shop::guest;

use crate::shopchips;

struct Mod;

impl Phone for Mod {
    fn register(&self, name: &str, icon: &[[u8; 4]], side: u32) -> bool {
        guest::register(GuestIcon { name: name.to_owned(), side, rgba: icon.to_vec() })
    }

    fn seen(&self) -> Seen {
        let s = shopchips::seen();
        let money = Money { ready: s.ready, world: s.world, cash: s.cash, chips: s.chips, busy: s.busy, ended: s.ended, result: s.result, bet: s.bet, day: shopchips::day(), pots: s.pots };
        Seen { open: guest::is_open(), times_opened: guest::times_opened(), money }
    }

    fn show(&self, picture: Vec<[u8; 4]>) {
        if guest::is_open() {
            guest::show(picture);
        }
    }

    fn press(&self) -> u32 {
        guest::next_press()
    }

    fn close(&self) {
        guest::ask_close();
    }

    fn buy(&self, dollars: u32) -> bool {
        shopchips::buy(dollars)
    }

    fn cash_out(&self) -> bool {
        shopchips::cash_out()
    }

    fn change(&self, by: i64, world: u32) -> bool {
        shopchips::change(by, world)
    }

    fn feed(&self, room: usize, bet: i64, world: u32) {
        shopchips::feed(room, bet, world);
    }

    fn take_pot(&self, room: usize, pot: usize, world: u32) -> Option<i64> {
        shopchips::take_pot(room, pot, world)
    }

    fn log(&self, line: &str) {
        tracing::info!("casino: {line}");
    }
}

/// `data`: the folder casino.ini (sound on or off) is kept in.
pub(crate) fn start(data: &Path) {
    casino::start(Mod, data.join("casino.ini"));
}
