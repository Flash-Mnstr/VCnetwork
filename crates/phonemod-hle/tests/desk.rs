//! VC Network on a computer, from the login to getting up, as the pad and the
//! seat's own tick drive it.
use larp_gpu::phonescreen::{self as screen, WIDE};
use phonemod_hle::settings::menu::{self, Share};
use phonemod_hle::settings::shop::{self, Screen, desk};

const NONE: [f32; 2] = [0.0; 2];

struct Pad(u64);

impl Pad {
    fn read(&mut self, held: u32) -> Share {
        self.0 += 1;
        menu::input(held, held != 0, self.0, NONE)
    }
    /// A press and its release.
    fn tap(&mut self, key: u32) {
        assert!(self.read(key) == Share::Nothing, "the title sees nothing of it");
        self.read(0);
        // (A second A at once is the pad's chatter.)
        std::thread::sleep(std::time::Duration::from_millis(270));
        desk::keep();
    }
}

#[test]
fn from_the_login_to_getting_up() {
    shop::offer(vec![shop::Entry { key: 1, name: "Banshee".into() }]);
    let mut pad = Pad(0);
    assert!(pad.read(0) == Share::All);
    // Not while the phone is out.
    shop::set_screen(Screen::Home);
    assert!(!desk::open(None, String::new()) && !desk::is_open());
    shop::set_screen(Screen::Away);
    assert!(desk::open(None, String::new()) && desk::is_open());
    assert!(!desk::open(None, String::new()), "it is open already");
    // The Y still held from the prompt is no press.
    assert!(pad.read(menu::SHOP_KEY) == Share::Nothing);
    pad.read(0);
    desk::clock(1_798_658_655);
    pad.tap(menu::CONFIRM);
    // Its picture is a whole screen, for our own window alone.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while screen::window_frame(false).is_none_or(|f| f.rgba.len() != (WIDE.0 * WIDE.1) as usize) {
        assert!(std::time::Instant::now() < until, "nothing drawn");
        std::thread::sleep(std::time::Duration::from_millis(20));
        desk::keep();
    }
    assert!(!screen::has_frame(), "never put on the phone");
    // Bank, by RIGHT, DOWN, DOWN; B out of it is the desktop again.
    for k in [menu::RIGHT, menu::DOWN, menu::DOWN, menu::CONFIRM, menu::BACK] {
        pad.tap(k);
        assert!(desk::is_open() && !desk::take_left());
    }
    // B there: he gets up. The held B is still not the title's.
    assert!(pad.read(menu::BACK) == Share::Nothing);
    assert!(!desk::is_open() && desk::take_left() && !desk::take_left());
    assert!(pad.read(menu::BACK) == Share::Nothing);
    pad.read(0);
    assert!(pad.read(menu::CONFIRM) == Share::All, "the pad is the title's again");
    pad.read(0);

    // The phone comes out: the computer goes, without him getting up.
    assert!(desk::open(None, String::new()));
    shop::set_screen(Screen::Home);
    assert!(!desk::is_open() && !desk::take_left());
    shop::set_screen(Screen::Away);

    // Nobody keeps it: the pad comes back by itself.
    assert!(desk::open(None, String::new()));
    std::thread::sleep(std::time::Duration::from_millis(2_300));
    assert!(!desk::is_open());
    pad.read(0);
    pad.read(0);
    assert!(pad.read(menu::CONFIRM) == Share::All);
    assert!(desk::open(None, String::new()), "and it opens again");
    desk::close();
}
