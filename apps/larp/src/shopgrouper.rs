//! Brian's runs (a contact in Messages; Pete's until 2026-12-24, and still so
//! in the save's lines and the settings' names): he runs the smuggling, his
//! pilot drops bales by night off the south-west coast, now and then on an
//! island's shore; they are fetched by boat within a day and sold to Skeeter,
//! who waits at a shack on a point of the Grassrivers. A bale is taken up by
//! coming close to it, without a prompt, so that nothing is in the way at the
//! wheel. What it holds is the game's own weed, in the game's own bag.
//!
//! The script thread keeps the run and its texts (kept with the save, tag
//! `pete`); the rooms' maker thread makes the bales (a site's extras) and
//! Skeeter.

use crate::shopbrian::{Lab, Says};
use super::{call, lottest, mm3, place, ray, read, spawn_allowed, staff, u64_at, unplace, vehicles_near, Extra, IS_MODEL_IN_CDIMAGE, TASK_UNPIN};
use crate::modaddr::Addr;
use crate::modsave;
use crate::shopconfig::{self, K};
use crate::shopmap::{Marker, Status, Want};
use crate::shopmoney::money;
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop::{self as menu, chat::{Contact, Line, Sticker, Who}};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

type Entity = [u64; 2];
type Pos = [f32; 3];

const DOES_EXIST: Addr = Addr(0x3c0_7510);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const SET_HEADING: Addr = Addr(0x3c1_3b80);
const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
const INVINCIBLE: Addr = Addr(0x3c1_4370);
const BLOCK_EVENTS: Addr = Addr(0x4bd_5cb0);
const KEEP_TASK: Addr = Addr(0x4bd_95e0);
const FLEE_ATTRIBUTES: Addr = Addr(0x4bd_8d60);
const DELETE_PED: Addr = Addr(0x4bc_9280);
const GET_WANTED: Addr = Addr(0x3e8_85a0);
const SET_WANTED: Addr = Addr(0x3e9_1db0);
/// What a run that is talked about brings, at the bale that gives it away; a
/// big one.
const STARS: i32 = 3;
const BIG_STARS: i32 = 4;
/// Runs before he has cocaine for him too.
const TRUST: u32 = 5;

/// Where a load comes down: open water, all of it inside the owner's red line
/// round Leonida Bay and the Grassrivers (his drawing of 2026-12-27, fitted to
/// the game's map to some 10 m), as is all of SHORES.
const DROPS: [[f32; 2]; 10] = [
    [-4140.0, -6006.0], [-5239.0, -4454.0], [-4860.0, -5912.0], [-5250.0, -5270.0], [-4397.0, -5064.0], [-4771.0, -5422.0], [-4445.0, -5717.0],
    [-4103.0, -5485.0], [-4524.0, -6143.0], [-4903.0, -4728.0],
];
/// Drops with a place for each bale. The first 10 are by a beach or an island
/// (the owner's word, 2026-12-27: "sometimes the drop fall on land"): the second
/// lies on the sand, and in most the fourth. The others are in the bay and the
/// marsh, all in the water. Numbers go on after DROPS.
const SHORES: [[[f32; 2]; BALES]; 22] = [
    [[-5345.0, -4265.0], [-4934.0, -4044.0], [-4687.0, -3896.0], [-4829.0, -4275.0], [-5076.0, -4333.0], [-5213.0, -4044.0]],
    [[-5081.0, -4354.0], [-5018.0, -4007.0], [-5260.0, -4080.0], [-4818.0, -4217.0], [-5334.0, -4328.0], [-4776.0, -3933.0]],
    [[-5081.0, -4433.0], [-4818.0, -4222.0], [-5318.0, -4280.0], [-5124.0, -4086.0], [-4692.0, -4475.0], [-4892.0, -3954.0]],
    [[-4418.0, -4838.0], [-4497.0, -4554.0], [-4371.0, -4317.0], [-4676.0, -4359.0], [-4929.0, -4428.0], [-4734.0, -4759.0]],
    [[-4150.0, -5206.0], [-4329.0, -4586.0], [-4482.0, -4964.0], [-4087.0, -4933.0], [-3903.0, -4517.0], [-3892.0, -5185.0]],
    [[-4113.0, -5380.0], [-3582.0, -5217.0], [-4155.0, -5017.0], [-3903.0, -5112.0], [-3692.0, -5496.0], [-3997.0, -4817.0]],
    [[-3561.0, -5659.0], [-3256.0, -5306.0], [-3571.0, -5401.0], [-3829.0, -5259.0], [-3250.0, -5596.0], [-3808.0, -5517.0]],
    [[-4255.0, -5438.0], [-3892.0, -5128.0], [-3871.0, -5596.0], [-3745.0, -5370.0], [-4087.0, -5833.0], [-3603.0, -5596.0]],
    [[-4040.0, -5912.0], [-3961.0, -5443.0], [-3671.0, -5538.0], [-3771.0, -5806.0], [-3882.0, -6127.0], [-3419.0, -5575.0]],
    [[-3782.0, -6311.0], [-3661.0, -6054.0], [-3929.0, -6069.0], [-3761.0, -5791.0], [-3445.0, -6185.0], [-3524.0, -5696.0]],
    [[-4918.0, -3965.0], [-4666.0, -4275.0], [-4403.0, -3912.0], [-4387.0, -4175.0], [-4655.0, -3933.0], [-4261.0, -3680.0]],
    [[-4634.0, -4217.0], [-4397.0, -4386.0], [-4382.0, -4717.0], [-4613.0, -4554.0], [-3919.0, -4375.0], [-4140.0, -4596.0]],
    [[-4208.0, -4280.0], [-4671.0, -4170.0], [-4545.0, -3944.0], [-4076.0, -3833.0], [-4471.0, -4333.0], [-4334.0, -3775.0]],
    [[-4366.0, -3796.0], [-3950.0, -3607.0], [-4197.0, -3554.0], [-3819.0, -3944.0], [-4087.0, -3875.0], [-4240.0, -4086.0]],
    [[-5066.0, -4733.0], [-4860.0, -4391.0], [-4808.0, -4870.0], [-5239.0, -4528.0], [-5181.0, -4228.0], [-4592.0, -4512.0]],
    [[-4855.0, -4764.0], [-4529.0, -5070.0], [-4608.0, -4543.0], [-4324.0, -4885.0], [-4803.0, -5159.0], [-5050.0, -4991.0]],
    [[-5097.0, -5843.0], [-4887.0, -6001.0], [-5281.0, -6048.0], [-5318.0, -5491.0], [-5066.0, -5580.0], [-5408.0, -5764.0]],
    [[-3634.0, -5427.0], [-3429.0, -5648.0], [-3782.0, -5954.0], [-4076.0, -5491.0], [-3377.0, -5391.0], [-3961.0, -5738.0]],
    [[-5329.0, -4586.0], [-5518.0, -5001.0], [-5602.0, -4733.0], [-5239.0, -5233.0], [-5197.0, -4870.0], [-5550.0, -5301.0]],
    [[-4255.0, -5533.0], [-4629.0, -5685.0], [-4818.0, -5417.0], [-4508.0, -5312.0], [-4203.0, -5080.0], [-4555.0, -4964.0]],
    [[-3577.0, -4270.0], [-3634.0, -3928.0], [-3455.0, -3659.0], [-3345.0, -3986.0], [-3840.0, -3749.0], [-4071.0, -3886.0]],
    [[-3350.0, -3980.0], [-3503.0, -4207.0], [-3098.0, -4038.0], [-3761.0, -4317.0], [-3619.0, -3975.0], [-3261.0, -4286.0]],
];
const PLACES_OF_DROPS: usize = DROPS.len() + SHORES.len();
/// The most bales of any run, and those of the usual one.
const BALES: usize = 6;
const FEW: usize = 4;
/// At sea: one in the middle, the others this far round it (metres, degrees),
/// so that any two are 250 to 490 m apart ("spread out farther", the owner,
/// 2026-12-27). The whole is turned another way
/// each run.
const RING: f32 = 255.0;
const ROUND: [f32; BALES - 1] = [0.0, 144.0, 216.0, 72.0, 288.0];
/// What one bale holds, of the game's weed or its cocaine.
const UNITS: u32 = 5;
const WEED: u32 = crate::shopbag::PRODUCT_ITEMS[1];
const COCAINE: u32 = crate::shopbag::PRODUCT_ITEMS[4];

fn goods(big: bool) -> u32 {
    if big { COCAINE } else { WEED }
}

fn load_of(big: bool) -> usize {
    if big { BALES } else { FEW }
}
/// A bale is taken up this near, at walking pace or by a slow boat.
const REACH: f32 = 7.0;
const REACH_UP: f32 = 6.0;
/// One on land: he has to get out for it.
const REACH_LAND: f32 = 3.0;
/// The ground under a bale is known this near.
const GROUND_AT: f32 = 80.0;
const SLOW: f32 = 9.0;
const SEEN: f32 = 740.0;
/// A bale in the water moves with it this near.
const BOBS: f32 = 130.0;
pub(super) const SITE: u32 = 0x5045_5445;
const BALE_MODELS: [&str; 4] = ["prop_am_coke_bale_01a", "prop_am_coke_bale_02a", "prop_am_coke_bale_damaged_01a", "prop_am_weed_bag_01a"];

/// Where Skeeter waits: the boardwalk of the swamp camp, by the owner's own
/// place on it (the map, 2026-12-22, within some 3 m), and, one run in
/// OLD_ONE_IN, the sand by the lone shack on the point at (-4181, -4378).
const PLACES: [[f32; 2]; 2] = [[-3992.5, -4130.5], [-4165.0, -4384.0]];
const CAMP: u8 = 0;
const OLD: u8 = 1;
const OLD_ONE_IN: u64 = 6;
/// Tried in turn until one is flat, open ground.
const OLD_SPOTS: [[f32; 2]; 14] = [
    [-4170.0, -4384.0], [-4167.0, -4387.0], [-4172.0, -4378.0], [-4165.0, -4380.0], [-4163.0, -4390.0], [-4160.0, -4384.0], [-4169.0, -4372.0],
    [-4193.0, -4376.0], [-4197.0, -4379.0], [-4200.0, -4374.0], [-4204.0, -4378.0], [-4189.0, -4371.0], [-4155.0, -4392.0], [-4150.0, -4378.0],
];

/// The camp's: all round the owner's place, the nearest first. The walk runs
/// east from there, about 2 m wide, over the water.
fn spots(place: u8) -> Vec<[f32; 2]> {
    if place == OLD {
        return OLD_SPOTS.into();
    }
    let c = PLACES[0];
    let mut all: Vec<[f32; 2]> = (-10..=22).flat_map(|i| (-14..=14).map(move |k| [c[0] + i as f32 * 0.5, c[1] + k as f32 * 0.5])).collect();
    let d = |p: &[f32; 2]| (p[0] - c[0]).hypot(p[1] - c[1]);
    all.sort_by(|a, b| d(a).total_cmp(&d(b)));
    all
}
const SKEETER_MODELS: [&str; 3] = ["cs_mangrove_hunter", "cs_hunter", "cs_dealergoon_joe"];
const MAKE_AT: f32 = 90.0;
const LEAVE_AT: f32 = 130.0;
const TALK: f32 = 2.6;

const HOUR: i64 = 3_600;
/// He writes, and takes no for an answer, between these hours.
const DUSK: i64 = 20;
const LAST_CALL: i64 = 3;
/// What a run gets, and when he says that little of it is left.
const A_DAY: i64 = 24 * HOUR;
const LOW_AT: i64 = 4 * HOUR;
/// To the next one.
const REST: i64 = 14 * HOUR;

const BLIP: u32 = 0x504b_1000;
/// The owner's picks (2026-12-27).
const BLIP_SPRITE: u32 = crate::shop::joaat(b"blip_ambient_drugs_package");
const SKEETER_SPRITE: u32 = crate::shop::joaat(b"blip_ambient_cash");

/// Whether a map marker is one of a run's: shown from afar, as a goal.
pub(crate) fn is_marker(key: u32) -> bool {
    key & 0xffff_ff00 == BLIP
}

// The texts. What he can send first; numbers are kept in saves: new ones go
// at the end.
const ME_ASK: u8 = 0;
const ME_WHAT: u8 = 1;
const ME_YES: u8 = 2;
const ME_NO: u8 = 3;
const ME_WAY: u8 = 4;
const ME_OFF: u8 = 5;
const HEY: u8 = 6;
const JOB: u8 = 7;
const PAY: u8 = 8;
const SPOT: u8 = 9;
const NOPE: u8 = 10;
const DAY: u8 = 11;
const RESTING: u8 = 12;
const GO: u8 = 13;
const WALK: u8 = 14;
const PAID: u8 = 15;
const LATE: u8 = 16;
const OFFED: u8 = 17;
const GOOD: u8 = 18;
const LOST: u8 = 19;
const LOW: u8 = 20;
const N_BALE: u8 = 21;
const N_SOLD: u8 = 22;
const COPS: u8 = 23;
/// (No longer sent; in the logs of older saves.)
const GANG: u8 = 24;
/// The cocaine, once he trusts him.
const ME_BIG: u8 = 25;
const BIG: u8 = 26;
const BIG_SPOT: u8 = 27;
const BIG_COPS: u8 = 28;
/// The acid lab he lets (the owner's wish, 2026-12-24; shopbrian.rs): what he
/// is told, then what he says to it.
const ME_RENT: u8 = 29;
const ME_BACK: u8 = 30;
const ME_SURE: u8 = 31;
const ME_KEEP: u8 = 32;
const ME_OWE: u8 = 33;
const LAB_INTRO: u8 = 34;
const N_RENTED: u8 = 35;
const LAB_YOURS: u8 = 36;
const LAB_BROKE: u8 = 37;
const LAB_STRANGER: u8 = 38;
const LAB_NOT_NOW: u8 = 39;
const N_GAVE: u8 = 40;
const LAB_GAVE: u8 = 41;
const LAB_PAID: u8 = 42;
const LAB_LATE: u8 = 43;
const LAB_TOOK: u8 = 44;
const LAB_BOUGHT: u8 = 45;
const LAB_SURE: u8 = 46;
const LAB_KEEP: u8 = 47;
const LAB_OWE: u8 = 48;
const LAB_SQUARE: u8 = 49;
/// Out of nowhere: of no job (shopchat.rs says when).
const CHATS: u8 = 50;
const KINDS: u8 = 51;

