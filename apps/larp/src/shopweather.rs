//! The Weather app's script side: which kinds of weather the title has, which
//! it is, and the change he asks for. The title goes back to its own weather
//! after half a minute (log of 2026-12-22, 19:58), so what was asked for is
//! frozen once it is there, and asked for again if it goes; but not while a
//! mission seems to be on, which gets its own.
//!
//! Dynamic weather (a switch, kept with the save, tag `weather`) makes such a
//! change by itself every few hours of the title's clock, each kind leading
//! to its likely next ones (`NEXT`); never while a mission or a cutscene
//! seems to be on, and a hurricane of ours ends when one begins. A hurricane comes out of a storm, an hour after its
//! warning, and brings the sea up over the low streets while it lasts
//! (`Surge`), with high waves.
//!
//! A hurricane takes half a day of the title's (`PARTS`; the owner,
//! 2026-12-30: "just transistion into short storm then hurricane it should
//! last half the day"; it was a whole day with an eye before): a short storm,
//! the hurricane, and out.
//! The power goes out (shoppower.rs) and the streets round him flood
//! (shopflood.rs). It stands still for a mission and goes on after it.

use crate::modaddr::Addr;
use crate::shop::{call, joaat};
use crate::shophud::read;
use larp_hle::settings::shop::chat::{Contact, Line, Sticker, Who};
use larp_hle::settings::shop::{self as menu, weather::{self, DYNAMIC, HAARP, KINDS, View, locked}};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// Handlers and globals of build 1794606036. Calls and layout: VISE (MIT,
// Copyright (c) 2026 letilav0), docs/re-deep/weather-time-water.
/// SET_WEATHER_TYPE (type, at once, keep, blend, f32 seconds, lock, dry).
const SET: Addr = Addr(0x3e9_20d0);
/// GET_CURR_WEATHER_STATE (u32 out, u32 out, f32 out).
const GET: Addr = Addr(0x3e8_89d0);
const CLEAR_OVERRIDE: Addr = Addr(0x3e8_30b0);
const CLEAR_KEPT: Addr = Addr(0x3e8_3470);
/// The loaded types: their count, and 0x38 bytes further a pointer to records
/// of 0x38 bytes that begin with the type.
const TYPES: Addr = Addr(0xab4_5e80);

const BLEND: f32 = 6.0;
/// The blend should show in the state by then; else the change is made at once.
const CHECK: Duration = Duration::from_secs(3);

struct Pending {
    kind: usize,
    hash: u32,
    at: Instant,
}

/// What follows each kind (a place in KINDS), and how likely.
/// (About 12 % of the time wet, a quarter of an hour of playing at once, and a
/// hurricane every 18 days. It was 30 %, 40 minutes and nine days: "it feels
/// like it rains a lot", 2026-12-23.)
const NEXT: [&[(usize, u32)]; KINDS.len()] = [
    &[(1, 3), (2, 2), (3, 2)],
    &[(2, 4), (3, 5)],
    &[(1, 4), (3, 5), (5, 1)],
    &[(1, 4), (2, 3), (4, 4), (6, 3)],
    &[(3, 3), (6, 5), (7, 2)],
    &[(1, 2), (3, 3)],
    &[(3, 4), (1, 2), (7, 3)],
    &[(3, 4), (6, 2), (4, 1), (HURRICANE, 1)],
    &[(6, 3), (4, 2)],
    &[],
    &[],
];
/// How long each kind stays: at least, and at most (hours of the title's).
fn stays(kind: usize) -> (i64, i64) {
    match kind {
        1 | 2 => (3, 7),
        6 | 7 => (1, 3),
        HURRICANE => (2, 4),
        _ => (2, 5),
    }
}
const HURRICANE: usize = 8;
/// The parts of our hurricane: from which minute of the clock on (two real
/// seconds), the weather, the sea (0-12), and the share of the map without power.
struct Part {
    from: i64,
    kind: usize,
    sea: Option<u64>,
    dark: f32,
    name: &'static str,
}
const fn part(from: i64, kind: usize, sea: Option<u64>, dark: f32, name: &'static str) -> Part {
    Part { from, kind, sea, dark, name }
}
impl Part {
    /// In all of it but the rain at the end (shopchaos.rs).
    fn wild(&self) -> bool {
        self.kind != 6
    }
}

/// Whether people go wild now.
static CHAOS: AtomicBool = AtomicBool::new(false);
pub(crate) fn wild() -> bool {
    CHAOS.load(Ordering::Relaxed)
}
const PARTS: [Part; 4] = [
    part(0, 7, Some(9), 0.0, "Storm, the water rises"),
    part(30, HURRICANE, Some(BEAUFORT), 1.0, "Hurricane, the lights go out"),
    part(10 * 60 + 30, 7, Some(9), 1.0, "Storm, the last of the water"),
    part(11 * 60 + 15, 6, None, 0.0, "Rain, the lights come back"),
];
const STORM_ENDS: i64 = 12 * 60;

/// The water over the roads round him, in metres: as the hurricane begins,
/// and at its highest, halfway (the owner, 2026-12-30: "during the half part
/// of the hurricane water level should rise higher than it is and settle
/// slowly for the remaining half").
const DEEP: f32 = 1.2;
const DEEPEST: f32 = 2.1;

/// `min` minutes in: how much of the way up the sea is, and how deep the
/// roads are to be then.
fn tide(min: f32) -> (f32, f32) {
    let (begins, half, dry) = (PARTS[1].from as f32, STORM_ENDS as f32 / 2.0, PARTS[3].from as f32);
    if min < begins {
        (0.5, DEEP)
    } else if min < half {
        (1.0, DEEP + (DEEPEST - DEEP) * (min - begins) / (half - begins))
    } else if min < dry {
        (1.0, DEEPEST * (dry - min) / (dry - half))
    } else {
        (0.0, 0.0)
    }
}

/// Which part it is after `secs`, or none before and after it.
fn part_at(secs: i64) -> Option<usize> {
    (0..STORM_ENDS * 60).contains(&secs).then(|| PARTS.iter().rposition(|p| secs >= p.from * 60)).flatten()
}

/// Our hurricane: when it began (the mod's clock), and the part shown now.
struct Storm {
    began: i64,
    shown: Option<usize>,
    /// The clock at the last look.
    seen: Option<i64>,
}

impl Storm {
    /// Whether the clock went on by much at once (he waited or slept, or it
    /// is a loaded game's): what the part brings is to be there soon then.
    fn jumped(&mut self, clock: i64) -> bool {
        let was = self.seen.replace(clock).unwrap_or(self.began);
        clock - was >= HOUR / 2
    }
}

