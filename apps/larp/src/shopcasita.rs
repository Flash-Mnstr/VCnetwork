//! La Casita, the trap house in Hamlet (the owner's words, 2026-12-28): the
//! acid lab's kind of bench stands where he stood to show it, a portable radio
//! plays on it, and he cooks crack cocaine there. Each batch he puts in a bag,
//! and the bag stays on the bench till he takes it: Silk Alley sells it, to
//! those who come to the door (shopalley.rs, `ROCKS`), of supplies from
//! Juan (shoptrap.rs). Kept with the save as `casita <bags> <bench> <radio>`.

use super::{Extra, IS_MODEL_IN_CDIMAGE, call, dims, mm3, place, ray, site_props_of, unplace};
use crate::modaddr::Addr;
use crate::shopprompt::{self, Source};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

type Pos = [f32; 3];

pub(super) const SITE: u32 = 0x4341_5342;

const GET_COORDS: Addr = Addr(0x3c0_9d00);
const GET_HEADING: Addr = Addr(0x3c0_9ed0);
const IN_ANY_VEHICLE: Addr = Addr(0x4bf_5e90);
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
/// TASK_START_SCENARIO_AT_POSITION, IS_PED_USING_ANY_SCENARIO and
/// SET_PED_SHOULD_PLAY_NORMAL_SCENARIO_EXIT (as shophome.rs's bed).
const SCENARIO_AT: Addr = Addr(0x44c_8540);
const USING_SCENARIO: Addr = Addr(0x445_fc30);
const NORMAL_EXIT: Addr = Addr(0x446_24f0);
const CLEAR_PED_TASKS: Addr = Addr(0x44b_d630);
/// The radio of a vehicle or an object: (entity 2, who asks), and for the
/// station (entity 2, its name's hash, open, who asks), for the volume
/// (entity 2, 0 to 1, who asks).
const RADIO_ON: Addr = Addr(0x4bf_a5c0);
const RADIO_IS_ON: Addr = Addr(0x4bf_3ff0);
const RADIO_STATION: Addr = Addr(0x4bf_27c0);
const RADIO_VOLUME: Addr = Addr(0x4bf_8a10);

/// Where he stood, facing south to the wall (his log, 21:00:40 UTC, and his
/// picture). The bench goes a little to the east of it, between the door and
/// the mattress.
const STOOD: Pos = [-2868.02, -3351.65, 7.67];
const FLOOR: f32 = 6.64;
const BENCH_X: f32 = -2867.75;
/// The wall from where he stood, if no ray meets it.
const WALL: f32 = 1.55;
/// The props are there from so far.
const SHOWN: f32 = 30.0;
/// He is at the hot plates this near to the bench's front, and this far along
/// it (of half its length): the radio beside them has the game's own prompt for
/// its station, which ours took the button from (the owner). For the cook's
/// prompt he faces it too, this far to either side of south at most (at first
/// it showed over the mattress behind his back: the owner, 2026-12-28).
const AT_IT: f32 = 0.7;
const FACES: f32 = 1.0;
const ALONG: f32 = 0.4;

/// The bench, the one he has had from the start. It alone: others took its
/// place when it was not loaded in time, and all on it moved ("everyload the
/// workbench changes", the owner, 2026-12-29).
const BENCH: &str = "prop_am_workbench_wood_01a";
/// REQUEST_MODEL, HAS_MODEL_LOADED and SET_MODEL_AS_NO_LONGER_NEEDED (model).
const REQUEST_MODEL: Addr = Addr(0x446_1060);
const HAS_MODEL: Addr = Addr(0x446_95e0);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
/// The portable speaker of Jason's deck first: the game has its own "Radio" on
/// the D-pad there, with every station (the owner's picture, 2026-12-28). The
/// interactions come with the model (the owner's log, 2026-12-28). It alone:
/// with others behind it the list ran on to the boombox by itself ("the boombox
/// is back idk why", 2026-12-29).
const RADIO: &str = "prop_am_speaker_portable_01a";
/// GET_PLAYER_INTERACTION_TARGET_ENTITY (player, out handle*, 0, 1).
const INTERACTION_TARGET: Addr = Addr(0x450_1370);
const STATION: u32 = crate::shop::joaat(b"radio_dirty_south_classics");
const VOLUME: f32 = 0.7;
/// The radio stands on the floor between the mattress and the white doors,
/// before the chair (the owner's picture; his log, 2026-12-28 21:29:16 UTC:
/// he stood at -2868.56 -3350.97 and looked west), its front to the east.
const RADIO_AT: Pos = [-2869.18, -3351.0, FLOOR];
const RADIO_TURNED: f32 = 95.0;
/// He changes its station from so near, if the game has no prompt of its own.
const TUNES_AT: f32 = 1.3;
/// GET_NUM_UNLOCKED_RADIO_STATIONS; GET_RADIO_STATION_NAME (index) -> the
/// station's hash, as the game's radio has it (ours by name was refused).
const STATIONS: Addr = Addr(0x4bf_4630);
const STATION_NAME: Addr = Addr(0x4bf_4a40);
const STATION_NAMES: [(&[u8], &str); 29] = [
    (b"bonus_tracks", "Bonus Tracks"),
    (b"public_bodega_the_dj", "Bodega the DJ"),
    (b"public_dj_stevie_j", "DJ Stevie J"),
    (b"public_the_sniper_of_la_perle", "The Sniper of La Perle"),
    (b"radio_afrobank_fm", "AfroBank FM"),
    (b"radio_back_country", "Back Country Radio"),
    (b"radio_circoloco", "CircoLoco Records Radio"),
    (b"radio_cocoteo_fm", "Cocoteo FM"),
    (b"radio_dirty_south_classics", "Dirty South Classics"),
    (b"radio_emotion", "Emotion 98.3"),
    (b"radio_flash_fm", "Flash FM"),
    (b"radio_gloriana_blues", "Gloriana Blues Radio"),
    (b"radio_honey_fm", "Honey FM"),
    (b"radio_kaleidoscope_fm", "Kaleidoscope FM"),
    (b"radio_la_ola", "Radio La Ola"),
    (b"radio_leonida_jazz_radio", "Leonida Jazz Radio"),
    (b"radio_mudclub", "Mud Club"),
    (b"radio_on_u", "Radio On-U"),
    (b"radio_stockyard_fm", "Stockyard FM"),
    (b"radio_symphony_fm", "Symphony FM"),
    (b"radio_the_chamber", "The Chamber 106.6"),
    (b"radio_the_vault", "The Vault Radio"),
    (b"radio_the_wipe", "The Wipe"),
    (b"radio_v_rock", "V-Rock"),
    (b"radio_vcrr", "VCRR"),
    (b"radio_vice_city_fm", "Vice City FM"),
    (b"radio_wktt", "WKTT"),
    (b"radio_wwfm", "Worldwide FM"),
    (b"weazel_news", "Weazel News"),
];