fn who(kind: u8) -> Who {
    match kind {
        ..=ME_OFF | ME_BIG | ME_RENT..=ME_OWE => Who::Me,
        N_BALE | N_SOLD | N_RENTED | N_GAVE => Who::Note,
        _ => Who::Friend,
    }
}

/// `v`: which of its lines, or a note's number.
fn text(kind: u8, v: u32) -> String {
    let pick = |all: &[&str]| all[v as usize % all.len()].to_owned();
    match kind {
        ME_ASK => "Got any work?".into(),
        ME_WHAT => "Depends. What's the job?".into(),
        ME_YES => "I'm in. Send the spot".into(),
        ME_NO => "Not tonight".into(),
        ME_BIG => "Give me the cocaine".into(),
        BIG => format!("or 6 bales of the white stuff. {} but its hot. your call", money(v.into())),
        BIG_SPOT => pick(&["marked it. 6 of them. everybody wants this load so dont hang around", "its on your map. grab all 6 and get out of there"]),
        BIG_COPS => pick(&["they know about the white. every cop in the county is coming", "somebody sold us out. lose them before you go near skeeter"]),
        ME_WAY => "On my way".into(),
        ME_OFF => "Call it off".into(),
        HEY => pick(&["you got a boat? i got work", "no moon tonight. my pilot is going up. you around?", "plane is loaded. i need a man with a boat", "want to commit a federal crime? i pay good", "my last boat guy got lazy. dont be like him", "i got a load coming in tonight. you want in or not", "phone is on, plane is on. are you on", "got a load and nobody to carry it. thats you", "you awake? good. get your boat wet"]),
        JOB => pick(&["my pilot drops 4 bales at dark. you fetch. dont make me wait", "same deal. he drops 4 bales, you pick up, i get rich", "he comes in low over the glades, no lights. 4 bales. you go get them", "easy one. 4 bales, dark water, no questions", "he drops 4, you find 4. dont bring me 3"]),
        PAY => format!("you got one day to get them to skeeter. {} cash", money(v.into())),
        SPOT => pick(&["marked on your map. some may hit mud. get out and walk", "its on your map, all spread out. every one you grab, somebody may see"]),
        NOPE => pick(&["your loss. ill ask around", "fine. more for me", "you sound like my ex wife. the second one", "ok. ill call somebody hungry", "no? in this economy?", "suit yourself. boat guys are everywhere"]),
        DAY => pick(&["not in daylight. ask me after dark", "my planes dont go up in the sun. tonight", "sun is up. go to the beach like a normal person", "you want to do this at lunch? after dark man"]),
        RESTING => pick(&["let the swamp cool off. tomorrow night", "too hot right now. give it a night", "my pilot is drunk. tomorrow", "i call you when i got a load. not now", "plane needs a part. tomorrow", "nothing tonight. enjoy your legal evening"]),
        // (`v`: the place.)
        GO if v == u32::from(OLD) => "thats all of them. skeeter moved tonight, old shack on the point".into(),
        GO => "thats all of them. skeeter is on the boardwalk at the swamp camp".into(),
        WALK => pick(&["walk up slow. he dont like surprises", "dont touch his traps", "if he offers you jerky say no", "he talks to the gators. let him finish", "he smells like smoke and fish. dont say it", "say brian sent you. say it slow"]),
        PAID => pick(&["skeeter counted it twice. says youre alright", "smooth. just like 82", "he paid?? damn he likes you", "last guy got a handshake. you got cash. progress", "good work. dont buy anything shiny", "clean run. i almost smiled", "skeeter said nothing. thats a compliment", "thats how you do it. go take a shower"]),
        LATE => pick(&["too late. load is gone. you cost me money", "i gave you a whole day. a whole day. load is gone", "clock ran out. so did my patience. load is gone"]),
        OFFED => pick(&["fine. i send somebody else. lay low", "you quit on me? ok. i remember that", "ok. boat guy number two gets the call", "fine. but i already bought the gas"]),
        GOOD => pick(&["good. keep your lights low", "atta boy", "if you see lights they aint mine", "in 84 my guys did this with a canoe", "good. no lights, no radio, no singing", "thats my guy. watch the shallows", "dont stop to fish"]),
        LOST => pick(&["skeeter says you showed up empty. not good man", "no bales no money. you know how this works", "zero bales. my dog could bring me zero bales"]),
        LOW => pick(&["clock is running. few hours left. move", "where is my load? you got a few hours, then its gone", "i can hear the clock from here. go"]),
        COPS => pick(&["somebody talked. cops are on you. shake them before you go near skeeter", "radio is lit up, they know. lose them first, then skeeter", "you got company with badges. lose them, then skeeter"]),
        GANG => pick(&["kingfishers think thats their water. airboat coming your way, dont stop", "heads up, kingfisher patrol saw you load up. move"]),
        // (`v`: how many, and a hundred times the load; of before that, 4.)
        N_BALE => format!("{} of {} bales picked up", v % 100, if v >= 100 { v / 100 } else { FEW as u32 }),
        N_SOLD => format!("Sold to Skeeter for {}", money(v.into())),
        // (`v`: the rent of a day.)
        ME_RENT => format!("Rent me the lab, {} a day", money(v.into())),
        ME_BACK => "I'm done with the lab".into(),
        ME_SURE => "Yeah, take it back".into(),
        ME_KEEP => "Nah, I'll keep it".into(),
        ME_OWE => "Do I owe you?".into(),
        LAB_INTRO => "its brian. i got a lab in key lento if you want to rent it".into(),
        N_RENTED => "You're renting the Acid Lab".into(),
        LAB_YOURS => pick(&["its yours. dont burn it down", "deal. keep it quiet over there", "all yours. wear a mask. im serious"]),
        LAB_BROKE => pick(&["with what money. call me when your bank has some", "your bank says no. so i say no"]),
        LAB_STRANGER => "i dont rent to just anybody. get yourself a real business first".into(),
        LAB_NOT_NOW => pick(&["not now. get out of there first then we talk", "finish up at the lab first"]),
        N_GAVE => "You gave the lab back".into(),
        LAB_GAVE => pick(&["alright. i got it from here", "fine by me. door is always open. for money"]),
        LAB_PAID => pick(&["got the rent. good man", "rent came in. see you tomorrow", "paid on time. i like that", "money landed. pleasure doing business", "rent is in. you are my favorite tenant. only tenant"]),
        LAB_LATE => pick(&["rents late man. put money in your bank", "you forget something? rent. today", "i checked your bank. it was sad. fix it"]),
        LAB_TOOK => "you never paid me man. im taking the lab back".into(),
        LAB_BOUGHT => pick(&["you bought it huh. well its your problem now", "ok big shot. enjoy your lab"]),
        LAB_SURE => pick(&["whatever is in there stays with me. you sure", "you leave it, its all mine. upgrades too. sure about that"]),
        LAB_KEEP => pick(&["thats what i thought", "good. keep the money coming"]),
        // (`v`: what he owes.)
        LAB_OWE => format!("yeah you do. {}. put it in your bank and ill take it", money(v.into())),
        LAB_SQUARE => pick(&["nah youre good. i take it out of your bank every day", "were square. for today", "all paid up. go make something"]),
        CHATS => pick(&["radar was down for an hour. best hour of my week", "my pilot bought a hat. now he thinks hes a pilot", "you ever land on water by accident. my guy has. twice", "somebody asked what i do. i said logistics", "second ex wife wants the boat. she can swim for it", "watched a movie about smugglers. all wrong. good snacks", "a pelican is living in my plane. he pays no rent", "in 82 we did this with no gps and no pants", "skeeter sent me a photo of a gator. no words. just gator", "my doctor said less stress. i said less doctors", "if a man in a windbreaker says hi you dont know me", "my lawyer has a lawyer now. thats how good it is going", "quiet week. i hate a quiet week", "got a new phone. got rid of the old one. in the ocean", "you know what never goes down. the price of ice", "mechanic says the plane is unsafe. i said thats the look", "i miss pagers. nobody sent me a sticker on a pager", "skeeter wants a birthday cake. where do you even send it", "buy land. or a boat. land dont sink though", "my accountant quit. he read the books"]),
        _ => String::new(),
    }
}

fn sticker(kind: u8) -> Sticker {
    match kind {
        RESTING => Sticker::Beer,
        PAID => Sticker::Laugh,
        _ => Sticker::None,
    }
}

/// The chat's lines are of the program's life: each different one once.
fn kept(s: String) -> &'static str {
    static ALL: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = all.iter().find(|t| **t == s) {
        return t;
    }
    let t: &'static str = Box::leak(s.into_boxed_str());
    all.push(t);
    t
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Run {
    #[default]
    None,
    /// He wrote; `told`: what the job is.
    Offered { told: bool },
    Fetch { drop: u8, got: u8, until: i64 },
    Deliver { got: u8, until: i64 },
}

/// Kept with the save.
#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    run: Run,
    /// No run before this (the game's clock).
    rest: i64,
    runs: u32,
    /// Weed that went in his bag for this run.
    loaded: u32,
    /// What this run pays in full, and where he waits.
    pay: u32,
    place: u8,
    /// The bale at which somebody talks (the how manieth; 0: nobody).
    hot: u8,
    /// The bale after which the Kingfishers come (the how manieth; 0: never).
    gang: u8,
    /// It is cocaine; and what he offers for that tonight.
    big: bool,
    big_pay: u32,
    /// He said that time is running out.
    warned: bool,
    unread: u32,
    log: Vec<(u8, u32)>,
}

const KEEP: usize = 14;

impl Kept {
    /// Whether it shows as a bubble (shoppopup.rs).
    fn say(&mut self, kind: u8, v: u32) -> bool {
        self.log.push((kind, v));
        if who(kind) == Who::Friend {
            self.unread += 1;
        }
        let over = self.log.len().saturating_sub(KEEP);
        self.log.drain(..over);
        who(kind) == Who::Friend && crate::shoppopup::text("Brian", crate::shopcontacts::portrait("brian"), &text(kind, v))
    }

    fn lines(&self) -> Vec<String> {
        if *self == Kept::default() {
            return Vec::new();
        }
        let run = match self.run {
            Run::None => "0 0 0 0".to_owned(),
            Run::Offered { told } => format!("1 {} 0 0", u8::from(told)),
            Run::Fetch { drop, got, until } => format!("2 {drop} {got} {until}"),
            Run::Deliver { got, until } => format!("3 0 {got} {until}"),
        };
        vec![format!("pete {run} {} {} {} {} p={} s={} h={} k={} b={} c={} w={}{}", self.rest, self.runs, self.loaded, self.unread, self.pay, self.place, self.hot, self.gang, u8::from(self.big), self.big_pay, u8::from(self.warned), self.log.iter().map(|(k, v)| format!(" {k}.{v}")).collect::<String>())]
    }

    fn parse(lines: &[String]) -> Kept {
        let Some(w) = modsave::tagged(lines, "pete").next() else { return Kept::default() };
        let n = |i: usize| w.get(i).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
        // (A run of when it ended with the sun gets the day too.)
        let more = if w.iter().any(|x| x.starts_with("w=")) { 0 } else { A_DAY };
        let (drop, got) = (n(1).clamp(0, PLACES_OF_DROPS as i64 - 1) as u8, n(2).clamp(0, (1 << BALES) - 1) as u8);
        Kept {
            run: match n(0) {
                1 => Run::Offered { told: n(1) == 1 },
                2 => Run::Fetch { drop, got, until: n(3) + more },
                3 if got > 0 => Run::Deliver { got: got.min(BALES as u8), until: n(3) + more },
                _ => Run::None,
            },
            rest: n(4),
            runs: n(5).clamp(0, 1_000_000) as u32,
            loaded: n(6).clamp(0, 99) as u32,
            pay: tagged(&w, "p=").min(20_000_000),
            place: tagged(&w, "s=").min(1) as u8,
            hot: tagged(&w, "h=").min(BALES as u32) as u8,
            gang: tagged(&w, "k=").min(BALES as u32) as u8,
            big: tagged(&w, "b=") == 1,
            big_pay: tagged(&w, "c=").min(20_000_000),
            warned: tagged(&w, "w=") == 1,
            unread: n(7).clamp(0, 9) as u32,
            log: w.iter().skip(8).filter_map(|p| {
                let (k, v) = p.split_once('.')?;
                Some((k.parse().ok().filter(|k| *k < KINDS)?, v.parse().ok()?))
            }).take(KEEP).collect(),
        }
    }
}

fn tagged(w: &[&str], tag: &str) -> u32 {
    w.iter().find_map(|x| x.strip_prefix(tag)?.parse().ok()).unwrap_or(0)
}