/// The alert: a text of the game's own look ("like the ingame text bubble") for
/// a minute, with the sound of a phone's emergency alert ("sound 30 seconds").
const ALERT_TITLE: &str = "Extreme alert";
const ALERT: &str = "Leonida Weather Service: STORM SURGE WARNING. Danger of life-threatening flooding. A hurricane is about to hit. Get off the streets and away from the water. Follow evacuation orders.";
const ALERT_SHOWS: Duration = Duration::from_secs(60);
#[cfg_attr(not(windows), allow(dead_code))]
const ALERT_SOUNDS: f32 = 30.0;
/// The sound goes on while this is so.
static ALARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// "Aug 20, 5:04 PM", of seconds since 1970.
fn stamp(clock: i64) -> String {
    let (days, min) = (clock.div_euclid(86_400), clock.rem_euclid(86_400) / 60);
    // (Hinnant's days to a date.)
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = ["Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "Jan", "Feb"][mp as usize];
    let h = min / 60;
    format!("{month} {}, {}:{:02} {}", doy - (153 * mp + 2) / 5 + 1, (h + 11) % 12 + 1, min % 60, if h < 12 { "AM" } else { "PM" })
}

/// The alerts kept in Messages, the last few, by the clock; and how many he
/// has not read (the owner, 2026-12-30: "add the warning to the text message").
static KEPT: Mutex<(Vec<i64>, u32)> = Mutex::new((Vec::new(), 0));
const KEEPS: usize = 5;

/// The alerts' thread in Messages, with `shown`: it is on the screen. None
/// before the first.
pub(crate) fn contact(shown: bool) -> Option<Contact> {
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if shown {
        k.1 = 0;
    }
    let line = |who, text| Line { who, text, sticker: Sticker::None };
    (!k.0.is_empty()).then(|| Contact { name: ALERT_TITLE, photo: None, status: "Leonida Weather Service", near: false, lines: k.0.iter().flat_map(|&c| [line(Who::Note, crate::shoprooms::alley::kept(stamp(c))), line(Who::Friend, ALERT)]).collect(), replies: vec![], unread: k.1, typing: false })
}

fn keep(clock: i64) {
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    k.0.push(clock);
    let over = k.0.len().saturating_sub(KEEPS);
    k.0.drain(..over);
    k.1 = (k.1 + 1).min(KEEPS as u32);
}

fn alarm(clock: i64) {
    quiet();
    keep(clock);
    // (With the phone in his hand, or without the game's bubbles: the card.)
    let bubble = crate::shoppopup::alert(ALERT_TITLE, crate::shopcontacts::portrait("weather"), ALERT, ALERT_SHOWS.as_millis() as u64);
    if !bubble {
        weather::set_alert(ALERT_TITLE, &format!("{ALERT}\n{}", stamp(clock)), ALERT_SHOWS);
    }
    tracing::info!("weather: the alert goes off, as the game's own text: {bubble}");
    ALARMED.store(true, std::sync::atomic::Ordering::Release);
    #[cfg(windows)]
    casino::alarm(ALERT_SOUNDS, || ALARMED.load(std::sync::atomic::Ordering::Acquire));
}

/// The alert is seen, or over: nothing of it stays.
fn quiet() {
    if ALARMED.swap(false, std::sync::atomic::Ordering::AcqRel) {
        crate::shoppopup::end(ALERT_TITLE);
    }
    weather::clear_alert();
}
const HOUR: i64 = 3_600;
/// A mission is taken to go on this long after its objective last showed.
const BUSY_FOR: Duration = Duration::from_secs(90);
/// Before a hurricane of dynamic weather: longer, for a mission shows its
/// objective only now and then.
const CALM_FOR: Duration = Duration::from_secs(300);
/// The title's record of a mission's display lies just before that of its
/// objective line (shophud.rs HUD_LOG): bytes 0x18d-0x1a4 are what it shows.
const OBJECTIVE: Addr = Addr(0x9e2_4de8);
/// How often the weather is looked at. A weather that was set stays by itself:
/// the title's cycle stands still while one is forced (Kerosene's notes, MIT,
/// ACDevkit), and the launcher's watchdog only has to see the flag blink
/// (`flag_down`). (It was looked at on every call, 1,700 a second, for a tenth
/// of the game's time; in the owner's 8 minutes of hurricane it never went:
/// 2026-12-23.)
const LOOK: Duration = Duration::from_millis(250);
/// The sea rises in steps of these.
const LOOK_SEA: Duration = Duration::from_millis(100);
/// GET_ENTITY_COORDS (entity 2, alive).
const COORDS: Addr = Addr(0x3c0_9d00);
const CUTSCENE: Addr = Addr(0x4bf_56c0);
/// The byte of SET_MISSION_FLAG.
const ON_MISSION: Addr = Addr(0x9e4_0e38);
/// _SET_WEATHER_TYPE_FROZEN (bool).
const FREEZE: Addr = Addr(0x3e9_1fc0);

/// Dynamic weather: kept as `on` alone.
#[derive(Default)]
struct Auto {
    on: bool,
    /// The kind it is at, and when (the title's clock) the next one comes.
    at: usize,
    next: Option<(usize, i64)>,
    /// The hurricane that comes next is announced.
    warned: bool,
    seed: u64,
    busy: Option<Instant>,
    /// When a mission last seemed to be on.
    mission: Option<Instant>,
}

impl Auto {
    fn roll(&mut self, n: u32) -> u32 {
        // (SplitMix64.)
        self.seed = self.seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.seed;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ z >> 31) % u64::from(n.max(1))) as u32
    }

    /// Which kind comes after `at`, of those the title has.
    fn after(&mut self, at: usize, has: &[bool]) -> Option<usize> {
        let ways: Vec<(usize, u32)> = NEXT[at].iter().copied().filter(|w| has[w.0]).collect();
        let mut n = self.roll(ways.iter().map(|w| w.1).sum());
        ways.iter().find(|w| { let here = n < w.1; if !here { n -= w.1; } here }).map(|w| w.0)
    }

    /// The next change, when what it is now has had its time.
    fn plan(&mut self, now: i64, has: &[bool]) {
        let at = self.at;
        let (least, most) = stays(at);
        let wait = least * HOUR + i64::from(self.roll(((most - least) * HOUR) as u32));
        self.next = self.after(at, has).map(|k| (k, now + wait));
        self.warned = false;
    }

    /// What is due at `now`: a warning to give, or a change to make.
    fn due(&mut self, now: i64, has: &[bool]) -> Due {
        let Some((kind, when)) = self.next else {
            self.plan(now, has);
            return Due::Nothing;
        };
        // (The date went back: another save. Or on by days: asleep.)
        if when > now + 8 * HOUR {
            self.plan(now, has);
            return Due::Nothing;
        }
        if kind == HURRICANE && !self.warned && now >= when - HOUR {
            // Always an hour from the warning, also when he slept through it.
            self.warned = true;
            self.next = Some((kind, now + HOUR));
            return Due::Warning;
        }
        if now < when {
            return Due::Nothing;
        }
        let over = self.at == HURRICANE;
        self.at = kind;
        self.plan(now, has);
        Due::Change(kind, over)
    }
}

#[derive(Debug, PartialEq)]
enum Due {
    Nothing,
    Warning,
    /// To this kind; whether a hurricane ends with it.
    Change(usize, bool),
}

/// _SET_GLOBAL_WATER_HEIGHT_OFFSET (f32 metres), on all of the title's water;
/// _OVERRIDE_OCEAN_BEAUFORT_SCALE (0-12, or -1 for its own; at once).
const SEA_UP: Addr = Addr(0x4a8_faf0);
const WAVES: Addr = Addr(0x4a8_c360);
/// How high the sea comes, how long it takes to, and to go.
/// (15 ft: hurricane Ian's at Fort Myers Beach.)
const SURGE: f32 = 4.5;
const RISES: f32 = 60.0;
const FALLS: f32 = 75.0;
const BEAUFORT: u64 = 12;

