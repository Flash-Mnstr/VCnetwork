//! Water in the streets while our hurricane has the sea up. The title has
//! water only where a square of it was laid: its water manager holds a list of
//! squares and a grid of 60 x 68 cells of 512 m, each cell with a run of that
//! list. Most cells of the city have none, so a sea that was raised (its
//! height is added to every square as it is read) stayed at the shore.
//! Here the cells round the player get squares over their dry parts; the
//! records come from cells of the sea far away, for the title's drawing has
//! room for 7,240 and uses 7,216. All of it is put back when the sea is down.
//! (Found in the title's own code and read in a running game, 2026-12-30:
//! /notes/flood. The reads and writes are checked, none is a call.)

use crate::modaddr::Addr;
use crate::shop::poke_bytes;
use crate::shophud::read;
use std::collections::HashMap;

/// The pointer to the water manager.
const MANAGER: Addr = Addr(0x92d_b3b0);
const COLS: usize = 60;
const ROWS: usize = 68;
const WEST: f32 = -19_456.0;
const SOUTH: f32 = -17_408.0;
const SIDE: i32 = 512;
/// The cells in the manager, 12 bytes each: lowest, highest, count, first.
const CELLS: usize = 0x138;
const SIZE: usize = 0x2c;
/// The sea's own height.
const SEA: f32 = 0.3;
/// Water higher than this over the sea's level is a pool or a lake.
const POOL: f32 = 0.5;
/// Cells to each side of his that get water, and from where they lose it.
const NEAR: usize = 3;
const LEAVE: usize = 4;
/// Records are taken from cells at least this far, and given back when he
/// comes this near to one.
const FAR: usize = 11;
const TOO_NEAR: usize = 7;
/// The marks of a square, and the one for waves: the title gives it to water
/// of 150 m and more each way and all that touches it, not to a pond.
const MARKS: usize = 0x29;
const WAVES: u8 = 4;
const MURKY: u8 = 0xa0;
/// And at a corner where it meets the sea's own water, so that one goes over
/// into the other ("like water rough then a line where the calm water is").
const SHORE: u8 = 0x48;
/// More pieces than this, and the whole cell is covered instead.
const PIECES: usize = 24;

type Rect = [i32; 4];

#[derive(Clone, Copy, PartialEq, Debug)]
struct Quad([u8; SIZE]);

impl Quad {
    fn short(&self, at: usize) -> i32 {
        i32::from(i16::from_le_bytes([self.0[at], self.0[at + 1]]))
    }

    /// West, south, east, north.
    fn rect(&self) -> Rect {
        [self.short(0), self.short(2), self.short(4), self.short(6)]
    }

    fn z(&self) -> f32 {
        f32::from_le_bytes([self.0[0x18], self.0[0x19], self.0[0x1a], self.0[0x1b]])
    }

    /// Four straight sides, not a triangle.
    fn square(&self) -> bool {
        self.0[0x1c] == 0
    }

