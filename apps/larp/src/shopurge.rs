//! Drunk, he has to go (the owner, 2026-12-30: "also add the ability to piss
//! and puke when drunk"). Both by what the title has for its own people:
//! "stand_pee" and "kneel_vomit_drunk" of its scenario types. He pisses
//! whenever the player presses the left trigger and Y together (the owner,
//! 2026-12-30: "pissing should be on demand"). As he stands the title's own
//! prompt shows the trigger, and Y while it is held ("like vanilla like when
//! you talk to people"). From level 3 on he also throws
//! up by himself now and then. B ends either early. Not in missions.

use crate::modaddr::Addr;
use crate::shop::{call, joaat};
use crate::shoppad;
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop as menu;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

type Pos = [f32; 3];

const GET_COORDS: Addr = Addr(0x3c0_9d00);
const GET_HEADING: Addr = Addr(0x3c0_9ed0);
const SPEED: Addr = Addr(0x3c0_a900);
const SCENARIO_AT: Addr = Addr(0x44c_8540);
const USING_SCENARIO: Addr = Addr(0x445_fc30);
const GROUND_Z: Addr = Addr(0x3e8_5910);
const GET_WANTED: Addr = Addr(0x3e8_85a0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Urge {
    Piss,
    Puke,
}

impl Urge {
    const fn kind(self) -> u32 {
        match self {
            Urge::Piss => joaat(b"stand_pee"),
            Urge::Puke => joaat(b"kneel_vomit_drunk"),
        }
    }
    /// How long he is at it, once down to it.
    const fn lasts(self) -> Duration {
        Duration::from_secs(match self {
            Urge::Piss => 11,
            Urge::Puke => 12,
        })
    }
}

/// He is to be at it this soon, or the next way is tried.
const BEGINS: Duration = Duration::from_secs(3);
/// Getting up again: so long no falling over and no talk (shopdrunk.rs).
const UP: Duration = Duration::from_secs(4);
/// He throws up as he stands or strolls (m/s), but no later than this.
const STROLLS: f32 = 1.2;
const PATIENCE: Duration = Duration::from_secs(20);
/// Slower than this (m/s) he stands: the prompt for the trigger shows.
const STANDS: f32 = 0.3;
const NAME: &str = "Nature calls";
const PISS: &str = "Take a piss";
/// Told once each time the game is started, if its prompts can't be shown.
const TIP: &str = "LT + Y   Take a piss";
static TOLD: AtomicBool = AtomicBool::new(false);
/// Seconds between two times he throws up by himself, at level 3 and 4.
const PUKES: [[u32; 2]; 2] = [[100, 200], [60, 140]];
/// And from that drunk to the first time.
const FIRST: [u32; 2] = [30, 60];

struct At {
    urge: Urge,
    way: usize,
    asked: Instant,
    held: Option<Instant>,
}

struct State {
    puke: Option<Instant>,
    at: Option<At>,
    /// He is getting up until then.
    up: Option<Instant>,
    said: Option<(&'static str, Instant)>,
}

impl State {
    const NEW: State = State { puke: None, at: None, up: None, said: None };

    /// The time he next throws up, by how drunk he is; `draw` gives a number
    /// between two.
    fn needs(&mut self, level: usize, now: Instant, draw: &mut dyn FnMut([u32; 2]) -> u32) {
        if level < 3 {
            self.puke = None;
        } else if self.puke.is_none() {
            self.puke = Some(now + Duration::from_secs(u64::from(draw(FIRST))));
        }
    }
}

static STATE: Mutex<State> = Mutex::new(State::NEW);

/// Another save.
pub(crate) fn forget() {
    menu::chord(false);
    shoppad::want([None; 2]);
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.puke.is_some() || s.at.is_some() || s.said.is_some() {
        *s = State::NEW;
        shopprompt::offer(Source::Drunk, None);
    }
}

/// The floor under his middle `z`, from what the ray `found`.
fn floor(z: f32, found: Option<f32>) -> f32 {
    found.filter(|f| (0.5..1.6).contains(&(z - f))).unwrap_or(z - 1.0)
}

/// # Safety
/// As `call`.
unsafe fn begin(image: usize, me: [u64; 2], a: &At, pos: Pos) {
    let (kind, no_end) = (u64::from(a.urge.kind()), u64::from((-1.0f32).to_bits()));
    // SAFETY: by contract.
    unsafe {
        // (At the place he stands, as the bed's. The cell after next: 1 puts
        // him in the pose at once, "a litte wonky" to the owner, 2026-12-30;
        // 0 has him go down to it, as at La Casita's bench. The scenario "in
        // place" never began on him.)
        let h = call(image + GET_HEADING, &[me[0], me[1]])[0] & 0xffff_ffff;
        // (His place is his middle, 1 m up; the scenario's is the floor. With the
        // middle he never got to it and was then put floating, 2026-12-30.)
        let at = |z: f32| [u64::from(pos[0].to_bits()) | u64::from(pos[1].to_bits()) << 32, u64::from(z.to_bits())];
        let (mut z, mut normal, m) = ([0u64; 4], [0u64; 4], at(pos[2]));
        let ok = call(image + GROUND_Z, &[m[0], m[1], z.as_mut_ptr() as u64, normal.as_mut_ptr() as u64])[0] & 0xff != 0;
        let floor = floor(pos[2], ok.then_some(f32::from_bits(z[0] as u32)));
        tracing::info!("drunk: {:?} asked (way {}): his middle {:.2}, the floor {floor:.2} (found {ok})", a.urge, a.way, pos[2]);
        let q = at(floor);
        call(image + SCENARIO_AT, &[me[0], me[1], kind, q[0], q[1], h, u64::from(u32::MAX), 0, u64::from(a.way == 1), 0, no_end, 0]);
    }
}

/// Every look of shopdrunk.rs; whether he is at it. `able`: on foot, up, not
/// in water, no mission.
///
/// # Safety
/// As `call`; `me` is the player's ped.
pub(crate) unsafe fn look(image: usize, me: [u64; 2], level: usize, able: bool, draw: &mut dyn FnMut([u32; 2]) -> u32) -> bool {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if [SCENARIO_AT, USING_SCENARIO, GET_COORDS, GET_HEADING, GET_WANTED, SPEED, GROUND_Z].into_iter().any(|f| image + f == 0) {
        return false;
    }
    // (Beside a buyer LT and Y are the sale's.)
    let mine = !crate::shopclock::standing() && crate::shoprooms::alley::beside().is_none();
    let pressed = menu::chord(able && level > 0 && mine);
    if level == 0 && s.at.is_none() && s.puke.is_none() && s.said.is_none() {
        shoppad::want([None; 2]);
        return false;
    }
    let now = Instant::now();
    s.needs(level, now, draw);
    if able && level > 0 && s.said.is_none() && shoppad::failed() && !TOLD.swap(true, Ordering::Relaxed) {
        s.said = Some((TIP, now + Duration::from_secs(8)));
    }
    let mut prompt = [None; 2];
    // SAFETY: by contract.
    unsafe {
        let using = call(image + USING_SCENARIO, &[me[0], me[1], 0])[0] & 0xff != 0;
        let r = call(image + GET_COORDS, &[me[0], me[1], 1]);
        let pos = [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)];
        if let Some(mut a) = s.at.take() {
            let mut on = true;
            if using && a.held.is_none() {
                tracing::info!("drunk: {:?} begins after {} ms (way {})", a.urge, a.asked.elapsed().as_millis(), a.way);
                (a.held, s.said) = (Some(now), Some(("Press B to stop.", now + Duration::from_secs(4))));
            }
            let over = a.held.is_some_and(|t| now >= t + a.urge.lasts());
            if !able || over || shopprompt::b_stops() {
                tracing::info!("drunk: {:?} ends (able {able}, over {over})", a.urge);
                if able {
                    crate::shoprooms::casita::lets_go(image, me);
                }
                (on, s.said, s.up) = (false, None, Some(now + UP));
            } else if a.held.is_some() && !using {
                (on, s.said, s.up) = (false, None, Some(now + UP));
            } else if a.held.is_none() && now >= a.asked + BEGINS {
                if a.way == 0 {
                    tracing::warn!("drunk: {:?} did not begin, trying the other way", a.urge);
                    (a.way, a.asked) = (1, now);
                    begin(image, me, &a, pos);
                } else {
                    tracing::warn!("drunk: {:?} does not begin here", a.urge);
                    crate::shoprooms::casita::lets_go(image, me);
                    on = false;
                }
            }
            s.at = on.then_some(a);
        } else {
            let free = able && level > 0 && !using && s.up.is_none();
            let speed = f32::from_bits(call(image + SPEED, &[me[0], me[1]])[0] as u32);
            prompt = prompts(free && mine && menu::screen() == menu::Screen::Away, menu::chord_trigger(), speed);
            let mut goes = None;
            if pressed && free {
                goes = Some(Urge::Piss);
            } else if free && s.puke.is_some_and(|t| now >= t + PATIENCE || now >= t && speed < STROLLS) && call(image + GET_WANTED, &[me[0], me[1]])[0] as i32 <= 0 {
                s.puke = Some(now + Duration::from_secs(u64::from(draw(PUKES[level.clamp(3, 4) - 3]))));
                goes = Some(Urge::Puke);
            }
            if let Some(urge) = goes {
                let a = At { urge, way: 0, asked: now, held: None };
                begin(image, me, &a, pos);
                s.at = Some(a);
                prompt = [None; 2];
            }
        }
    }
    shoppad::want(prompt);
    s.said = s.said.filter(|x| now < x.1);
    shopprompt::offer(Source::Drunk, s.said.map(|x| (0.0, x.0.to_owned())));
    s.up = s.up.filter(|t| now < *t);
    s.at.is_some() || s.up.is_some()
}

/// The prompts that show, as the title's at a bartender (the owner's picture,
/// 2026-12-30): the trigger with the name of it as he stands, and while it is
/// held Y with what to do as well.
fn prompts(free: bool, trigger: bool, speed: f32) -> shoppad::Want {
    [(free && (trigger || speed < STANDS)).then_some(NAME), (free && trigger).then_some(PISS)]
}

#[test]
fn he_stands_on_the_floor_and_the_trigger_comes_before_y() {
    assert_eq!([floor(11.0, Some(9.9)), floor(11.0, None), floor(11.0, Some(5.0)), floor(11.0, Some(f32::NAN))], [9.9, 10.0, 10.0, 10.0]);
    assert_eq!(prompts(true, false, 0.0), [Some(NAME), None]);
    assert_eq!(prompts(true, true, 3.0), [Some(NAME), Some(PISS)]);
    assert_eq!([prompts(true, false, 1.0), prompts(false, true, 0.0)], [[None; 2]; 2]);
}

#[test]
fn he_has_to_go_only_when_drunk() {
    assert_eq!((Urge::Piss.kind(), Urge::Puke.kind()), (0xa1fe_7ed0, 0x658f_a5e4));
    let (t0, mut s) = (Instant::now(), State::NEW);
    let at = |secs: u64| Some(t0 + Duration::from_secs(secs));
    let mut least = |r: [u32; 2]| r[0];
    for level in 0..3 {
        s.needs(level, t0, &mut least);
        assert_eq!(s.puke, None);
    }
    s.needs(3, t0, &mut least);
    assert_eq!(s.puke, at(30));
    // More drunk or later: the time stays; less: none.
    s.needs(4, t0 + Duration::from_secs(5), &mut least);
    assert_eq!(s.puke, at(30));
    s.needs(2, t0, &mut least);
    assert_eq!(s.puke, None);
    // The tip takes no Y from the title.
    assert!(!TIP.starts_with("Hold Y"));
}
