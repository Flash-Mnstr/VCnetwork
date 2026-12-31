//! Properly drunk (the owner, 2026-12-30: "the regular game doesnt let you get
//! drunk fully like with ragdoll physics like gta 4"). The title has all but
//! the falling: each drink adds to a number from 0 to 1, that wears off by
//! itself, gives a level from 0 to 4, and he sways and sees badly by it. Here
//! his legs give way now and then as he walks or runs, the more so the higher
//! the level, by the title's own ragdoll. And it lasts as it
//! does for a man (the owner: "make the drunk realistic time", after "should
//! last a whole day unless he eats"): `Hold` lets the number go by the clock
//! at the rate a body does (`AN_HOUR`); food or sleep ends it, by the times the
//! title keeps of both (shoprested.rs). Nothing is kept with the save.

use crate::modaddr::Addr;
use crate::shop::call;
pub(crate) use crate::shop::joaat;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// VI_GET_PED_DRUNK_LEVEL (ped 2) -> 0..4; _GET_PED_DRUNKNESS (ped 2) -> f32.
const LEVEL: Addr = Addr(0x4bc_c540);
const DRUNKNESS: Addr = Addr(0x4bc_f050);
/// VI_REQUEST_PED_RAGDOLL (ped 2, block*) -> whether it began. The block: the
/// way of falling (a name's hash), the shortest and the longest time in ms.
const FALL: Addr = Addr(0x4bd_49e0);
/// (ped 2) -> bool, all of these.
const RAGDOLL: Addr = Addr(0x4bd_1410);
const ON_FOOT: Addr = Addr(0x4bd_1280);
const SWIMMING: Addr = Addr(0x4bd_1ab0);
const CLIMBING: Addr = Addr(0x4bc_ff40);
const VAULTING: Addr = Addr(0x4bd_1cd0);
const FALLING: Addr = Addr(0x4bd_0500);
const JUMPING: Addr = Addr(0x4bd_0ea0);
const GETTING_UP: Addr = Addr(0x44c_0660);
const IN_WATER: Addr = Addr(0x3c0_e0a0);
/// GET_ENTITY_SPEED (entity 2) -> m/s.
const SPEED: Addr = Addr(0x3c0_a900);

/// _SET_PED_DRUNKNESS (ped 2, on, f32).
const SET: Addr = Addr(0x4bd_8c40);

/// What he says (the owner, 2026-12-30: "can you have jason say random drunk
/// lines when drunk"): lines the title has in his own voice, by their names'
/// hashes. DOES_CONTEXT_EXIST_FOR_THIS_PED (ped 2, hash, bool), tried once
/// each; PLAY_PED_AMBIENT_SPEECH_NATIVE (ped 2, block*) picks one of the
/// recordings at random -> whether it began; the others (ped 2) -> bool.
/// These are the ones of his 292 that could be named and fit: his own drunk
/// groan, small talk, his swearing (notes/speech/).
const HAS_LINE: Addr = Addr(0x4bf_3580);
const SAY: Addr = Addr(0x4bf_3050);
const TALKING: Addr = Addr(0x4bf_5580);
const IN_TALK: Addr = Addr(0x4bf_5e10);
const LINES: [&[u8]; 8] = [
    b"DRUNK_GROAN",
    b"INTERACT_SMALL_TALK_INTRO",
    b"GENERIC_CURSE_MED",
    b"GENERIC_CURSE_HIGH",
    b"GENERIC_AGREE",
    b"GENERIC_SHOCKED_MED",
    b"INTERACT_DOG_WHISTLE",
    b"KNOCK_OVER_PED",
];
/// Seconds between two lines, by the level.
const SAYS: [[u32; 2]; 5] = [[0, 0], [70, 150], [40, 90], [25, 60], [15, 40]];

const HOUR: i64 = 3600;
/// What goes in an hour of the clock. A body gets rid of 0.015 % of alcohol
/// in the blood an hour; at 0.15 to 0.20 % one falls over. The title's 1.0 is
/// taken for 0.20: thirteen hours from there to none.
const AN_HOUR: f32 = 0.015 / 0.20;
/// It falls this fast (a second) once he ate, and faster than that second
/// number only when the title itself takes it from him.
const EATEN: f32 = 0.05;
const TAKEN: f32 = 0.02;
/// The time of a meal and a drink so close are one thing: a drink.
const APART: Duration = Duration::from_secs(12);

static SOBER_UP: AtomicBool = AtomicBool::new(false);
/// He ate or slept in one of the mod's homes.
pub(crate) fn sober_up() {
    SOBER_UP.store(true, Ordering::Relaxed);
}