    fn with(mut self, r: Rect, z: f32) -> Quad {
        for (i, v) in r.iter().enumerate() {
            self.0[i * 2..i * 2 + 2].copy_from_slice(&(*v as i16).to_le_bytes());
        }
        self.0[0x18..0x1c].copy_from_slice(&z.to_le_bytes());
        self
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Cell([u8; 12]);

impl Cell {
    fn count(&self) -> usize {
        i16::from_le_bytes([self.0[8], self.0[9]]).max(0) as usize
    }

    fn first(&self) -> usize {
        i16::from_le_bytes([self.0[10], self.0[11]]).max(0) as usize
    }

    fn heights(low: f32, high: f32) -> [u8; 8] {
        let mut b = [0; 8];
        b[..4].copy_from_slice(&low.to_le_bytes());
        b[4..].copy_from_slice(&high.to_le_bytes());
        b
    }

    fn run(first: usize, count: usize) -> [u8; 4] {
        let (c, f) = ((count as i16).to_le_bytes(), (first as i16).to_le_bytes());
        [c[0], c[1], f[0], f[1]]
    }
}

fn cell_of(at: [f32; 3]) -> Option<(usize, usize)> {
    let (x, y) = (((at[0] - WEST) / SIDE as f32).floor(), ((at[1] - SOUTH) / SIDE as f32).floor());
    (x >= 0.0 && y >= 0.0 && x < COLS as f32 && y < ROWS as f32).then_some((x as usize, y as usize))
}

fn apart(a: (usize, usize), i: usize) -> usize {
    a.0.abs_diff(i / ROWS).max(a.1.abs_diff(i % ROWS))
}

fn cell_rect(i: usize) -> Rect {
    let (w, s) = (WEST as i32 + (i / ROWS) as i32 * SIDE, SOUTH as i32 + (i % ROWS) as i32 * SIDE);
    [w, s, w + SIDE, s + SIDE]
}

/// What is left of `from` without `cut`.
fn without(from: Vec<Rect>, cut: Rect) -> Vec<Rect> {
    let mut left = Vec::new();
    for [w, s, e, n] in from {
        let c = [cut[0].max(w), cut[1].max(s), cut[2].min(e), cut[3].min(n)];
        if c[0] >= c[2] || c[1] >= c[3] {
            left.push([w, s, e, n]);
            continue;
        }
        left.extend([[w, s, c[0], n], [c[2], s, e, n], [c[0], s, c[2], c[1]], [c[0], c[3], c[2], n]].into_iter().filter(|r| r[0] < r[2] && r[1] < r[3]));
    }
    left
}

/// The sea's own squares, which stay beside ours.
fn open_sea(q: &Quad) -> bool {
    q.square() && (q.z() - SEA).abs() < 0.2
}

/// What of a cell gets our water, and whether the sea's squares stay. All
/// but these is ours, and no other low water is left in the cell: where two
/// lay over each other, a hand apart, the waves of one came through the other
/// ("flooded water on the street also flickers randomtl").
fn dry(cell: Rect, there: &[Quad]) -> (Vec<Rect>, bool) {
    let mut left = vec![cell];
    for q in there.iter().filter(|q| open_sea(q)) {
        left = without(left, q.rect());
        if left.len() > PIECES {
            return (vec![cell], false);
        }
    }
    (left, true)
}

/// The title's water as it is without us.
struct Water {
    manager: usize,
    list: usize,
    quads: Vec<Quad>,
    cells: Vec<Cell>,
    /// For each square of many sides the number of its edges (or -1): where
    /// that list is, and what it holds. Without its own, such a square is
    /// drawn as the whole of its rectangle.
    edges: usize,
    edge: Vec<i16>,
}

/// How high the sea's waves go, by how open the water is: the title has a map
/// of that (1 out at sea, 0 behind the shore, so 0 in every street), and ten
/// places with a curve each for the wind, 0x30 bytes a place: +4 how open,
/// +8 the list of its curves (pointer, count; 0x10 each), +0x10 their number.
/// Curve 1 is the swell, 2 the small waves; four pairs of wind and height.
const PLACES: Addr = Addr(0xa92_2860);
const PLACE: usize = 0x30;
const CURVE: usize = 32;

/// The two least open places get waves between their own and those of the
/// third while the streets are under water, `RISE` of the way for each curve.
/// (In a full hurricane 0.24 and 0.5 of the open sea's; the streets had 0 and
/// 0.16, the bays 0.12 and 0.16, the third 0.48 and 0.65.) With its own, our water lay as a mirror beside the sea ("look
/// at the difference in water fountain and in the ground"). The numbers of
/// the curves are changed, not the pointers, for the title frees each list.
const RISE: [f32; 2] = [0.35, 0.7];

struct Sheltered {
    list: usize,
    /// Where each curve is, and what it held.
    was: Vec<(usize, Vec<u8>)>,
}

/// The three least open of the places, the least first, if they are as we
/// know them.
fn sheltered(places: &[u8]) -> Option<[usize; 3]> {
    let mut open: Vec<(f32, usize)> = places.chunks_exact(PLACE).enumerate().map(|(i, p)| (f32::from_le_bytes([p[4], p[5], p[6], p[7]]), i)).collect();
    if open.len() < 5 || !open.iter().all(|o| (0.0..=1.0).contains(&o.0)) {
        return None;
    }
    open.sort_by(|a, b| a.0.total_cmp(&b.0));
    (open[0].0 == 0.0 && (0.05..0.2).contains(&open[1].0) && (0.2..0.3).contains(&open[2].0) && places.chunks_exact(PLACE).all(|p| p[0x10] == 3 && p[0x11] == 0)).then_some([open[0].1, open[1].1, open[2].1])
}

/// Four pairs, the wind going up from pair to pair, no height out of reach.
fn curve(b: &[u8]) -> bool {
    let v: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    v.len() == 8 && v.iter().all(|v| (-0.5..=2.0).contains(v)) && [0, 2, 4].iter().all(|i| v[*i] < v[i + 2])
}

/// From curve `a` a `part` of the way to `b`.
fn between(a: &[u8], b: &[u8], part: f32) -> Vec<u8> {
    let f = |c: &[u8]| f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
    a.chunks_exact(4).zip(b.chunks_exact(4)).flat_map(|(a, b)| (f(a) + (f(b) - f(a)) * part).to_le_bytes()).collect()
}

impl Sheltered {
    fn wake(image: usize) -> Result<Sheltered, String> {
        if image + PLACES == 0 {
            return Err("no address".into());
        }
        let list = pointer(image + PLACES).ok_or("no list")?;
        let n = read(image + PLACES + 8, 2).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]]))).filter(|n| *n <= 32).ok_or("no count")?;
        let places = bytes(list, n * PLACE).ok_or("the list does not read")?;
        let [calm, bay, open] = sheltered(&places).ok_or("other places than we know")?;
        let at = |place: usize, k: usize| {
            let e = pointer(list + place * PLACE + 8)? + k * 0x10;
            let points = read(e + 8, 2)?;
            let at = pointer(e)?;
            Some((at, read(at, CURVE).filter(|b| points == [4, 0] && curve(b))?))
        };
        let mut change = Vec::new();
        for k in [1, 2] {
            let odd = "a curve is not as we know it";
            let (streets, bays, wild) = (at(calm, k).ok_or(odd)?, at(bay, k).ok_or(odd)?, at(open, k).ok_or(odd)?);
            let new = between(&bays.1, &wild.1, RISE[k - 1]);
            change.push((streets.0, streets.1, new.clone()));
            change.push((bays.0, bays.1, new));
        }
        let mut s = Sheltered { list, was: Vec::new() };
        for (to, was, new) in change {
            s.was.push((to, was));
            if !poke_bytes(to, &new) {
                s.rest(image);
                return Err("it can't be written".into());
            }
        }
        Ok(s)
    }

    /// As it was.
    fn rest(&self, image: usize) {
        if pointer(image + PLACES) == Some(self.list) {
            self.was.iter().for_each(|(at, b)| {
                poke_bytes(*at, b);
            });
        }
    }
}

