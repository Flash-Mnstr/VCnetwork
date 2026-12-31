//! The power, area by area. The title keeps its lamps and lit windows in a
//! tree of power grids (3,597 of them, read in a running game, 2026-12-30);
//! VI_SET_POWER_GRID_ENABLED switches one with all below it. A storm of ours
//! turns them off part by part, and back on after it. (Lamps that hang on no
//! grid, about 3 in 100, stay lit.)

use crate::modaddr::Addr;
use crate::shop::call;
use crate::shophud::read;
use std::time::{Duration, Instant};

/// VI_SET_POWER_GRID_ENABLED (u32 id, bool).
const SET: Addr = Addr(0x3c0_f9d0);
/// The grids: their count, and 8 bytes further the pointer to records of
/// 0x30 bytes: +0 the one above it (or -1), +0x28 its id, +0x2c on.
const GRIDS: Addr = Addr(0x752_8988);
const SIZE: usize = 0x30;
/// The map goes in about so many parts, one every so often. (One switch is a
/// call that waits for the title; 40 a look, of 3,597, held the game up for a
/// tenth of a second at a time, in the owner's log.)
const PARTS: usize = 40;
const EVERY: Duration = Duration::from_millis(300);
/// All out: the tops said again so often, for lamps that came on again.
const AGAIN: Duration = Duration::from_secs(20);
/// _DISABLE_FAR_ARTIFICIAL_LIGHTS (bool): the lights of the city far off,
/// which hang on no grid. It stays as it is set.
const FAR_LIGHTS: Addr = Addr(0x3c0_7380);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    above: u32,
    id: u32,
    on: bool,
}

fn grids(b: &[u8]) -> Vec<Grid> {
    let four = |c: &[u8], at: usize| u32::from_le_bytes([c[at], c[at + 1], c[at + 2], c[at + 3]]);
    b.chunks_exact(SIZE).map(|c| Grid { above: four(c, 0), id: four(c, 0x28), on: c[0x2c] & 1 == 1 }).collect()
}

fn mix(n: u32) -> u32 {
    let n = (n ^ n >> 16).wrapping_mul(0x85eb_ca6b);
    (n ^ n >> 13).wrapping_mul(0xc2b2_ae35)
}

/// What to switch, in its order.
#[derive(Debug, Default, PartialEq)]
struct Order {
    /// The parts of the map, then the tops of those that were taken apart
    /// (each takes along all below it, so they go last).
    ids: Vec<u32>,
    tops: Vec<u32>,
    /// Those that were off without us, below one that was on.
    off: Vec<u32>,
}

/// A grid switches all below it. From the tops down the largest is taken
/// apart, as long as there are no more than PARTS of them.
fn order(all: &[Grid]) -> Order {
    let mut below: Vec<Vec<usize>> = vec![Vec::new(); all.len()];
    let mut tops = Vec::new();
    for (i, g) in all.iter().enumerate() {
        match below.get_mut(g.above as usize) {
            Some(b) => b.push(i),
            None => tops.push(i),
        }
    }
    // (From the tops on: what hangs in a circle has none, and is left out.)
    let mut line = tops.clone();
    let mut k = 0;
    while k < line.len() {
        line.extend(&below[line[k]]);
        k += 1;
    }
    let mut size = vec![1usize; all.len()];
    for &i in line.iter().rev() {
        size[i] = 1 + below[i].iter().map(|&b| size[b]).sum::<usize>();
    }
    let named = |i: usize| all[i].id != 0 && all[i].id != u32::MAX;
    let (mut parts, mut apart) = (tops.clone(), Vec::new());
    while let Some(at) = (0..parts.len()).filter(|&p| {
        let b = &below[parts[p]];
        !b.is_empty() && parts.len() - 1 + b.len() <= PARTS
    }).max_by_key(|&p| size[parts[p]]) {
        let i = parts.swap_remove(at);
        if size[i] < 20 {
            parts.push(i);
            break;
        }
        apart.push(i);
        parts.extend(&below[i]);
    }
    parts.retain(|&i| named(i) && all[i].on);
    parts.sort_by_key(|&i| mix(i as u32));
    let last = tops.iter().copied().filter(|i| apart.contains(i) && named(*i) && all[*i].on);
    let ids = parts.iter().copied().chain(last).map(|i| all[i].id).collect();
    let off = line.iter().filter(|&&i| !all[i].on && named(i) && all.get(all[i].above as usize).is_some_and(|a| a.on)).map(|&i| all[i].id).collect();
    Order { ids, tops: tops.into_iter().filter(|&i| named(i) && all[i].on).map(|i| all[i].id).collect(), off }
}