/// The lamp: a slim one on a pole, the first the game has. (The three-legged
/// prop_am_light_floor_lamp_01a before the door was the wrong one: the owner,
/// 2026-12-28, "use diff one move closer to corner".)
const LAMPS: [&str; 4] = ["prop_am_light_floor_torchiere_01a", "prop_am_light_floor_torchiere_02a", "prop_am_light_floor_lamp_04a", "prop_am_light_floor_lamp_05a"];
/// It stands against the front door's wall (west), as near to the graffiti
/// wall (south) as the big trash bag in the corner lets it. Both walls are
/// felt for from here, over the bags; until then the place by his pictures.
const LAMP_FROM: Pos = [-2868.9, -3338.2, FLOOR + 1.3];
const LAMP_WALL: [f32; 2] = [-2869.75, -3338.35];
const BAG_CORNER: f32 = 0.95;
/// DRAW_LIGHT_WITH_RANGE (place, red, green, blue, metres, strength), for one
/// frame: the room is lit whether or not the lamp's model has a light in it.
const DRAW_LIGHT: Addr = Addr(0x3c0_7a90);
const LAMP_COLOR: [u64; 3] = [255, 196, 130];
const LAMP_RANGE: f32 = 9.0;
const LAMP_STRENGTH: f32 = 50.0;

const HOTPLATE: &str = "prop_am_lsd_hotplate_01a";
const POT: &str = "prop_am_crack_pot_02a";
const PAN: &str = "prop_am_crack_pan_01a";
const TRAY: &str = "prop_am_coke_cracktray_01a";
const SCALE: &str = "prop_am_coke_scale_01a";
const POWDER: &str = "prop_am_crack_ingredient_01a";
const BEAKER: &str = "prop_am_lsd_beaker_01a";
/// The hot plates along the bench (of half its length, west is plus).
const PLATES: [f32; 2] = [-0.35, 0.08];
const BAG: &str = "prop_am_crack_bag_01a";
/// The cash on the bench, more of it from one to the next, and where along it.
const CASH: [&str; 4] = ["prop_am_com_cash_pile_used_01a", "prop_am_com_cash_pile_used_02a", "prop_am_com_cash_pile_used_03a", "prop_am_com_cash_pile_used_04a"];
/// Tyrone's cash, on the kitchen counter: where the owner put it (his log,
/// 2026-12-29 00:12 UTC).
const CASH_ON: Pos = [-2864.24, -3340.79, 7.69];
/// So near to Tyrone he is spoken to.
const TALKS_AT: f32 = 1.7;

pub(crate) const COOK_MS: u64 = 20_000;
/// A cook at a flat grill; the bagging one if none of them plays here.
pub(crate) const COOKING: [u32; 3] = [crate::shop::joaat(b"prop_flattopgrill_cook_veggies"), crate::shop::joaat(b"prop_flattopgrill_cook_meat"), BAGGING];
/// A man bags pills at a table in it.
const BAGGING: u32 = crate::shop::joaat(b"stand_table_baggingpills");
pub(crate) const BAG_MS: u64 = 9_000;
const TOLD_MS: u64 = 5_000;
/// As many bags as the bench has room for.
const BAGS_MOST: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Idle,
    /// Since when; he is kept at the hot plates by the scenario he plays.
    Cooks(u64),
    Bags(u64),
}

/// What is next: the cook goes over into the bagging, that into a bag.
fn next(step: Step, now: u64) -> Step {
    match step {
        Step::Cooks(t) if now >= t + COOK_MS => Step::Bags(now),
        Step::Bags(t) if now >= t + BAG_MS => Step::Idle,
        s => s,
    }
}

fn line(step: Step, faces: bool, bags: u32, [supplies, coming]: [u32; 2], now: u64) -> Option<String> {
    match step {
        Step::Idle if !faces => None,
        Step::Idle if bags >= BAGS_MOST => Some(format!("{bags} bags of crack. There's no room for more.")),
        Step::Idle if supplies == 0 && coming > 0 => Some("Out of supplies. Juan is bringing more to Tyrone.".into()),
        Step::Idle if supplies == 0 => Some("Out of supplies. Order more from Juan.".into()),
        Step::Idle => Some(format!("Hold Y   Cook a batch of crack ({BAG_GRAMS}g)")),
        Step::Cooks(t) => Some(format!("Cooking crack. {} seconds left. Press B to stop.", (t + COOK_MS).saturating_sub(now).div_ceil(1000))),
        Step::Bags(_) => Some("Bagging the crack.".into()),
    }
}

/// What is in one bag, in the Silk Alley's stash.
const BAG_GRAMS: u32 = 28;

fn picks(bags: u32) -> String {
    if bags == 1 { "Hold Y   Pick up the crack".into() } else { format!("Hold Y   Pick up {bags} bags of crack") }
}

/// A model's box: its low corner and its size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Size {
    pub(super) lo: Pos,
    pub(super) s: Pos,
}

impl Bench {
    /// The middle of the hot plates, at the front edge.
    fn cooks(&self) -> [f32; 2] {
        [self.at[0] - self.wide() / 2.0 * (PLATES[0] + PLATES[1]) / 2.0, self.at[1] + self.deep() / 2.0]
    }
}

/// Whether he is before the hot plates and faces them (`heading` in radians,
/// 0 north).
fn before(b: &Bench, pos: Pos, heading: f32) -> bool {
    let c = b.cooks();
    let front = pos[1] - c[1];
    let at = (pos[0] - c[0]).abs() < b.wide() / 2.0 * ALONG && (-0.3..AT_IT).contains(&front) && (pos[2] - STOOD[2]).abs() < 1.0;
    at && heading.cos() < -FACES.cos()
}