/// The pointer to it in the manager, and in there the list and its length.
const EDGES: usize = 0xc158;

fn pointer(at: usize) -> Option<usize> {
    read(at, 8).and_then(|b| b.try_into().ok()).map(usize::from_le_bytes).filter(|p| *p > 0x1_0000)
}

fn bytes(at: usize, len: usize) -> Option<Vec<u8>> {
    let mut all = Vec::with_capacity(len);
    while all.len() < len {
        all.extend(read(at + all.len(), (len - all.len()).min(0x2000))?);
    }
    Some(all)
}

impl Water {
    fn look(image: usize) -> Result<Water, String> {
        if image + MANAGER == 0 {
            return Err("no address".into());
        }
        let manager = pointer(image + MANAGER).ok_or("no manager")?;
        let list = pointer(manager).ok_or("no list")?;
        let count = read(manager + 8, 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or("no count")? as usize;
        if !(500..=7_240).contains(&count) {
            return Err(format!("{count} squares"));
        }
        let quads: Vec<Quad> = bytes(list, count * SIZE).ok_or("the list does not read")?.chunks_exact(SIZE).map(|c| Quad(c.try_into().unwrap())).collect();
        let cells: Vec<Cell> = bytes(manager + CELLS, COLS * ROWS * 12).ok_or("the cells do not read")?.chunks_exact(12).map(|c| Cell(c.try_into().unwrap())).collect();
        let (edges, edge) = (|| {
            let o = pointer(manager + EDGES)?;
            let at = pointer(o + 0x10)?;
            let n = read(o + 0x18, 2).map(|b| u16::from_le_bytes([b[0], b[1]]))? as usize;
            let b = (n >= count).then(|| bytes(at, count * 2)).flatten()?;
            Some((at, b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
        })().unwrap_or_default();
        tracing::info!("flood: {} of the squares have more sides, edges read: {}", quads.iter().filter(|q| !q.square()).count(), !edge.is_empty());
        let w = Water { manager, list, quads, cells, edges, edge };
        w.check()?;
        Ok(w)
    }

    /// That it is laid out as we take it to be: runs within the list, and
    /// squares within their cells.
    fn check(&self) -> Result<(), String> {
        let (mut wet, mut inside, mut all) = (0, 0, 0);
        for (i, c) in self.cells.iter().enumerate() {
            if c.count() == 0 {
                continue;
            }
            wet += 1;
            if c.first() + c.count() > self.quads.len() {
                return Err(format!("cell {i} goes past the list"));
            }
            let r = cell_rect(i);
            for q in &self.quads[c.first()..c.first() + c.count()] {
                let q = q.rect();
                all += 1;
                inside += usize::from(q[0] >= r[0] - 1 && q[1] >= r[1] - 1 && q[2] <= r[2] + 1 && q[3] <= r[3] + 1 && q[0] <= q[2] && q[1] <= q[3]);
            }
        }
        if wet < 100 || inside * 10 < all * 9 { Err(format!("{wet} cells, {inside} of {all} squares within them")) } else { Ok(()) }
    }

    fn of(&self, i: usize) -> &[Quad] {
        let c = self.cells[i];
        &self.quads[c.first()..c.first() + c.count()]
    }

    /// The look of our water, much less clear than any of the title's (each
    /// corner has a byte for it: 0x1a in the open sea, 0x3c in the bays, read
    /// 2026-12-30): over a street that clear it was only seen aslant.
    fn murky(mut q: Quad) -> Quad {
        q.0[8..12].copy_from_slice(&[MURKY; 4]);
        q.0[MARKS] |= WAVES;
        q
    }

    /// The look of our water: the open sea's, so that its waves run on into
    /// the streets. (That of a lake lay calm, with a hard line to the sea.)
    fn looks(&self) -> Option<Quad> {
        let size = |q: &Quad| { let r = q.rect(); i64::from(r[2] - r[0]) * i64::from(r[3] - r[1]) };
        self.quads.iter().filter(|q| open_sea(q)).max_by_key(|q| size(q)).copied()
    }

    /// Whether the sea's own water is at this spot, its edges with it.
    fn sea_at(&self, x: i32, y: i32) -> bool {
        [(0, 0), (-1, 0), (0, -1), (-1, -1)].iter().filter_map(|d| cell_of([(x + d.0) as f32, (y + d.1) as f32, 0.0])).any(|(c, r)| {
            self.of(c * ROWS + r).iter().any(|q| {
                let [w, s, e, n] = q.rect();
                (q.z() - SEA).abs() < 0.2 && (w..=e).contains(&x) && (s..=n).contains(&y)
            })
        })
    }

    /// Our square there: clearer at the corners by the sea. (South-west,
    /// south-east, north-west, north-east, as the title's own fade.)
    fn ours(&self, look: Quad, r: Rect, z: f32) -> Quad {
        let mut q = look.with(r, z);
        for (i, (x, y)) in [(r[0], r[1]), (r[2], r[1]), (r[0], r[3]), (r[2], r[3])].into_iter().enumerate() {
            if self.sea_at(x, y) {
                q.0[8 + i] = SHORE;
            }
        }
        q
    }
}

struct Laid {
    first: usize,
    /// Its records as written, and which of them are ours.
    all: Vec<Quad>,
    /// The numbers of their edges.
    edge: Vec<i16>,
    /// The heights they were written for.
    z: f32,
    up: f32,
    ours: Vec<usize>,
    /// Water that lies higher (a pool, a lake): it stays at its height.
    high: Vec<(usize, f32)>,
}

pub(crate) struct Flood {
    water: Water,
    look: Quad,
    laid: HashMap<usize, Laid>,
    /// Cells looked at that need nothing.
    fine: std::collections::HashSet<usize>,
    /// Which cell uses each record (none, or more than one: MAX), which of
    /// them are ours now, and the cells that gave theirs.
    owner: Vec<u16>,
    busy: Vec<bool>,
    given: Vec<usize>,
    /// Heights as they are written: ours, and the sea's rise.
    z: f32,
    up: f32,
    failed: bool,
    sheltered: Option<Sheltered>,
}

/// Our water's height over the sea's own level with the sea `up`: it comes
/// out of the ground with the first metre, so that nothing low is under
/// water at once.
fn level(up: f32) -> f32 {
    SEA - 3.0 * (1.0 - up).clamp(0.0, 1.0)
}

/// A pool's record while all water is `up`: once ours is over it, it lies
/// well below, or the two would shine through each other.
fn kept(z: f32, up: f32) -> f32 {
    (z - up).max(SEA - 1.0)
}

impl Flood {
    pub(crate) fn begin(image: usize, at: [f32; 3]) -> Result<Flood, String> {
        let water = Water::look(image)?;
        let look = water.looks().map(Water::murky).ok_or("no square to go by")?;
        let me = cell_of(at).ok_or("off the map")?;
        let mut f = Flood::plan(water, look);
        tracing::info!("flood: {} squares, {} cells with water, {} far; ours look like {:02x?}", f.water.quads.len(), f.water.cells.iter().filter(|c| c.count() > 0).count(), f.owner.iter().filter(|&&o| o != u16::MAX && apart(me, o as usize) >= FAR).count(), f.look.0);
        match Sheltered::wake(image) {
            Ok(w) => {
                tracing::info!("flood: waves in the streets");
                f.sheltered = Some(w);
            }
            Err(e) => tracing::info!("flood: no waves in the streets: {e}"),
        }
        Ok(f)
    }

    fn plan(water: Water, look: Quad) -> Flood {
        let mut owner = vec![u16::MAX; water.quads.len()];
        let mut shared = vec![false; water.quads.len()];
        for (i, c) in water.cells.iter().enumerate() {
            for q in c.first()..c.first() + c.count() {
                shared[q] |= owner[q] != u16::MAX;
                owner[q] = i as u16;
            }
        }
        owner.iter_mut().zip(shared).filter(|o| o.1).for_each(|o| *o.0 = u16::MAX);
        let busy = vec![false; owner.len()];
        Flood { water, look, laid: HashMap::new(), fine: Default::default(), owner, busy, given: Vec::new(), z: f32::NAN, up: 0.0, failed: false, sheltered: None }
    }

    /// `n` records in a row, of the cells farthest from him, and the cells
    /// that lose theirs for it.
    fn take(&mut self, n: usize, me: (usize, usize)) -> Option<(usize, Vec<usize>)> {
        let far: Vec<usize> = self.owner.iter().zip(&self.busy).map(|(&o, &b)| if b || o == u16::MAX { 0 } else { apart(me, o as usize) }).collect();
        let (first, how) = far.windows(n.max(1)).enumerate().map(|(i, w)| (i, w.iter().copied().min().unwrap_or(0))).max_by_key(|w| (w.1, std::cmp::Reverse(w.0)))?;
        if how < FAR {
            return None;
        }
        self.busy[first..first + n].fill(true);
        let mut lose: Vec<usize> = (first..first + n).map(|q| self.owner[q] as usize).collect();
        lose.dedup();
        lose.retain(|c| !self.given.contains(c));
        self.given.extend(&lose);
        Some((first, lose))
    }

    /// Those records are free again: the cells that have all of theirs back.
    fn give(&mut self, first: usize, n: usize) -> Vec<usize> {
        self.busy[first..first + n].fill(false);
        let mut back: Vec<usize> = (first..first + n).map(|q| self.owner[q] as usize).collect();
        back.dedup();
        back.retain(|&c| {
            let c = self.water.cells[c];
            !self.busy[c.first()..c.first() + c.count()].contains(&true)
        });
        self.given.retain(|c| !back.contains(c));
        back
    }

    fn cell_at(&self, i: usize) -> usize {
        self.water.manager + CELLS + i * 12
    }

    fn quad_at(&self, q: usize) -> usize {
        self.water.list + q * SIZE
    }

    /// Whether the title still has the water we wrote in.
    fn same(&self, image: usize) -> bool {
        pointer(image + MANAGER) == Some(self.water.manager) && pointer(self.water.manager) == Some(self.water.list)
    }

    /// The records for a cell: high water first, then ours, then the rest.
    fn records(&self, i: usize) -> Option<Laid> {
        let there = self.water.of(i);
        let (ours, stays) = dry(cell_rect(i), there);
        if ours.is_empty() {
            return None;
        }
        let mut l = Laid { first: 0, all: Vec::new(), edge: Vec::new(), z: self.z, up: self.up, ours: Vec::new(), high: Vec::new() };
        let from = self.water.cells[i].first();
        for (k, q) in there.iter().enumerate().filter(|q| q.1.z() > SEA + POOL) {
            l.high.push((l.all.len(), q.z()));
            l.all.push(q.with(q.rect(), kept(q.z(), self.up)));
            l.edge.push(self.water.edge.get(from + k).copied().unwrap_or(-1));
        }
        for r in ours {
            l.ours.push(l.all.len());
            l.all.push(self.water.ours(self.look, r, self.z));
        }
        l.all.extend(there.iter().filter(|q| stays && open_sea(q)));
        l.edge.resize(l.all.len(), -1);
        Some(l)
    }

    fn put(&mut self, at: usize, b: &[u8]) {
        if !poke_bytes(at, b) && !std::mem::replace(&mut self.failed, true) {
            tracing::warn!("flood: the title's water can't be written");
        }
    }

    /// Our water into a cell; where it has some, onto other records, before
    /// the ones it had are given back.
    fn lay(&mut self, i: usize, me: (usize, usize)) {
        let Some(mut l) = self.records(i) else {
            self.fine.insert(i);
            return;
        };
        let Some((first, lose)) = self.take(l.all.len(), me) else {
            if !self.laid.contains_key(&i) {
                self.fine.insert(i);
                tracing::info!("flood: no room for cell {i} ({} squares)", l.all.len());
            }
            return;
        };
        self.cells(lose, false);
        l.first = first;
        // The records before the cell points to them.
        self.write(&l);
        self.edges(first, &l.edge);
        // (Wide enough for every height it gets.)
        let high = l.all.iter().map(Quad::z).chain(l.high.iter().map(|h| h.1)).fold(SEA, f32::max);
        let b = [&Cell::heights(level(0.0), high)[..], &Cell::run(first, l.all.len())[..]].concat();
        self.put(self.cell_at(i), &b);
        if let Some(was) = self.laid.insert(i, l) {
            self.restore(&was);
        }
    }

    /// Cells that lose their water, or have it back: neighbours in one write
    /// (each of our cells takes that of some 20).
    fn cells(&mut self, mut which: Vec<usize>, back: bool) {
        which.sort_unstable();
        for run in which.chunk_by(|a, b| a + 1 == *b) {
            let b: Vec<u8> = run.iter().flat_map(|&c| {
                let mut c = self.water.cells[c];
                if !back {
                    let none = Cell::run(c.first(), 0);
                    c.0[8..].copy_from_slice(&none);
                }
                c.0
            }).collect();
            self.put(self.cell_at(run[0]), &b);
        }
    }

    fn edges(&mut self, first: usize, to: &[i16]) {
        if self.water.edge.get(first..first + to.len()).is_some_and(|was| was.iter().chain(to).any(|e| *e != -1)) {
            let b: Vec<u8> = to.iter().flat_map(|e| e.to_le_bytes()).collect();
            self.put(self.water.edges + first * 2, &b);
        }
    }

    /// All its records in one write: each is a slow one, whatever its size.
    fn write(&mut self, l: &Laid) {
        let b: Vec<u8> = l.all.iter().flat_map(|q| q.0).collect();
        self.put(self.quad_at(l.first), &b);
    }

    /// Records no cell of ours uses any more: as they were, and their own
    /// cells' water with them.
    fn restore(&mut self, l: &Laid) {
        let b: Vec<u8> = self.water.quads[l.first..l.first + l.all.len()].iter().flat_map(|q| q.0).collect();
        self.put(self.quad_at(l.first), &b);
        let was = self.water.edge.get(l.first..l.first + l.all.len()).map(<[i16]>::to_vec).unwrap_or_default();
        self.edges(l.first, &was);
        let back = self.give(l.first, l.all.len());
        self.cells(back, true);
    }

    fn lift(&mut self, i: usize) {
        if let Some(l) = self.laid.remove(&i) {
            let c = self.water.cells[i].0;
            self.put(self.cell_at(i), &c);
            self.restore(&l);
        }
    }

    /// Puts a cell's water to the height it is to have now.
    fn raise(&mut self, i: usize) {
        let Some(mut l) = self.laid.remove(&i) else { return };
        (l.z, l.up) = (self.z, self.up);
        for &q in &l.ours {
            l.all[q] = l.all[q].with(l.all[q].rect(), l.z);
        }
        for &(q, z) in &l.high {
            l.all[q] = l.all[q].with(l.all[q].rect(), kept(z, l.up));
        }
        self.write(&l);
        self.laid.insert(i, l);
    }

    /// Whether what is written in the cell is off by enough to be seen.
    fn stale(&self, l: &Laid) -> bool {
        !((l.z - self.z).abs() < 0.03) || !l.high.is_empty() && (l.up - self.up).abs() >= 0.08
    }

    /// Ten times a second while the sea is `up`. False: it is to be ended
    /// (and may be begun anew).
    pub(crate) fn tick(&mut self, image: usize, at: [f32; 3], up: f32) -> bool {
        if self.failed || !self.same(image) {
            return false;
        }
        let Some(me) = cell_of(at) else { return true };
        (self.z, self.up) = (level(up), up);
        self.work(me);
        true
    }

    /// A few writes a look, the nearest cells first.
    fn work(&mut self, me: (usize, usize)) {
        let mut old: Vec<usize> = self.laid.iter().filter(|(_, l)| self.stale(l)).map(|c| *c.0).collect();
        old.sort_by_key(|i| apart(me, *i));
        for &i in old.iter().take(12) {
            self.raise(i);
        }
        let gone: Vec<usize> = self.laid.keys().copied().filter(|&i| apart(me, i) > LEAVE).take(3).collect();
        for &i in &gone {
            self.lift(i);
        }
        // He comes near the sea some of it was borrowed from: other records.
        let near = |f: &Flood, l: &Laid| (l.first..l.first + l.all.len()).any(|q| apart(me, f.owner[q] as usize) < TOO_NEAR);
        if let Some(i) = self.laid.iter().filter(|(_, l)| near(self, l)).map(|c| *c.0).min() {
            self.lay(i, me);
            return;
        }
        if gone.is_empty() {
            let next = (0..COLS * ROWS).filter(|i| apart(me, *i) <= NEAR && !self.laid.contains_key(i) && !self.fine.contains(i)).min_by_key(|i| apart(me, *i));
            if let Some(i) = next {
                self.lay(i, me);
                if self.laid.len() % 10 == 0 {
                    tracing::info!("flood: {} cells have our water, {} gave theirs", self.laid.len(), self.given.len());
                }
            }
        }
    }

    /// The sea is down (ours lies in the ground now): a few cells a look go
    /// back, for all at once held the game up for 1.2 seconds. True: done.
    pub(crate) fn ebb(&mut self, image: usize) -> bool {
        if self.failed || !self.same(image) {
            return true;
        }
        for i in self.laid.keys().copied().take(2).collect::<Vec<_>>() {
            self.lift(i);
        }
        self.laid.is_empty()
    }

    /// All as it was.
    pub(crate) fn end(mut self, image: usize) {
        if let Some(w) = self.sheltered.take() {
            w.rest(image);
        }
        if !self.same(image) {
            tracing::info!("flood: the title has new water, nothing to put back");
            return;
        }
        let laid: Vec<usize> = self.laid.keys().copied().collect();
        let n = laid.len();
        for i in laid {
            self.lift(i);
        }
        tracing::info!("flood: {n} cells put back{}", if self.failed { ", not all could be written" } else { "" });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(r: Rect, z: f32) -> Quad {
        Quad([0; SIZE]).with(r, z)
    }

    fn area(r: &[Rect]) -> i64 {
        r.iter().map(|r| i64::from(r[2] - r[0]) * i64::from(r[3] - r[1])).sum()
    }

    /// Sea everywhere but in the land's cells, one square to a cell, a shore
    /// down the middle of one column and a pool in one cell.
    fn water() -> Water {
        let (mut quads, mut cells) = (Vec::new(), Vec::new());
        for i in 0..COLS * ROWS {
            let r = cell_rect(i);
            let first = quads.len();
            match i / ROWS {
                25..=34 if i == 30 * ROWS + 20 => quads.push(quad([r[0] + 10, r[1] + 10, r[0] + 20, r[1] + 30], 4.0)),
                25..=34 => {}
                35 => quads.push(quad([r[0] + 256, r[1], r[2], r[3]], SEA)),
                _ => quads.push(quad(r, SEA)),
            }
            let mut c = [0u8; 12];
            c[..8].copy_from_slice(&Cell::heights(SEA, SEA));
            c[8..].copy_from_slice(&Cell::run(first, quads.len() - first));
            cells.push(Cell(c));
        }
        Water { manager: 0x10_0000, list: 0x20_0000, quads, cells, edges: 0, edge: Vec::new() }
    }

    #[test]
    fn only_places_as_we_know_them_lend_their_waves() {
        let place = |open: f32| {
            let mut p = [0u8; PLACE];
            p[4..8].copy_from_slice(&open.to_le_bytes());
            p[0x10] = 3;
            p
        };
        // As read in the running game.
        let all: Vec<u8> = [1.0, 0.888, 0.777, 0.666, 0.555, 0.444, 0.333, 0.222, 0.111, 0.0].into_iter().flat_map(place).collect();
        assert_eq!(sheltered(&all), Some([9, 8, 7]));
        assert_eq!(sheltered(&all[..9 * PLACE]), None);
        assert_eq!(sheltered(&[&all[..], &place(7.0)].concat()), None);
        let points = |v: [f32; 8]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        assert!(curve(&points([0.0, 0.0, 0.3, 0.1, 0.6, 0.2, 1.0, 0.4])));
        // The small waves of a bay and of the third place, as read.
        let new = between(&points([0.0, 0.045, 0.305, 0.074, 0.636, 0.119, 1.0, 0.164]), &points([0.0, 0.23, 0.292, 0.23, 0.636, 0.34, 1.0, 0.652]), RISE[1]);
        assert!(curve(&new) && (0.5..0.51).contains(&f32::from_le_bytes(new[28..].try_into().unwrap())));
        assert!(!curve(&points([0.0, 0.0, 0.3, 0.1, 0.2, 0.2, 1.0, 0.4])));
        assert!(!curve(&points([0.0, 0.0, 0.3, 90.0, 0.6, 0.2, 1.0, 0.4])));
    }

    #[test]
    fn a_square_and_a_cell_read_as_the_title_wrote_them() {
        // The sea cell read in the running game: 0.3, 0.3, one square, the first.
        let c = Cell([0x9a, 0x99, 0x99, 0x3e, 0x9a, 0x99, 0x99, 0x3e, 1, 0, 0, 0]);
        assert_eq!((c.count(), c.first()), (1, 0));
        assert_eq!(c.0[..8], Cell::heights(SEA, SEA));
        assert_eq!(c.0[8..], Cell::run(0, 1));
        let q = quad([-19_456, -17_408, -18_944, -16_896], SEA);
        assert_eq!((q.rect(), q.z(), q.square()), (cell_rect(0), SEA, true));
        assert_eq!(cell_of([-3_186.0, -6_665.0, 2.8]), Some((31, 20)));
        assert_eq!(cell_of([-30_000.0, 0.0, 0.0]), None);
    }

    #[test]
    fn the_dry_part_is_all_the_sea_does_not_cover() {
        let cell = cell_rect(35 * ROWS + 9);
        let [w, s, e, n] = cell;
        assert_eq!(dry(cell, &[]), (vec![cell], true));
        assert!(dry(cell, &[quad(cell, SEA)]).0.is_empty());
        let left = dry(cell, &[quad([w, s, w + 100, n], SEA), quad([w + 50, s + 200, e, s + 300], SEA), quad([w + 200, s + 400, w + 210, s + 410], 6.0)]).0;
        // (The pool at 6 m is no sea.)
        assert_eq!(area(&left), 512 * 512 - 100 * 512 - 412 * 100);
        for (i, a) in left.iter().enumerate() {
            assert!(left[i + 1..].iter().all(|b| a[0] >= b[2] || b[0] >= a[2] || a[1] >= b[3] || b[1] >= a[3]));
        }
        // A shore of many steps: one square over all of it.
        let steps: Vec<Quad> = (0..60).map(|i| quad([w + 8 * i, s + 8 * i, w + 8 * i + 4, s + 8 * i + 4], SEA)).collect();
        assert_eq!(dry(cell, &steps), (vec![cell], false));
    }

    #[test]
    fn only_far_water_is_borrowed_and_each_record_once() {
        let w = water();
        w.check().unwrap();
        let look = w.looks().map(Water::murky).unwrap();
        assert_eq!(look.z(), SEA);
        let me = (30, 20);
        let mut f = Flood::plan(w, look);
        f.z = level(2.0);
        f.up = 2.0;
        let mut used = std::collections::HashSet::new();
        for i in (0..COLS * ROWS).filter(|i| apart(me, *i) <= NEAR) {
            let l = f.records(i).unwrap();
            assert_eq!(l.ours.len() + l.high.len(), l.all.len());
            if i == 30 * ROWS + 20 {
                // The pool stays where it is as all water goes up by two.
                assert_eq!((l.high.clone(), l.all[0].z()), (vec![(0, 4.0)], 2.0));
            }
            assert!(l.ours.iter().all(|&q| (l.all[q].z() - SEA).abs() < 1e-5));
            let (first, lose) = f.take(l.all.len(), me).unwrap();
            assert!(lose.iter().all(|&c| apart(me, c) >= FAR));
            for q in first..first + l.all.len() {
                assert!(used.insert(q) && f.given.contains(&(f.owner[q] as usize)));
            }
        }
        assert!(f.given.len() < 80, "{}", f.given.len());
        // By the sea it is as clear as that, inland murky.
        let l = f.records(34 * ROWS + 20).unwrap();
        assert_eq!(l.all[0].0[8..12], [MURKY; 4]);
        let l = f.records(25 * ROWS + 20).unwrap();
        assert_eq!(l.all[0].0[8..12], [SHORE, MURKY, SHORE, MURKY]);
        // The shore: only its dry half.
        let l = f.records(35 * ROWS + 20).unwrap();
        assert_eq!((l.ours.len(), l.all.len()), (1, 2));
        assert_eq!(area(&[l.all[0].rect()]), 256 * 512);
        assert!(f.records(40 * ROWS + 20).is_none());
    }

    #[test]
    fn no_water_lies_over_other_water() {
        let mut w = water();
        // The shore's cell: its square of sea, a low one of three sides, and
        // a pool of many sides.
        let i = 35 * ROWS + 20;
        let r = cell_rect(i);
        let mut low = quad([r[0], r[1], r[0] + 200, r[1] + 200], SEA);
        let mut pool = quad([r[0] + 50, r[1] + 50, r[0] + 60, r[1] + 60], 5.0);
        (low.0[0x1c], pool.0[0x1c]) = (3, 8);
        let first = w.quads.len();
        w.quads.extend([quad([r[0] + 256, r[1], r[2], r[3]], SEA), low, pool]);
        w.cells[i].0[8..].copy_from_slice(&Cell::run(first, 3));
        w.edge = vec![-1; first + 3];
        (w.edge[first + 1], w.edge[first + 2]) = (6, 7);
        let look = quad([0, 0, 1, 1], 4.0);
        let mut f = Flood::plan(w, look);
        f.z = level(2.0);
        let l = f.records(i).unwrap();
        // The pool with its edges, ours, the open sea; the low one is gone.
        assert_eq!((l.all.len(), l.high.len(), l.ours.len()), (3, 1, 1));
        assert_eq!(l.edge, [7, -1, -1]);
        let flat: Vec<Rect> = l.all[1..].iter().map(Quad::rect).collect();
        assert_eq!(area(&flat), 512 * 512);
    }

    #[test]
    fn a_long_drive_leaves_no_holes_in_the_sea() {
        let w = water();
        let look = w.looks().map(Water::murky).unwrap();
        let mut f = Flood::plan(w, look);
        f.z = level(2.0);
        f.up = 2.0;
        // Up the land and back, a cell every 20 looks.
        for y in (5..60).chain((5..60).rev()) {
            for _ in 0..20 {
                f.work((30, y));
            }
            let me = (30, y);
            assert!(f.laid.keys().all(|&i| apart(me, i) <= LEAVE));
            assert!(f.given.iter().all(|&c| apart(me, c) >= TOO_NEAR), "{y}");
            assert!(f.given.len() <= f.laid.values().map(|l| l.all.len()).sum(), "{} for {}", f.given.len(), f.laid.len());
            assert_eq!(f.busy.iter().filter(|b| **b).count(), f.laid.values().map(|l| l.all.len()).sum::<usize>());
        }
        assert!(f.laid.len() >= 49);
        // The height changes: all of them within a second.
        f.z = level(0.2);
        for _ in 0..10 {
            f.work((30, 5));
        }
        assert!(f.laid.values().all(|l| l.ours.iter().all(|&q| (l.all[q].z() - level(0.2)).abs() < 0.03)));
        for i in f.laid.keys().copied().collect::<Vec<_>>() {
            f.lift(i);
        }
        assert!(f.given.is_empty() && !f.busy.contains(&true));
    }

    #[test]
    fn a_list_that_is_none_is_left_alone() {
        let mut w = water();
        w.cells[3] = Cell([0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0xff, 0x7f]);
        assert!(w.check().is_err());
        let mut w = water();
        w.quads.iter_mut().for_each(|q| *q = q.with([0, 0, 1, 1], SEA));
        assert!(w.check().is_err());
        assert!(Water::look(0).is_err());
    }

    #[test]
    fn it_rises_out_of_the_ground() {
        assert!(level(0.0) < -2.0 && level(0.5) < 0.0);
        assert!((level(1.0) - SEA).abs() < 1e-5 && level(4.0) == level(1.0));
        assert_eq!((kept(4.0, 1.5), kept(1.0, 3.0)), (2.5, SEA - 1.0));
    }
}