/// Keeps him drunk.
struct Hold {
    /// How drunk he is to be.
    much: f32,
    /// What was left in the title at the last look, and the clock then.
    last: Option<(f32, i64)>,
    drank: Option<Instant>,
    /// The title's times of his last sleep and meal; a new meal seen.
    times: Option<(u32, u32)>,
    meal: Option<Instant>,
    /// He ate: it goes.
    over: bool,
}

impl Hold {
    const NONE: Hold = Hold { much: 0.0, last: None, drank: None, times: None, meal: None, over: false };

    /// The title has `v` now, `secs` after the last look: what to set.
    fn look(&mut self, v: f32, clock: i64, secs: f32, now: Instant) -> Option<f32> {
        if !v.is_finite() || clock <= 0 {
            return None;
        }
        let (last, then) = self.last.unwrap_or((v, clock));
        // (What was soaked up since the last look, less what went meanwhile.)
        if v > last + 0.0005 || self.much == 0.0 && v > 0.005 {
            // A drink.
            (self.much, self.drank, self.over) = (v.max(self.much).min(1.0), Some(now), false);
        } else if self.much == 0.0 {
            self.last = None;
            return None;
        } else if v <= 0.001 && last > 0.03 {
            // The title made him sober: he slept, died or was arrested.
            tracing::info!("drunk: the title made him sober");
            *self = Hold::NONE;
            return None;
        } else if clock - then < HOUR / 2 && last - v > TAKEN * secs {
            self.much = v;
        }
        if self.over {
            self.much -= EATEN * secs;
        }
        self.much -= AN_HOUR * (clock - then).max(0) as f32 / HOUR as f32;
        let to = self.much;
        if to <= 0.005 || clock < then {
            tracing::info!("drunk: sober again{}", if self.over { ", he ate" } else { "" });
            *self = Hold::NONE;
            return Some(0.0);
        }
        self.last = Some((to, clock));
        ((to - v).abs() > 0.0005).then_some(to)
    }

    /// The title's times of his last sleep and meal, as they read now.
    fn at(&mut self, times: Option<(u32, u32)>, now: Instant) {
        let Some(t) = times else { return };
        if let Some(was) = self.times.replace(t) {
            if t.0 != was.0 {
                self.over = true;
                tracing::info!("drunk: he slept");
            }
            if t.1 != was.1 {
                self.meal = Some(now);
            }
        }
        if self.meal.is_some_and(|m| now >= m + APART) {
            let m = self.meal.take().unwrap_or(now);
            let drink = self.drank.is_some_and(|d| d + APART >= m);
            tracing::info!("drunk: the title counts a meal{}", if drink { ", but it was a drink" } else { "" });
            self.over |= !drink;
        }
    }
}

/// What SAY is told, by 32-bit words (read in the title at 0x4c0d280 and
/// 0x2aaa9e0): 2, 3 a POINTER to the line's name, or none; 4 the line's hash,
/// taken before the name when it is there; 5 another voice's hash, or 0; 7 the
/// hash of how it is said. dev302 had the hash where the pointer goes: the
/// title read from it, faulted and stood still (2026-12-30 06:17 UTC).
pub(crate) fn to_say(line: u32) -> [u64; 32] {
    let mut block = [0u64; 32];
    block[2] = u64::from(line);
    block[3] = u64::from(joaat(b"SPEECH_PARAMS_FORCE")) << 32;
    block
}

#[test]
fn a_line_is_never_given_as_a_pointer() {
    let b = to_say(0x2781_3be2);
    let word = |i: usize| (b[i / 2] >> (i % 2 * 32)) as u32;
    assert_eq!([2, 3, 4, 5, 6, 7].map(word), [0, 0, 0x2781_3be2, 0, 0, 0xf85d_d899]);
    assert!(b[0] == 0 && b[4..].iter().all(|v| *v == 0));
}

const LOOK: Duration = Duration::from_millis(250);
const SOBER_LOOK: Duration = Duration::from_secs(1);
/// He walks from here on, and runs from there.
const WALKS: f32 = 0.7;
const RUNS: f32 = 3.2;