pub(crate) struct Power {
    /// Those to switch: `from..to` of them are off. They go out from the
    /// first on, and come back from the first on: the ones with others below
    /// them last both times, for they take all of those along.
    ids: Vec<u32>,
    from: usize,
    to: usize,
    /// After a load: all on first, whatever the title did with them.
    again: bool,
    /// The tops, to be said again while all is out, and the one that is next.
    tops: Vec<u32>,
    top: usize,
    /// Those that were off before, to be put off again once all is on.
    off: Vec<u32>,
    /// The far lights are off.
    far: bool,
    next: Option<Instant>,
    /// It did not read as a list: not tried again.
    bad: bool,
}

impl Power {
    pub(crate) const fn new() -> Power {
        Power { ids: Vec::new(), from: 0, to: 0, again: false, tops: Vec::new(), top: 0, off: Vec::new(), far: false, next: None, bad: false }
    }

    pub(crate) fn still(&self) -> bool {
        self.from == self.to && !self.far && self.off.is_empty()
    }

    /// A save was loaded: which are on isn't known any more.
    pub(crate) fn loaded(&mut self) {
        // (Those that were off are the loaded game's business.)
        self.off.clear();
        if !self.still() {
            (self.from, self.to, self.again) = (0, self.ids.len(), true);
        }
    }

    fn look(&mut self, image: usize) -> Option<()> {
        if image + GRIDS == 0 || image + SET == 0 {
            return None;
        }
        let head = read(image + GRIDS, 16)?;
        let count = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let at = usize::from_le_bytes(head[8..].try_into().ok()?);
        if !(10..=20_000).contains(&count) {
            tracing::info!("power: {count} areas, not touched");
            return None;
        }
        let mut b = Vec::with_capacity(count * SIZE);
        while b.len() < count * SIZE {
            b.extend(read(at + b.len(), (count * SIZE - b.len()).min(0x1800))?);
        }
        let all = grids(&b);
        if all.iter().any(|g| g.above != u32::MAX && g.above as usize >= count) {
            tracing::info!("power: the areas do not read as a tree, not touched");
            return None;
        }
        let o = order(&all);
        tracing::info!("power: {count} areas, {} on, {} at the top, {} off below one that is on; switched as {} parts", all.iter().filter(|g| g.on).count(), o.tops.len(), o.off.len(), o.ids.len());
        // (More than that is no list of a few broken lamps.)
        self.off = o.off;
        self.off.truncate(200);
        (self.ids, self.tops, self.top) = (o.ids, o.tops, 0);
        Some(())
    }

    /// Which to switch now for `share` of them to be off, and whether on.
    fn step(&self, share: f32) -> (std::ops::Range<usize>, bool) {
        let (n, off) = (self.ids.len(), self.to - self.from);
        let want = (n as f32 * share.clamp(0.0, 1.0)).round() as usize;
        let k = want.abs_diff(off).min(1);
        if want < off {
            (self.from..self.from + k, true)
        } else if self.to < n {
            (self.to..(self.to + k).min(n), false)
        } else {
            (self.from - k.min(self.from)..self.from, false)
        }
    }

    fn done(&mut self, r: &std::ops::Range<usize>, on: bool) {
        if on {
            self.from = r.end;
        } else if r.start == self.to {
            self.to = r.end;
        } else {
            self.from = r.start;
        }
        if self.from == self.to {
            (self.from, self.to) = (0, 0);
        }
    }

