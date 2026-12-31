//! A text in Messages shows as the game's own bubble at the bottom right,
//! with the sender's name and portrait, while the phone is away.
//!
//! The game's script keeps those bubbles in a list its UI draws: the object
//! registered as 0x82ea56e5 (class 0x16978fa7, seen opened at every load,
//! shopphonepage.rs), its list at +0x28. Each entry is a wrapper (key
//! `Message_Incoming`) of a message (class 0x4c7e4923: sender, portrait)
//! with a list of its own holding the words (class 0xcc2e90b3). This makes
//! those objects with the script heap's own allocator, tells the UI as a
//! script would, and takes them off again.
//!
//! The objects, their fields and the order of the steps were worked out by
//! VISE (letilav0, MIT: core/src/game_ui.cpp `NotificationList`,
//! docs/re-deep/phone-sms-notifs-1021.md). Every address was compared with
//! the title of build 1794606036.
//!
//! The words are label hashes, so the mod's own go through the game's label
//! lookup: hashes from `FIRST_LABEL` on give our text, any other goes on.
//! Nothing here is part of a save. Whatever does not look as expected turns
//! the bubbles off until the next start; the sender is then told of by a
//! line at the bottom of the screen, as before (`missed`).

use crate::modaddr::Addr;
use crate::phonegrid::{APPENDED_NOTIFY, ARRAY_STORE, FIELD_NOTIFY, LOCK, LOCK_OBJECT, NEW, UNLOCK, notify, r32, r64, w};
use crate::shop::{call, now_ms};
use larp_hle::settings::shop::{self as menu, Screen};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, AtomicU64, AtomicUsize, Ordering};

const NEW_ARRAY: Addr = Addr(0xae_b590);
const REMOVED_NOTIFY: Addr = Addr(0x5e5_26e0);
const RESOLVE: Addr = Addr(0x154_0fd0);
const FIND_LABEL: Addr = Addr(0x375_80d0);
/// The UI's table of registered objects, and the script heap's young and old
/// parts with the table of marks (a store into the old part marks its card).
const BINDINGS: Addr = Addr(0x9e2_4948);
pub(crate) const YOUNG: Addr = Addr(0xabc_e178);
pub(crate) const OLD: Addr = Addr(0xabc_e1e8);
const CARDS: Addr = Addr(0xabc_e1f8);
const THIS_THREAD: Addr = Addr(0x446_8ff0);

/// First bytes of the functions only called.
const PROLOGUES: [(Addr, &[u8]); 8] = [
    (NEW, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x8D, 0x5C, 0x24, 0x28, 0x48, 0x89, 0xCE]),
    (NEW_ARRAY, &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x85, 0xD2, 0x89, 0xCE, 0x0F, 0x44, 0xD1, 0x4C, 0x89, 0xC1, 0xE8]),
    (ARRAY_STORE, &[0x4C, 0x8B, 0x49, 0x20, 0x48, 0x89, 0xC8, 0x45, 0x8B, 0x51, 0x6C, 0x41, 0xF6, 0xC2, 0x1C]),
    (FIELD_NOTIFY, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x89, 0xCE, 0xE8]),
    (APPENDED_NOTIFY, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x60, 0x48, 0x8D, 0x54, 0x24, 0x20, 0x48, 0xC7, 0x02]),
    (REMOVED_NOTIFY, &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x68, 0x89, 0xD6, 0x48, 0x8D, 0x54, 0x24, 0x28]),
    (RESOLVE, &[0x56, 0x48, 0x83, 0xEC, 0x30, 0x85, 0xC9, 0x0F, 0x84, 0x8D, 0x00, 0x00, 0x00, 0x89, 0xCE]),
    (LOCK, &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C]),
];
/// The label lookup's bytes from +0x16 on, past any mod's jump at its start.
const FIND_LABEL_BODY: [u8; 11] = [0x4C, 0x89, 0xCE, 0x44, 0x89, 0xC5, 0x89, 0xD3, 0x48, 0x89, 0xCF];

const PROVIDER: u32 = 0x82ea_56e5;
const PROVIDER_CLASS: u32 = 0x1697_8fa7;
const LIST_CLASS: u32 = 0x847b_8fc4;
const WRAPPER_CLASS: u32 = 0x3300_f2b0;
const MESSAGE_CLASS: u32 = 0x4c7e_4923;
const WORDS_CLASS: u32 = 0xcc2e_90b3;
/// Where the script's program keeps the classes of its own.
const PROVIDER_AT: u64 = 0x3a_0260;
const MESSAGE_AT: u64 = 0x38_5498;
const WORDS_AT: u64 = 0x36_dd88;
/// joaat of `Message_Incoming` and `BodyText`: which look the UI gives them.
const INCOMING: u32 = 0xa71d_97b9;
const BODY_TEXT: u32 = 0xee5c_c3bd;
/// The provider's list, and whether it has any (`_hasNotifications`).
const LIST: u64 = 0x28;
const HAS_ANY: u64 = 0x22;
const MOST_ROWS: u32 = 64;