/// A number for run `runs` of the clock's day `day`, well mixed.
fn chance(epoch: i64, runs: u32) -> u64 {
    let mut h = (epoch as u64) ^ (u64::from(runs) << 40) ^ 0x9e37_79b9_7f4a_7c15;
    for _ in 0..2 {
        h = (h ^ h >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ h >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    }
    h ^ h >> 31
}

/// The bale of `of` that gives the run away, each with `percent` (0: none).
fn talks(seed: u64, of: usize, percent: u64) -> u8 {
    (1..=of as u32).find(|&n| chance(seed as i64, n) % 100 < percent).unwrap_or(0) as u8
}

/// The boats that come and how many sit beside the driver of each: another
/// lot each time (the owner, 2026-12-27: "different group sizes"), more of
/// them for cocaine.
fn groups(seed: u64, big: bool) -> Vec<u8> {
    const FEW_COME: [&[u8]; 7] = [&[1], &[2], &[2], &[3], &[4], &[1, 1], &[2, 1]];
    const MANY_COME: [&[u8]; 7] = [&[3], &[4], &[2, 2], &[3, 1], &[3, 3], &[4, 2], &[2, 1, 1]];
    let of = if big { MANY_COME } else { FEW_COME };
    of[(seed >> 20) as usize % of.len()].to_vec()
}

/// Tonight's price: from three quarters to a third more, in steps of $500.
fn tonight(base: u32, chance: u64) -> u32 {
    let share = 75 + (chance >> 8) % 59;
    ((u64::from(base) * share / 100 + 250) / 500 * 500).min(20_000_000) as u32
}

fn hour(epoch: i64) -> i64 {
    epoch.rem_euclid(24 * HOUR) / HOUR
}

fn night(epoch: i64) -> bool {
    hour(epoch) >= DUSK || hour(epoch) < LAST_CALL
}

fn bales_of(got: u8) -> u32 {
    got.count_ones()
}

/// No more than what is left of what he took up is paid for.
fn pays(full: u32, bales: u32, of: usize, loaded: u32, carried: u32) -> u32 {
    let mut p = u64::from(full) * u64::from(bales.min(of as u32)) / of as u64;
    if loaded > 0 {
        p = p * u64::from(carried.min(loaded)) / u64::from(loaded);
    }
    (p / 100 * 100) as u32
}

struct Actor {
    task: Option<(usize, [u64; 4], u64)>,
    entity: Entity,
    at: [f32; 4],
    ready: bool,
    model: usize,
    /// When to see that he does smoke.
    look: u64,
}

struct State {
    kept: Kept,
    generation: u64,
    /// Texts of his to come.
    due: Vec<(u64, u8, u32)>,
    next: u64,
    epoch: i64,
    /// It is night by the clock he sees (with Real time on, not the mod's own).
    seen_dark: bool,
    photo: Option<Option<PathBuf>>,
    /// He asked whether he means to give the lab back.
    asks: bool,
    /// The weed of bale n on its way into the bag, since when, and tries.
    taking: Option<(usize, Option<u64>, u64, u8)>,
    selling: Option<(u64, u32, u64)>,
    bales_at: [Option<Pos>; BALES],
    /// Those found to lie on land.
    ashore: [bool; BALES],
    /// The ground under each, once the game had it.
    land: [Option<f32>; BALES],
    /// Put at its exact height.
    settled: [bool; BALES],
    /// The bales' lowest and highest point about their origin.
    size: Option<[f32; 2]>,
    /// The height of the water at each as it was last put, and the lowest and
    /// highest since the log's last line.
    afloat: [Option<f32>; BALES],
    waves: [f32; 2],
    bobbed: u64,
    waves_at: u64,
    looked: u64,
    last: Option<(Pos, u64)>,
    skeeter: Option<Actor>,
    ground: Option<[f32; 4]>,
    drop_before: Option<u8>,
    /// When the police hear of it.
    talk: Option<u64>,
    /// When the Kingfishers set out, and they.
    raid: Option<u64>,
    /// Boats of theirs still to come (how many beside the driver of each, the
    /// next one last), how many were sent again, and those that
    /// are out.
    groups: Vec<u8>,
    again: u8,
    patrol: Vec<Patrol>,
    ground_since: Option<u64>,
    look_ground: u64,
    said: Option<(String, u64)>,
}

static STATE: Mutex<State> = Mutex::new(State {
    kept: Kept { run: Run::None, rest: 0, runs: 0, loaded: 0, pay: 0, place: 0, hot: 0, gang: 0, big: false, big_pay: 0, warned: false, unread: 0, log: Vec::new() },
    generation: 0, due: Vec::new(), next: 0, epoch: 0, seen_dark: false, photo: None, asks: false, taking: None, selling: None, bales_at: [None; BALES], ashore: [false; BALES], land: [None; BALES], settled: [false; BALES], size: None, afloat: [None; BALES], waves: [f32::MAX, f32::MIN], bobbed: 0, waves_at: 0, looked: 0, last: None, skeeter: None, ground: None, drop_before: None, talk: None, raid: None, groups: Vec::new(), again: 0, patrol: Vec::new(), ground_since: None, look_ground: 0, said: None,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}


/// Nothing between them that a word about nothing would get into.
pub(crate) fn idle() -> bool {
    let s = state();
    s.kept.run == Run::None && s.due.is_empty() && !s.asks
}

/// He writes, of no job: the line after the last one of these, or `luck`'s.
pub(crate) fn chats(luck: u32) {
    let mut s = state();
    let last = s.kept.log.iter().rev().find(|l| l.0 == CHATS).map(|l| l.1);
    let now = crate::shop::now_ms();
    s.later(now, 0, CHATS, last.map_or(luck % 1_000, |v| (v + 7) % 1_000));
}

pub(crate) fn save_lines() -> Vec<String> {
    state().kept.lines()
}

pub(crate) fn restore(lines: &[String]) {
    let kept = Kept::parse(lines);
    tracing::info!("pete: {:?}, {} runs, rest till {}", kept.run, kept.runs, kept.rest);
    let mut s = state();
    s.kept = kept;
    s.asks = false;
    s.due.clear();
    (s.taking, s.selling, s.said, s.last) = (None, None, None, None);
    (s.ground, s.ground_since, s.talk) = (None, None, None);
    // (Those of before the load are gone with it.)
    (s.raid, s.groups) = (None, Vec::new());
    s.patrol.clear();
    s.bales_at = [None; BALES];
    (s.ashore, s.land, s.settled) = ([false; BALES], [None; BALES], [false; BALES]);
    drop(s);
    crate::shopmap::refresh();
}

pub(crate) fn is_mod_actor(ped: Entity) -> bool {
    STATE.try_lock().map_or(true, |s| s.skeeter.as_ref().is_some_and(|a| a.entity == ped) || s.patrol.iter().any(|p| p.crew.contains(&ped)))
}

/// The bales left, or Skeeter.
pub(crate) fn markers() -> Vec<Marker> {
    let s = state();
    let pin = |n: u32, at: Pos, name: &str| Marker::new(Want { key: BLIP | n, at, sprite: BLIP_SPRITE, label: 0 }, name, Status::Destination);
    match s.kept.run {
        Run::Fetch { drop, got, until } => (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0).map(|i| {
            let p = bale(drop, until, i);
            pin(i as u32 + 1, [p[0], p[1], 1.0], "Brian's bale")
        }).collect(),
        Run::Deliver { .. } => {
            let c = PLACES[usize::from(s.kept.place)];
            let at = s.ground.map_or([c[0], c[1], 2.0], |g| [g[0], g[1], g[2]]);
            vec![Marker::new(Want { key: BLIP | 9, at, sprite: SKEETER_SPRITE, label: 0 }, "Skeeter", Status::Destination)]
        }
        _ => Vec::new(),
    }
}

/// Where bale `i` came down; `until` turns those at sea (it is kept with the
/// run, so they stay where they are).
fn bale(drop: u8, until: i64, i: usize) -> [f32; 2] {
    let drop = usize::from(drop) % PLACES_OF_DROPS;
    if let Some(shore) = drop.checked_sub(DROPS.len()) {
        return SHORES[shore][i];
    }
    let c = DROPS[drop];
    let Some(k) = i.checked_sub(1) else { return c };
    let (sin, cos) = ((chance(until, drop as u32) % 360) as f32 + ROUND[k]).to_radians().sin_cos();
    [c[0] + RING * sin, c[1] + RING * cos]
}

/// The height of a bale's origin so that it hangs nowhere (the owner's word,
/// 2026-12-27): its underside on the ground, or a third of it under the water.
/// `size`: its lowest and highest point about the origin.
fn rests(water: f32, land: Option<f32>, [lo, hi]: [f32; 2]) -> f32 {
    land.map_or(water - lo - (hi - lo) / 3.0, |g| g - lo - 0.02)
}

/// The bales in the water near him go up and down with it and lean a little,
/// each frame (the owner's word, 2026-12-27: "bob with waves"); they stay over
/// their place, and those on land lie still. They are held by the mod, not by
/// the game's physics, so that none drifts off or is thrown about by a wake.
///
/// # Safety
/// As `tick`.
unsafe fn bobs(image: usize, s: &mut State, now: u64) {
    let Run::Fetch { got, .. } = s.kept.run else { return };
    let (Some((he, _)), Some(size)) = (s.last, s.size) else { return };
    if now < s.bobbed + 8 {
        return;
    }
    let passed = (now - s.bobbed).min(100) as f32 / 1_000.0;
    s.bobbed = now;
    let near: Vec<(usize, Pos)> = s.bales_at.iter().enumerate().filter(|&(i, _)| got & 1 << i == 0 && !s.ashore[i]).filter_map(|(i, p)| Some((i, (*p)?))).filter(|(_, p)| (p[0] - he[0]).hypot(p[1] - he[1]) < BOBS).collect();
    if near.is_empty() {
        return;
    }
    let props = super::site_props();
    for (i, at) in near {
        let Some(&(_, e)) = props.iter().find(|x| x.0 == at) else { continue };
        // SAFETY: by contract; the props are the mod's own, seen this frame.
        unsafe {
            let Some(top) = [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, at[0], at[1], z)) else { continue };
            if call(image + DOES_EXIST, &e)[0] & 0xff == 0 {
                continue;
            }
            let z = follows(s.afloat[i], top, passed);
            s.afloat[i] = Some(z);
            s.waves = [s.waves[0].min(top), s.waves[1].max(top)];
            let ([up, pitch, roll], q) = (sways(now, i), at);
            let q = place([q[0], q[1], rests(z, None, size) + up]);
            call(image + PUT, &[e[0], e[1], q[0], q[1], 0, 0, 0, 0]);
            let turn = place([pitch, roll, HEADINGS[i].to_radians()]);
            call(image + SET_ROTATION, &[e[0], e[1], turn[0], turn[1], 2, 1]);
        }
    }
    if now >= s.waves_at + 20_000 {
        s.waves_at = now;
        tracing::info!("pete: bales bob: the water between {:.2} and {:.2}", s.waves[0], s.waves[1]);
        s.waves = [f32::MAX, f32::MIN];
    }
}

/// SET_ENTITY_COORDS_NO_OFFSET.
const PUT: Addr = super::SET_ENTITY_COORDS_NO_OFFSET;
const HEADINGS: [f32; BALES] = [20.0, 110.0, 65.0, 160.0, 85.0, 135.0];

/// The height a bale is at after `passed` seconds, the water being at `top`:
/// it goes after it as something heavy does, and is put there at the start or
/// when it is far from it.
fn follows(was: Option<f32>, top: f32, passed: f32) -> f32 {
    was.filter(|z| (z - top).abs() < 1.5).map_or(top, |z| z + (top - z) * (passed * 5.0).min(1.0))
}

/// Its own small sway: up (metres), pitch and roll (radians). Each to its own
/// time, so that no two go together.
fn sways(now: u64, i: usize) -> [f32; 3] {
    let t = (now % 3_600_000) as f32 / 1_000.0 + i as f32 * 1.7;
    [0.05 * (t * 1.9).sin(), 0.09 * (t * 1.3).sin(), 0.07 * (t * 1.6 + 1.0).sin()]
}

/// The middle of a drop.
fn middle(drop: u8) -> [f32; 2] {
    let drop = usize::from(drop) % PLACES_OF_DROPS;
    drop.checked_sub(DROPS.len()).map_or_else(|| DROPS[drop], |k| [0, 1].map(|x| SHORES[k].iter().map(|p| p[x]).sum::<f32>() / BALES as f32))
}

/// What he can text about the lab: a kind and its number.
fn lab_replies(lab: Lab, asks: bool) -> Vec<(u8, u32)> {
    if lab.rented && asks {
        vec![(ME_SURE, 0), (ME_KEEP, 0)]
    } else if lab.rented {
        vec![(ME_OWE, 0), (ME_BACK, 0)]
    } else if lab.owned {
        vec![]
    } else {
        vec![(ME_RENT, u32::try_from(lab.a_day).unwrap_or(0))]
    }
}

/// All he can text him now, the runs first.
fn all_replies(run: Run, trusts: bool, lab: Lab, asks: bool) -> Vec<(u8, u32)> {
    let runs = if lab.rented && asks { vec![] } else { replies(run, trusts) };
    runs.into_iter().map(|k| (k, 0)).chain(lab_replies(lab, asks)).collect()
}

/// `trusts`: he has cocaine for him too.
fn replies(run: Run, trusts: bool) -> Vec<u8> {
    match run {
        Run::None => vec![ME_ASK],
        Run::Offered { told: false } => vec![ME_WHAT, ME_NO],
        Run::Offered { told: true } if trusts => vec![ME_YES, ME_BIG, ME_NO],
        Run::Offered { told: true } => vec![ME_YES, ME_NO],
        Run::Fetch { .. } | Run::Deliver { .. } => vec![ME_WAY, ME_OFF],
    }
}

impl State {
    fn later(&mut self, now: u64, wait: u64, kind: u8, v: u32) {
        self.due.push((now + wait, kind, v));
    }

    /// What he tells of the job, with tonight's price.
    fn tell(&mut self, now: u64, soon: u64) {
        let c = chance(self.epoch, self.kept.runs);
        self.kept.pay = tonight(shopconfig::money(K::PETE_PAY), c);
        self.kept.run = Run::Offered { told: true };
        self.later(now, soon, JOB, self.kept.runs);
        self.later(now, soon * 2, PAY, self.kept.pay);
        if self.kept.runs >= TRUST {
            self.kept.big_pay = tonight(shopconfig::money(K::PETE_BIG_PAY), c.rotate_right(17));
            self.later(now, soon * 3, BIG, self.kept.big_pay);
        }
    }

    /// This run's full price (one begun before there were prices: the usual).
    fn full(&self) -> u32 {
        if self.kept.pay > 0 { self.kept.pay } else { shopconfig::money(K::PETE_PAY) }
    }

    fn end(&mut self) {
        self.kept.run = Run::None;
        self.kept.loaded = 0;
        (self.kept.hot, self.kept.gang, self.kept.big, self.kept.warned) = (0, 0, false, false);
        // (Nothing of this run is told, or comes, in the next.)
        self.talk = None;
        self.due.retain(|d| !matches!(d.1, GO | WALK | COPS | BIG_COPS | GANG | LOW));
        self.kept.rest = self.epoch + REST;
        self.taking = None;
        self.drop_bales();
    }

    fn sent(&mut self, reply: u8, now: u64) {
        if !replies(self.kept.run, self.kept.runs >= TRUST).contains(&reply) {
            return;
        }
        let v = self.kept.runs;
        self.kept.say(reply, 0);
        const SOON: u64 = 1_800;
        match reply {
            ME_ASK => {
                if self.epoch < self.kept.rest {
                    self.later(now, SOON, RESTING, v);
                } else if !self.dark() {
                    self.later(now, SOON, DAY, v);
                } else {
                    self.tell(now, SOON);
                }
            }
            ME_WHAT => self.tell(now, SOON),
            ME_YES | ME_BIG => {
                self.kept.big = reply == ME_BIG;
                let c = chance(self.epoch ^ (now as i64) << 20, self.kept.runs);
                // (Not twice in a row at one place.)
                let mut drop = (c % PLACES_OF_DROPS as u64) as u8;
                if self.drop_before == Some(drop) {
                    drop = (drop + 1 + (c >> 16) as u8 % 12) % PLACES_OF_DROPS as u8;
                }
                self.drop_before = Some(drop);
                self.kept.place = if (c >> 24).is_multiple_of(OLD_ONE_IN) { OLD } else { CAMP };
                let of = load_of(self.kept.big);
                let cops = shopconfig::int(if self.kept.big { K::PETE_BIG_COPS } else { K::PETE_COPS }) as u64;
                self.kept.hot = talks(c, of, cops);
                // (With the police or without: he asked that the rivals do come, 2026-12-27.)
                // (After any bale, not always the last: he again, the same night.)
                let comes = (c >> 44) % 100 < shopconfig::int(if self.kept.big { K::PETE_BIG_GANG } else { K::PETE_GANG }) as u64;
                self.kept.gang = if comes { 1 + (chance(c as i64, 77) % of as u64) as u8 } else { 0 };
                self.kept.warned = false;
                if self.kept.big {
                    if self.kept.big_pay > 0 {
                        self.kept.pay = self.kept.big_pay;
                    }
                }
                (self.ground, self.ground_since) = (None, None);
                self.kept.run = Run::Fetch { drop, got: 0, until: self.epoch + A_DAY };
                self.kept.loaded = 0;
                self.later(now, SOON, if self.kept.big { BIG_SPOT } else { SPOT }, v);
                tracing::info!("pete: a run for {} (cocaine {}, police at bale {}, Kingfishers at bale {}): Skeeter at place {}, drop {drop} at {:?}, till {}", self.kept.pay, self.kept.big, self.kept.hot, self.kept.gang, self.kept.place, middle(drop), self.epoch + A_DAY);
                menu::status("Brian marked the bales on your map. Bring a boat. You have one day.");
                crate::shopmap::refresh();
            }
            ME_NO => {
                self.kept.run = Run::None;
                self.kept.rest = self.epoch + REST;
                self.later(now, SOON, NOPE, v);
            }
            ME_WAY => self.later(now, SOON, GOOD, v),
            _ => {
                self.end();
                self.later(now, SOON, OFFED, v);
            }
        }
        tracing::info!("pete: he sent {reply} ({}): {:?}", text(reply, 0), self.kept.run);
    }

    /// He sent something about the lab; what shopempire.rs is to do.
    fn sent_lab(&mut self, reply: u8, lab: Lab, now: u64) -> Option<u8> {
        let (_, v) = lab_replies(lab, self.asks).into_iter().find(|r| r.0 == reply)?;
        self.kept.say(reply, v);
        let v = now as u32 / 1_000;
        self.asks = reply == ME_BACK;
        match reply {
            ME_BACK => self.later(now, 1_200, LAB_SURE, v),
            ME_KEEP => self.later(now, 1_200, LAB_KEEP, v),
            ME_OWE if lab.owed > 0 => self.later(now, 1_200, LAB_OWE, u32::try_from(lab.owed).unwrap_or(0)),
            ME_OWE => self.later(now, 1_200, LAB_SQUARE, v),
            _ => return Some(reply),
        }
        None
    }

    /// Dark by the mod's time or by the clock he sees.
    fn dark(&self) -> bool {
        self.seen_dark || night(self.epoch)
    }

    /// What the clock brings.
    fn clock(&mut self, now: u64) {
        let v = self.kept.runs;
        match self.kept.run {
            Run::None if self.epoch >= self.kept.rest && self.dark() && self.due.is_empty() => {
                self.kept.run = Run::Offered { told: false };
                self.later(now, 0, HEY, v);
            }
            Run::Offered { .. } if !self.dark() && self.due.is_empty() => {
                // (Another night.)
                self.kept.run = Run::None;
            }
            Run::Fetch { until, .. } | Run::Deliver { until, .. } if self.epoch >= until && self.taking.is_none() && self.selling.is_none() => {
                tracing::info!("pete: the day is over: {:?}", self.kept.run);
                self.end();
                self.later(now, 0, LATE, v);
                menu::status("Too late. Brian's load is gone.");
            }
            Run::Fetch { until, .. } | Run::Deliver { until, .. } if self.epoch >= until - LOW_AT && !self.kept.warned => {
                self.kept.warned = true;
                self.later(now, 0, LOW, v);
            }
            _ => {}
        }
    }

    fn drop_bales(&mut self) {
        self.bales_at = [None; BALES];
        (self.ashore, self.land, self.settled) = ([false; BALES], [None; BALES], [false; BALES]);
        super::set_site(SITE, [0.0; 3], 0.0);
        super::set_site_extras(SITE, Vec::new());
        crate::shopmap::refresh();
    }

    fn took(&mut self, i: usize, now: u64) {
        let Run::Fetch { drop, got, until } = self.kept.run else { return };
        let got = got | 1 << i;
        let n = bales_of(got);
        self.bales_at[i] = None;
        let of = load_of(self.kept.big);
        self.kept.say(N_BALE, n + 100 * of as u32);
        tracing::info!("pete: bale {n} of {of} ({} units so far)", self.kept.loaded);
        let v = self.kept.runs;
        // (Each bale may be seen; once in a run.)
        let hot = self.kept.hot > 0 && n >= u32::from(self.kept.hot);
        if hot {
            self.kept.hot = 0;
            self.talk = Some(now + 9_000);
            self.later(now, 9_500, if self.kept.big { BIG_COPS } else { COPS }, v);
        }
        if self.kept.gang > 0 && n >= u32::from(self.kept.gang) {
            self.kept.gang = 0;
            (self.groups, self.again) = (groups(chance(self.epoch, v ^ n << 8), self.kept.big), 0);
            tracing::info!("pete: the Kingfishers come after bale {n}: beside their drivers {:?}", self.groups);
            // (After the police, if they come too.)
            self.raid = Some(now + if hot { 21_000 } else { 6_000 });
        }
        if n as usize == of {
            self.kept.run = Run::Deliver { got: n as u8, until };
            self.drop_bales();
            self.later(now, 1_500, GO, self.kept.place.into());
            if !hot && self.raid.is_none() && self.patrol.is_empty() {
                self.later(now, 4_000, WALK, v);
            }
            menu::status(format!("That's all {of} bales. Take them to Skeeter. He is on your map."));
        } else {
            self.kept.run = Run::Fetch { drop, got, until };
            self.site(drop);
            menu::status(format!("Bale {n} of {of} on board."));
        }
        crate::shopmap::refresh();
    }

    /// The bales left, floating where they were last seen to.
    fn site(&self, drop: u8) {
        let Some(model) = BALE.lock().unwrap_or_else(|e| e.into_inner()).filter(|&m| m != 0) else { return };
        let c = middle(drop);
        let all = self.bales_at.iter().enumerate().filter_map(|(i, p)| p.map(|at| Extra { model, at, heading: HEADINGS[i], nosnap: true, tilt: 0.0 })).collect();
        super::set_site(SITE, [c[0], c[1], 0.0], SEEN);
        super::set_site_extras(SITE, all);
    }
}

/// The first of the bale models that the game has (0: none).
static BALE: Mutex<Option<u64>> = Mutex::new(None);

/// He sent `reply`, from the messages page.
pub(crate) fn sent(reply: u8) {
    let now = crate::shop::now_ms();
    if !(ME_RENT..=ME_OWE).contains(&reply) {
        state().sent(reply, now);
        return;
    }
    let lab = crate::shopempire::lab_now();
    let does = state().sent_lab(reply, lab, now);
    // (Not with the talk held: the answer comes back through `lab_says`.)
    match does {
        Some(ME_RENT) => crate::shopempire::text_rent(),
        Some(_) => crate::shopempire::text_back(),
        None => {}
    }
}

/// What came of the lab, from shopempire.rs.
pub(crate) fn lab_says(what: Says) {
    let mut s = state();
    let now = crate::shop::now_ms();
    let v = now as u32 / 1_000;
    s.asks = false;
    let kind = match what {
        Says::Rented => {
            s.kept.say(N_RENTED, 0);
            LAB_YOURS
        }
        Says::Broke => LAB_BROKE,
        Says::Stranger => LAB_STRANGER,
        Says::NotNow => LAB_NOT_NOW,
        Says::GaveBack => {
            s.kept.say(N_GAVE, 0);
            LAB_GAVE
        }
        Says::Paid => LAB_PAID,
        Says::Late => LAB_LATE,
        Says::TookBack => LAB_TOOK,
        Says::Bought => LAB_BOUGHT,
    };
    s.later(now, 1_200, kind, v);
}

/// The contact, with `shown`: his thread is on the screen.
pub(crate) fn contact(shown: bool) -> Contact {
    let lab = crate::shopempire::lab_now();
    let mut s = state();
    if s.kept.log.is_empty() && !lab.owned && modsave::ready() {
        s.kept.say(LAB_INTRO, 0);
    }
    if shown {
        s.kept.unread = 0;
    }
    let photo = crate::shopcontacts::photo("brian").or_else(|| s.photo.get_or_insert_with(|| Some(crate::shopphone::pictures().join("guards").join("brian.png")).filter(|p| p.is_file())).clone());
    let now = crate::shop::now_ms();
    let run = s.kept.run;
    Contact {
        name: "Brian",
        photo,
        status: match run {
            _ if lab.owed > 0 => "Wants his rent",
            Run::Offered { .. } => "Has work for you",
            Run::Fetch { .. } | Run::Deliver { .. } => "On a job",
            Run::None if s.epoch < s.kept.rest => "Laying low",
            Run::None if lab.rented => "Your landlord",
            Run::None => "Works at night",
        },
        near: false,
        lines: s.kept.log.iter().map(|&(k, v)| Line { who: who(k), text: kept(text(k, v)), sticker: sticker(k) }).collect(),
        replies: all_replies(run, s.kept.runs >= TRUST, lab, s.asks).into_iter().map(|(k, v)| (k, kept(text(k, v)))).collect(),
        unread: s.kept.unread,
        typing: s.due.iter().any(|d| d.0 < now + 1_800),
    }
}

/// # Safety
/// On the hook's script thread, `original` the handler that gives his ped.
pub(crate) unsafe fn tick(image: usize, original: usize) {
    let now = crate::shop::now_ms();
    let Ok(mut s) = STATE.try_lock() else { return };
    // SAFETY: by contract.
    unsafe { bobs(image, &mut s, now) };
    if now < s.next || !modsave::ready() {
        return;
    }
    s.next = now + 100;
    // SAFETY: by contract, throughout.
    unsafe {
        let epoch = crate::shopclock::epoch(image);
        if epoch <= 0 || crate::shopclock::standing() {
            return;
        }
        s.epoch = epoch;
        s.seen_dark = night(crate::shopclock::raw_epoch(image));
        if s.generation != modsave::generation() {
            s.generation = modsave::generation();
            (s.taking, s.selling, s.last) = (None, None, None);
        }
        s.clock(now);
        s.due.sort_by_key(|d| d.0);
        while s.due.first().is_some_and(|d| d.0 <= now) {
            let (_, kind, v) = s.due.remove(0);
            if !s.kept.say(kind, v) && matches!(kind, HEY | LATE) {
                menu::status("Brian texted you. Open Messages in VC Network.");
            }
        }
        if matches!(s.kept.run, Run::None | Run::Offered { .. }) && s.selling.is_none() && s.said.is_none() {
            shopprompt::offer(Source::Pete, None);
            return;
        }
        let me = call(original, &[]);
        let me = [me[0], me[1]];
        if me == [0; 2] {
            return;
        }
        let inventory = call(image + crate::shop::INVENTORY_ID_FROM_PED, &me)[0] as u32;
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let speed = s.last.filter(|l| now > l.1).map_or(0.0, |(p, t)| (p[0] - pos[0]).hypot(p[1] - pos[1]) * 1000.0 / (now - t) as f32);
        s.last = Some((pos, now));
        if let Run::Fetch { drop, got, until } = s.kept.run {
            fetch(image, inventory, &mut s, (drop, until), got, pos, speed, now);
        }
        let wanted = call(image + GET_WANTED, &me)[0] as i32;
        if s.talk.is_some_and(|t| now >= t) {
            s.talk = None;
            let stars = if s.kept.big { BIG_STARS } else { STARS };
            if matches!(s.kept.run, Run::Fetch { .. } | Run::Deliver { .. }) && wanted < stars {
                call(image + SET_WANTED, &[me[0], me[1], stars as u64]);
                tracing::info!("pete: somebody talked: wanted level {wanted} -> {}", call(image + GET_WANTED, &me)[0] as i32);
                menu::status("Somebody talked. Lose the cops before you see Skeeter.");
            }
        }
        sell(image, inventory, &mut s, pos, wanted, now);
    }
}

/// # Safety
/// As `tick`.
#[expect(clippy::too_many_arguments)]
unsafe fn fetch(image: usize, inventory: u32, s: &mut State, (drop, until): (u8, i64), got: u8, pos: Pos, speed: f32, now: u64) {
    let c = middle(drop);
    let far = (c[0] - pos[0]).hypot(c[1] - pos[1]);
    // SAFETY: by contract, throughout.
    unsafe {
        if far < SEEN + 40.0 && now >= s.looked {
            s.looked = now + 2_000;
            let mut b = BALE.lock().unwrap_or_else(|e| e.into_inner());
            if b.is_none() {
                let found = BALE_MODELS.iter().find(|m| call(image + IS_MODEL_IN_CDIMAGE, &[mm3(m)])[0] & 0xff != 0);
                tracing::info!("pete: the bales are {found:?}");
                *b = Some(found.map_or(0, |m| mm3(m)));
            }
            let size = b.filter(|&m| m != 0).and_then(|m| super::dims(image, m)).map(|(lo, hi)| [lo[2], hi[2]]);
            std::mem::drop(b);
            s.size = size;
            let mut moved = false;
            for i in (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0) {
                let p = bale(drop, until, i);
                // (Where the game knows of no surface: the sea's own height.)
                let top = [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, p[0], p[1], z)).unwrap_or(0.0);
                // On land (unless a flood is over it) by the height that the
                // maker thread found.
                let land = s.land[i].filter(|&g| g > top + 0.15);
                let at = [p[0], p[1], rests(top, land, size.unwrap_or([-0.2, 0.2]))];
                if s.ashore[i] != land.is_some() {
                    s.ashore[i] = land.is_some();
                    s.bales_at[i] = None;
                }
                // On land once more to the hand's breadth when he is near: from
                // afar the model may not have been there yet. (Those in the
                // water follow it, see bobs.)
                let exact = land.is_some() && !s.settled[i] && size.is_some() && (p[0] - pos[0]).hypot(p[1] - pos[1]) < GROUND_AT;
                s.settled[i] |= exact;
                // (A flood lifts them; the waves alone do not have them made anew.)
                if s.bales_at[i].is_none_or(|old| (old[2] - at[2]).abs() > if exact { 0.08 } else { 0.9 }) {
                    s.bales_at[i] = Some(at);
                    moved = true;
                }
            }
            if moved {
                tracing::info!("pete: bales at {:?}", s.bales_at);
                s.site(drop);
            }
        }
        if let Some((i, ticket, since, tries)) = s.taking {
            let Some(t) = ticket else {
                // Another load or sale was under way.
                if now >= since + 500 {
                    s.taking = match crate::shopbag::load(image, inventory, goods(s.kept.big), UNITS) {
                        Ok(t) => Some((i, Some(t), now, tries)),
                        Err(why) if tries < 20 => {
                            tracing::info!("pete: the weed waits: {why}");
                            Some((i, None, now, tries + 1))
                        }
                        Err(why) => {
                            tracing::warn!("pete: bale {i} without its weed: {why}");
                            s.took(i, now);
                            None
                        }
                    };
                }
                return;
            };
            if let Some(d) = crate::shopbag::take(t) {
                tracing::info!("pete: bale {i}: {d:?}");
                s.kept.loaded += d.moved;
                s.taking = None;
                s.took(i, now);
            } else if now > since + 25_000 {
                tracing::warn!("pete: bale {i}: no end of the load");
                s.taking = None;
                s.took(i, now);
            }
            return;
        }
        if speed < SLOW {
            let near = (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0).find(|&i| s.bales_at[i].is_some_and(|b| (b[0] - pos[0]).hypot(b[1] - pos[1]) < if s.ashore[i] { REACH_LAND } else { REACH } && (b[2] - pos[2]).abs() < REACH_UP));
            if let Some(i) = near {
                s.taking = Some((i, None, 0, 0));
            }
        }
    }
}

