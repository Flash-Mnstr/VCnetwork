//! The casino on the phone: its icon, games and pages. The phone itself (its
//! home grid, screen and buttons) and the money are the mod's, which gives
//! them to [`start`]. Till dev195 this was a mod of its own, casino.dll; it is
//! in the one DLL now (the owner, 2026-12-26).

mod app;
mod blackjack;
mod draw;
mod horses;
mod host;
mod pot;
mod rng;
mod slots;
mod sound;
#[cfg(windows)]
#[path = "../../../crates/larp-gpu/src/phonescreen/text.rs"]
mod text;
#[cfg(not(windows))]
#[path = "../../../crates/phonemod-gpu/src/phonescreen/text.rs"]
mod text;

pub use app::{Money, NAME};
pub use host::{Phone, Seen, start};
#[cfg(windows)]
pub use sound::speaker::alarm;