/// The label lookup is hooked this long after the scripts began: other mods
/// find it by its first bytes when they start.
const AFTER: u64 = 20_000;
/// How long a bubble stays.
const STAYS: u64 = 7_000;
/// Not shown by then (no script thread of the UI's came by): given up.
const WAITS: u64 = 10_000;
/// Of ours at once; the others wait their turn.
const AT_ONCE: usize = 3;
const QUEUE: usize = 8;
/// Bubbles in a row that could not be made: off after them.
const FAILS: u8 = 3;

struct Bubble {
    name: &'static str,
    words: String,
    portrait: u64,
    asked: u64,
    uid: u32,
    /// The sender's label, 0 until it is made.
    header: u32,
    /// Since when it shows.
    shown: Option<u64>,
    /// How long; and whether it comes with the sound of a text.
    stays: u64,
    chimes: bool,
}

static BUBBLES: Mutex<VecDeque<Bubble>> = Mutex::new(VecDeque::new());
/// When there is next something to do (`u64::MAX`: nothing).
static NEXT: AtomicU64 = AtomicU64::new(u64::MAX);
static WORKING: AtomicBool = AtomicBool::new(false);
/// 0 not looked at yet, 1 on, 2 off.
static STATE: AtomicU8 = AtomicU8::new(0);
static FAILED: AtomicU8 = AtomicU8::new(0);

fn off(why: &str) {
    if STATE.swap(2, Ordering::AcqRel) != 2 {
        tracing::warn!("text bubbles: off: {why}");
    }
}

/// `name` texted `words`: a bubble for it, soon. False when there is none
/// (he has the phone out, or the bubbles are off).
pub(crate) fn text(name: &'static str, portrait: u64, words: &str) -> bool {
    ask(name, portrait, words, STAYS, true)
}

/// An alert that brings its own sound, shown for `stays` ms.
pub(crate) fn alert(name: &'static str, portrait: u64, words: &str, stays: u64) -> bool {
    ask(name, portrait, words, stays, false)
}

/// The bubbles of `name` go at once.
pub(crate) fn end(name: &str) {
    let mut all = BUBBLES.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|b| b.name != name || b.shown.is_some());
    for b in all.iter_mut().filter(|b| b.name == name) {
        b.stays = 0;
        NEXT.store(0, Ordering::Release);
    }
}

fn ask(name: &'static str, portrait: u64, words: &str, stays: u64, chimes: bool) -> bool {
    if STATE.load(Ordering::Acquire) != 1 || menu::screen() != Screen::Away {
        return false;
    }
    let words = printable(&larp_i18n::tr(words));
    if words.is_empty() {
        return false;
    }
    static UID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x5643_0000);
    let mut all = BUBBLES.lock().unwrap_or_else(|e| e.into_inner());
    if all.len() >= QUEUE {
        return false;
    }
    let uid = UID.fetch_add(1, Ordering::Relaxed);
    all.push_back(Bubble { name, words, portrait, asked: now_ms(), uid, header: 0, shown: None, stays, chimes });
    NEXT.store(0, Ordering::Release);
    true
}

