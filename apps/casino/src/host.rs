//! The casino in the game: puts the app on the phone and runs it on a thread
//! of its own. The game is never made to wait.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::app::{App, House, Money, NAME};
use crate::draw::{Canvas, icon};
use crate::rng::Rng;

/// A picture every so often while something moves.
const FRAME: Duration = Duration::from_millis(33);

/// What the phone and the bank say now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    pub open: bool,
    /// Another number: it was closed and opened again.
    pub times_opened: u32,
    pub money: Money,
}

/// The mod's side: the phone and the money. None of these waits for the title.
pub trait Phone: Send + 'static {
    /// The app's name and icon (RGBA rows, `side` wide); false when another
    /// app has the place.
    fn register(&self, name: &str, icon: &[[u8; 4]], side: u32) -> bool;
    fn seen(&self) -> Seen;
    /// A whole picture of the screen, 512 x 1024 RGBA.
    fn show(&self, picture: Vec<[u8; 4]>);
    /// The next press (`app::UP` ...), 0 none.
    fn press(&self) -> u32;
    fn close(&self);
    fn buy(&self, dollars: u32) -> bool;
    fn cash_out(&self) -> bool;
    fn change(&self, by: i64, world: u32) -> bool;
    fn feed(&self, room: usize, bet: i64, world: u32);
    fn take_pot(&self, room: usize, pot: usize, world: u32) -> Option<i64>;
    fn log(&self, line: &str);
}

struct Mart<P>(P);

impl<P: Phone> House for Mart<P> {
    fn buy(&mut self, dollars: u32) -> bool {
        self.0.buy(dollars)
    }
    fn cash_out(&mut self) -> bool {
        self.0.cash_out()
    }
    fn change(&mut self, by: i64, world: u32) -> bool {
        self.0.change(by, world)
    }
    fn feed(&mut self, room: usize, bet: i64, world: u32) {
        self.0.feed(room, bet, world);
    }
    fn take_pot(&mut self, room: usize, pot: usize, world: u32) -> Option<i64> {
        self.0.take_pot(room, pot, world)
    }
    fn close(&mut self) {
        self.0.close();
    }
    fn log(&mut self, line: &str) {
        self.0.log(line);
    }
}

/// Starts the casino. `settings` is casino.ini, where sound on or off is
/// kept (the same file as casino.dll had).
pub fn start(phone: impl Phone, settings: PathBuf) {
    let _ = std::thread::Builder::new().name("casino".into()).spawn(move || run(phone, settings));
}

fn run(phone: impl Phone, settings: PathBuf) {
    const SIDE: usize = 128;
    let mut mart = Mart(phone);
    if !mart.0.register(NAME, icon(SIDE, false).pixels(), SIDE as u32) {
        mart.log("the casino is not on the phone: another app has the place");
        return;
    }
    let mut app = App::new(Rng::new());
    app.sound_on = std::fs::read_to_string(&settings).ok().is_none_or(|t| !t.replace(' ', "").contains("sound=0"));
    let mut sound_kept = app.sound_on;
    #[cfg(windows)]
    let speaker = crate::sound::speaker::start();
    let mut canvas = Canvas::new();
    let (mut open, mut times) = (false, 0);
    loop {
        let s = mart.0.seen();
        let now = Instant::now();
        // Closed, or closed and opened again between two looks.
        if open && (!s.open || s.times_opened != times) {
            app.closed(&mut mart);
            open = false;
        }
        app.money(s.money, &mut mart, now);
        if !s.open {
            std::thread::sleep(Duration::from_millis(60));
            continue;
        }
        if !open {
            (open, times) = (true, s.times_opened);
            app.opened();
        }
        loop {
            match mart.0.press() {
                0 => break,
                act => app.press(act, &mut mart, now),
            }
        }
        let changed = app.step(now);
        for s in app.sounds.drain(..) {
            #[cfg(windows)]
            let _ = speaker.send(s);
            #[cfg(not(windows))]
            let _ = s;
        }
        if app.sound_on != sound_kept {
            sound_kept = app.sound_on;
            let _ = std::fs::write(&settings, format!("# Casino: 1 with sound, 0 without.\r\nsound = {}\r\n", u8::from(sound_kept)));
        }
        if changed {
            app.draw(&mut canvas, now);
            mart.0.show(canvas.picture());
        }
        std::thread::sleep(FRAME.saturating_sub(now.elapsed()).max(Duration::from_millis(4)));
    }
}