/// Whether he is before the tray with the bags, west of the hot plates, and
/// faces the bench.
fn at_tray(b: &Bench, pos: Pos, heading: f32) -> bool {
    let along = (b.at[0] - pos[0]) / (b.wide() / 2.0);
    let front = pos[1] - b.at[1] - b.deep() / 2.0;
    (0.3..1.15).contains(&along) && (-0.3..AT_IT).contains(&front) && (pos[2] - STOOD[2]).abs() < 1.0 && heading.cos() < -FACES.cos()
}

/// He is, or was, in the house: its people may be made (outside it they would
/// not be drawn once he comes in).
static INSIDE: AtomicBool = AtomicBool::new(false);
/// The game has the floor under Tyrone's place: he can be made, before the
/// player is at the door ("i see him spawn in", the owner, 2026-12-29).
static FLOORED: AtomicBool = AtomicBool::new(false);

pub(super) fn floored() -> bool {
    FLOORED.load(Ordering::Relaxed)
}

pub(super) fn inside() -> bool {
    INSIDE.load(Ordering::Relaxed)
}

fn at_radio(pos: Pos) -> bool {
    (pos[0] - RADIO_AT[0]).hypot(pos[1] - RADIO_AT[1]) < TUNES_AT && (pos[2] - STOOD[2]).abs() < 1.0
}

/// Where the prompt hangs: over the bench's front edge.
static SIGN: Mutex<Option<Pos>> = Mutex::new(None);

pub(crate) fn sign() -> Option<Pos> {
    *SIGN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The bench's middle and half its length, and its front edge.
static FRONT: Mutex<Option<[f32; 3]>> = Mutex::new(None);

/// Whether he stands along the bench's front: the mattress beside it gives no
/// line there, or the radio's own prompt has no button.
pub(crate) fn along_the_bench(pos: Pos) -> bool {
    inside() && at_radio(pos) || FRONT.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|[x, half, y]| (pos[0] - x).abs() < half + 0.2 && (-0.3..1.0).contains(&(pos[1] - y)) && (pos[2] - STOOD[2]).abs() < 1.0)
}

/// Where the bench stands: its middle on the floor, and its box.
#[derive(Clone, Copy, Debug)]
struct Bench {
    at: Pos,
    turned: bool,
    size: Size,
}

impl Bench {
    /// Along the wall, and out from it.
    fn wide(&self) -> f32 {
        if self.turned { self.size.s[1] } else { self.size.s[0] }
    }
    fn deep(&self) -> f32 {
        if self.turned { self.size.s[0] } else { self.size.s[1] }
    }
}

/// `name` with the middle of its box's foot at `at`, turned by `heading`.
pub(crate) fn put(name: &str, size: Size, at: Pos, heading: f32) -> Extra {
    let (cx, cy) = (size.lo[0] + size.s[0] / 2.0, size.lo[1] + size.s[1] / 2.0);
    let (sin, cos) = heading.to_radians().sin_cos();
    Extra { model: mm3(name), at: [at[0] - (cx * cos - cy * sin), at[1] - (cx * sin + cy * cos), at[2] - size.lo[2]], heading, nosnap: true, tilt: 0.0 }
}

/// Everything there: the bench, and on its top (at height `top`, once known)
/// the cooking things, the radio and the bags.
fn layout(b: &Bench, top: Option<f32>, [bags, cash]: [u32; 2], wall: [f32; 2], size: &dyn Fn(&'static str) -> Option<Size>) -> Vec<Extra> {
    let mut out = vec![put(BENCH, b.size, b.at, if b.turned { 90.0 } else { 180.0 })];
    let Some(top) = top else { return out };
    // (x: along the bench from its middle, west is plus as he sees it; y: to the wall.)
    let on = |x: f32, y: f32, z: f32| [b.at[0] - x, b.at[1] - y, z];
    let (half, back) = (b.wide() / 2.0, b.deep() / 2.0);
    let mut set = |name: &'static str, x: f32, y: f32, z: f32, heading: f32| {
        let Some(s) = size(name) else { return z };
        out.push(put(name, s, on(x, y, z), heading));
        z + s.s[2]
    };
    // As far forward as they go: their backs and the pots went into the
    // bench's shelf (the owner, 2026-12-28).
    let front = -back + size(HOTPLATE).map_or(0.2, |s| s.s[1] / 2.0) + 0.02;
    for (pan, x) in [(POT, PLATES[0]), (PAN, PLATES[1])] {
        let plate = set(HOTPLATE, half * x, front, top, 180.0);
        set(pan, half * x, front, plate, 180.0);
    }
    set(SCALE, -half * 0.78, back * 0.1, top, 180.0);
    set(POWDER, -half * 0.78, back * 0.65, top, 150.0);
    set(BEAKER, half * 0.34, -back * 0.5, top, 180.0);
    // The bags on the tray at the west end: three by two, and as many on them.
    let tray = set(TRAY, half * 0.6, -back * 0.35, top, 180.0);
    if let Some(s) = size(BAG) {
        for k in 0..bags.min(BAGS_MOST) {
            let (along, deep, up) = ((k % 3) as f32, (k / 3 % 2) as f32, (k / 6) as f32);
            set(BAG, half * (0.48 + 0.12 * along), back * (-0.75 + 0.4 * deep), tray + up * s.s[2], 180.0 + 17.0 * along);
        }
    }
    // What Tyrone made, on the kitchen counter.
    if cash > 0 {
        let pile = CASH[(cash / 2_500).min(3) as usize];
        out.extend(size(pile).map(|s| put(pile, s, CASH_ON, 40.0)));
    }
    if let Some(s) = size(RADIO) {
        out.push(put(RADIO, s, RADIO_AT, RADIO_TURNED));
    }
    if let Some((n, s)) = LAMPS.iter().find_map(|n| Some((*n, size(n)?))) {
        out.push(put(n, s, [wall[0] + s.s[0] / 2.0 + 0.06, wall[1], FLOOR], 0.0));
    }
    out
}

struct State {
    next: u64,
    step: Step,
    bags: u32,
    bench: Option<Bench>,
    top: Option<f32>,
    came: Option<u64>,
    said: Option<(String, u64)>,
    /// The radio looked after, since when, and how often it was turned on.
    plays: Option<([u64; 2], u64, u32)>,
    /// Which of `COOKING` he plays, since when it was asked, and whether it began.
    kind: usize,
    asked: u64,
    held: bool,
    /// Put back to it once in a cook, if the scenario let him go by itself.
    again: bool,
    /// The radio's, among those the game has unlocked.
    station: u32,
    /// The game's own prompt was seen at this radio; else since when it shows.
    own: bool,
    offers: Option<u64>,
    /// Where the lamp touches its wall, once felt for.
    wall: Option<[f32; 2]>,
}