/// It goes no higher than this to reach the streets he is on (but for what
/// they get deeper than `DEEP`).
const HIGHEST: f32 = 7.5;

/// How high the sea is to go: `share` of the way to where the roads round him,
/// at `streets`, are `deep` under water; at least `sea`, which goes with `deep`.
fn target((share, deep): (f32, f32), sea: f32, streets: Option<f32>) -> f32 {
    if sea <= 0.0 || share <= 0.0 {
        return 0.0;
    }
    let over = (deep - DEEP).max(0.0);
    let sea = sea * (deep / DEEP).min(1.0) + over;
    let reach = streets.filter(|z| z + DEEP - 0.3 <= HIGHEST).map(|z| z + deep - 0.3);
    share * reach.map_or(sea, |z| z.max(sea))
}

/// The storm surge: the sea's height over its own now, and what is set.
struct Surge {
    up: f32,
    waves: Option<u64>,
    /// The roads' height round him, and when it was looked at.
    streets: Option<f32>,
    /// What was read of them, one place at a time.
    read: [Option<[f32; 3]>; 5],
    turn: usize,
    /// The roads' height it goes by now, and when the sea's was last said.
    road: Option<f32>,
    said: Option<Instant>,
    /// The height the log has.
    told: f32,
    /// Until then it goes much faster: the clock was put on.
    quick: Option<Instant>,
    asked: Option<Instant>,
    at: Option<Instant>,
    /// Another load: all of it back at once.
    drop: bool,
}

impl Surge {
    /// The height after `secs`, going to `to`.
    fn step(up: f32, to: f32, secs: f32) -> f32 {
        if up < to { (up + SURGE / RISES * secs).min(to) } else { (up - SURGE / FALLS * secs).max(to) }
    }

    fn still(&self) -> bool {
        self.up == 0.0 && self.waves.is_none()
    }

    /// # Safety
    /// As `call`, on the script thread.
    unsafe fn tick(&mut self, image: usize, to: f32, waves: Option<u64>, now: Instant) {
        if image + SEA_UP == 0 || image + WAVES == 0 {
            return;
        }
        let secs = self.at.replace(now).map_or(0.0, |t| now.duration_since(t).as_secs_f32()).min(1.0) * if self.quick.is_some_and(|t| now < t) { 30.0 } else { 1.0 };
        let was = self.up;
        self.up = if std::mem::take(&mut self.drop) { 0.0 } else { Surge::step(self.up, to, secs) };
        // SAFETY: by contract; each takes plain numbers.
        unsafe {
            if self.up != was || self.up > 0.0 && self.said.is_none_or(|t| now >= t + Duration::from_secs(2)) {
                // (Said again now and then, should the title put it back.)
                self.said = Some(now);
                call(image + SEA_UP, &[u64::from(self.up.to_bits())]);
                if self.up != was && ((was == 0.0) != (self.up == 0.0) || self.up == to && (to - self.told).abs() >= 1.0) {
                    self.told = self.up;
                    tracing::info!("weather: the sea is {:.2} m up, the roads round him at {:?}", self.up, self.streets);
                }
            }
            if waves != self.waves {
                self.waves = waves;
                // (The last: to keep it. Without, it was for one frame.)
                call(image + WAVES, &[waves.unwrap_or(u64::from(u32::MAX)), 1]);
                tracing::info!("weather: waves {waves:?}");
            }
        }
    }

    /// Every two seconds, a place at a time (each holds the game a little):
    /// the lower ones of the roads round him, so that a bridge or a ramp
    /// doesn't count.
    ///
    /// # Safety
    /// As `call`, on the script thread.
    unsafe fn look(&mut self, image: usize, him: [f32; 3], now: Instant) {
        if self.asked.is_some_and(|t| now < t + Duration::from_millis(400)) {
            return;
        }
        self.asked = Some(now);
        let d = [[0.0, 0.0], [70.0, 0.0], [-70.0, 0.0], [0.0, 70.0], [0.0, -70.0]][self.turn % 5];
        // SAFETY: by contract.
        self.read[self.turn % 5] = unsafe { crate::shoprooms::hits::node(image, [him[0] + d[0], him[1] + d[1], him[2]]) }.map(|n| [n[0], n[1], n[2]]);
        self.turn += 1;
        let mut z: Vec<f32> = self.read.iter().flatten().filter(|n| (n[0] - him[0]).hypot(n[1] - him[1]) < 200.0).map(|n| n[2]).collect();
        z.sort_by(f32::total_cmp);
        self.streets = z.get(z.len() / 4).copied();
        // (Not for every hump of the road.)
        if !matches!((self.streets, self.road), (Some(a), Some(b)) if (a - b).abs() < 0.15) {
            self.road = self.streets;
        }
    }
}

/// The display of a mission: trusted once it was seen without one.
#[derive(Clone, Copy, PartialEq)]
enum Display { Unknown, Trusted }

/// Whether the title shows a mission's timer, item, tracker or list now.
fn display(image: usize) -> Option<bool> {
    if image + OBJECTIVE == 0 {
        return None;
    }
    let at = read(image + OBJECTIVE - 8, 8).and_then(|b| b.try_into().ok()).map(usize::from_le_bytes)?;
    let b = read(at + 0x18d, 0x30)?;
    // (+0x1bc: in use; +0x1b8: not blocked.)
    let four = u32::from_le_bytes([b[0x2b], b[0x2c], b[0x2d], b[0x2e]]);
    // Timer, tracker's prompt and meter, item, tracker, list, objective.
    Some(b[0x2f] == 1 && four == 0 && [0x18d, 0x192, 0x193, 0x197, 0x19c, 0x1a2, 0x1a4].iter().any(|i| b[i - 0x18d] == 1))
}

/// The weather asked for, kept until another is.
#[derive(Default)]
struct Hold {
    kind: Option<usize>,
    /// The title was told to leave its weather as it is.
    frozen: bool,
    /// How often it went all the same.
    lost: u32,
    /// The title's own word for it, where that is none of the known names.
    given: Option<u32>,
    /// What there was before it was set at once.
    before: Option<(u32, u32)>,
    /// When it last went, and how often within seconds of the time before.
    last: Option<Instant>,
    quick: u32,
    /// Since when it is frozen, and whether the flag is down for a moment.
    since: Option<Instant>,
    down: bool,
}

/// The launcher (weather.rs, "orphaned-lock watchdog") takes a lock or freeze
/// that stands for 15-120 s outside of missions for one left behind, and
/// clears it. It counts anew when the flag changes: so the flag goes down for
/// a moment now and then. What is persisted stays all the while.
fn flag_down(frozen_for: Duration) -> bool {
    frozen_for.as_millis() % 5_000 >= 4_700
}

/// How the weather stands to the one that is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands { There, Coming, Gone }

impl Hold {
    fn is(&self, k: usize, h: u32) -> bool {
        kind_of(h) == Some(k) || self.given == Some(h)
    }

