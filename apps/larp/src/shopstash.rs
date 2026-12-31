//! What is left of the main home and its cash stash, taken out on 2026-12-30
//! (the owner: "i dont need that ... remove it from the whole app"; "only the
//! vanilla stash in Jason's house should be kept", which was never ours). A
//! save with money still in it gets that money in the Bank of Hialeah, once.

use std::sync::atomic::{AtomicI64, Ordering};

static LEFT: AtomicI64 = AtomicI64::new(0);

/// What a save of an older build says is in it (tag `s`).
fn amount_in(lines: &[String]) -> i64 {
    crate::modsave::tagged(lines, "s").filter(|w| w.first() == Some(&"amount")).filter_map(|w| w.get(1)?.parse::<i64>().ok()).last().unwrap_or(0).max(0)
}

pub(crate) fn restore(lines: &[String]) {
    LEFT.store(amount_in(lines), Ordering::Release);
}

/// (Until it is paid it stays in the save, as it was.)
pub(crate) fn save_lines() -> Vec<String> {
    match LEFT.load(Ordering::Acquire) {
        n if n > 0 => vec![format!("s amount {n}")],
        _ => Vec::new(),
    }
}

/// On the shop's script thread.
pub(crate) fn tick() {
    if LEFT.load(Ordering::Relaxed) <= 0 || !crate::modsave::ready() {
        return;
    }
    let left = LEFT.swap(0, Ordering::AcqRel);
    if left > 0 {
        crate::shopbank::put(left, "Cash stash");
        let text = format!("The cash stash is gone from VC Network. Your {} is in your bank.", crate::shopmoney::money(left));
        tracing::info!("stash: {text}");
        larp_hle::settings::shop::status(text);
    }
}

#[test]
fn an_old_saves_stash_is_read_and_kept_until_it_is_paid() {
    let lines = |v: &[&str]| v.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
    assert_eq!(amount_in(&lines(&["s amount 250000", "s main 01c675fb"])), 250_000);
    assert_eq!(amount_in(&lines(&["s amount 0", "s main 01c675fb"])), 0);
    assert_eq!(amount_in(&lines(&["h 504d4801", "s amount -5"])), 0);
}