static STATE: Mutex<State> = Mutex::new(State { next: 0, step: Step::Idle, bags: 0, bench: None, top: None, came: None, said: None, plays: None, kind: 0, asked: 0, held: false, again: false, station: 0, own: false, offers: None, wall: None });

/// The bags on the tray, for those who can't wait for the state.
static ON_TRAY: AtomicU32 = AtomicU32::new(0);

/// Grams of crack cooked and not picked up yet.
pub(crate) fn tray() -> u32 {
    ON_TRAY.load(Ordering::Relaxed) * BAG_GRAMS
}

/// The bags on the tray into the stock, as many as fit: they are sold from his
/// phone (the owner, 2026-12-29: "it says no stock", with three bags there).
/// False if it is busy just now.
pub(crate) fn clears_tray() -> bool {
    let Ok(mut s) = STATE.try_lock() else { return false };
    if s.bags == 0 {
        return true;
    }
    let Some(n) = super::alley::takes_crack(s.bags, BAG_GRAMS) else { return false };
    s.bags -= n;
    ON_TRAY.store(s.bags, Ordering::Relaxed);
    tracing::info!("la casita: {n} bags from the tray, to be sold wholesale");
    true
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn save_lines() -> Vec<String> {
    let s = state();
    if s.bags == 0 && !s.own {
        return vec![];
    }
    vec![format!("casita {} -1 {}", s.bags, if s.own { 0 } else { -1 })]
}

pub(crate) fn restore(lines: &[String]) {
    let kept = crate::modsave::tagged(lines, "casita").next();
    let word = |i: usize| kept.as_ref().and_then(|w| w.get(i)).and_then(|w| w.parse::<i32>().ok());
    let mut s = state();
    s.bags = word(0).unwrap_or(0).clamp(0, BAGS_MOST as i32) as u32;
    ON_TRAY.store(s.bags, Ordering::Relaxed);
    // (The second was the acid lab's bench: it is always the same one now.)
    s.own = word(2) == Some(0);
    (s.step, s.bench, s.top, s.said) = (Step::Idle, None, None, None);
    (s.came, s.plays, s.offers) = (None, None, None);
    drop(s);
    // What stands there is of the save before.
    super::set_site(SITE, STOOD, 0.0);
    super::set_site_extras(SITE, vec![]);
    *SIGN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *FRONT.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// He is before `at`, so near, and faces it.
fn faces(pos: Pos, heading: f32, at: Pos, near: f32) -> bool {
    let (x, y) = (at[0] - pos[0], at[1] - pos[1]);
    let far = x.hypot(y);
    far < near && (at[2] - pos[2]).abs() < 1.0 && (far < 0.3 || (x * -heading.sin() + y * heading.cos()) / far > 0.5)
}

/// # Safety
/// As `call`.
pub(crate) unsafe fn size_of(image: usize, name: &str) -> Option<Size> {
    let m = mm3(name);
    // SAFETY: by contract.
    unsafe {
        if call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff == 0 {
            return None;
        }
        dims(image, m).map(|(lo, hi)| Size { lo, s: [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]] })
    }
}

/// The box of `name` with the model loaded, the same ever after. Before that
/// the game gives another one or none (his log, 2026-12-29: the hot plates 4 cm
/// lower a moment later, all made twice). Err: not known yet.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn true_size(image: usize, name: &'static str) -> Result<Option<Size>, ()> {
    static KNOWN: Mutex<Vec<(&'static str, Option<Size>)>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = known.iter().find(|k| k.0 == name) {
        return Ok(k.1);
    }
    let m = mm3(name);
    // SAFETY: by contract.
    unsafe {
        if [REQUEST_MODEL, HAS_MODEL, MODEL_RELEASE].iter().any(|&a| image + a == 0) {
            return Ok(size_of(image, name));
        }
        if call(image + IS_MODEL_IN_CDIMAGE, &[m])[0] & 0xff == 0 {
            // (The game has no such model: that stays so.)
            return Ok(None);
        }
        call(image + REQUEST_MODEL, &[m]);
        if call(image + HAS_MODEL, &[m])[0] & 0xff == 0 {
            return Err(());
        }
        let size = size_of(image, name);
        call(image + MODEL_RELEASE, &[m]);
        known.push((name, size));
        Ok(size)
    }
}

/// Finds the bench's place against the wall. The rooms load as he comes near,
/// so a while passes before the place is taken without a wall seen.
///
/// # Safety
/// As `call`.
unsafe fn find_place(image: usize, s: &mut State, now: u64) {
    let since = *s.came.get_or_insert(now);
    // SAFETY: by contract.
    unsafe {
        let Ok(Some(size)) = true_size(image, BENCH) else {
            if now >= since + 20_000 {
                s.came = Some(now + 60_000);
                tracing::warn!("la casita: the bench did not load");
            }
            return;
        };
        let turned = size.s[1] > size.s[0];
        let mut b = Bench { at: [BENCH_X, 0.0, FLOOR], turned, size };
        let half = b.wide() / 2.0 - 0.05;
        let wall = [-half, 0.0, half].iter().filter_map(|dx| {
            let x = BENCH_X + dx;
            ray(image, [x, STOOD[1], FLOOR + 0.6], [x, STOOD[1] - 3.0, FLOOR + 0.6], 1).map(|h| h.0)
        }).filter(|d| (0.9..2.5).contains(d)).min_by(f32::total_cmp);
        if wall.is_none() && now < since + 6_000 {
            return;
        }
        b.at[1] = STOOD[1] - wall.unwrap_or(WALL) + b.deep() / 2.0 + 0.03;
        tracing::info!("la casita: {} ({:.2} by {:.2}, {:.2} high) at ({:.2} {:.2} {:.2}), wall {wall:.2?} m from where he stood", BENCH, b.wide(), b.deep(), size.s[2], b.at[0], b.at[1], b.at[2]);
        s.bench = Some(b);
        *FRONT.lock().unwrap_or_else(|e| e.into_inner()) = Some([b.at[0], b.wide() / 2.0, b.at[1] + b.deep() / 2.0]);
        s.came = None;
    }
}