    /// Of the two types, the first goes over into the second.
    fn stands(&self, k: usize, a: u32, b: u32) -> Stands {
        match (self.is(k, a), self.is(k, b)) {
            (true, true) => Stands::There,
            (false, true) => Stands::Coming,
            _ => Stands::Gone,
        }
    }

    /// A type without a known name that came with what was set at once is
    /// the title's word for it.
    fn learn(&mut self, a: u32, b: u32) {
        if let Some(old) = self.before.take() {
            if a == b && kind_of(a).is_none() && a != old.0 && a != old.1 {
                self.given = Some(a);
                tracing::info!("weather: the title calls it {a:08x}");
            }
        }
    }

    /// How long until it is looked at again after it was set at once: ever
    /// longer, so that a title that never keeps it does not flicker.
    fn wait(&self) -> Duration {
        Duration::from_secs(if self.quick > 6 { 60 } else { 2 })
    }

    /// (The title puts its own weather back about every 30 s, frozen or not:
    /// that alone is no reason to wait.)
    fn went(&mut self, now: Instant) {
        self.lost += 1;
        self.quick = if self.last.is_some_and(|t| now < t + Duration::from_secs(10)) { self.quick + 1 } else { 0 };
        self.last = Some(now);
    }

    /// # Safety
    /// As `call`, on the script thread.
    unsafe fn freeze(&mut self, image: usize, on: bool) {
        if self.frozen != on && image + FREEZE != 0 {
            self.frozen = on;
            // SAFETY: by contract; one flag.
            unsafe { call(image + FREEZE, &[u64::from(on)]) };
            (self.since, self.down) = (None, false);
            tracing::info!("weather: {}", if on { "frozen" } else { "let go" });
        }
    }

    /// # Safety
    /// As `freeze`; each tick while it is frozen.
    unsafe fn pulse(&mut self, image: usize, now: Instant) {
        if self.frozen {
            let down = flag_down(now.duration_since(*self.since.get_or_insert(now)));
            if down != self.down {
                self.down = down;
                // SAFETY: by contract; one flag.
                unsafe { call(image + FREEZE, &[u64::from(!down)]) };
            }
        }
    }
}

/// The title's signs of a mission, and what he said to them.
struct Signs {
    /// Since when there is one without a break.
    since: Option<Instant>,
    /// Not before then: a save was just loaded.
    quiet: Option<Instant>,
    /// He was told that a mission seems to be on.
    told: Option<Instant>,
    /// He wants it all the same.
    force: bool,
}

impl Signs {
    /// Whether what shows now is to be taken for a mission: not a moment's
    /// flash, nor what a load leaves behind.
    fn mission(&mut self, shows: bool, now: Instant) -> bool {
        if !shows || self.quiet.is_some_and(|t| now < t) {
            self.since = None;
            return false;
        }
        now >= *self.since.get_or_insert(now) + Duration::from_secs(2)
    }
}

struct State {
    signs: Signs,
    hold: Hold,
    /// HAARP is his (kept with the save).
    haarp: bool,
    display: Display,
    surge: Surge,
    storm: Option<Storm>,
    flood: Option<crate::shopflood::Flood>,
    /// No flood anew before then: it did not read, or was ended.
    flood_at: Option<Instant>,
    power: crate::shoppower::Power,
    auto: Auto,
    /// The title's type for each kind.
    types: Option<[Option<u32>; KINDS.len()]>,
    look: Option<Instant>,
    pending: Option<Pending>,
    /// His phone was out at the last look.
    phone: bool,
}

static STATE: Mutex<State> = Mutex::new(State { signs: Signs { since: None, quiet: None, told: None, force: false }, hold: Hold { kind: None, frozen: false, lost: 0, given: None, before: None, last: None, quick: 0, since: None, down: false }, haarp: false, display: Display::Unknown, surge: Surge { up: 0.0, waves: None, streets: None, read: [None; 5], turn: 0, road: None, said: None, told: 0.0, quick: None, asked: None, at: None, drop: false }, storm: None, flood: None, flood_at: None, power: crate::shoppower::Power::new(), auto: Auto { on: false, at: 0, next: None, warned: false, seed: 0, busy: None, mission: None }, types: None, look: None, pending: None, phone: false });

impl State {
    /// Nothing of a hurricane of ours is there.
    fn calm(&self) -> bool {
        self.surge.still() && !self.surge.drop && self.storm.is_none() && self.flood.is_none() && self.power.still()
    }
}

fn unplace(r: &[u64]) -> [f32; 3] {
    [r[0] as u32, (r[0] >> 32) as u32, r[1] as u32].map(f32::from_bits)
}

fn hash(name: &str) -> u32 {
    joaat(name.as_bytes())
}

/// The title's list of types, or why it does not read as one.
fn loaded(image: usize) -> Result<Vec<u32>, String> {
    let at = image + TYPES;
    if at == 0 {
        return Err("no address".into());
    }
    let four = |at: usize| read(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let count = four(at).ok_or("no count")? as usize;
    let list = read(at + 0x38, 8).and_then(|b| b.try_into().ok()).map(usize::from_le_bytes).ok_or("no pointer")?;
    if !(1..=256).contains(&count) {
        return Err(format!("{count} types at {list:#x}"));
    }
    // (One by one: together they may be more than one read takes.)
    let all: Vec<u32> = (0..count).map_while(|i| four(list + i * 0x38)).collect();
    // The few that are surely there tell it is the list.
    if all.len() == count && ["sunny", "rain", "thunder"].iter().any(|n| all.contains(&hash(n))) { Ok(all) } else { Err(format!("{count} types at {list:#x}: {all:08x?}")) }
}

/// Each kind's type out of `all`; with no list, its best known name.
fn pick(all: Option<&[u32]>) -> [Option<u32>; KINDS.len()] {
    std::array::from_fn(|i| {
        let mut names = KINDS[i].types.iter().map(|n| hash(n));
        match all {
            Some(all) => names.find(|h| all.contains(h)),
            None => names.next(),
        }
    })
}

/// The kind of type `h`, by any of its names. The title has its own words
/// for most ("hurricane" asked for becomes "am_hurricane"), some of them
/// for each season.
fn kind_of(h: u32) -> Option<usize> {
    KINDS.iter().position(|k| k.types.iter().any(|n| ["", "_w", "_sp", "_su", "_au"].iter().any(|s| hash(&format!("{n}{s}")) == h)))
}

/// The two types and how far it is from the first to the second.
///
/// # Safety
/// As `call`, on the script thread.
unsafe fn current(image: usize) -> (u32, u32, f32) {
    let mut out = [0u64; 3];
    let p = out.as_mut_ptr();
    // SAFETY: by contract; each out is a cell of its own.
    unsafe {
        call(image + GET, &[p as u64, p.add(1) as u64, p.add(2) as u64]);
        let at = |i: usize| p.add(i).read_volatile() as u32;
        (at(0), at(1), f32::from_bits(at(2)))
    }
}

/// Whether a mission seems to be on.
pub(crate) fn mission() -> bool {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.signs.since.is_some() && !s.signs.force && s.auto.busy.is_some_and(|t| Instant::now() < t)
}

/// A mission or a cutscene by the title's own marks, read now.
///
/// # Safety
/// As `call`, on the script thread.
pub(crate) unsafe fn story_now(image: usize) -> bool {
    // SAFETY: by contract; a native without an argument.
    image + ON_MISSION != 0 && read(image + ON_MISSION, 1).is_some_and(|b| b[0] == 1) || image + CUTSCENE != 0 && unsafe { call(image + CUTSCENE, &[]) }[0] & 0xff != 0
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    [(s.auto.on, "weather dynamic"), (s.haarp, "weather haarp")].into_iter().filter(|l| l.0).map(|l| l.1.to_owned()).chain(s.storm.as_ref().map(|t| format!("weather storm {}", t.began))).chain(KEPT.lock().unwrap_or_else(|e| e.into_inner()).0.iter().map(|c| format!("weather alert {c}"))).collect()
}

pub(crate) fn restore(lines: &[String]) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let seed = s.auto.seed;
    let has = |what: &str| crate::modsave::tagged(lines, "weather").any(|w| w.first() == Some(&what));
    s.haarp = has("haarp");
    s.auto = Auto { on: has("dynamic"), seed, ..Auto::default() };
    s.pending = None;
    s.signs = Signs { since: None, quiet: Some(Instant::now() + Duration::from_secs(20)), told: None, force: false };
    (s.hold.kind, s.hold.given, s.hold.before) = (None, None, None);
    s.storm = crate::modsave::tagged(lines, "weather").find_map(|w| (w.first() == Some(&"storm")).then(|| w.get(1)?.parse().ok()).flatten()).map(|began| Storm { began, shown: None, seen: None });
    (s.surge.drop, s.surge.streets) = (true, None);
    s.power.loaded();
    let alerts: Vec<i64> = crate::modsave::tagged(lines, "weather").filter(|w| w.first() == Some(&"alert")).filter_map(|w| w.get(1)?.parse().ok()).collect();
    *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = (alerts, 0);
    CHAOS.store(false, Ordering::Relaxed);
    quiet();
}