/// For a level: how often in a hundred seconds he falls walking and running,
/// how long he lies (ms), and how long he is let be after it (s).
struct Drunk {
    walks: u32,
    runs: u32,
    lies: [u32; 2],
    rest: u64,
}
const DRUNK: [Drunk; 5] = [
    Drunk { walks: 0, runs: 0, lies: [0, 0], rest: 0 },
    Drunk { walks: 0, runs: 0, lies: [0, 0], rest: 0 },
    Drunk { walks: 3, runs: 8, lies: [900, 2_000], rest: 12 },
    Drunk { walks: 7, runs: 18, lies: [1_300, 3_200], rest: 8 },
    Drunk { walks: 13, runs: 33, lies: [2_000, 5_000], rest: 6 },
];

struct State {
    look: Option<Instant>,
    rest: Option<Instant>,
    level: usize,
    falls: u32,
    seed: u32,
    hold: Hold,
    held: Option<Instant>,
    says: Option<Instant>,
    /// Those of `LINES` his voice has, once tried; the last one said.
    lines: Option<Vec<u32>>,
    said: u32,
    lines_said: u32,
}

static STATE: Mutex<State> = Mutex::new(State { look: None, rest: None, level: 0, falls: 0, seed: 0x9e37_79b9, hold: Hold::NONE, held: None, says: None, lines: None, said: 0, lines_said: 0 });

impl State {
    /// 0 to `n` - 1.
    fn roll(&mut self, n: u32) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed % n.max(1)
    }

    /// Whether he goes down at this look, and for how long; `often` is the
    /// setting, 100 as made.
    fn falls(&mut self, speed: f32, often: u32) -> Option<[u32; 2]> {
        let d = &DRUNK[self.level.min(4)];
        let each = if speed >= RUNS { d.runs } else if speed >= WALKS { d.walks } else { 0 };
        // (Per 100 s, a look is a quarter of one.)
        if self.roll(40_000) >= each * often {
            return None;
        }
        let ms = d.lies[0] + self.roll(d.lies[1] - d.lies[0] + 1);
        Some([ms, ms + 1_500])
    }

    /// Whether he is to say something at this look; `often` is the setting.
    fn talks(&mut self, now: Instant, often: u32) -> bool {
        let [least, most] = SAYS[self.level.min(4)];
        if most == 0 || often == 0 {
            self.says = None;
            return false;
        }
        let due = self.says.is_some_and(|t| now >= t);
        if due || self.says.is_none() {
            let secs = least + self.roll(most - least + 1);
            self.says = Some(now + Duration::from_millis(u64::from(secs) * 100_000 / u64::from(often)));
        }
        due
    }

    /// One of his lines, not the last one again.
    fn line(&mut self) -> Option<u32> {
        let all = self.lines.as_ref()?;
        let left: Vec<u32> = all.iter().copied().filter(|&l| l != self.said || all.len() == 1).collect();
        let i = self.roll(left.len() as u32) as usize;
        self.said = left.get(i).copied()?;
        Some(self.said)
    }
}