/// The height of the bench's top: a ray down on it, or its box's.
///
/// # Safety
/// As `call`.
unsafe fn find_top(image: usize, s: &mut State, b: &Bench, now: u64) {
    if site_props_of(SITE).is_empty() {
        return;
    }
    let since = *s.came.get_or_insert(now);
    let [x, y, z] = b.at;
    // SAFETY: by contract. (17: the map and objects.)
    let hit = unsafe { ray(image, [x, y, z + 1.7], [x, y, z + 0.3], 17) }.map(|h| h.1[2]).filter(|t| (0.6..1.2).contains(&(t - z)));
    if hit.is_none() && now < since + 1_500 {
        return;
    }
    let top = hit.unwrap_or(z + b.size.s[2].min(1.0));
    tracing::info!("la casita: the bench's top is {:.2} m up ({})", top - z, if hit.is_some() { "seen" } else { "by its box" });
    s.top = Some(top);
}

/// Where the lamp goes: on the front door's wall, beside the bag in the corner.
///
/// # Safety
/// As `call`.
unsafe fn lamp_wall(image: usize) -> [f32; 2] {
    let [x, y, z] = LAMP_FROM;
    // SAFETY: by contract. (1: the map only.)
    let (south, west) = unsafe {
        let south = ray(image, [x, y, z], [x, y - 3.0, z], 1).map(|h| h.1[1]);
        let at = along_the_wall(south);
        (south, ray(image, [x, at, z], [x - 3.0, at, z], 1).map(|h| h.1[0]))
    };
    let at = [west.filter(|w| (w - LAMP_WALL[0]).abs() < 0.8).unwrap_or(LAMP_WALL[0]), along_the_wall(south)];
    tracing::info!("la casita: the lamp's walls: west {west:?}, south {south:?}; it goes to {at:?}");
    at
}

/// Beside the bag in the corner, never back before the door or into the wall.
fn along_the_wall(south: Option<f32>) -> f32 {
    south.map_or(LAMP_WALL[1], |y| y + BAG_CORNER).clamp(-3338.75, -3338.15)
}

/// Turns the radio on.
///
/// # Safety
/// As `call`.
unsafe fn music(image: usize, s: &mut State, now: u64) {
    let model = mm3(RADIO);
    let Some(e) = site_props_of(SITE).into_iter().find(|p| p.0 == model).map(|p| p.1) else {
        s.plays = None;
        return;
    };
    let (_, at, tries) = *s.plays.as_ref().filter(|p| p.0 == e).unwrap_or(&(e, now, 0));
    s.plays = Some((e, at, tries));
    if now < at || tries > 4 {
        return;
    }
    // SAFETY: by contract; the entity was made by us and is there this frame.
    unsafe {
        let yes = |native: Addr, args: &[u64]| call(image + native, args)[0] & 0xff != 0;
        if yes(RADIO_IS_ON, &[e[0], e[1], 0]) {
            let tuned = yes(RADIO_STATION, &[e[0], e[1], u64::from(STATION), 0, 0]);
            let loud = yes(RADIO_VOLUME, &[e[0], e[1], u64::from(VOLUME.to_bits()), 0]);
            tracing::info!("la casita: {} plays (station {tuned}, volume {loud})", RADIO);
            s.plays = Some((e, u64::MAX, tries));
        } else if tries < 4 {
            let on = yes(RADIO_ON, &[e[0], e[1], 0]);
            let tuned = yes(RADIO_STATION, &[e[0], e[1], u64::from(STATION), 0, 0]);
            tracing::info!("la casita: {} turned on: {on}, station {tuned}", RADIO);
            s.plays = Some((e, now + 1_500, tries + 1));
        } else {
            tracing::warn!("la casita: {} has no music in it", RADIO);
            s.plays = Some((e, now, 5));
        }
    }
}

/// # Safety
/// As `shop::call`; on the hook's script thread.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    if s.bench.is_some() {
        // (Every frame, or it flickers.)
        let [x, y] = s.wall.unwrap_or(LAMP_WALL);
        let p = place([x + 0.4, y, FLOOR + 1.7]);
        let [red, green, blue] = LAMP_COLOR;
        // SAFETY: by contract.
        unsafe { call(image + DRAW_LIGHT, &[p[0], p[1], red, green, blue, u64::from(LAMP_RANGE.to_bits()), u64::from(LAMP_STRENGTH.to_bits())]) };
    }
    if now < s.next || !crate::modsave::ready() {
        return;
    }
    s.next = now + 100;
    // SAFETY: by contract, throughout.
    unsafe {
        let me = call(original, &[]);
        let me = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let far = (pos[0] - STOOD[0]).hypot(pos[1] - STOOD[1]);
        if far > SHOWN || !super::trap::owned() {
            INSIDE.store(false, Ordering::Relaxed);
            FLOORED.store(false, Ordering::Relaxed);
            if s.step != Step::Idle {
                tracing::info!("la casita: he left, the batch is lost");
                s.step = Step::Idle;
            }
            if s.bench.take().is_some() {
                super::set_site(SITE, STOOD, 0.0);
                shopprompt::offer(Source::Casita, None);
            }
            (s.top, s.came, s.plays, s.said) = (None, None, None, None);
            return;
        }
        if !floored() {
            let [x, y, z] = super::staff::tyrone();
            // (1: the map only.)
            if ray(image, [x, y, z + 1.2], [x, y, z - 0.5], 1).is_some_and(|h| (h.1[2] - z).abs() < 0.25) {
                FLOORED.store(true, Ordering::Relaxed);
                tracing::info!("la casita: Tyrone's floor is there, he is {far:.0} m from the bench");
            }
        }
        let Some(b) = s.bench else {
            if far < 15.0 {
                find_place(image, s, now);
            }
            return;
        };
        if s.top.is_none() {
            find_top(image, s, &b, now);
        }
        if s.wall.is_none() && inside() {
            s.wall = Some(lamp_wall(image));
        }
        super::set_site(SITE, STOOD, SHOWN + 5.0);
        // (Nothing new is put there before all of it is loaded.)
        let waits = std::cell::Cell::new(false);
        let all = layout(&b, s.top, [s.bags, super::trap::cash()], s.wall.unwrap_or(LAMP_WALL), &|n| true_size(image, n).unwrap_or_else(|()| {
            waits.set(true);
            None
        }));
        if !waits.get() {
            super::set_site_extras(SITE, all);
        }
        music(image, s, now);
        if !inside() && (call(image + super::GET_INTERIOR_FROM_ENTITY, &me)[0] as u32 != 0 || (pos[0] - LAMP_FROM[0]).hypot(pos[1] - LAMP_FROM[1]) < 2.0) {
            INSIDE.store(true, Ordering::Relaxed);
            tracing::info!("la casita: he is in the house; the lamp is {:?}", LAMPS.iter().find_map(|n| Some((*n, size_of(image, n)?))));
        }
        works(image, me, s, &b, pos, now);
    }
}