/// Asks the title for a kind, blended in.
///
/// # Safety
/// As `call`, on the script thread.
unsafe fn change(image: usize, s: &mut State, k: usize, h: u32, now: Instant) {
    // SAFETY: by contract. (One he kept before would hold against the blend.)
    unsafe {
        s.hold.freeze(image, false);
        call(image + CLEAR_OVERRIDE, &[]);
        call(image + CLEAR_KEPT, &[]);
        call(image + SET, &[u64::from(h), 0, 1, 1, u64::from(BLEND.to_bits()), 0, 0]);
    }
    tracing::info!("weather: {} ({h:08x}) asked", KINDS[k].name);
    if s.hold.kind != Some(k) {
        (s.hold.kind, s.hold.lost, s.hold.given, s.hold.before) = (Some(k), 0, None, None);
    }
    s.pending = Some(Pending { kind: k, hash: h, at: now + CHECK + Duration::from_secs_f32(BLEND) });
}

/// The title's own weather again; what our hurricane brought goes by itself.
///
/// # Safety
/// As `change`.
unsafe fn let_go(image: usize, s: &mut State) {
    (s.pending, s.hold.kind) = (None, None);
    // SAFETY: by contract; natives without an argument.
    unsafe {
        s.hold.freeze(image, false);
        call(image + CLEAR_OVERRIDE, &[]);
        call(image + CLEAR_KEPT, &[]);
    }
}

/// Our hurricane's own step: the weather of its part.
///
/// # Safety
/// As `change`.
unsafe fn storm(image: usize, s: &mut State, now: Instant) {
    // SAFETY: by contract; a native without an argument.
    let clock = unsafe { crate::shopclock::epoch(image) };
    let Some(t) = s.storm.as_mut() else { return };
    if clock <= 0 {
        return;
    }
    let at = part_at(clock - t.began);
    if t.jumped(clock) {
        tracing::info!("weather: the clock went on by hours, the sea follows at once");
        s.surge.quick = Some(now + Duration::from_secs(12));
    }
    if at.is_none() {
        tracing::info!("weather: the hurricane is over");
        s.storm = None;
        (s.auto.at, s.auto.next, s.auto.warned) = (3, None, false);
        // SAFETY: by contract.
        unsafe { let_go(image, s) };
        return;
    }
    if t.shown != at && s.pending.is_none() {
        t.shown = at;
        let p = &PARTS[at.unwrap_or(0)];
        tracing::info!("weather: hurricane, {} minutes in: {}", (clock - t.began) / 60, p.name);
        if let Some(h) = s.types.and_then(|t| t[p.kind]) {
            // SAFETY: by contract.
            unsafe { change(image, s, p.kind, h, now) };
        }
    }
}

/// Dynamic weather's own step.
///
/// # Safety
/// As `change`.
unsafe fn dynamic(image: usize, s: &mut State, has: &[bool], now: Instant) {
    // SAFETY: by contract; a native without an argument.
    let clock = unsafe { crate::shopclock::epoch(image) };
    if clock <= 0 || crate::shopclock::standing() {
        return;
    }
    let hurricane = s.auto.next.is_some_and(|n| n.0 == HURRICANE);
    if s.auto.mission.is_some_and(|t| now < t + if hurricane { CALM_FOR } else { BUSY_FOR }) {
        // (One that is announced does not wait behind the mission: the
        // weather is planned anew.)
        if hurricane {
            (s.auto.next, s.auto.warned) = (None, false);
        }
        return;
    }
    if s.auto.next.is_none() {
        // From what it is now.
        // SAFETY: by contract.
        let (a, b, part) = unsafe { current(image) };
        s.auto.at = kind_of(if part >= 0.5 { b } else { a }).unwrap_or(0);
    }
    match s.auto.due(clock, has) {
        Due::Nothing => {}
        Due::Warning => {
            tracing::info!("weather: hurricane warning");
            alarm(clock);
        }
        Due::Change(k, _) => {
            if k == HURRICANE {
                s.storm = Some(Storm { began: clock, shown: None, seen: None });
            } else if let Some(h) = s.types.and_then(|t| t[k]) {
                // SAFETY: by contract.
                unsafe { change(image, s, k, h, now) };
            }
        }
    }
}