/// # Safety
/// As `tick`.
unsafe fn sell(image: usize, inventory: u32, s: &mut State, pos: Pos, wanted: i32, now: u64) {
    if let Some((line, until)) = &s.said {
        if now < *until {
            shopprompt::offer(Source::Pete, Some((0.0, line.clone())));
            return;
        }
        s.said = None;
    }
    let pressed = shopprompt::pressed(Source::Pete);
    // SAFETY: by contract, throughout.
    unsafe {
        if let Some((ticket, pay, since)) = s.selling {
            let done = crate::shopbag::take(ticket);
            if done.is_none() && now < since + 25_000 {
                shopprompt::offer(Source::Pete, Some((0.0, "Skeeter is counting it.".into())));
                return;
            }
            s.selling = None;
            let left = crate::shopbag::carried(image, inventory, goods(s.kept.big));
            tracing::info!("pete: sold: {done:?}, {left} left, pays {pay}");
            if done.is_some_and(|d| d.moved == 0) {
                s.said = Some(("Skeeter could not take the bales. Try again.".into(), now + 4_000));
                return;
            }
            paid(s, pay, now);
            return;
        }
        let Run::Deliver { got, .. } = s.kept.run else {
            shopprompt::offer(Source::Pete, None);
            return;
        };
        let here = s.skeeter.as_ref().filter(|a| a.ready).map(|a| (a.at[0] - pos[0]).hypot(a.at[1] - pos[1]) + if (a.at[2] - pos[2]).abs() < 3.0 { 0.0 } else { 100.0 });
        let Some(d) = here.filter(|&d| d < TALK) else {
            shopprompt::offer(Source::Pete, None);
            return;
        };
        if wanted > 0 {
            shopprompt::offer(Source::Pete, Some((d, "Skeeter won't deal with the cops around. Lose them first.".into())));
            return;
        }
        let carried = crate::shopbag::carried(image, inventory, goods(s.kept.big)).clamp(0, 999) as u32;
        let pay = pays(s.full(), got.into(), load_of(s.kept.big), s.kept.loaded, carried);
        shopprompt::offer(Source::Pete, Some((d, format!("Hold Y   Sell the bales for {}", money(pay.into())))));
        if !pressed {
            return;
        }
        if pay == 0 {
            s.said = Some(("\"You came all the way out here with nothing?\"".into(), now + 5_000));
            let v = s.kept.runs;
            s.end();
            s.later(now, 6_000, LOST, v);
            return;
        }
        let n = carried.min(s.kept.loaded);
        if n == 0 {
            paid(s, pay, now);
            return;
        }
        match crate::shopbag::sell(image, inventory, goods(s.kept.big), n) {
            Ok(t) => s.selling = Some((t, pay, now)),
            Err(why) => {
                tracing::warn!("pete: not sold: {why}");
                s.said = Some(("Skeeter is busy. Try again in a moment.".into(), now + 3_000));
            }
        }
    }
}