/// # Safety
/// On the script thread; `original` gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if s.look.is_some_and(|t| now < t) || image + LEVEL == 0 {
        return;
    }
    s.look = Some(now + if s.level == 0 { SOBER_LOOK } else { LOOK });
    if !crate::modsave::ready() {
        // Another save: what he drank in this one is over.
        s.hold = Hold::NONE;
        crate::shopurge::forget();
        crate::shoprested::watch(false);
        return;
    }
    // SAFETY: by contract; each takes his ped, the last one a block of ours.
    unsafe {
        let me = call(original, &[]);
        if me[0] == 0 && me[1] == 0 {
            return;
        }
        let him = |f: Addr| call(image + f, &[me[0], me[1]])[0];
        let level = (him(LEVEL) as u32).min(4) as usize;
        if level != s.level {
            tracing::info!("drunk: level {} -> {level} ({:.2}), fell {} times", s.level, f32::from_bits(him(DRUNKNESS) as u32), s.falls);
            if s.level == 0 {
                s.seed = (now.elapsed().subsec_nanos() ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos())) | 1;
                s.falls = 0;
            }
            s.level = level;
        }
        // It lasts. A mission has its own way with him: it goes on after it.
        let ate = SOBER_UP.swap(false, Ordering::Relaxed);
        let secs = s.held.replace(now).map_or(0.25, |t| now.duration_since(t).as_secs_f32()).clamp(0.0, 5.0);
        if crate::shopconfig::int(crate::shopconfig::K::DRUNK_REAL) == 0 || image + SET == 0 {
            s.hold = Hold::NONE;
        } else if crate::shopweather::mission() {
            s.hold.last = None;
        } else {
            s.hold.over |= ate && s.hold.much > 0.0;
            if s.hold.much > 0.0 {
                s.hold.at(crate::shoprested::times(), now);
            }
            let v = f32::from_bits(him(DRUNKNESS) as u32);
            if let Some(to) = s.hold.look(v, crate::shopclock::epoch(image), secs, now) {
                call(image + SET, &[me[0], me[1], 1, u64::from(to.to_bits())]);
            }
        }
        crate::shoprested::watch(s.hold.much > 0.0);
        // He has to go.
        if crate::shopconfig::int(crate::shopconfig::K::DRUNK_URGES) != 0 {
            let up = level > 0 && him(ON_FOOT) & 0xff != 0 && ![RAGDOLL, SWIMMING, CLIMBING, VAULTING, FALLING, JUMPING, GETTING_UP, IN_WATER].into_iter().any(|f| him(f) & 0xff != 0) && !crate::shopweather::mission();
            let st = &mut *s;
            if crate::shopurge::look(image, [me[0], me[1]], level, up, &mut |r| r[0] + st.roll(r[1] - r[0] + 1)) {
                return;
            }
        } else {
            crate::shopurge::forget();
        }
        let talks = crate::shopconfig::get(crate::shopconfig::K::DRUNK_TALKS).max(0.0) as u32;
        if s.talks(now, talks) && [HAS_LINE, SAY, TALKING, IN_TALK].into_iter().all(|f| image + f != 0) && !crate::shopweather::mission() && [SWIMMING, IN_WATER, TALKING, IN_TALK].into_iter().all(|f| him(f) & 0xff == 0) {
            if s.lines.is_none() {
                let has: Vec<u32> = LINES.iter().map(|n| joaat(n)).filter(|&l| call(image + HAS_LINE, &[me[0], me[1], u64::from(l), 1])[0] & 0xff != 0).collect();
                tracing::info!("drunk: {} of {} kinds of line are in his voice", has.len(), LINES.len());
                s.lines = Some(has);
            }
            if let Some(line) = s.line() {
                let mut block = to_say(line);
                let said = call(image + SAY, &[me[0], me[1], block.as_mut_ptr() as u64])[0] & 0xff != 0;
                s.lines_said += 1;
                if s.lines_said <= 10 || !said {
                    tracing::info!("drunk: he says {line:08x} at level {level}: {said}");
                }
            }
        }
        let often = crate::shopconfig::get(crate::shopconfig::K::DRUNK_FALLS).max(0.0) as u32;
        if level == 0 || often == 0 || image + FALL == 0 || s.rest.is_some_and(|t| now < t) {
            return;
        }
        let Some([least, most]) = s.falls(f32::from_bits(him(SPEED) as u32), often) else { return };
        if him(ON_FOOT) & 0xff == 0 || [RAGDOLL, SWIMMING, CLIMBING, VAULTING, FALLING, JUMPING, GETTING_UP, IN_WATER].into_iter().any(|f| him(f) & 0xff != 0) || crate::shopweather::mission() {
            return;
        }
        let mut block = [0u64; 32];
        block[0] = u64::from(joaat(b"relax")) | u64::from(least) << 32;
        block[1] = u64::from(most);
        let went = call(image + FALL, &[me[0], me[1], block.as_mut_ptr() as u64])[0] & 0xff != 0;
        s.rest = Some(now + Duration::from_millis(u64::from(most)) + Duration::from_secs(DRUNK[level].rest));
        s.falls += u32::from(went);
        if s.falls <= 5 || !went {
            tracing::info!("drunk: down for {least} ms at level {level}: {went}");
        }
    }
}

#[test]
fn he_falls_more_the_more_he_had_and_never_sober_or_standing() {
    assert_eq!(joaat(b"relax"), 0x4349_e22b);
    let mut s = State { look: None, rest: None, level: 0, falls: 0, seed: 77, hold: Hold::NONE, held: None, says: None, lines: None, said: 0, lines_said: 0 };
    // Falls in 10,000 s of looks.
    let mut count = |level: usize, speed: f32, often: u32| {
        s.level = level;
        (0..40_000).filter_map(|_| s.falls(speed, often)).inspect(|t| {
            let d = &DRUNK[level];
            assert!((d.lies[0]..=d.lies[1]).contains(&t[0]) && t[1] > t[0]);
        }).count()
    };
    assert_eq!((count(0, 5.0, 300), count(4, 0.0, 300), count(1, 5.0, 100), count(4, 5.0, 0)), (0, 0, 0, 0));
    let run: Vec<usize> = (2..5).map(|l| count(l, 5.0, 100)).collect();
    let walk: Vec<usize> = (2..5).map(|l| count(l, 1.5, 100)).collect();
    assert!(run.windows(2).all(|w| w[0] < w[1]) && walk.windows(2).all(|w| w[0] < w[1]), "{run:?} {walk:?}");
    assert!((2_700..3_900).contains(&run[2]), "{run:?}");
    assert!(count(4, 5.0, 300) > 2 * run[2]);
}