/// # Safety
/// On the script thread; `original` gives the player's ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let asked = weather::take_ask();
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if asked.is_none() && s.pending.is_none() && !s.auto.on && s.calm() && s.hold.kind.is_none() && !s.hold.frozen && !weather::watched() && !crate::shopclock::real() {
        return;
    }
    if !crate::modsave::ready() {
        return;
    }
    let now = Instant::now();
    if asked.is_none() && s.look.is_some_and(|t| now < t) {
        return;
    }
    s.look = Some(now + if s.calm() { LOOK } else { LOOK_SEA });
    // He takes the phone out: the alert is seen, and goes.
    let out = menu::screen() != menu::Screen::Away;
    if out && !std::mem::replace(&mut s.phone, out) {
        quiet();
    }
    s.phone = out;
    let types = *s.types.get_or_insert_with(|| {
        let all = loaded(image);
        tracing::info!("weather: the title's types: {:08x?}", all);
        pick(all.ok().as_deref())
    });
    // SAFETY: by contract, throughout.
    unsafe {
        if let Some(k) = asked {
            s.pending = None;
            if k == HAARP {
                let price = i64::from(crate::shopconfig::money(crate::shopconfig::K::HAARP));
                if !s.haarp && (price == 0 || crate::shopbank::charge(price, "HAARP")) {
                    s.haarp = true;
                    tracing::info!("weather: HAARP bought for {price}");
                }
            } else if locked(k) && !s.haarp && crate::shopconfig::money(crate::shopconfig::K::HAARP) != 0 {
                tracing::info!("weather: {} is locked", KINDS[k].name);
            } else if k == HURRICANE && !s.signs.force && s.signs.since.is_some() && s.auto.busy.is_some_and(|t| now < t) && s.signs.told.is_none_or(|t| now > t + Duration::from_secs(20)) {
                s.signs.told = Some(now);
                menu::status("A mission seems to be on. Not on one? Pick it again.");
            } else if k == DYNAMIC {
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
                s.auto = Auto { on: !s.auto.on, seed, ..Auto::default() };
                quiet();
                tracing::info!("weather: dynamic {}", s.auto.on);
            } else if k == 0 {
                (s.auto.on, s.auto.next, s.auto.warned) = (false, None, false);
                quiet();
                s.storm = None;
                let_go(image, &mut s);
                tracing::info!("weather: given back to the title");
            } else if let Some(h) = types.get(k).copied().flatten() {
                if k == HURRICANE {
                    // Told, and picked again; or nothing shows any more.
                    if s.signs.since.is_some() {
                        s.signs.force = s.auto.busy.is_some_and(|t| now < t);
                    } else {
                        s.auto.busy = None;
                    }
                }
                // Dynamic weather goes on from it.
                s.auto.next = None;
                if k == HURRICANE {
                    // Picked while there is one: on to its next part.
                    let clock = crate::shopclock::epoch(image);
                    let at = s.storm.as_ref().and_then(|t| part_at(clock - t.began));
                    if at.is_none() {
                        alarm(clock);
                    }
                    let on = at.map_or(0, |i| PARTS.get(i + 1).map_or(STORM_ENDS, |p| p.from));
                    s.storm = Some(Storm { began: clock - on * 60, shown: None, seen: Some(clock) });
                } else {
                    s.storm = None;
                    change(image, &mut s, k, h, now);
                }
            }
        }
        // (The sea goes back for a mission too.)
        let shows = display(image);
        if shows == Some(false) && s.display == Display::Unknown {
            s.display = Display::Trusted;
            tracing::info!("weather: the display of missions reads");
        }
        let flag = image + ON_MISSION != 0 && read(image + ON_MISSION, 1).is_some_and(|b| b[0] == 1);
        let signs = [flag, image + CUTSCENE != 0 && call(image + CUTSCENE, &[])[0] & 0xff != 0, crate::shophud::title_objective_shows(image), s.display == Display::Trusted && shows == Some(true)];
        if s.signs.mission(signs.contains(&true), now) {
            if s.auto.busy.is_none_or(|t| now >= t) {
                tracing::info!("weather: a mission seems to be on (flag, cutscene, objective, display: {signs:?})");
            }
            (s.auto.busy, s.auto.mission) = (Some(now + BUSY_FOR), Some(now));
        }
        if s.signs.force && s.auto.busy.is_none_or(|t| now >= t) {
            s.signs.force = false;
        }
        let stop = !s.signs.force && s.auto.busy.is_some_and(|t| now < t);
        if stop {
            // A hurricane of ours never goes on into a mission: it waits.
            if s.storm.as_mut().is_some_and(|t| t.shown.take().is_some()) {
                let_go(image, &mut s);
                tracing::info!("weather: the hurricane waits for a mission");
            }
        } else {
            storm(image, &mut s, now);
        }
        if s.auto.on && s.storm.is_none() && s.pending.is_none() {
            let has = types.map(|t| t.is_some());
            dynamic(image, &mut s, &has, now);
        }
        let (a, b, part) = current(image);
        if let Some(p) = s.pending.take_if(|p| now >= p.at) {
            s.hold.learn(a, b);
            if [a, b].iter().any(|&h| h == p.hash || s.hold.is(p.kind, h)) {
                tracing::info!("weather: {} is there ({a:08x} {b:08x} {part:.2})", KINDS[p.kind].name);
            } else {
                call(image + SET, &[u64::from(p.hash), 1, 1, 0, 0, 0, u64::from(!matches!(KINDS[p.kind].name, "Rain" | "Storm" | "Hurricane"))]);
                let after = current(image);
                if s.hold.kind == Some(p.kind) && (s.signs.force || s.auto.busy.is_none_or(|t| now >= t)) {
                    s.hold.before = Some((a, b));
                    s.hold.went(now);
                    s.pending = Some(Pending { at: now + s.hold.wait(), ..p });
                }
                tracing::info!("weather: {} did not blend in ({a:08x} {b:08x} {part:.2}): set at once, now {after:08x?}", KINDS[p.kind].name);
                if !s.auto.on && s.hold.lost <= 1 && after.1 != p.hash && kind_of(after.1).is_some_and(|k| k != p.kind) {
                    menu::status(format!("The game did not take {}.", KINDS[p.kind].name.to_lowercase()));
                }
            }
        }
        // What was asked for stays, but for a mission.
        let busy = !s.signs.force && s.auto.busy.is_some_and(|t| now < t);
        match s.hold.kind.filter(|_| !busy) {
            None => s.hold.freeze(image, false),
            Some(_) if s.pending.is_some() => {}
            Some(k) if s.hold.stands(k, a, b) != Stands::Gone => {
                if s.hold.stands(k, a, b) == Stands::There {
                    s.hold.freeze(image, true);
                    s.hold.pulse(image, now);
                }
            }
            Some(k) => {
                s.hold.went(now);
                if s.hold.lost <= 20 {
                    tracing::info!("weather: {} went ({a:08x} {b:08x} {part:.2}), time {}", KINDS[k].name, s.hold.lost);
                }
                if let Some(h) = types[k] {
                    // At once, before it is seen to go.
                    s.hold.freeze(image, false);
                    call(image + SET, &[u64::from(h), 1, 1, 0, 0, 0, 0]);
                    s.hold.before = Some((a, b));
                    s.pending = Some(Pending { kind: k, hash: h, at: now + s.hold.wait() });
                }
            }
        }
        // What our hurricane brings, or takes back.
        let at = s.storm.as_ref().filter(|_| !stop).and_then(|t| t.shown).map(|i| &PARTS[i]);
        let clean = s.surge.drop;
        CHAOS.store(at.is_some_and(Part::wild) && !busy, Ordering::Relaxed);
        if !s.calm() {
            let me = call(original, &[]);
            let him = (me[0] != 0 || me[1] != 0).then(|| unplace(&call(image + COORDS, &[me[0], me[1], 1])));
            if let (Some(him), Some(_)) = (him, at) {
                s.surge.look(image, him, now);
            }
            let sea = (crate::shopconfig::get(crate::shopconfig::K::FLOOD) * 0.3) as f32;
            // (`seen`: the clock at this look.)
            let min = s.storm.as_ref().and_then(|t| Some((t.seen? - t.began) as f32 / 60.0));
            let to = target(at.and(min).map_or((0.0, 0.0), tide), sea, s.surge.road);
            s.surge.tick(image, to, at.and_then(|p| p.sea), now);
            {
                let _cost = crate::shopcost::span("storm: power");
                s.power.tick(image, at.map_or(0.0, |p| p.dark), now);
            }
            let _cost = crate::shopcost::span("storm: flood");
            let up = s.surge.up;
            if let Some(f) = s.flood.as_mut() {
                if clean || up == 0.0 && f.ebb(image) || up > 0.0 && him.is_some_and(|him| !f.tick(image, him, up)) {
                    if let Some(f) = s.flood.take() {
                        f.end(image);
                    }
                    s.flood_at = Some(now + Duration::from_secs(5));
                }
            } else if let Some(him) = him.filter(|_| up > 0.0 && at.is_some() && s.flood_at.is_none_or(|t| now >= t)) {
                match crate::shopflood::Flood::begin(image, him) {
                    Ok(f) => s.flood = Some(f),
                    Err(e) => {
                        tracing::info!("flood: not begun: {e}");
                        s.flood_at = Some(now + Duration::from_secs(120));
                    }
                }
            }
        }
        let mut there = types.map(|t| t.is_some());
        (there[0], there[DYNAMIC], there[HAARP]) = (true, true, true);
        let price = i64::from(crate::shopconfig::money(crate::shopconfig::K::HAARP));
        let haarp = s.haarp || price == 0;
        let (share, part) = (part, s.storm.as_ref().and_then(|t| t.shown).map(|i| PARTS[i].name));
        let short = if haarp { 0 } else { (price - crate::shopbank::balance()).max(0) };
        weather::publish(View { there, now: kind_of(if share >= 0.5 { b } else { a }), dynamic: s.auto.on, warned: s.auto.warned, haarp, price, short, storm: part });
    }
}