fn paid(s: &mut State, pay: u32, now: u64) {
    let v = s.kept.runs;
    crate::shopbank::put(pay.into(), "Brian's run");
    s.kept.say(N_SOLD, pay);
    s.kept.runs += 1;
    s.end();
    s.later(now, 5_000, PAID, v);
    s.said = Some((format!("Skeeter paid {}. It is in the Bank of Hialeah.", money(pay.into())), now + 6_000));
    tracing::info!("pete: run {} paid {pay}", s.kept.runs);
}

/// Flat, open ground for him to stand on, if this is some: its height.
///
/// # Safety
/// As `call`; rays against the map only.
unsafe fn stands(image: usize, p: [f32; 2], place: u8) -> Option<f32> {
    // SAFETY: by contract.
    let down = |x: f32, y: f32| unsafe { ray(image, [x, y, 14.0], [x, y, -3.0], 1) }.map(|h| h.1[2]);
    let z = down(p[0], p[1])?;
    let flat = [[0.6, 0.0], [-0.6, 0.0], [0.0, 0.6], [0.0, -0.6]].iter().all(|d| down(p[0] + d[0], p[1] + d[1]).is_some_and(|q| (q - z).abs() < 0.35));
    if place == CAMP {
        // Planks, not mud: well over the water that is under them.
        // SAFETY: by contract.
        let top = [20.0, 120.0].into_iter().find_map(|h| unsafe { crate::shopphotos::water(image, p[0], p[1], h) }).unwrap_or(0.0);
        return (flat && (0.45..3.2).contains(&(z - top))).then_some(z);
    }
    // (Above the tide, and no roof or tree top.)
    (flat && (0.35..4.5).contains(&z)).then_some(z)
}

/// The ground under the bales he is near, for those that came down on land.
///
/// # Safety
/// As `maker_tick`; rays against the map only.
unsafe fn ground_of_bales(image: usize, me: Entity, s: &mut State, now: u64) {
    let Run::Fetch { drop, got, until } = s.kept.run else { return };
    if now < s.look_ground || s.bales_at.iter().all(Option::is_none) {
        return;
    }
    s.look_ground = now + 1_000;
    // SAFETY: by contract, throughout.
    unsafe {
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        for i in (0..load_of(s.kept.big)).filter(|i| got & 1 << i == 0) {
            let p = bale(drop, until, i);
            if s.land[i].is_none() && (p[0] - pos[0]).hypot(p[1] - pos[1]) < GROUND_AT {
                s.land[i] = ray(image, [p[0], p[1], 14.0], [p[0], p[1], -3.0], 1).map(|h| h.1[2]);
                if let Some(z) = s.land[i] {
                    tracing::info!("pete: the ground under bale {i} is at {z:.2}");
                }
            }
        }
    }
}

/// # Safety
/// On the rooms' maker thread.
pub(super) unsafe fn maker_tick(image: usize, maker: super::Maker, me: Entity, now: u64) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let s = &mut *g;
    // SAFETY: by contract.
    unsafe {
        patrol(image, maker, me, s);
        ground_of_bales(image, me, s, now);
    }
    let delivers = matches!(s.kept.run, Run::Deliver { .. }) && modsave::ready();
    if !delivers && s.skeeter.is_none() {
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let pos = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let place = s.kept.place;
        let c = s.ground.map_or(PLACES[usize::from(place)], |g| [g[0], g[1]]);
        let far = (c[0] - pos[0]).hypot(c[1] - pos[1]);
        if s.skeeter.is_some() && (far > LEAVE_AT || !delivers && far > 45.0) {
            let a = s.skeeter.take().unwrap_or_else(|| unreachable!());
            if let Some((_, holder, _)) = a.task {
                unpin(image, holder);
            }
            if a.entity != [0; 2] && call(image + DOES_EXIST, &a.entity)[0] & 0xff != 0 {
                let mut e = a.entity;
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + DELETE_PED, &[e.as_mut_ptr() as u64]);
            }
            tracing::info!("pete: Skeeter went");
            return;
        }
        if let Some(a) = s.skeeter.as_mut() {
            if let Some((task, holder, since)) = a.task {
                let Some(b) = read(task, 0x40) else { return };
                let status = b.get(0x12).copied().unwrap_or(0);
                if !(5..=7).contains(&status) && now < since + 30_000 {
                    return;
                }
                let e = [u64_at(&b, 0x28), u64_at(&b, 0x30)];
                unpin(image, holder);
                a.task = None;
                if e[0] == 0 || call(image + DOES_EXIST, &e)[0] & 0xff == 0 {
                    tracing::warn!("pete: Skeeter not made as {} (status {status})", SKEETER_MODELS[a.model]);
                    s.skeeter = None;
                    SKIP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    return;
                }
                a.entity = e;
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + SET_HEADING, &[e[0], e[1], u64::from(a.at[3].to_radians().to_bits())]);
                for (native, v) in [(BLOCK_EVENTS, 1u64), (KEEP_TASK, 1), (INVINCIBLE, 1)] {
                    call(image + native, &[e[0], e[1], v]);
                }
                call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
                call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(b"stand_smoke")), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                let at = unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
                a.ready = true;
                a.look = now + 5_000;
                tracing::info!("pete: Skeeter ({}) at {at:?}", SKEETER_MODELS[a.model]);
            } else if a.entity != [0; 2] && call(image + DOES_EXIST, &a.entity)[0] & 0xff == 0 {
                tracing::info!("pete: Skeeter is gone: made again");
                s.skeeter = None;
            } else if a.look != 0 && now >= a.look {
                a.look = 0;
                let e = a.entity;
                let smokes = call(image + staff::USING_SCENARIO, &[e[0], e[1], 0])[0] & 0xff != 0;
                tracing::info!("pete: Skeeter smokes: {smokes}");
                if !smokes {
                    call(image + staff::SCENARIO_IN_PLACE, &[e[0], e[1], u64::from(crate::shop::joaat(b"dps_stand")), 0, 1, 0, u64::from((-1.0f32).to_bits()), 0]);
                }
            }
            return;
        }
        if far > MAKE_AT {
            s.ground_since = None;
            return;
        }
        // (The ground shows a while after he comes near.)
        let since = *s.ground_since.get_or_insert(now);
        if s.ground.is_none() {
            if now < since + 1_500 {
                return;
            }
            // (Looked for again each half second.)
            if now < s.look_ground {
                return;
            }
            s.look_ground = now + 500;
            let all = spots(place);
            let found = all.iter().find_map(|&p| Some((p, stands(image, p, place)?)));
            let Some((p, z)) = found else {
                if now > since + 12_000 {
                    // None is good: the first that has any ground.
                    let any = all.iter().find_map(|&p| ray(image, [p[0], p[1], 14.0], [p[0], p[1], -1.0], 1).map(|h| (p, h.1[2])));
                    let (p, z) = any.unwrap_or((all[0], 1.5));
                    tracing::warn!("pete: no open ground at place {place}: {p:?} at {z}");
                    s.ground = Some([p[0], p[1], z, 270.0]);
                }
                return;
            };
            tracing::info!("pete: Skeeter's place {place}: {p:?} at {z:.2} (he at {pos:.2?}), {} vehicles near", vehicles_near(image, [p[0], p[1], z], 30.0).len());
            s.ground = Some([p[0], p[1], z, 270.0]);
            crate::shopmap::refresh();
        }
        let Some(mut at) = s.ground else { return };
        // He looks to where the other comes from.
        at[3] = (-(pos[0] - at[0])).atan2(pos[1] - at[1]).to_degrees().rem_euclid(360.0);
        let from = SKIP.load(std::sync::atomic::Ordering::Relaxed);
        if from > 5 {
            return;
        }
        let Some(model) = (0..SKEETER_MODELS.len()).map(|i| (i + from) % SKEETER_MODELS.len()).find(|&i| call(image + IS_MODEL_IN_CDIMAGE, &[mm3(SKEETER_MODELS[i])])[0] & 0xff != 0) else {
            tracing::warn!("pete: none of Skeeter's models is in the game");
            SKIP.store(9, std::sync::atomic::Ordering::Relaxed);
            return;
        };
        if let Some((task, holder)) = staff::ask(image, maker, mm3(SKEETER_MODELS[model]), at) {
            s.skeeter = Some(Actor { task: Some((task, holder, now)), entity: [0; 2], at, ready: false, model, look: 0 });
        }
    }
}