#[test]
fn it_wears_off_as_in_a_man_unless_he_eats() {
    let t0 = Instant::now();
    let after = |s: u64| t0 + Duration::from_secs(s);
    let mut h = Hold::NONE;
    // Sober: nothing is touched.
    assert_eq!(h.look(0.0, 100, 0.25, t0), None);
    // Three drinks, each soaked up over a few looks; the title wears it off.
    let (mut v, mut clock) = (0.0f32, 1_000);
    for i in 0..60 {
        v += if i % 20 < 5 { 0.04 } else { -0.0002 };
        clock += 8;
        if let Some(to) = h.look(v, clock, 0.25, after(i)) { v = to; }
    }
    assert!((v - 0.6).abs() < 0.02, "{v}");
    // He waits four hours: a tenth less for each and a bit.
    clock += 4 * HOUR;
    v = h.look(0.2, clock, 0.25, after(61)).unwrap();
    assert!((v - 0.3).abs() < 0.02, "{v}");
    // Hour by hour or in one go is the same, and then he is sober.
    v = h.look(v, clock + 2 * HOUR, 0.25, after(62)).unwrap();
    assert!((v - 0.15).abs() < 0.02, "{v}");
    assert_eq!(h.look(v, clock + 5 * HOUR, 0.25, after(63)), Some(0.0));
    assert_eq!(h.much, 0.0);
    // From as drunk as he gets: the night and half the morning.
    let mut h = Hold::NONE;
    let (mut v, mut t) = (1.0, 0);
    h.look(v, 1, 0.25, t0);
    while h.much > 0.0 { t += 8; v = h.look(v, 1 + t, 0.25, t0).unwrap_or(v); }
    assert!((13 * HOUR..=14 * HOUR).contains(&t), "{t}");
    // A drink the title counts as a meal is none; food is.
    let mut h = Hold::NONE;
    h.look(0.5, 1_000, 0.25, t0);
    h.at(Some((1, 1)), t0);
    h.at(Some((1, 2)), after(2));
    h.at(Some((1, 2)), after(20));
    assert!(!h.over);
    h.at(Some((1, 3)), after(40));
    h.at(Some((1, 3)), after(60));
    assert!(h.over);
    let mut n = 0;
    let mut v = 0.5;
    while h.much > 0.0 { v = h.look(v, 1_100, 0.25, after(61)).unwrap_or(v); n += 1; assert!(n < 100); }
    assert_eq!(v, 0.0);
    // Sleep, and what the title does itself.
    h.look(0.5, 1_000, 0.25, t0);
    h.at(Some((1, 1)), t0);
    h.at(Some((2, 1)), t0);
    assert!(h.over);
    let mut h = Hold::NONE;
    h.look(0.5, 1_000, 0.25, t0);
    assert_eq!((h.look(0.0, 1_010, 0.25, t0), h.much), (None, 0.0));
}

#[test]
fn he_talks_more_the_more_he_had() {
    let t0 = Instant::now();
    let count = |level: usize, often: u32| {
        let mut s = State { look: None, rest: None, level, falls: 0, seed: 77, hold: Hold::NONE, held: None, says: None, lines: None, said: 0, lines_said: 0 };
        (0..40_000u64).filter(|i| s.talks(t0 + Duration::from_millis(i * 250), often)).count()
    };
    let n: Vec<usize> = (0..5).map(|l| count(l, 100)).collect();
    assert!(n[0] == 0 && n.windows(2).all(|w| w[0] < w[1]) && n[4] < 700, "{n:?}");
    assert!(count(4, 200) > n[4] * 3 / 2 && count(4, 0) == 0);
    let mut s = State { look: None, rest: None, level: 4, falls: 0, seed: 77, hold: Hold::NONE, held: None, says: None, lines: Some(vec![1, 2, 3]), said: 0, lines_said: 0 };
    let l: Vec<u32> = (0..60).filter_map(|_| s.line()).collect();
    assert!(l.len() == 60 && l.windows(2).all(|w| w[0] != w[1]) && [1, 2, 3].iter().all(|x| l.contains(x)));
    s.lines = Some(vec![]);
    assert_eq!(s.line(), None);
}