#[test]
fn kinds_find_the_titles_types() {
    assert_eq!([hash("sunny"), hash("thunder"), hash("rain"), hash("fog")], [0x614a_1f91, 0xb677_829f, 0x54a6_9840, 0xd61b_de01]);
    let types = pick(Some(&[hash("sunny"), hash("cloudy"), hash("thunder"), 7]));
    let there: Vec<&str> = KINDS.iter().zip(types).filter(|k| k.1.is_some()).map(|k| k.0.name).collect();
    assert_eq!(there, ["Sunny", "Cloudy", "Storm"]);
    assert_eq!(types[3], Some(hash("cloudy")));
    assert_eq!(pick(None)[1..].iter().flatten().count(), 8);
    assert!(NEXT[..DYNAMIC].iter().flat_map(|n| n.iter()).all(|n| (1..DYNAMIC).contains(&n.0)));
    assert_eq!(pick(None)[8], Some(hash("hurricane")));
    assert_eq!((kind_of(hash("misty")), kind_of(7)), (Some(5), None));
    // As a session's log had it: hurricane asked for, this one came.
    assert_eq!([kind_of(0x0365_3f47), kind_of(hash("am_rain_au")), kind_of(hash("am_clear"))], [Some(8), Some(6), Some(2)]);
}

#[test]
fn a_hurricane_comes_out_of_a_storm_an_hour_after_its_warning() {
    let has = [true; KINDS.len()];
    let mut a = Auto { on: true, seed: 5, at: 3, ..Auto::default() };
    let (mut warned, mut seen) = (None, [0u32; KINDS.len()]);
    let (mut last, mut spent) = ((3, 0), [0i64; KINDS.len()]);
    // Two years of the title's time, looked at every five minutes of it.
    for t in (0..720 * 24 * HOUR).step_by(300) {
        let was = a.at;
        match a.due(t, &has) {
            Due::Nothing => {}
            Due::Warning => { assert_eq!(a.at, 7); warned = Some(t); }
            Due::Change(k, over) => {
                assert!(NEXT[was].iter().any(|w| w.0 == k), "{was} -> {k}");
                assert_eq!(over, was == HURRICANE);
                assert_eq!(k == HURRICANE, warned.take().is_some_and(|w| t == w + HOUR));
                assert!((HOUR..=8 * HOUR).contains(&(t - last.1)), "{}", t - last.1);
                spent[was] += t - last.1;
                last = (k, t);
                seen[k] += 1;
            }
        }
    }
    let all: u32 = seen.iter().sum();
    assert!((3_600..5_400).contains(&all), "{all}");
    // Every three weeks or so, for they flood; every kind now and then.
    assert!((720 / 40..720 / 12).contains(&seen[HURRICANE]), "{seen:?}");
    // Mostly dry: Florida, not Seattle.
    let wet = 100 * spent[6..=HURRICANE].iter().sum::<i64>() / spent.iter().sum::<i64>();
    assert!((11..=19).contains(&wet), "{wet} % of the time wet");
    assert!(seen[1..=HURRICANE].iter().all(|n| *n > 0), "{seen:?}");
}

#[test]
fn slept_through_or_loaded_it_starts_well() {
    let has = [true; KINDS.len()];
    let mut a = Auto { on: true, seed: 1, at: 7, next: Some((HURRICANE, 1_000)), ..Auto::default() };
    // Asleep over it: the warning first all the same.
    assert_eq!(a.due(90_000, &has), Due::Warning);
    assert_eq!(a.due(90_000 + HOUR - 1, &has), Due::Nothing);
    assert_eq!(a.due(90_000 + HOUR, &has), Due::Change(HURRICANE, false));
    // The clock of an older save: planned anew.
    let mut a = Auto { on: true, seed: 1, at: 1, next: Some((3, 900_000)), ..Auto::default() };
    assert_eq!(a.due(5_000, &has), Due::Nothing);
    assert!(a.next.unwrap().1 <= 5_000 + 7 * HOUR);
    // Only what the title has.
    let mut few = [false; KINDS.len()];
    (few[1], few[3]) = (true, true);
    for at in 0..=HURRICANE {
        assert!(a.after(at, &few).is_none_or(|k| few[k]));
    }
    restore(&["weather dynamic".to_owned(), "weather haarp".to_owned()]);
    assert_eq!(save_lines(), ["weather dynamic", "weather haarp"]);
    restore(&["weather storm 7200".to_owned()]);
    assert_eq!(save_lines(), ["weather storm 7200"]);
    // The alert stays in Messages, and with the save.
    assert!(contact(false).is_none());
    keep(7_200);
    assert_eq!(contact(false).map(|c| (c.lines.len(), c.unread)), Some((2, 1)));
    assert_eq!((contact(true).map(|c| c.unread), contact(false).map(|c| c.unread)), (Some(0), Some(0)));
    restore(&save_lines());
    assert_eq!(save_lines(), ["weather storm 7200", "weather alert 7200"]);
    restore(&[]);
    assert!(save_lines().is_empty());
    // A load in the middle of it asks for all of it back at once.
    assert!(STATE.lock().unwrap_or_else(|e| e.into_inner()).surge.drop);
}