/// As the game's text takes it: '~' starts its markup, no control characters,
/// at most 250 bytes.
fn printable(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().filter(|c| !c.is_control()) {
        let c = if c == '~' { '-' } else { c };
        if out.len() + c.len_utf8() > 250 {
            break;
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------------
// The mod's own labels.

/// "VC" and the number of the label.
const FIRST_LABEL: u32 = 0x5643_4c00;
const LABELS: usize = 1024;
/// The table a found label is in: any (VISE `text_any_table`).
const ANY_TABLE: u64 = 0xffff_fffe_a5b6_7fd4;

/// What the lookup gives for a label: the game calls the second function of
/// the table, which puts the text's place in the record at +0x18 (the
/// title's own, 0x3756770, does the same).
#[repr(C)]
struct Label {
    table: *const [usize; 6],
    text: *const u8,
}


extern "win64" fn label_text(label: *const Label, _: i32, record: *mut u8) -> bool {
    if label.is_null() || record.is_null() {
        return false;
    }
    // SAFETY: a label of ours (never freed) and the caller's record, written
    // where the title's own function writes it.
    unsafe {
        std::ptr::write_unaligned(record.cast::<[u64; 2]>(), [0; 2]);
        std::ptr::write_unaligned(record.add(0x10).cast::<u16>(), 0);
        std::ptr::write_unaligned(record.add(0x18).cast::<*const u8>(), (*label).text);
    }
    true
}

extern "win64" fn label_other(_: *const Label, _: i32, _: *mut u8) -> bool {
    false
}

static MADE: [AtomicPtr<Label>; LABELS] = [const { AtomicPtr::new(std::ptr::null_mut()) }; LABELS];
static FIND_ORIGINAL: AtomicUsize = AtomicUsize::new(0);

fn ours(hash: u32) -> Option<*mut Label> {
    let label = MADE.get(hash.wrapping_sub(FIRST_LABEL) as usize)?.load(Ordering::Acquire);
    (!label.is_null()).then_some(label)
}

/// The title's label lookup, on any thread and very often: one comparison
/// for a label that is not ours.
extern "win64" fn find_label(table: *mut u64, hash: u32, exact: u8, found_in: *mut u64) -> usize {
    if let Some(label) = ours(hash) {
        for to in [table, found_in] {
            if !to.is_null() {
                // SAFETY: the caller's cells, which the lookup writes.
                unsafe { std::ptr::write_unaligned(to, ANY_TABLE) };
            }
        }
        return label as usize;
    }
    // SAFETY: the function as it was (the detour's trampoline).
    unsafe {
        let f: extern "win64" fn(*mut u64, u32, u8, *mut u64) -> usize = std::mem::transmute(FIND_ORIGINAL.load(Ordering::Acquire));
        f(table, hash, exact, found_in)
    }
}

/// A label of ours that says `text`; none while the labels are not in.
///
/// # Safety
/// On a script thread, inside a native call.
pub(crate) unsafe fn own_label(image: usize, text: &str) -> Option<u32> {
    // SAFETY: by contract; on only after the build was checked (`start`).
    if STATE.load(Ordering::Acquire) == 1 { unsafe { label(image, text) } } else { None }
}

/// The label that says `text`: each text gets one, for good (the UI may
/// still hold the old ones). None when all are used.
///
/// # Safety
/// On a script thread, inside a native call.
unsafe fn label(image: usize, text: &str) -> Option<u32> {
    static TEXTS: Mutex<Vec<Option<String>>> = Mutex::new(Vec::new());
    let mut texts = TEXTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = texts.iter().position(|t| t.as_deref() == Some(text)) {
        return Some(FIRST_LABEL + i as u32);
    }
    while texts.len() < LABELS {
        let i = texts.len();
        let hash = FIRST_LABEL + i as u32;
        // (One the game has a text under stays the game's.)
        // SAFETY: by contract; the build was checked (`start`).
        if unsafe { crate::shopnames::text_of(image, hash) }.is_some() {
            texts.push(None);
            continue;
        }
        let other = label_other as *const () as usize;
        let table = Box::leak(Box::new([other, label_text as *const () as usize, other, other, other, other]));
        let bytes = Vec::leak(text.bytes().chain([0]).collect());
        let made = Box::leak(Box::new(Label { table, text: bytes.as_ptr() }));
        texts.push(Some(text.to_owned()));
        MADE[i].store(made, Ordering::Release);
        return Some(hash);
    }
    None
}

// ---------------------------------------------------------------------------
// The script's list.

/// The class of a script object (its header's top byte is the collector's).
fn class_of(object: u64) -> Option<u64> {
    r64(object).map(|h| h & 0x00ff_ffff_ffff_ffff).filter(|&c| c != 0)
}

/// Whether `class` is the class `id` with `size` bytes of fields.
fn is_class(class: u64, id: u32, size: u16) -> bool {
    r32(class + 0x18) == Some(id) && r32(class + 0x70).is_some_and(|s| s as u16 == size) && r32(class + 0x6c).is_some_and(|f| f & 0x405c == 0)
}

/// The place of `name` in the UI's table: its group's first and the mark to
/// look for (the table's own mixing).
fn mix(name: u32) -> (u32, u8) {
    let mut h = name;
    h = (h ^ h >> 16).wrapping_mul(0x85eb_ca6b);
    h = (h ^ h >> 13).wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h >> 7, (h & 0x7f) as u8)
}

/// The provider's registration: the UI's handle and the script thread it
/// belongs to. To be called with the UI's lock held.
fn registration(table: u64) -> Option<(u32, u32)> {
    let groups = r32(table).filter(|&g| g.is_power_of_two() && g <= 4096)?;
    let storage = r64(table + 8).filter(|&s| s != 0)?;
    let (first, mark) = mix(PROVIDER);
    for probe in 0..groups {
        let group = storage + u64::from(first.wrapping_add(probe) & (groups - 1)) * 0x190;
        let marks: [u8; 16] = crate::phonegrid::read(group)?;
        for (slot, _) in marks.iter().enumerate().filter(|m| *m.1 == mark) {
            let entry = group + 0x10 + slot as u64 * 0x18;
            if r32(entry) != Some(PROVIDER) {
                continue;
            }
            let binding = r64(entry + 8).filter(|&b| b != 0)?;
            let (handle, owner, class) = (r32(binding + 0x4c0)?, r32(binding + 0x4c4)?, r32(binding + 0x4c8)?);
            return (handle & 0x8000_000f == 0x8000_0002 && class == PROVIDER_CLASS).then_some((handle, owner));
        }
        if marks.contains(&0x80) {
            return None;
        }
    }
    None
}

/// Calls `f` with the UI's lock held.
///
/// # Safety
/// On a script thread; `image` checked (`start`).
unsafe fn locked<R>(image: usize, f: impl FnOnce() -> R) -> R {
    // SAFETY: by contract; phonegrid.rs `notify` takes it the same way.
    unsafe {
        let lock: extern "win64" fn(usize) = std::mem::transmute(image + LOCK);
        let unlock: extern "win64" fn(usize) = std::mem::transmute(image + UNLOCK);
        lock(image + LOCK_OBJECT);
        let r = f();
        unlock(image + LOCK_OBJECT);
        r
    }
}

enum Found {
    /// Not registered: no world, so nothing of ours shows.
    Gone,
    /// It belongs to another script thread.
    Elsewhere,
    Here,
}

/// # Safety
/// As `locked`, inside a native call.
unsafe fn whose(image: usize) -> Found {
    // SAFETY: by contract; a native with no argument.
    unsafe {
        let thread = call(image + THIS_THREAD, &[])[0] as u32;
        match locked(image, || registration((image + BINDINGS) as u64)) {
            None => Found::Gone,
            Some((_, owner)) if owner != thread || thread == 0 => Found::Elsewhere,
            Some(_) => Found::Here,
        }
    }
}

/// The list as it is now. Read again after everything that may allocate: the
/// collector moves objects, only classes stay.
#[derive(Clone, Copy)]
struct Rows {
    provider: u64,
    program: u64,
    list_class: u64,
    wrapper_class: u64,
    list: u64,
    storage: u64,
    count: u32,
    changes: u32,
    room: u32,
}

/// # Safety
/// As `whose`, on the provider's thread.
unsafe fn rows(image: usize) -> Option<Rows> {
    // SAFETY: by contract; RESOLVE takes a handle and gives its object now.
    let provider = unsafe {
        locked(image, || {
            let (handle, _) = registration((image + BINDINGS) as u64)?;
            let resolve: extern "win64" fn(u32) -> u64 = std::mem::transmute(image + RESOLVE);
            Some(resolve(handle)).filter(|&o| o != 0)
        })
    }?;
    let class = class_of(provider)?;
    let program = r64(class + 0x50)?;
    if !is_class(class, PROVIDER_CLASS, 0x28) || program.checked_add(PROVIDER_AT) != Some(class) {
        return None;
    }
    let list = r64(provider + LIST).filter(|&l| l != 0)?;
    let list_class = class_of(list)?;
    let storage = r64(list + 8).filter(|&s| s != 0)?;
    let (count, changes, length, room) = (r32(list + 0x10)?, r32(list + 0x14)?, r32(storage + 8)?, r32(storage + 0xc)?);
    let wrapper_class = r64(storage + 0x20)?;
    let fits = count <= length && length <= room && room <= MOST_ROWS;
    (fits && is_class(list_class, LIST_CLASS, 0x18) && is_class(wrapper_class, WRAPPER_CLASS, 0x10)).then_some(Rows { provider, program, list_class, wrapper_class, list, storage, count, changes, room })
}

impl Rows {
    fn wrapper(&self, i: u32) -> Option<u64> {
        r64(self.storage + 0x28 + u64::from(i) * 8).filter(|&p| p != 0 && class_of(p) == Some(self.wrapper_class))
    }

    /// The message in row `i`, if it is one of a text.
    fn message(&self, i: u32) -> Option<u64> {
        let outer = self.wrapper(i)?;
        if r32(outer + 0x10) != Some(INCOMING) {
            return None;
        }
        r64(outer + 8).filter(|&m| m != 0 && class_of(m) == Some(self.program + MESSAGE_AT))
    }

    /// The list of words in row `i`'s message.
    fn words(&self, i: u32) -> Option<u64> {
        r64(self.message(i)? + 0x28).filter(|&l| l != 0 && class_of(l) == Some(self.list_class))
    }

    /// Row `i` that is the bubble `b`.
    fn find(&self, b: &Bubble) -> Option<u32> {
        (0..self.count).find(|&i| self.message(i).is_some_and(|m| r32(m + 8) == Some(b.uid) && r32(m + 0x14) == Some(b.header)))
    }
}

/// The game's functions for script objects.
struct Heap {
    image: usize,
}

/// Whether a store at `field` of the reference `value` marks a card, and
/// which: an old object that points to a young one.
fn card(young: u64, old: u64, field: u64, value: u64) -> Option<u64> {
    let is_young = value.checked_sub(young).is_some_and(|d| d < 0x20_0000);
    field.checked_sub(old).filter(|&d| is_young && d < 0x100_0000).map(|d| d >> 9)
}

impl Heap {
    /// # Safety
    /// On the provider's script thread, inside a native call.
    unsafe fn object(&self, class: u64) -> Option<u64> {
        let mut made = 0u64;
        // SAFETY: by contract (phonegrid.rs `append` makes its items so).
        unsafe {
            let new: extern "win64" fn(*mut u64, u64) = std::mem::transmute(self.image + NEW);
            new(&mut made, class);
        }
        (made != 0).then_some(made)
    }

    /// # Safety
    /// As `object`.
    unsafe fn array(&self, length: u32, room: u32, class: u64) -> Option<u64> {
        // SAFETY: by contract.
        let made = unsafe {
            let new: extern "win64" fn(u32, u32, u64) -> u64 = std::mem::transmute(self.image + NEW_ARRAY);
            new(length, room, class)
        };
        (made != 0).then_some(made)
    }

    /// # Safety
    /// As `object`; `array` a live array with room for `i`.
    unsafe fn put(&self, array: u64, i: u32, value: u64) {
        // SAFETY: by contract.
        unsafe {
            let store: extern "win64" fn(u64, u32, u64) = std::mem::transmute(self.image + ARRAY_STORE);
            store(array, i, value);
        }
    }

    /// Sets the reference at `field` as the scripts do.
    ///
    /// # Safety
    /// As `object`; `field` a reference field of a live object.
    unsafe fn refer(&self, field: u64, value: u64) -> Option<()> {
        let at = |a: Addr| r64((self.image + a) as u64).filter(|&v| v != 0);
        let (young, old, cards) = (at(YOUNG)?, at(OLD)?, at(CARDS)?);
        // SAFETY: by contract; the mark as the title's own store sets it.
        unsafe {
            w(field, value);
            if let Some(n) = card(young, old, field, value) {
                w(cards + n, 1u8);
            }
        }
        Some(())
    }

    /// Room for one more row.
    ///
    /// # Safety
    /// As `object`.
    unsafe fn grown(&self, r: Rows) -> Option<Rows> {
        if r.count < r.room {
            return Some(r);
        }
        let room = (r.room * 2).max(8);
        if room > MOST_ROWS {
            return None;
        }
        // SAFETY: by contract; the list is read again after the allocation.
        unsafe {
            let array = self.array(r.count, room, r.wrapper_class)?;
            let now = rows(self.image).filter(|n| n.count == r.count && n.wrapper_class == r.wrapper_class)?;
            if r32(array + 8) != Some(r.count) || r32(array + 0xc) != Some(room) {
                return None;
            }
            for i in 0..now.count {
                self.put(array, i, r64(now.storage + 0x28 + u64::from(i) * 8)?);
            }
            self.refer(now.list + 8, array)?;
            rows(self.image)
        }
    }

    /// Makes row `r.count` with the bubble's sender and words. The new
    /// objects hang in the row from the start (so the collector keeps them),
    /// but the list does not count it yet.
    ///
    /// # Safety
    /// As `object`; the list has room.
    unsafe fn build(&self, r: Rows, b: &Bubble, words: u32) -> Option<()> {
        let (i, wrap, message, text) = (r.count, r.wrapper_class, r.program + MESSAGE_AT, r.program + WORDS_AT);
        if !is_class(message, MESSAGE_CLASS, 0x68) || !is_class(text, WORDS_CLASS, 0x58) {
            return None;
        }
        // SAFETY: by contract; after each allocation the list is read again
        // and has to be the same one with the same rows.
        unsafe {
            let fresh = || rows(self.image).filter(|n| n.count == i && i < n.room && n.wrapper_class == wrap);
            let outer = self.object(wrap)?;
            let n = fresh()?;
            self.put(n.storage, i, outer);
            w(n.storage + 8, i + 1);

            let made = self.object(message)?;
            let outer = fresh()?.wrapper(i)?;
            w(outer + 0x10, u64::from(INCOMING));
            self.refer(outer + 8, made)?;

            let made = self.object(r.list_class)?;
            self.refer(fresh()?.message(i)? + 0x28, made)?;

            let made = self.array(1, 1, wrap)?;
            self.refer(fresh()?.words(i)? + 8, made)?;

            let made = self.object(wrap)?;
            let array = r64(fresh()?.words(i)? + 8).filter(|&a| a != 0)?;
            self.put(array, 0, made);

            let made = self.object(text)?;
            let n = fresh()?;
            let list = n.words(i)?;
            let array = r64(list + 8).filter(|&a| a != 0)?;
            let inner = r64(array + 0x28).filter(|&p| p != 0 && class_of(p) == Some(wrap))?;
            w(inner + 0x10, u64::from(BODY_TEXT));
            self.refer(inner + 8, made)?;

            w(made + 8, b.uid);
            w(made + 0x14, words);
            // (Shown whole, not the one-line form.)
            w(made + 0x5c, 1u8);
            w(list + 0x10, 1u32);
            w(list + 0x14, 1u32);
            let row = n.message(i)?;
            w(row + 8, b.uid);
            w(row + 0x14, b.header);
            // The unread dot, no app picture, the portrait, shown whole.
            w(row + 0x20, 1u8);
            w(row + 0x30, 0u64);
            w(row + 0x38, b.portrait);
            w(row + 0x48, 1u8);
            w(row + 0x50, 0u64);
            w(row + 0x68, 0u32);
        }
        Some(())
    }

    /// # Safety
    /// As `object`.
    unsafe fn show(&self, b: &Bubble, words: u32) -> Option<()> {
        // SAFETY: by contract.
        unsafe {
            let r = self.grown(rows(self.image)?)?;
            if self.build(r, b, words).is_none() {
                // The half-made row comes off again.
                if let Some(n) = rows(self.image).filter(|n| n.count == r.count && n.count < n.room) {
                    self.put(n.storage, n.count, 0);
                    w(n.storage + 8, n.count);
                }
                return None;
            }
            let n = rows(self.image).filter(|n| n.count == r.count)?;
            w(n.list + 0x10, n.count + 1);
            w(n.list + 0x14, n.changes.wrapping_add(1));
            w(n.provider + HAS_ANY, 1u8);
            notify(self.image, APPENDED_NOTIFY, n.provider + LIST);
            notify(self.image, FIELD_NOTIFY, n.provider + HAS_ANY);
        }
        Some(())
    }

    /// Takes the bubble off, if the game has not done so itself.
    ///
    /// # Safety
    /// As `object`.
    unsafe fn hide(&self, b: &Bubble) -> Option<()> {
        // SAFETY: by contract; nothing here allocates.
        unsafe {
            let r = rows(self.image)?;
            let Some(i) = r.find(b) else { return Some(()) };
            let last = r.count - 1;
            for k in i..last {
                self.put(r.storage, k, r64(r.storage + 0x28 + u64::from(k + 1) * 8)?);
            }
            self.put(r.storage, last, 0);
            w(r.storage + 8, last);
            w(r.list + 0x10, last);
            w(r.list + 0x14, r.changes.wrapping_add(1));
            locked(self.image, || {
                let removed: extern "win64" fn(u64, u32) = std::mem::transmute(self.image + REMOVED_NOTIFY);
                removed(r.provider + LIST, i);
            });
            w(r.provider + HAS_ANY, u8::from(last != 0));
            notify(self.image, FIELD_NOTIFY, r.provider + HAS_ANY);
        }
        Some(())
    }
}

/// Looks at the title once, with the scripts running (so after the other
/// mods have looked for the functions they use), and puts the labels in.
fn start(image: usize) {
    if STATE.load(Ordering::Acquire) != 0 {
        return;
    }
    // (PengVIn places detours only before the title starts. VISE has bubbles
    // and labels of its own at the same places.)
    if cfg!(target_os = "linux") {
        return off("not on this system");
    }
    if crate::shopphonepage::share_with_vise() {
        return off("VISE is there");
    }
    if [NEW, NEW_ARRAY, ARRAY_STORE, FIELD_NOTIFY, APPENDED_NOTIFY, REMOVED_NOTIFY, RESOLVE, FIND_LABEL, BINDINGS, YOUNG, OLD, CARDS, THIS_THREAD, LOCK, UNLOCK, LOCK_OBJECT].iter().any(|&a| image + a < 0x1_0000) {
        return off("another build of the game");
    }
    if let Err(e) = crate::shopnames::build_check(image) {
        return off(&e);
    }
    if let Some((rva, found)) = PROLOGUES.iter().find_map(|(rva, bytes)| Some((rva, crate::shopnames::callable(image + *rva, bytes).err()?))) {
        return off(&format!("title+{rva:#x} is not as expected ({found})"));
    }
    let at = image + FIND_LABEL;
    if crate::phonegrid::read::<11>(at as u64 + 0x16) != Some(FIND_LABEL_BODY) {
        return off("the label lookup is not as expected");
    }
    // SAFETY: a function of this image (checked above); the hook has its
    // shape and calls it.
    match unsafe { larp_loader::detour_found(at, at + 0x30, find_label as *const () as usize, &FIND_ORIGINAL) } {
        Ok(()) => {
            STATE.store(1, Ordering::Release);
            tracing::info!("text bubbles: on (texts show as the game's own bubbles while the phone is away)");
        }
        Err(e) => off(&format!("the label lookup not hooked: {e}")),
    }
}

/// On the shop's hook (one call looks at the title).
///
/// # Safety
/// On a script thread, inside a native call.
pub(crate) unsafe fn tick(image: usize) {
    static BEGAN: AtomicU64 = AtomicU64::new(0);
    let now = now_ms().max(1);
    let began = BEGAN.compare_exchange(0, now, Ordering::AcqRel, Ordering::Acquire).err().unwrap_or(now);
    if now >= began + AFTER {
        start(image);
    }
    // SAFETY: by contract.
    unsafe { pump(image) };
}

/// Shows and takes off what is due, if this is the UI's script thread. Also
/// called at each of the scripts' UI event reads (shop.rs): the provider's
/// thread may call nothing else the mod watches.
///
/// # Safety
/// On a script thread, inside a native call.
pub(crate) unsafe fn pump(image: usize) {
    let next = NEXT.load(Ordering::Acquire);
    if next == u64::MAX {
        return;
    }
    let (now, away) = (now_ms(), menu::screen() == Screen::Away);
    if away && now < next || WORKING.swap(true, Ordering::AcqRel) {
        return;
    }
    // SAFETY: by contract; one thread at a time, and not from inside itself.
    unsafe { work(image, now, away) };
    WORKING.store(false, Ordering::Release);
}

/// # Safety
/// As `pump`.
unsafe fn work(image: usize, now: u64, away: bool) {
    // SAFETY: by contract.
    let found = unsafe { whose(image) };
    // (Not kept locked over the game's functions.)
    let mut all = std::mem::take(&mut *BUBBLES.lock().unwrap_or_else(|e| e.into_inner()));
    let heap = Heap { image };
    let mut showing = all.iter().filter(|b| b.shown.is_some()).count();
    all.retain_mut(|b| match b.shown {
        Some(_) if matches!(found, Found::Gone) => false,
        Some(at) => {
            let over = !away || now >= at + b.stays;
            // SAFETY: by contract, on the provider's thread.
            if over && matches!(found, Found::Here) && unsafe { heap.hide(b) }.is_some() {
                showing -= 1;
                return false;
            }
            // (Kept until it is off or the world goes: with the game's scripts
            // standing for longer than that, as when he leaves its window, one
            // was forgotten and stayed on the screen, 2026-12-30. Only one that
            // its own script can't take off is given up.)
            !matches!(found, Found::Here) || now < at + b.stays + WAITS
        }
        // (He took the phone out: Messages has it.)
        None if !away => false,
        None if matches!(found, Found::Here) && showing < AT_ONCE => {
            // SAFETY: as above.
            let shown = unsafe {
                b.header = label(image, b.name).unwrap_or(0);
                label(image, &b.words).filter(|_| b.header != 0).and_then(|words| heap.show(b, words))
            };
            if shown.is_some() {
                showing += 1;
                b.shown = Some(now);
                FAILED.store(0, Ordering::Relaxed);
                if b.chimes {
                    crate::shopsound::chime();
                }
                tracing::info!("text bubbles: {} texted", b.name);
                return true;
            }
            miss(b);
            if FAILED.fetch_add(1, Ordering::Relaxed) + 1 >= FAILS {
                off("the game's list of bubbles is not as expected");
            }
            false
        }
        None if showing < AT_ONCE && now >= b.asked + WAITS => {
            miss(b);
            false
        }
        None => {
            // (Its time to wait starts when it is its turn.)
            if showing >= AT_ONCE {
                b.asked = now;
            }
            true
        }
    });
    let mut kept = BUBBLES.lock().unwrap_or_else(|e| e.into_inner());
    // (What came meanwhile goes behind.)
    all.extend(kept.drain(..));
    *kept = all;
    NEXT.store(due(&kept), Ordering::Release);
}

fn miss(b: &Bubble) {
    tracing::warn!("text bubbles: no bubble for {}", b.name);
    if !b.chimes {
        return menu::status(b.words.as_str());
    }
    let app = if b.name == crate::shoprooms::alley::BUYER { "Silk Alley" } else { "Messages" };
    menu::status(format!("{} texted you. Open {app} in VC Network.", b.name));
}

/// When there is next something to do.
fn due(all: &VecDeque<Bubble>) -> u64 {
    let showing = all.iter().filter(|b| b.shown.is_some()).count();
    all.iter()
        .filter_map(|b| match b.shown {
            Some(at) => Some(at + b.stays),
            None => (showing < AT_ONCE).then_some(0),
        })
        .min()
        .unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (The names of UI kinds keep their capitals.)
    const fn joaat(name: &[u8]) -> u32 {
        let (mut h, mut i) = (0u32, 0);
        while i < name.len() {
            h = h.wrapping_add(name[i] as u32);
            h = h.wrapping_add(h << 10);
            h ^= h >> 6;
            i += 1;
        }
        h = h.wrapping_add(h << 3);
        h ^= h >> 11;
        h.wrapping_add(h << 15)
    }

    fn bubble(shown: Option<u64>) -> Bubble {
        Bubble { name: "Cal", words: "yo".into(), portrait: 0, asked: 0, uid: 1, header: 2, shown, stays: STAYS, chimes: true }
    }

    #[test]
    fn the_looks_are_the_games_names() {
        assert_eq!((INCOMING, BODY_TEXT), (joaat(b"Message_Incoming"), joaat(b"BodyText")));
    }

    #[test]
    fn texts_fit_the_games_text() {
        assert_eq!(printable("~r~hi\n"), "-r-hi");
        let long = printable(&"\u{e9}".repeat(200));
        assert_eq!(long.len(), 250);
    }

    #[test]
    fn a_label_gives_its_text_and_others_go_on() {
        extern "win64" fn original(_: *mut u64, hash: u32, _: u8, _: *mut u64) -> usize {
            hash as usize
        }
        FIND_ORIGINAL.store(original as *const () as usize, Ordering::Release);
        let other = label_other as *const () as usize;
        let table: &'static _ = Box::leak(Box::new([other, label_text as *const () as usize, other, other, other, other]));
        MADE[7].store(Box::leak(Box::new(Label { table, text: c"hello".as_ptr().cast() })), Ordering::Release);
        let (mut a, mut b) = (0u64, 0u64);
        assert_eq!(find_label(&mut a, FIRST_LABEL - 1, 0, &mut b), FIRST_LABEL as usize - 1);
        assert_eq!(find_label(&mut a, FIRST_LABEL + LABELS as u32, 0, &mut b), FIRST_LABEL as usize + LABELS);
        assert_eq!((a, b), (0, 0));
        let found = find_label(&mut a, FIRST_LABEL + 7, 0, &mut b) as *const Label;
        assert_eq!((a, b), (ANY_TABLE, ANY_TABLE));
        let mut record = [0xffu8; 0x20];
        // SAFETY: the label made above, asked as the game asks it.
        let text = unsafe {
            let get: extern "win64" fn(*const Label, i32, *mut u8) -> bool = std::mem::transmute((*(*found).table)[1]);
            assert!(get(found, 0, record.as_mut_ptr()));
            std::ffi::CStr::from_ptr(u64::from_le_bytes(record[0x18..].try_into().unwrap()) as *const _)
        };
        assert_eq!(text.to_str(), Ok("hello"));
        assert_eq!(record[..0x12], [0; 0x12]);
    }

    #[test]
    fn only_an_old_object_that_points_to_a_young_one_marks_its_card() {
        let (young, old) = (0x1000_0000, 0x4000_0000);
        assert_eq!(card(young, old, old + 0x400, young + 8), Some(2));
        assert_eq!(card(young, old, old + 0x400, young + 0x20_0000), None);
        assert_eq!(card(young, old, old + 0x100_0000, young), None);
        assert_eq!(card(young, old, young + 8, young), None);
    }

    #[test]
    fn the_registration_is_found_as_the_game_finds_it() {
        let mut binding = vec![0u8; 0x4d8];
        binding[0x4c0..0x4cc].copy_from_slice(&[0xb000_06f2u32, 7, PROVIDER_CLASS].map(u32::to_le_bytes).concat());
        let (first, mark) = mix(PROVIDER);
        let mut groups = vec![0x80u8; 0x190 * 2];
        let at = (first & 1) as usize * 0x190;
        groups[at + 3] = mark;
        let entry = at + 0x10 + 3 * 0x18;
        groups[entry..entry + 4].copy_from_slice(&PROVIDER.to_le_bytes());
        groups[entry + 8..entry + 16].copy_from_slice(&(binding.as_ptr() as u64).to_le_bytes());
        let table = [2u64, groups.as_ptr() as u64];
        assert_eq!(registration(table.as_ptr() as u64), Some((0xb000_06f2, 7)));
        groups[at + 3] = 0x80;
        assert_eq!(registration(table.as_ptr() as u64), None);
    }

    #[test]
    fn work_is_due_for_new_ones_and_at_their_end() {
        assert_eq!(due(&VecDeque::new()), u64::MAX);
        assert_eq!(due(&VecDeque::from([bubble(Some(100)), bubble(Some(50))])), 50 + STAYS);
        assert_eq!(due(&VecDeque::from([bubble(Some(100)), bubble(None)])), 0);
        // Three show: the fourth waits for the first to go.
        assert_eq!(due(&VecDeque::from([bubble(Some(1)), bubble(Some(2)), bubble(Some(3)), bubble(None)])), 1 + STAYS);
    }
}