const SOUTH: f32 = std::f32::consts::PI;

/// He goes to the hot plates and plays `kind` there, facing `heading`, till he
/// is told to stop: the game holds a scenario of the player's through his
/// buttons (run 885).
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn plays(image: usize, me: [u64; 2], stand: Pos, heading: f32, kind: u32) {
    let p = place(stand);
    // SAFETY: by contract. (No teleport: he walks the step.)
    unsafe { call(image + SCENARIO_AT, &[me[0], me[1], u64::from(kind), p[0], p[1], u64::from(heading.to_bits()), u64::from(u32::MAX), 0, 0, 0, u64::from((-1.0f32).to_bits()), 0]) };
}

/// He is let go, by the scenario's own way out.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn lets_go(image: usize, me: [u64; 2]) {
    // SAFETY: by contract.
    unsafe {
        call(image + NORMAL_EXIT, &[me[0], me[1]]);
        call(image + CLEAR_PED_TASKS, &[me[0], me[1], 0, 0]);
    }
}

/// Whether the game offers something of its own at the radio now (its "Radio"
/// on the D-pad): ours yields.
///
/// # Safety
/// As `call`.
unsafe fn game_offers(image: usize, s: &mut State, now: u64) -> bool {
    let model = mm3(RADIO);
    let Some(e) = site_props_of(SITE).into_iter().find(|p| p.0 == model).map(|p| p.1) else {
        return false;
    };
    let mut target = [0u64; 2];
    // SAFETY: by contract; the entity was made by us and is there this frame.
    let aimed = unsafe { call(image + INTERACTION_TARGET, &[0, target.as_mut_ptr() as u64, 0, 1])[0] } & 0xff != 0 && target == e;
    if s.own {
        // (An action that shows for 20 s on end isn't counted: no asking again.)
        return true;
    }
    // At the deck's speaker there are two, "Examine" and "Radio". One alone may
    // be "Dance", which comes with any music.
    let (n, kind, with) = super::game_prompts_shown(image);
    if aimed || n >= 2 {
        let since = *s.offers.get_or_insert(now);
        if now >= since + 800 {
            tracing::info!("la casita: the game has its own prompt at {} (aimed at it: {aimed}; {n} actions, the first of type {kind}, with {with:#x})", RADIO);
            s.own = true;
        }
        return true;
    }
    s.offers = None;
    false
}

/// The radio's next station: its name, if we know it.
///
/// # Safety
/// As `call`.
unsafe fn next_station(image: usize, s: &mut State) -> Option<&'static str> {
    let model = mm3(RADIO);
    let e = site_props_of(SITE).into_iter().find(|p| p.0 == model)?.1;
    // SAFETY: by contract; the entity was made by us and is there this frame.
    unsafe {
        let n = (call(image + STATIONS, &[])[0] as u32).min(64);
        for _ in 0..n {
            s.station = (s.station + 1) % n;
            let hash = call(image + STATION_NAME, &[u64::from(s.station)])[0] as u32;
            if hash == 0 || call(image + RADIO_STATION, &[e[0], e[1], u64::from(hash), 0, 0])[0] & 0xff == 0 {
                continue;
            }
            let name = station_name(hash);
            tracing::info!("la casita: the radio is on station {} of {n}, {hash:08x} {name:?}", s.station);
            return Some(name.unwrap_or("another station"));
        }
        let all: Vec<u32> = (0..n).map(|i| call(image + STATION_NAME, &[u64::from(i)])[0] as u32).collect();
        tracing::warn!("la casita: the radio took none of the {n} stations {all:08x?}");
    }
    None
}

fn station_name(hash: u32) -> Option<&'static str> {
    // (The sound's own hashes have 29 bits.)
    STATION_NAMES.iter().find(|n| (crate::shop::joaat(n.0) ^ hash) & 0x1fff_ffff == 0).map(|n| n.1)
}