#[test]
fn what_is_kept_is_known_by_any_name() {
    let mut h = Hold { kind: Some(1), frozen: false, lost: 0, given: None, before: None, last: None, quick: 0, since: None, down: false };
    let (sun, fog, odd) = (hash("am_sunny_w"), hash("am_fog"), 0x1234_5678);
    assert_eq!(h.stands(1, sun, sun), Stands::There);
    assert_eq!(h.stands(1, fog, sun), Stands::Coming);
    assert_eq!(h.stands(1, sun, fog), Stands::Gone);
    // An unknown one is not taken for it, unless it came as it was set.
    h.learn(odd, odd);
    assert_eq!(h.stands(1, odd, odd), Stands::Gone);
    h.before = Some((odd, odd));
    h.learn(odd, odd);
    assert_eq!(h.given, None);
    h.before = Some((fog, fog));
    h.learn(odd, odd);
    assert_eq!(h.stands(1, odd, odd), Stands::There);
    // Every 30 s: at once each time. Within moments: ever less.
    let t = Instant::now();
    for i in 0..20 {
        h.went(t + Duration::from_secs(30 * i));
    }
    assert_eq!(h.wait(), Duration::from_secs(2));
    for i in 0..8 {
        h.went(t + Duration::from_secs(600 + 2 * i));
    }
    assert!(h.wait() > Duration::from_secs(30));
}

#[test]
fn the_flag_changes_well_within_the_launchers_wait() {
    // At a frame each 33 ms: never 6 s without a change, and down for long
    // enough to be seen.
    let (mut last, mut was, mut downs) = (0, false, 0);
    for t in (0..120_000u64).step_by(33) {
        let d = flag_down(Duration::from_millis(t));
        if d != was {
            assert!(t - last < 6_000);
            assert!(was || !d || t - last > 1_000);
            (last, was) = (t, d);
        }
        downs += u32::from(d);
    }
    assert!(downs > 24 * 5);
}

#[test]
fn a_flash_or_a_load_is_no_mission() {
    let t = Instant::now();
    let at = |s: u64| t + Duration::from_secs(s);
    let mut g = Signs { since: None, quiet: Some(at(20)), told: None, force: false };
    assert!((0..20).all(|s| !g.mission(true, at(s))));
    assert!(!g.mission(true, at(20)));
    assert!(!g.mission(true, at(21)));
    assert!(g.mission(true, at(22)));
    assert!(!g.mission(false, at(23)));
    assert!(!g.mission(true, at(24)));
}

#[test]
fn the_sea_comes_up_slowly_and_goes_all_the_way_back() {
    let (mut up, mut t) = (0.0, 0);
    while up < SURGE { up = Surge::step(up, SURGE, 0.5); t += 1; assert!(t < 400); }
    assert!((115..=125).contains(&t), "{t}");
    for _ in 0..160 { up = Surge::step(up, 0.0, 0.5); }
    assert_eq!(up, 0.0);
    // As high as set, or as the streets need, but never up a hill.
    assert_eq!(target((1.0, DEEP), 2.4, None), 2.4);
    assert!((target((1.0, DEEP), 2.4, Some(4.0)) + 0.3 - 4.0 - DEEP).abs() < 1e-4);
    assert_eq!((target((1.0, DEEP), 2.4, Some(1.0)), target((1.0, DEEP), 2.4, Some(30.0))), (2.4, 2.4));
    assert_eq!((target((0.0, DEEP), 2.4, Some(4.0)), target((1.0, DEEP), 0.0, Some(4.0))), (0.0, 0.0));
}

#[test]
fn the_alert_has_the_games_date() {
    assert_eq!(stamp(1_787_245_440), "Aug 20, 5:04 PM");
    assert_eq!([stamp(0), stamp(951_782_400 + 43_200)], ["Jan 1, 12:00 AM", "Feb 29, 12:00 PM"]);
}

#[test]
fn the_water_is_highest_halfway_and_settles_slowly() {
    let up: Vec<f32> = (0..=STORM_ENDS).map(|m| target(tide(m as f32), 2.4, Some(2.4))).collect();
    let top = up.iter().copied().fold(0.0, f32::max);
    // (0.3 is the sea's own level.)
    assert!((top + 0.3 - 2.4 - DEEPEST).abs() < 1e-4 && (up[360] - top).abs() < 1e-4);
    assert!(up[30..=360].windows(2).all(|w| w[1] >= w[0]) && up[360..].windows(2).all(|w| w[1] <= w[0]));
    // No jump from the hurricane's start until the roads are dry again.
    assert!(up[30..675].windows(2).all(|w| (w[1] - w[0]).abs() < 0.02));
    // Halfway through the settling the roads are still a metre deep.
    assert!((0.9..1.2).contains(&(up[517] + 0.3 - 2.4)));
    assert!((up[674] + 0.3 - 2.4).abs() < 0.02 && up[675] == 0.0);
    // A low road, and none at all: down all the same.
    for road in [Some(1.0), None] {
        assert!(target(tide(674.0), 2.4, road) < 0.8 && target(tide(360.0), 2.4, road) > 3.0);
    }
}

#[test]
fn a_hurricane_lasts_half_a_day_and_takes_all_of_it_back() {
    assert_eq!((part_at(-1), part_at(0), part_at(12 * HOUR - 1), part_at(12 * HOUR)), (None, Some(0), Some(3), None));
    assert!(PARTS.windows(2).all(|p| p[0].from < p[1].from));
    let last = &PARTS[3];
    assert_eq!((last.sea, last.dark), (None, 0.0));
    // (The sea is down again before it is over: two real seconds a minute.)
    assert!((STORM_ENDS - last.from) as f32 * 2.0 > FALLS);
    assert_eq!(PARTS.iter().map(Part::wild).collect::<Vec<_>>(), [true, true, true, false]);
    // The lights go out with the hurricane, not before.
    assert_eq!((PARTS[0].dark, PARTS[1].dark), (0.0, 1.0));
    // A short storm, then the hurricane for most of it.
    assert_eq!(PARTS[1].kind, HURRICANE);
    assert!(PARTS[1].from <= 30 && PARTS[2].from - PARTS[1].from >= STORM_ENDS * 3 / 4);
    // Waiting some hours: the part of the hour it is then, and the sea soon.
    let mut t = Storm { began: 0, shown: None, seen: None };
    assert!(!t.jumped(60) && !t.jumped(600) && t.jumped(600 + 3 * HOUR) && !t.jumped(660 + 3 * HOUR));
    assert_eq!(part_at(660 + 3 * HOUR), Some(1));
    // Picked again and again it goes through all of them, and ends.
    let (mut on, mut seen) = (0, 0);
    while let Some(i) = part_at(on * 60) {
        assert_eq!(i, seen);
        seen += 1;
        on = PARTS.get(i + 1).map_or(STORM_ENDS, |p| p.from);
    }
    assert_eq!(seen, PARTS.len());
}

#[test]
fn the_flag_blinks_for_the_watchdog_at_the_pace_it_is_looked_at() {
    // Wherever the looks fall: down once in every 5 s, and up again after.
    for first in (0..250).step_by(7) {
        let looks: Vec<bool> = (0..).map(|n| Duration::from_millis(first) + LOOK * n).take_while(|t| t.as_secs() < 60).map(flag_down).collect();
        assert!(looks.chunks(20).all(|c| c.contains(&true) && c.contains(&false)), "{first}");
    }
}