// The Kingfishers' patrol: their airboat, two of them in it, set in the
// water ahead of him once he has all of the bales, and after him from there.

const AIRBOAT: &str = "airgator";
const KINGFISHERS: [&str; 2] = ["g_m_m_kingfishers_00", "g_f_m_kingfishers_00"];
const REQUEST_MODEL: Addr = Addr(0x446_1060);
const MODEL_LOADED: Addr = Addr(0x446_95e0);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
const SET_COORDS: Addr = Addr(0x3c1_3760);
const SET_ROTATION: Addr = Addr(0x3c1_4d00);
const GET_HEADING: Addr = Addr(0x3c0_9ed0);
const BOAT_ANCHOR: Addr = Addr(0x4a8_e620);
const ENGINE_ON: Addr = Addr(0x4a9_3160);
const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);
const COMBAT_ABILITY: Addr = Addr(0x3cd_79c0);
const SHOOT_RATE: Addr = Addr(0x3cd_84d0);
const COMBAT_RANGE: Addr = Addr(0x3cd_7d40);
const COMBAT_MOVEMENT: Addr = Addr(0x3cd_7cc0);
const IS_SHOOTING: Addr = Addr(0x4bd_1930);
/// TASK_DRIVE_BY, as the hired guards use it (shopguards.rs).
const DRIVE_BY: Addr = Addr(0x4bf_9e30);
const INTO_VEHICLE: Addr = Addr(0x4bf_8ea0);
const DEAD_OR_DYING: Addr = Addr(0x4bd_0030);
const SET_REL: Addr = Addr(0x4bd_a5d0);
const REL_BETWEEN: Addr = Addr(0x4bd_b410);
const ACCURACY: Addr = Addr(0x4bd_78e0);
const COMBAT_ATTR: Addr = Addr(0x3cd_7a40);
const GIVE_LOADOUT: Addr = Addr(0x4a8_7ea0);
const COMBAT_PED: Addr = Addr(0x44c_4990);
/// TASK_BOAT_MISSION (driver 2, boat 2, target boat 2, target ped 2, place 2,
/// mission, speed, style, radius, boat flags).
const BOAT_MISSION: Addr = Addr(0x44c_44d0);
/// joaat rel_player_enemy, rel_player_ally, lo_criminal, loadout.
const ENEMY: u64 = 0x4bad_542c;
const ALLY: u64 = 0xa448_ef1c;
const LOADOUT: u64 = 0xad84_84f0;
const LOADOUT_STAGE: u64 = 0x0665_32dd;

/// They set out this far off; are lost beyond that; and give up after this.
const OFF: [f32; 4] = [200.0, 160.0, 240.0, 120.0];
const LOST_AT: f32 = 600.0;
/// Checks (6 s each) without coming closer before they try the other way.
const NO_CLOSER: u8 = 3;
/// SET_VEHICLE_FORWARD_SPEED (vehicle 2, m/s).
const FORWARD_SPEED: Addr = Addr(0x4a9_33c0);
/// Nearer than this they have met him; one that never did is sent again, this
/// many times a run.
const MET: f32 = 90.0;
const AGAIN: u8 = 3;
/// How long they look for water to set out from.
const LOOK_FOR: u64 = 10 * 60_000;
/// He is shot at from this near.
const FIRE_AT: f32 = 150.0;
/// The most beside the driver ("add passenger", the owner, 2026-12-27), if the
/// boat has the seats.
const GUNS: u8 = 4;
const PASSENGERS: Addr = Addr(0x4a8_4370);
const SEAT_FREE: Addr = Addr(0x4a8_a720);
const CLEAR_TASKS: Addr = super::alley::CLEAR_TASKS;
const IN_COMBAT: Addr = super::hits::IN_COMBAT;
/// LO_MISSION_DEFAULT_PISTOL: one hand is free to shoot from a boat.
const PISTOL: u64 = 0x8db3_5c42;
const GIVE_UP: u64 = 6 * 60_000;

const RIVALS: &str = "King Fishers know you got dope they are coming for you";

enum Step {
    Boat { task: usize, pin: [u64; 4], since: u64 },
    /// The crew, one after the other.
    Crew { asked: Option<(usize, [u64; 4], u64)>, tries: u8 },
    After,
    /// Down, lost or done: taken away once he is not near.
    Over,
}

struct Patrol {
    step: Step,
    boat: Entity,
    at: [f32; 4],
    crew: Vec<Entity>,
    /// Passengers that were to come, that the boat takes, and that do come.
    wanted: u8,
    room: u8,
    seats: u8,
    /// The seat of each of them.
    sits: [u8; 1 + GUNS as usize],
    /// Where the boat has been since when.
    still: Option<(Pos, u64)>,
    /// Times each of the crew was seen to shoot, and how the gunners were told
    /// last (a fight, or shots from the boat).
    shots: [u32; 1 + GUNS as usize],
    ways: [u8; 1 + GUNS as usize],
    since: u64,
    told: u64,
    /// How far off it was then, and whether the driver was told otherwise.
    gap: f32,
    other_way: bool,
    no_closer: u8,
    /// Where he and the boat were, and when.
    was: Option<(Pos, Pos, u64)>,
    logged: u64,
    fired: u64,
    met: bool,
    /// It came to nothing: another is to come.
    missed: bool,
    /// Just set out after him: to be said on the screen.
    comes: bool,
}

/// Those that are out, and the next to come.
///
/// # Safety
/// As `maker_tick`.
unsafe fn patrol(image: usize, maker: super::Maker, me: Entity, s: &mut State) {
    let now = crate::shop::now_ms();
    // (Or is still at it: they come after any bale.)
    let delivers = matches!(s.kept.run, Run::Fetch { .. } | Run::Deliver { .. });
    // SAFETY: by contract.
    unsafe {
        let (mut missed, mut comes) = (Vec::new(), false);
        s.patrol.retain_mut(|p| {
            let stays = one(image, maker, me, delivers, p, now);
            missed.extend(std::mem::take(&mut p.missed).then_some(p.wanted));
            comes |= std::mem::take(&mut p.comes);
            stays
        });
        if comes {
            // (At the bottom of the screen, in the owner's words; he wants no
            // text of Brian's for it, 2026-12-27.)
            s.said = Some((RIVALS.into(), now + 7_000));
        }
        if !missed.is_empty() && delivers && s.again < AGAIN {
            s.again += 1;
            s.groups.append(&mut missed);
            s.raid = Some(now + 3_000);
            tracing::info!("pete: he left the airboat behind: another comes ({} of {AGAIN})", s.again);
        }
        // (One at a time is made.)
        if !s.groups.is_empty() && s.patrol.iter().all(|p| matches!(p.step, Step::After | Step::Over)) {
            sets_out(image, maker, me, s, delivers, now);
        }
    }
}

/// # Safety
/// As `maker_tick`.
unsafe fn sets_out(image: usize, maker: super::Maker, me: Entity, s: &mut State, delivers: bool, now: u64) {
    // SAFETY: by contract, throughout.
    unsafe {
        let here = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let Some(due) = s.raid.filter(|&t| now >= t) else { return };
        if !delivers || now > due + LOOK_FOR || image + BOAT_MISSION == 0 {
            tracing::info!("pete: {} boat(s) did not come", s.groups.len());
            (s.raid, s.groups) = (None, Vec::new());
            return;
        }
        let model = mm3(AIRBOAT);
        call(image + REQUEST_MODEL, &[model]);
        if call(image + MODEL_LOADED, &[model])[0] & 0xff == 0 || !spawn_allowed(image) {
            return;
        }
        static LOOK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        if now < LOOK.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        LOOK.store(now + 1_000, std::sync::atomic::Ordering::Relaxed);
        // (The second comes from his side.)
        let turned = if s.patrol.is_empty() { 0.0 } else { 90.0 };
        let facing = f32::from_bits(call(image + GET_HEADING, &me)[0] as u32).to_degrees() + turned;
        let Some(at) = set_out(here, facing, |x, y| {
            let top = [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, x, y, z))?;
            let bed = ray(image, [x, y, top + 6.0], [x, y, top - 30.0], 1).map(|h| h.1[2]);
            bed.is_none_or(|b| b < top - 0.8).then_some(top)
        }) else { return };
        let Some(wanted) = s.groups.pop() else { return };
        // (The next has as long to find its water.)
        s.raid = (!s.groups.is_empty()).then_some(now + 8_000);
        let Some((task, pin)) = lottest::start_vehicle(image, maker.native, model, at) else {
            tracing::warn!("pete: the airboat was not started");
            s.groups.push(wanted);
            s.raid = Some(due.max(now.saturating_sub(LOOK_FOR / 2)));
            return;
        };
        tracing::info!("pete: the Kingfishers set out from {at:.0?}, he is at {here:.0?}, {} more to come", s.groups.len());
        s.patrol.push(Patrol { step: Step::Boat { task, pin, since: now }, boat: [0; 2], at, crew: Vec::new(), wanted, room: 1, seats: 1, sits: [0; 1 + GUNS as usize], still: None, shots: [0; 1 + GUNS as usize], ways: [0; 1 + GUNS as usize], since: now, told: 0, gap: 0.0, other_way: true, no_closer: 0, was: None, logged: 0, fired: 0, met: false, missed: false, comes: false });
    }
}