    /// Ten times a second: `share` of the map without power. One switch at
    /// most, and most looks none.
    ///
    /// # Safety
    /// As `call`, on the script thread.
    pub(crate) unsafe fn tick(&mut self, image: usize, share: f32, now: Instant) {
        self.again &= self.from != self.to;
        let share = if self.again { 0.0 } else { share };
        if self.bad || self.still() && share <= 0.0 || self.next.is_some_and(|t| now < t) {
            return;
        }
        self.next = Some(now + EVERY);
        // SAFETY: by contract; an id and a flag.
        let set = |id: u32, on: bool| unsafe { call(image + SET, &[u64::from(id), u64::from(on)]) };
        // The far lights with the last of the city's, or the first back.
        let dark = share >= 1.0 && self.to - self.from >= self.ids.len();
        if self.far != dark && image + FAR_LIGHTS != 0 {
            self.far = dark;
            // SAFETY: by contract; a flag.
            unsafe { call(image + FAR_LIGHTS, &[u64::from(dark)]) };
            return;
        }
        if self.from == self.to && share <= 0.0 {
            if let Some(id) = self.off.pop() {
                set(id, false);
            }
            return;
        }
        if self.from == self.to && self.look(image).is_none() {
            self.bad = true;
            return;
        }
        let (range, on) = self.step(share);
        if range.is_empty() {
            if dark && !self.tops.is_empty() {
                set(self.tops[self.top % self.tops.len()], false);
                self.top += 1;
                if self.top % self.tops.len() == 0 {
                    self.next = Some(now + AGAIN);
                }
            }
            return;
        }
        for i in range.clone() {
            set(self.ids[i], on);
        }
        self.done(&range, on);
        if self.from == self.to {
            tracing::info!("power: all back on");
        } else if !on && self.to - self.from == self.ids.len() {
            tracing::info!("power: all out");
        }
    }
}

#[test]
fn a_record_of_the_title_reads() {
    // The first two of a running game.
    let mut b = vec![0u8; 0x60];
    b[..8].copy_from_slice(&[0xff, 0xff, 0xff, 0xff, 1, 0, 0, 0]);
    b[0x28..0x30].copy_from_slice(&0x7070_7001_7393_9a65u64.to_le_bytes());
    b[0x30..0x34].copy_from_slice(&0u32.to_le_bytes());
    b[0x58..0x60].copy_from_slice(&0x4500_3c00_b9d4_e51bu64.to_le_bytes());
    assert_eq!(grids(&b), [Grid { above: u32::MAX, id: 0x7393_9a65, on: true }, Grid { above: 0, id: 0xb9d4_e51b, on: false }]);
}

#[test]
fn the_map_goes_in_parts_and_all_of_it_comes_back() {
    // A top, a middle, 10 quarters, 30 areas in each; and a lone one.
    let mut all = vec![Grid { above: u32::MAX, id: 1, on: true }, Grid { above: 0, id: 2, on: true }];
    all.extend((0..10).map(|q| Grid { above: 1, id: 100 + q, on: true }));
    for q in 0..10u32 {
        all.extend((0..30).map(|k| Grid { above: 2 + q, id: 1_000 + 100 * q + k, on: k != 7 }));
    }
    all.push(Grid { above: u32::MAX, id: 9, on: true });
    let o = order(&all);
    assert_eq!((o.tops.clone(), o.off.len()), (vec![1, 9], 10));
    assert!(o.ids.len() <= PARTS + 2 && *o.ids.last().unwrap() == 1);
    // Each lamp's grid is below one of the parts.
    let part = |mut i: usize| loop {
        if o.ids[..o.ids.len() - 1].contains(&all[i].id) { return true; }
        match all.get(all[i].above as usize) { Some(_) => i = all[i].above as usize, None => return false }
    };
    assert!((12..all.len()).filter(|&i| all[i].on).all(part));
    let n = o.ids.len();
    let mut p = Power { ids: o.ids, ..Power::new() };
    let walk = |p: &mut Power, share: f32| loop {
        let (r, on) = p.step(share);
        if r.is_empty() { return; }
        assert!(r.len() == 1);
        p.done(&r, on);
    };
    walk(&mut p, 0.3);
    assert_eq!((p.from, p.to), (0, (n as f32 * 0.3).round() as usize));
    walk(&mut p, 1.0);
    assert_eq!((p.from, p.to), (0, n));
    walk(&mut p, 0.5);
    assert_eq!(p.to, n);
    walk(&mut p, 1.0);
    assert_eq!((p.from, p.to), (0, n));
    walk(&mut p, 0.0);
    assert!(p.still());
    // Those that hang in a circle are no hang, and many tops all go.
    let round = [Grid { above: 1, id: 5, on: true }, Grid { above: 0, id: 6, on: true }];
    assert_eq!(order(&round), Order::default());
    let flat: Vec<Grid> = (1..=100).map(|id| Grid { above: u32::MAX, id, on: true }).collect();
    assert_eq!(order(&flat).ids.len(), 100);
}