/// The cook: his press, the wait, the bagging.
///
/// # Safety
/// As `call`.
unsafe fn works(image: usize, me: [u64; 2], s: &mut State, b: &Bench, pos: Pos, now: u64) {
    let pressed = shopprompt::pressed(Source::Casita);
    // Where he stands for it: as near to the bench's front as it lets him.
    let cooks = b.cooks();
    // (A scenario's place is on the floor. His own height, a meter up, had
    // him cook in the air: the owner, 2026-12-28.)
    let stand = [cooks[0], cooks[1] + 0.27, FLOOR];
    let off = (pos[0] - stand[0]).hypot(pos[1] - stand[1]);
    // SAFETY: by contract.
    unsafe {
        let yes = |native: Addr, args: &[u64]| call(image + native, args)[0] & 0xff != 0;
        let well = !yes(DEAD_OR_DYING, &[me[0], me[1], 1]) && !yes(IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]);
        let heading = f32::from_bits(call(image + GET_HEADING, &[me[0], me[1]])[0] as u32);
        let faces = before(b, pos, heading) && well && s.top.is_some();
        *SIGN.lock().unwrap_or_else(|e| e.into_inner()) = s.top.map(|t| [cooks[0], cooks[1], t + 0.1]);
        if pressed && faces && s.step == Step::Idle && s.bags < BAGS_MOST && super::trap::supplies() > 0 {
            tracing::info!("la casita: he cooks a batch, {off:.2} m from his place");
            (s.step, s.said, s.kind, s.asked, s.held, s.again) = (Step::Cooks(now), None, 0, now, false, false);
            plays(image, me, stand, SOUTH, COOKING[0]);
        }
        let tray = !faces && s.step == Step::Idle && s.bags > 0 && s.top.is_some() && well && at_tray(b, pos, heading);
        if tray {
            *SIGN.lock().unwrap_or_else(|e| e.into_inner()) = s.top.map(|t| [b.at[0] - b.wide() / 2.0 * 0.6, cooks[1], t + 0.1]);
        }
        if pressed && tray {
            // Into the stash the phone's Silk Alley shows (the owner,
            // 2026-12-28: "i like the mechanic").
            let text = match super::alley::takes_crack(s.bags, BAG_GRAMS) {
                None => "Try again in a moment.".into(),
                Some(0) => "La Casita's stock is full.".into(),
                Some(n) => {
                    tracing::info!("la casita: he picks up {n} of {} bags, {}g", s.bags, n * BAG_GRAMS);
                    s.bags -= n;
                    ON_TRAY.store(s.bags, Ordering::Relaxed);
                    let left = if s.bags > 0 { " The rest doesn't fit." } else { "" };
                    format!("{}g of crack picked up. It's in La Casita's stock.{left}", n * BAG_GRAMS)
                }
            };
            s.said = Some((text, now + TOLD_MS));
        }
        let cash = if !faces && !tray && s.step == Step::Idle && s.top.is_some() && well && self::faces(pos, heading, CASH_ON, 1.3) { super::trap::cash() } else { 0 };
        if cash > 0 {
            *SIGN.lock().unwrap_or_else(|e| e.into_inner()) = Some([CASH_ON[0], CASH_ON[1], CASH_ON[2] + 0.15]);
        }
        if pressed && cash > 0 {
            let n = super::trap::picks_up();
            s.said = Some((format!("{} picked up. It's in your bank.", crate::shopmoney::money(n.into())), now + TOLD_MS));
        }
        // Tyrone, by the graffiti wall.
        let him = super::staff::tyrone();
        let talk = s.step == Step::Idle && well && (pos[0] - him[0]).hypot(pos[1] - him[1]) < TALKS_AT && (pos[2] - STOOD[2]).abs() < 1.0;
        if talk {
            *SIGN.lock().unwrap_or_else(|e| e.into_inner()) = Some([him[0], him[1], him[2] + 1.1]);
        }
        if pressed && talk {
            s.said = Some((super::trap::talks(), now + TOLD_MS));
        }
        let radio = !faces && !tray && cash == 0 && !talk && s.step == Step::Idle && well && s.top.is_some() && at_radio(pos);
        let radio = if at_radio(pos) && s.step == Step::Idle { !game_offers(image, s, now) && radio } else { radio };
        if radio {
            *SIGN.lock().unwrap_or_else(|e| e.into_inner()) = Some([RADIO_AT[0], RADIO_AT[1], FLOOR + 0.45]);
        }
        if pressed && radio {
            s.said = Some((next_station(image, s).map_or_else(|| "The radio stays on this station.".into(), |n| format!("Radio: {n}")), now + 2_000));
        }
        if s.step != Step::Idle {
            let using = yes(USING_SCENARIO, &[me[0], me[1], 0]);
            if using && !s.held {
                tracing::info!("la casita: he is at it after {} ms (kind {})", now - s.asked, s.kind);
            }
            s.held |= using;
            let stops = matches!(s.step, Step::Cooks(_)) && crate::shopprompt::b_stops();
            // Knocked away from it, or up again by himself.
            let lost = !well || off > 1.5 || s.held && !using && now >= s.asked + 2_500 && matches!(s.step, Step::Cooks(_));
            if lost && well && off <= 1.5 && !stops && !s.again {
                tracing::info!("la casita: the scenario let him go, {off:.2} m off; put back to it");
                (s.again, s.held, s.asked) = (true, false, now);
                plays(image, me, stand, SOUTH, COOKING[s.kind]);
            } else if stops || lost {
                tracing::info!("la casita: the cook ends early (B {stops}, well {well}, {off:.2} m off, in the scenario {using})");
                if well {
                    lets_go(image, me);
                }
                s.step = Step::Idle;
                s.said = Some(("You stopped cooking. You keep the supplies.".into(), now + TOLD_MS));
            } else if !s.held && now >= s.asked + 5_000 && matches!(s.step, Step::Cooks(_)) && s.kind + 1 < COOKING.len() {
                // This one does not play here: the next.
                s.kind += 1;
                s.asked = now;
                tracing::warn!("la casita: scenario {:#010x} did not begin, trying {:#010x}", COOKING[s.kind - 1], COOKING[s.kind]);
                plays(image, me, stand, SOUTH, COOKING[s.kind]);
            }
        }
        let was = s.step;
        s.step = next(was, now);
        match (was, s.step) {
            (Step::Cooks(_), Step::Bags(_)) => {
                tracing::info!("la casita: he bags it");
                plays(image, me, stand, SOUTH, BAGGING);
            }
            (Step::Bags(_), Step::Idle) => {
                lets_go(image, me);
                s.bags += 1;
                ON_TRAY.store(s.bags, Ordering::Relaxed);
                super::trap::uses_one();
                let all = if s.bags == 1 { "1 bag".to_owned() } else { format!("{} bags", s.bags) };
                tracing::info!("la casita: {all}");
                s.said = Some((format!("Crack bagged. {all} on the tray. Supplies left for {} more.", super::trap::supplies()), now + TOLD_MS));
            }
            _ => {}
        }
        s.said = s.said.take().filter(|x| now < x.1);
        let text = s.said.as_ref().map(|x| x.0.clone()).or_else(|| line(s.step, faces, s.bags, [super::trap::supplies(), super::trap::coming()], now)).or_else(|| (tray && s.bags > 0).then(|| picks(s.bags))).or_else(|| (cash > 0).then(|| format!("Hold Y   Pick up {}", crate::shopmoney::money(cash.into())))).or_else(|| talk.then(|| format!("Hold Y   Talk to {}", super::trap::NAME))).or_else(|| radio.then(|| "Hold Y   Change station".into()));
        shopprompt::offer(Source::Casita, text.map(|t| (off, t)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Size = Size { lo: [-0.9, -0.35, 0.0], s: [1.8, 0.7, 0.9] };

    fn bench(size: Size) -> Bench {
        Bench { at: [BENCH_X, STOOD[1] - 1.1, FLOOR], turned: size.s[1] > size.s[0], size }
    }

    #[test]
    fn a_batch_is_cooked_then_bagged() {
        let s = Step::Cooks(1_000);
        assert_eq!((next(s, 20_999), next(s, 21_000)), (s, Step::Bags(21_000)));
        assert_eq!((next(Step::Bags(21_000), 29_999), next(Step::Bags(21_000), 30_000)), (Step::Bags(21_000), Step::Idle));
        assert_eq!(line(Step::Idle, true, 0, [1, 0], 0).as_deref(), Some("Hold Y   Cook a batch of crack (28g)"));
        assert!(line(Step::Idle, false, 0, [1, 0], 0).is_none());
        assert!(!line(Step::Idle, true, BAGS_MOST, [1, 0], 0).unwrap().starts_with("Hold Y"));
        assert!([[0, 0], [0, 5]].iter().all(|n| line(Step::Idle, true, 0, *n, 0).unwrap().starts_with("Out of supplies.")));
        assert!(line(s, false, 0, [0, 0], 2_000).unwrap().ends_with("Press B to stop."));
    }

    #[test]
    fn everything_stands_on_the_bench_and_each_bag_shows() {
        let small = |_: &'static str| Some(Size { lo: [-0.05, -0.05, 0.0], s: [0.1, 0.1, 0.1] });
        let b = bench(BOX);
        let top = FLOOR + 0.9;
        assert_eq!(layout(&b, None, [5, 9], LAMP_WALL, &small).len(), 1);
        let none = layout(&b, Some(top), [0, 0], LAMP_WALL, &small);
        let full = layout(&b, Some(top), [40, 9_999], LAMP_WALL, &small);
        assert_eq!(full.len() - none.len(), BAGS_MOST as usize + 1);
        let radio = mm3(RADIO);
        assert!(full.iter().any(|e| e.model == radio && e.at[2] < top));
        let lamp = mm3(LAMPS[0]);
        for e in full[1..].iter().filter(|e| e.model != radio && e.model != lamp && !CASH.iter().any(|c| mm3(c) == e.model)) {
            assert!((e.at[0] - b.at[0]).abs() < 0.9 && (e.at[1] - b.at[1]).abs() < 0.35 && e.at[2] >= top, "{e:?}");
        }
        // No two on one place, or one of them would not be made.
        for (i, e) in full.iter().enumerate() {
            assert!(full[..i].iter().all(|o| o.model != e.model || o.at != e.at));
        }
    }

    #[test]
    fn the_cash_is_on_the_kitchen_counter() {
        let small = |_: &'static str| Some(Size { lo: [-0.05, -0.05, 0.0], s: [0.1, 0.1, 0.1] });
        let with = layout(&bench(BOX), Some(7.54), [0, 300], LAMP_WALL, &small);
        let pile = with.iter().find(|e| e.model == mm3(CASH[0])).unwrap();
        assert!((pile.at[0] - CASH_ON[0]).abs() < 0.1 && (pile.at[2] - CASH_ON[2]).abs() < 1e-3);
        // Where the owner stood when he put it there.
        assert!(faces([-2863.91, -3340.49, 7.67], 2.315, CASH_ON, 1.3) && !faces([-2863.91, -3340.49, 7.67], 0.0, CASH_ON, 1.3));
    }

    #[test]
    fn the_prompt_is_for_him_who_faces_the_bench() {
        let b = bench(BOX);
        let front = b.at[1] + 0.35;
        let south = std::f32::consts::PI;
        assert!(before(&b, [b.at[0], front + 0.35, 7.67], south));
        assert!(before(&b, [b.at[0], front + 0.35, 7.67], south + 0.9));
        // At the radio: its own prompt has the button there.
        assert!(!before(&b, [b.at[0] - 0.72 * 0.9, front + 0.35, 7.67], south));
        // His back or his side to it, over at the mattress, a step back.
        assert!(!before(&b, [b.at[0], front + 0.35, 7.67], 0.85));
        assert!(!before(&b, [b.at[0], front + 0.35, 7.67], 1.77));
        assert!(!before(&b, [b.at[0] - 1.1, front + 0.2, 7.67], south));
        assert!(!before(&b, [b.at[0], front + 1.0, 7.67], south));
        // The tray's own place, never both.
        let at = [b.at[0] - 0.6 * 0.9, front + 0.35, 7.67];
        assert!(at_tray(&b, at, south) && !before(&b, at, south) && !at_tray(&b, at, 0.0));
        assert!(!at_tray(&b, [b.at[0], front + 0.35, 7.67], south));
    }

    #[test]
    fn a_bench_drawn_the_other_way_is_turned_along_the_wall() {
        let b = bench(Size { lo: [-0.1, -0.9, 0.0], s: [0.7, 1.8, 0.9] });
        assert_eq!((b.wide(), b.deep()), (1.8, 0.7));
        // Its box's middle is where it was asked for, though its origin is not.
        let e = put("x", b.size, b.at, 90.0);
        assert!((e.at[0] - b.at[0]).abs() < 1e-3 && (e.at[1] - (b.at[1] - 0.25)).abs() < 1e-3, "{e:?}");
    }

    #[test]
    fn the_lamp_goes_beside_the_bag_in_the_corner() {
        assert_eq!((along_the_wall(None), along_the_wall(Some(-3337.0)), along_the_wall(Some(-3341.0))), (LAMP_WALL[1], -3338.15, -3338.75));
        assert!((along_the_wall(Some(-3339.5)) + 3338.55).abs() < 1e-2);
    }

    #[test]
    fn a_station_is_known_by_either_hash() {
        let h = crate::shop::joaat(b"radio_flash_fm");
        assert_eq!((station_name(h), station_name(h & 0x1fff_ffff), station_name(1)), (Some("Flash FM"), Some("Flash FM"), None));
        assert!(at_radio([-2868.56, -3350.97, 7.67]) && !at_radio([BENCH_X, STOOD[1] - 0.4, 7.67]));
    }

    #[test]
    fn the_bags_are_kept_with_the_save() {
        restore(&["casita 0 -1 0".into()]);
        assert_eq!(save_lines(), ["casita 0 -1 0"]);
        // (The boombox of a save before dev273 is the speaker again.)
        restore(&["casita 0 -1 3".into()]);
        assert!(save_lines().is_empty());
        restore(&["casita 3 2".into()]);
        assert_eq!(save_lines(), ["casita 3 -1 -1"]);
        restore(&["casita 99 77".into()]);
        assert_eq!(save_lines(), ["casita 12 -1 -1"]);
        // (dev267 kept the counter's place there.)
        restore(&["casita 0 -1 -1 -286512 -334275 757".into()]);
        assert!(save_lines().is_empty());
        restore(&[]);
        assert!(save_lines().is_empty());
    }
}