/// One boat's step; false once it is done with.
///
/// # Safety
/// As `maker_tick`.
unsafe fn one(image: usize, maker: super::Maker, me: Entity, delivers: bool, p: &mut Patrol, now: u64) -> bool {
    // SAFETY: by contract, throughout.
    unsafe {
        let pos = |e: Entity| unplace(&call(image + GET_COORDS, &[e[0], e[1], 1]));
        let there = |e: Entity| e != [0; 2] && call(image + DOES_EXIST, &e)[0] & 0xff != 0;
        let here = pos(me);
        let mut over = None;
        match &mut p.step {
            Step::Boat { task, pin, since } => {
                let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return true };
                call(image + MODEL_RELEASE, &[mm3(AIRBOAT)]);
                if e == [0; 2] {
                    tracing::warn!("pete: no airboat (status {status})");
                    p.missed = true;
                    return false;
                }
                p.boat = e;
                let (q, r) = (place([p.at[0], p.at[1], p.at[2] + 0.4]), place([0.0, 0.0, p.at[3].to_radians()]));
                call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                call(image + SET_COORDS, &[e[0], e[1], q[0], q[1], 0, 0, 0, 0, 0]);
                call(image + SET_ROTATION, &[e[0], e[1], r[0], r[1], 2, 1]);
                call(image + BOAT_ANCHOR, &[e[0], e[1], 1]);
                let seats = call(image + PASSENGERS, &e)[0] as i32;
                p.room = seats.clamp(1, 12) as u8;
                p.seats = p.wanted.clamp(1, GUNS.min(p.room));
                tracing::info!("pete: the airboat takes {seats} beside its driver: {} come", p.seats);
                p.step = Step::Crew { asked: None, tries: 0 };
            }
            Step::Crew { asked, tries } => {
                if !there(p.boat) {
                    tracing::warn!("pete: the airboat is gone before its crew came");
                    p.missed = true;
                    over = Some("");
                } else if let Some((task, pin, since)) = asked {
                    let Some((e, status)) = lottest::poll(image, *task, pin, *since, now) else { return true };
                    *asked = None;
                    if e == [0; 2] {
                        *tries += 1;
                        tracing::warn!("pete: a Kingfisher was not made (status {status})");
                    } else {
                        // The wheel first, then the seats beside and behind.
                        let seat = p.crew.len().checked_sub(1).map_or(u64::from(u32::MAX), |k| k as u64);
                        p.sits[p.crew.len()] = p.crew.len().saturating_sub(1) as u8;
                        call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                        // (Armed before they sit down: in the seats behind none
                        // took a gun up, his run of 2026-12-27, 05:32.)
                        for loadout in [LOADOUT, PISTOL] {
                            call(image + GIVE_LOADOUT, &[e[0], e[1], loadout, LOADOUT_STAGE]);
                        }
                        super::guards::draws(image, e);
                        call(image + INTO_VEHICLE, &[e[0], e[1], p.boat[0], p.boat[1], seat]);
                        // (What goes on round them does not take them off him.)
                        call(image + BLOCK_EVENTS, &[e[0], e[1], 1]);
                        call(image + SET_REL, &[e[0], e[1], ENEMY]);
                        call(image + REL_BETWEEN, &[5, ENEMY, ALLY]);
                        call(image + FLEE_ATTRIBUTES, &[e[0], e[1], 0, 0]);
                        // (Always fights, does not flee, shoots from the boat, stays in it.)
                        for (what, on) in [(7u64, 1u64), (43, 1), (8, 0), (6, 1), (61, 1), (75, 0)] {
                            call(image + COMBAT_ATTR, &[e[0], e[1], what, on]);
                        }
                        // (Able, fast on the trigger, and at him rather than away.)
                        for (native, v) in [(COMBAT_ABILITY, 2u64), (SHOOT_RATE, 1_000), (COMBAT_RANGE, 2), (COMBAT_MOVEMENT, 2)] {
                            if image + native != 0 {
                                call(image + native, &[e[0], e[1], v]);
                            }
                        }
                        call(image + ACCURACY, &[e[0], e[1], 30]);
                        p.crew.push(e);
                    }
                } else if p.crew.len() > usize::from(p.seats) || *tries >= 4 {
                    if p.crew.is_empty() {
                        p.missed = true;
                        over = Some("");
                    } else {
                        let b = p.boat;
                        call(image + BOAT_ANCHOR, &[b[0], b[1], 0]);
                        call(image + ENGINE_ON, &[b[0], b[1], 1, 1, 0]);
                        tracing::info!("pete: {} Kingfishers after him", p.crew.len());
                        p.comes = true;
                        p.step = Step::After;
                    }
                } else {
                    let name = KINGFISHERS[(chance(p.since as i64, p.crew.len() as u32) as usize / 7 + usize::from(*tries)) % 2];
                    let at = [p.at[0], p.at[1], p.at[2] + 1.6, p.at[3]];
                    match staff::ask(image, maker, mm3(name), at) {
                        Some((task, pin)) => *asked = Some((task, pin, now)),
                        None => *tries += 1,
                    }
                }
                if now > p.since + 60_000 {
                    over = Some("");
                }
            }
            Step::After => {
                let up: Vec<Entity> = p.crew.iter().copied().filter(|&e| there(e) && call(image + DEAD_OR_DYING, &[e[0], e[1], 1])[0] & 0xff == 0).collect();
                let lead = up.first().map_or([f32::MAX; 3], |&e| pos(e));
                let gap = (lead[0] - here[0]).hypot(lead[1] - here[1]);
                p.met |= gap < MET;
                let b = pos(p.boat);
                if p.still.is_none_or(|(a, _)| (a[0] - b[0]).hypot(a[1] - b[1]) > 15.0) {
                    p.still = Some((b, now));
                }
                if up.is_empty() {
                    over = Some("The Kingfishers are down.");
                } else if gap > LOST_AT || now > p.since + GIVE_UP {
                    // (Lost: another comes, met or not, as often as AGAIN says.)
                    p.missed = delivers && gap > LOST_AT;
                    over = Some(if p.met { "You lost the Kingfishers." } else { "" });
                } else if delivers && gap > 150.0 && p.still.is_some_and(|(_, since)| now > since + 20_000) {
                    tracing::info!("pete: the airboat is stuck at {:.0?}", pos(p.boat));
                    p.missed = true;
                    over = Some("");
                } else if !delivers && gap > 150.0 {
                    over = Some("");
                } else if now >= p.told + 6_000 {
                    // (As a fight he turns and comes back; on the boat task he
                    // ran on past him for 400 m, his run of 05:32. So that is
                    // only for a moment, when the fight gets no closer.)
                    p.no_closer = if p.told != 0 && gap > 70.0 && gap > p.gap - 5.0 { p.no_closer + 1 } else { 0 };
                    if p.no_closer >= if p.other_way { NO_CLOSER } else { 1 } {
                        (p.other_way, p.no_closer) = (!p.other_way, 0);
                        tracing::info!("pete: the airboat does not come closer ({gap:.0} m): {}", if p.other_way { "as a fight" } else { "as a chase" });
                    }
                    (p.told, p.gap) = (now, gap);
                    let b = p.boat;
                    for &e in &up {
                        // (The first of the crew has the wheel. It was asked
                        // of the wrong native before dev202, and so nobody was
                        // ever told to go after him.)
                        if p.crew.first() == Some(&e) && !p.other_way {
                            let f = |v: f32| u64::from(v.to_bits());
                            // Attack, 45 m/s, the avoiding style, close by, open water.
                            call(image + BOAT_MISSION, &[e[0], e[1], b[0], b[1], 0, 0, me[0], me[1], 0, 0, 6, f(45.0), 786_469, f(6.0), 1_071]);
                        } else if p.crew.first() == Some(&e) {
                            call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                        }
                    }
                }
                // A fast boat left them behind within seconds (his run of
                // 2026-12-27, 04:39): they are helped along, towards him only.
                let driver = p.crew.first().is_some_and(|d| up.contains(d));
                if over.is_none() && driver && there(p.boat) && p.was.is_none_or(|w| now >= w.2 + 200) {
                    let b = p.boat;
                    let at = pos(b);
                    if let Some((his, its, t)) = p.was.replace((here, at, now)).filter(|w| now < w.2 + 1_500) {
                        let moved = |a: Pos, b: Pos| (a[0] - b[0]).hypot(a[1] - b[1]) * 1_000.0 / (now - t) as f32;
                        let heading = f32::from_bits(call(image + GET_HEADING, &b)[0] as u32);
                        let ahead = [-heading.sin(), heading.cos()];
                        let to = [here[0] - at[0], here[1] - at[1]];
                        let onward = (at[0] - its[0]) * ahead[0] + (at[1] - its[1]) * ahead[1] > 0.0;
                        if let Some(v) = braked(moved(at, its), gap, ahead, to).filter(|_| onward && image + FORWARD_SPEED != 0) {
                            call(image + FORWARD_SPEED, &[b[0], b[1], u64::from(v.to_bits())]);
                        } else if let Some(v) = helped(moved(here, his), moved(at, its), gap, ahead, to)
                            && image + FORWARD_SPEED != 0
                            && [20.0, 120.0].into_iter().find_map(|z| crate::shopphotos::water(image, at[0], at[1], z)).is_some_and(|top| (at[2] - top).abs() < 2.0)
                            && ray(image, [at[0], at[1], at[2] + 1.2], [at[0] + ahead[0] * 40.0, at[1] + ahead[1] * 40.0, at[2] + 1.2], 1).is_none()
                        {
                            call(image + FORWARD_SPEED, &[b[0], b[1], u64::from(v.to_bits())]);
                        }
                    }
                }
                // All but the driver shoot at him all the while. Until dev203
                // none was ever seen to (his run of 2026-12-27, 04:39): each now
                // has a gun in hand, and whoever has not fired by the next look
                // is told the other way: shots from the boat, or a fight.
                for (k, e) in p.crew.iter().enumerate().filter(|(_, e)| up.contains(e)) {
                    p.shots[k] += u32::from(call(image + IS_SHOOTING, e)[0] & 0xff != 0);
                }
                if over.is_none() && gap < FIRE_AT && now >= p.fired + 5_000 && image + DRIVE_BY != 0 {
                    p.fired = now;
                    for (k, &e) in p.crew.iter().enumerate().skip(1).filter(|(_, e)| up.contains(e)) {
                        let shots = std::mem::take(&mut p.shots[k]);
                        let (held, gun) = super::guards::draws(image, e);
                        let fights = call(image + IN_COMBAT, &[e[0], e[1], me[0], me[1]])[0] & 0xff != 0;
                        tracing::info!("pete: gunner {k}: {gap:.0} m, seen firing {shots} times, told {}, in combat {fights}, held {held:08x}, best {gun:08x}", ["nothing", "to shoot from the boat", "to fight"][usize::from(p.ways[k])]);
                        // (One that fires is let be, and one at him from afar.)
                        if shots > 0 || p.ways[k] == 2 && fights && gap > 80.0 {
                            continue;
                        }
                        // No gun can be used in this seat: the next free one.
                        if [held, gun] == [0, 0] {
                            let b = p.boat;
                            let next = (1..p.room).map(|n| (p.sits[k] + n) % p.room).find(|&n| call(image + SEAT_FREE, &[b[0], b[1], u64::from(n)])[0] & 0xff != 0);
                            if let Some(n) = next {
                                p.sits[k] = n;
                                call(image + INTO_VEHICLE, &[e[0], e[1], b[0], b[1], u64::from(n)]);
                                tracing::info!("pete: gunner {k} moves to seat {n}: {:08x?}", super::guards::draws(image, e));
                            }
                        }
                        call(image + CLEAR_TASKS, &[e[0], e[1], 0, 0]);
                        if p.ways[k] != 2 {
                            // (This is what they fired on, in his run of 05:32.)
                            p.ways[k] = 2;
                            call(image + COMBAT_PED, &[e[0], e[1], me[0], me[1], 0, 0, u64::from(u32::MAX), 0]);
                        } else {
                            p.ways[k] = 1;
                            let (zero, pattern) = (place([0.0; 3]), u64::from(crate::shop::joaat(b"firing_pattern_full_auto")));
                            call(image + DRIVE_BY, &[e[0], e[1], me[0], me[1], 0, 0, zero[0], zero[1], u64::from(170f32.to_bits()), 100, 0, pattern]);
                        }
                    }
                }
                if now >= p.logged + 5_000 {
                    p.logged = now;
                    let b = pos(p.boat);
                    tracing::info!("pete: patrol {gap:.0} m off, {} up, the boat at {b:.0?}, he at {here:.0?}", up.len());
                }
            }
            Step::Over => {
                let near = |e: Entity| there(e) && { let a = pos(e); (a[0] - here[0]).hypot(a[1] - here[1]) < 180.0 };
                if near(p.boat) || p.crew.iter().any(|&e| near(e)) {
                    return true;
                }
                for &e in p.crew.iter().filter(|&&e| there(e)) {
                    let mut h = e;
                    call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
                    call(image + DELETE_PED, &[h.as_mut_ptr() as u64]);
                }
                if there(p.boat) {
                    let mut h = p.boat;
                    call(image + MISSION_ENTITY, &[h[0], h[1], 1, 1]);
                    call(image + DELETE_VEHICLE, &[h.as_mut_ptr() as u64]);
                }
                tracing::info!("pete: the patrol is taken away");
                return false;
            }
        }
        if let Some(line) = over {
            tracing::info!("pete: the patrol is over: {line}");
            if !line.is_empty() {
                menu::status(line);
            }
            p.step = Step::Over;
        }
        true
    }
}

/// The speed the airboat is given when it falls behind: a little more than
/// his, reached bit by bit, and only while it points at him.
fn helped(his: f32, its: f32, gap: f32, ahead: [f32; 2], to: [f32; 2]) -> Option<f32> {
    let points = (ahead[0] * to[0] + ahead[1] * to[1]) / to[0].hypot(to[1]).max(1.0);
    let want = (his + 9.0).clamp(20.0, 48.0);
    (gap > 45.0 && points > 0.8 && its < want).then(|| (its + 3.0).min(want))
}

/// Past him or away from him it slows down, so that it can turn round.
fn braked(its: f32, gap: f32, ahead: [f32; 2], to: [f32; 2]) -> Option<f32> {
    let points = (ahead[0] * to[0] + ahead[1] * to[1]) / to[0].hypot(to[1]).max(1.0);
    (gap > 20.0 && points < 0.2 && its > 9.0).then(|| (its - 3.0).max(8.0))
}

/// Water ahead of him to set out from (a fast boat leaves those behind it
/// long before their crew is made), else beside or behind, heading to him.
fn set_out(here: Pos, facing: f32, water: impl Fn(f32, f32) -> Option<f32>) -> Option<[f32; 4]> {
    for d in OFF {
        for turn in [20.0f32, -20.0, 45.0, -45.0, 70.0, -70.0, 100.0, -100.0, 150.0, -150.0, 180.0] {
            // (0 north, counter-clockwise.)
            let a = (facing + turn).to_radians();
            let (x, y) = (here[0] - a.sin() * d, here[1] + a.cos() * d);
            if let Some(top) = water(x, y) {
                return Some([x, y, top, (facing + turn + 180.0).rem_euclid(360.0)]);
            }
        }
    }
    None
}

static SKIP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// # Safety
/// Once for each holder that was pinned.
unsafe fn unpin(image: usize, mut holder: [u64; 4]) {
    // SAFETY: by contract.
    unsafe {
        let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
        unpin(holder.as_mut_ptr());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brian_lets_the_lab_and_asks_twice_before_he_takes_it_back() {
        let mut s = state();
        let was = std::mem::take(&mut s.kept);
        let mut lab = Lab { a_day: 5_000, ..Lab::default() };
        assert_eq!(all_replies(Run::None, false, lab, false).iter().map(|&(k, v)| text(k, v)).collect::<Vec<_>>(), ["Got any work?", "Rent me the lab, $5,000 a day"]);
        assert_eq!(s.sent_lab(ME_RENT, lab, 10), Some(ME_RENT));
        lab = Lab { owned: true, rented: true, ..lab };
        // (Not offered: nothing is sent.)
        assert_eq!((s.sent_lab(ME_RENT, lab, 30), s.sent_lab(ME_SURE, lab, 30)), (None, None));
        assert_eq!(s.sent_lab(ME_BACK, lab, 30), None);
        assert_eq!(all_replies(Run::None, true, lab, s.asks), [(ME_SURE, 0), (ME_KEEP, 0)]);
        assert_eq!(s.sent_lab(ME_SURE, lab, 40), Some(ME_SURE));
        // Bought: only the runs are left.
        assert_eq!(all_replies(Run::None, false, Lab { owned: true, ..Lab::default() }, false), [(ME_ASK, 0)]);
        assert!((0..KINDS).all(|k| !text(k, 3).is_empty() && text(k, 3).is_ascii()));
        s.kept = was;
        s.due.clear();
        s.asks = false;
    }

    #[test]
    fn every_text_is_there_and_fits() {
        for k in 0..KINDS {
            for v in 0..4 {
                let t = text(k, v);
                assert!(!t.is_empty() && t.len() <= 80 && t.is_ascii(), "{k}: {t}");
            }
            assert_eq!(k <= ME_OFF || k == ME_BIG || (ME_RENT..=ME_OWE).contains(&k), who(k) == Who::Me);
        }
        assert_eq!(kept("same".into()).as_ptr(), kept("same".into()).as_ptr());
        for run in [Run::None, Run::Offered { told: false }, Run::Offered { told: true }, Run::Fetch { drop: 0, got: 0, until: 0 }, Run::Deliver { got: 1, until: 0 }] {
            assert!([false, true].iter().flat_map(|&t| replies(run, t)).collect::<Vec<_>>().iter().all(|&k| who(k) == Who::Me));
        }
    }

    #[test]
    fn he_is_kept_with_the_save() {
        assert!(Kept::default().lines().is_empty());
        for run in [Run::None, Run::Offered { told: true }, Run::Fetch { drop: 28, got: 5, until: 99_000 }, Run::Deliver { got: 4, until: 7 }] {
            let k = Kept { run, rest: 1_234, runs: 3, loaded: 15, pay: 57_500, place: 1, hot: 3, gang: 4, big: true, big_pay: 150_000, warned: true, unread: 2, log: vec![(PAY, 60_000), (ME_YES, 0), (N_SOLD, 60_000)] };
            assert_eq!(Kept::parse(&k.lines()), k);
        }
        // A save of before the prices.
        let old = Kept::parse(&["pete 3 0 4 9 5 1 20 0 7.0 2.0".into()]);
        assert_eq!((old.run, old.loaded, old.pay, old.place, old.log.len()), (Run::Deliver { got: 4, until: 9 + A_DAY }, 20, 0, 0, 2));
        let odd = Kept::parse(&["pete 2 77 0 5 0 0 0 0 99.1 x 7.0".into()]);
        assert_eq!((odd.run, odd.log.len()), (Run::Fetch { drop: PLACES_OF_DROPS as u8 - 1, got: 0, until: 5 + A_DAY }, 1));
    }

    #[test]
    fn a_run_from_the_offer_to_the_last_bale() {
        let mut s = State { kept: Kept::default(), generation: 0, due: Vec::new(), next: 0, epoch: 10 * 24 * HOUR + 12 * HOUR, seen_dark: false, photo: None, asks: false, taking: None, selling: None, bales_at: [None; BALES], ashore: [false; BALES], land: [None; BALES], settled: [false; BALES], size: None, afloat: [None; BALES], waves: [f32::MAX, f32::MIN], bobbed: 0, waves_at: 0, looked: 0, last: None, skeeter: None, ground: None, drop_before: None, talk: None, raid: None, groups: Vec::new(), again: 0, patrol: Vec::new(), ground_since: None, look_ground: 0, said: None };
        // Not by day.
        s.clock(1);
        assert_eq!(s.kept.run, Run::None);
        s.sent(ME_ASK, 1);
        assert_eq!((s.kept.run, s.due[0].1), (Run::None, DAY));
        s.due.clear();
        s.epoch += 9 * HOUR;
        s.clock(2);
        assert_eq!((s.kept.run, s.due[0].1), (Run::Offered { told: false }, HEY));
        s.sent(ME_YES, 3);
        assert_eq!(s.kept.run, Run::Offered { told: false });
        s.sent(ME_WHAT, 3);
        s.sent(ME_YES, 4);
        let Run::Fetch { got: 0, until, .. } = s.kept.run else { panic!() };
        assert_eq!(until, s.epoch + A_DAY);
        // Helped along only while behind, slower and pointing at him.
        assert_eq!(helped(30.0, 20.0, 200.0, [0.0, 1.0], [0.0, 200.0]), Some(23.0));
        assert_eq!(helped(30.0, 38.0, 200.0, [0.0, 1.0], [0.0, 200.0]), Some(39.0));
        assert!(helped(30.0, 20.0, 30.0, [0.0, 1.0], [0.0, 30.0]).is_none() && helped(30.0, 20.0, 200.0, [0.0, -1.0], [0.0, 200.0]).is_none());
        // The rivals come on every run.
        assert!((1..=4).contains(&s.kept.gang));
        assert!(braked(20.0, 60.0, [0.0, 1.0], [0.0, -60.0]) == Some(17.0) && braked(20.0, 60.0, [0.0, 1.0], [0.0, 60.0]).is_none() && braked(8.0, 60.0, [0.0, 1.0], [0.0, -60.0]).is_none());
        (s.kept.hot, s.kept.gang) = (2, 3);
        // The second bale is seen: once, and before the rest is on board.
        s.took(0, 5);
        assert!(s.talk.is_none());
        s.took(1, 5);
        assert!(s.talk.take().is_some() && s.kept.hot == 0 && matches!(s.kept.run, Run::Fetch { .. }));
        assert!(s.groups.is_empty() && s.raid.is_none());
        // The rivals after the third, once.
        s.took(2, 5);
        assert!(!s.groups.is_empty() && s.kept.gang == 0 && s.raid.take().is_some());
        s.took(3, 5);
        assert!(s.raid.is_none());
        let all = |big| (0..400).map(|i| groups(chance(i, 1), big)).collect::<std::collections::HashSet<_>>();
        assert!(all(false).len() == 6 && all(true).len() == 7 && all(true).iter().flatten().all(|&n| (1..=GUNS).contains(&n)));
        assert!(s.talk.is_none());
        assert_eq!(s.kept.run, Run::Deliver { got: 4, until });
        // Little time left: said once.
        s.due.clear();
        s.epoch = until - LOW_AT;
        s.clock(5);
        s.clock(5);
        assert_eq!(s.due.iter().map(|d| d.1).collect::<Vec<_>>(), [LOW]);
        paid(&mut s, 60_000, 6);
        assert_eq!((s.kept.run, s.kept.runs, s.kept.rest), (Run::None, 1, s.epoch + REST));
        s.clock(7);
        assert_eq!(s.kept.run, Run::None);
        // Too late: with none, with some and on the way to Skeeter.
        for run in [Run::Fetch { drop: 1, got: 0, until: s.epoch }, Run::Fetch { drop: 1, got: 0b101, until: s.epoch }, Run::Deliver { got: 4, until: s.epoch }] {
            s.kept.run = run;
            s.due.clear();
            s.clock(8);
            assert_eq!((s.kept.run, s.due[0].1), (Run::None, LATE));
        }
    }

    #[test]
    fn after_five_runs_he_has_cocaine_too() {
        let k = Kept { run: Run::Offered { told: false }, runs: TRUST - 1, ..Kept::default() };
        let mut s = State { kept: k, generation: 0, due: Vec::new(), next: 0, epoch: 10 * 24 * HOUR + 21 * HOUR, seen_dark: false, photo: None, asks: false, taking: None, selling: None, bales_at: [None; BALES], ashore: [false; BALES], land: [None; BALES], settled: [false; BALES], size: None, afloat: [None; BALES], waves: [f32::MAX, f32::MIN], bobbed: 0, waves_at: 0, looked: 0, last: None, skeeter: None, ground: None, drop_before: None, talk: None, raid: None, groups: Vec::new(), again: 0, patrol: Vec::new(), ground_since: None, look_ground: 0, said: None };
        s.sent(ME_WHAT, 1);
        s.sent(ME_BIG, 2);
        assert_eq!((s.kept.run, s.kept.big), (Run::Offered { told: true }, false));
        s.kept.runs = TRUST;
        s.due.clear();
        s.tell(3, 1);
        assert_eq!(s.due.last().map(|d| (d.1, d.2)), Some((BIG, s.kept.big_pay)));
        assert!((56_000..=100_000).contains(&s.kept.big_pay));
        s.sent(ME_BIG, 4);
        assert!(s.kept.big && s.kept.pay == s.kept.big_pay);
        (s.kept.hot, s.kept.gang) = (6, 6);
        for i in 0..BALES - 1 {
            s.took(i, 5);
        }
        assert!(matches!(s.kept.run, Run::Fetch { .. }) && Kept::parse(&s.kept.lines()) == s.kept);
        s.took(BALES - 1, 5);
        assert!(matches!(s.kept.run, Run::Deliver { got: 6, .. }) && !s.groups.is_empty() && s.talk < s.raid);
        assert_eq!(pays(150_000, 6, load_of(true), 30, 30), 150_000);
        paid(&mut s, 150_000, 6);
        assert!(!s.kept.big && text(N_BALE, 603) == "3 of 6 bales picked up" && text(N_BALE, 2) == "2 of 4 bales picked up");
        // About a third of the usual runs are seen, and six in ten of the big.
        for (of, percent, share) in [(FEW, 10, 344), (BALES, 15, 623)] {
            let hot = (0..4_000).filter(|&i| talks(chance(i, 7), of, percent) > 0).count() / 4;
            assert!(hot.abs_diff(share) < 40, "{hot}");
        }
    }

    #[test]
    fn he_pays_for_what_comes() {
        assert_eq!(pays(60_000, 4, FEW, 20, 20), 60_000);
        assert_eq!(pays(60_000, 4, FEW, 20, 99), 60_000);
        assert_eq!(pays(60_000, 2, FEW, 10, 10), 30_000);
        assert_eq!(pays(60_000, 4, FEW, 20, 5), 15_000);
        assert_eq!(pays(60_000, 4, FEW, 20, 0), 0);
        // The game gave no weed: not his fault.
        assert_eq!(pays(60_000, 4, FEW, 0, 0), 60_000);
        assert!(night(22 * HOUR) && night(HOUR) && !night(12 * HOUR) && !night(5 * HOUR));
    }

    #[test]
    fn the_price_and_the_place_change() {
        let all: Vec<u32> = (0..400).map(|i| tonight(60_000, chance(1_568_000_000 + i * 86_400, i as u32))).collect();
        let (lo, hi) = (all.iter().min().unwrap(), all.iter().max().unwrap());
        assert!((45_000..=46_500).contains(lo) && (78_000..=80_000).contains(hi), "{lo} {hi}");
        assert!(all.iter().all(|p| p % 500 == 0) && all.windows(2).filter(|w| w[0] == w[1]).count() < 20);
        let old = (0..3_000).filter(|&i| (chance(i * 4_111, 3) >> 24).is_multiple_of(OLD_ONE_IN)).count();
        assert!((400..600).contains(&old), "{old}");
        // The camp's: his own place first, all within reach of the walk.
        let s = spots(CAMP);
        assert_eq!(s[0], PLACES[0]);
        assert!(s.iter().all(|p| (p[0] - s[0][0]).hypot(p[1] - s[0][1]) < 14.0));
    }

    #[test]
    fn the_patrol_sets_out_from_water_ahead_of_him_and_heads_for_him() {
        // He goes north: they start north of him, coming at him.
        let a = set_out([10.0, 20.0, 0.0], 0.0, |_, _| Some(0.5)).unwrap();
        assert!((a[0] + 58.4).abs() < 0.1 && (a[1] - 207.9).abs() < 0.1 && a[2] == 0.5);
        assert!((a[3] - 200.0).abs() < 0.1);
        // Land behind: somewhere else, still heading for him.
        let b = set_out([0.0; 3], 90.0, |x, _| (x < 0.0).then_some(0.0)).unwrap();
        let (s, c) = b[3].to_radians().sin_cos();
        let d = b[0].hypot(b[1]);
        assert!((b[0] - s * d).abs() < 0.5 && (b[1] + c * d).abs() < 0.5, "{b:?}");
        assert!(set_out([0.0; 3], 0.0, |_, _| None).is_none());
    }

    #[test]
    fn a_bale_follows_the_water() {
        assert_eq!(follows(None, 1.0, 0.016), 1.0);
        assert_eq!(follows(Some(9.0), 1.0, 0.016), 1.0);
        let z = follows(Some(1.0), 1.4, 0.016);
        assert!(z > 1.0 && z < 1.1);
        assert!((0..60_000).step_by(16).all(|t| sways(t, 3).iter().all(|v| v.abs() < 0.1)));
        assert!((sways(1_000, 0)[0] - sways(1_016, 0)[0]).abs() < 0.003);
    }

    #[test]
    fn the_places() {
        for (i, a) in DROPS.iter().enumerate() {
            assert!(DROPS[i + 1..].iter().all(|b| (a[0] - b[0]).hypot(a[1] - b[1]) > 400.0));
        }
        // Its underside: on the ground, or a third of its height under water,
        // wherever the model's origin is.
        for size in [[0.0, 0.6], [-0.3, 0.3]] {
            assert!((rests(1.0, Some(3.0), size) + size[0] - 2.98).abs() < 0.001);
            assert!((rests(1.0, None, size) + size[0] - 0.8).abs() < 0.001);
        }
        for drop in 0..PLACES_OF_DROPS as u8 {
            for until in [0, 77_777] {
                let all: Vec<_> = (0..BALES).map(|i| bale(drop, until, i)).collect();
                let c = middle(drop);
                for (i, a) in all.iter().enumerate() {
                    // The red line's farthest reach each way.
                    assert!((-5720.0..-2720.0).contains(&a[0]) && (-6440.0..-3330.0).contains(&a[1]), "{drop}: {a:?}");
                    assert!((a[0] - c[0]).hypot(a[1] - c[1]) < SEEN - 100.0);
                    // (None by itself, far from the others.)
                    assert!(all.iter().filter(|b| *b != a).any(|b| (a[0] - b[0]).hypot(a[1] - b[1]) < 500.0));
                    assert!(all[i + 1..].iter().all(|b| (249.0..766.0).contains(&(a[0] - b[0]).hypot(a[1] - b[1]))), "{drop}: {all:?}");
                }
            }
        }
        assert!(is_marker(BLIP | 1) && is_marker(BLIP | 9) && !is_marker(0x504b_0003));
        assert_eq!(place([1.0, 2.0, 3.0]).len(), 2);
    }
}
