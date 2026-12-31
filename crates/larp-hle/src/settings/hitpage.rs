//! The Assassination Market's page: the list of targets with their pictures,
//! and one of them up close, to take or to call off.

use super::{App, BACK, CONFIRM, DOWN, LEFT, Page, RIGHT, UP, money, moved, shop, tr, tr_args};
use larp_gpu::phonescreen::{HitFile, HitLine, HitStep, Hits};
use shop::hitlist::{self, LEVELS, Press, Target, View};

/// (A name: it stays as it is in every language, as Silk Alley does.)
pub(super) const NAME: &str = "Assassination Market";

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    at: usize,
    /// The one looked at.
    who: Option<u32>,
    act: usize,
}

pub(super) fn open(a: &mut App) {
    // (The job he is on first.)
    let at = hitlist::view().targets.iter().position(|t| t.taken).unwrap_or(0);
    a.hits = Browser { open: true, at, ..Browser::default() };
}

/// At this one's file.
pub(super) fn open_at(a: &mut App, id: u32) {
    open(a);
    a.hits.at = hitlist::view().targets.iter().position(|t| t.id == id).unwrap_or(0);
    a.hits.who = Some(id);
}

/// "Tier 3, 2 bodyguards".
fn risk(t: &Target) -> String {
    let what = match (t.level, t.guards) {
        (0, _) => tr("unarmed"),
        (_, 0) => tr("armed"),
        (_, n) => tr_args("{0} bodyguards", &[&n.to_string()]),
    };
    tr_args("{0}, {1}", &[&tr(LEVELS[t.level]), &what])
}

/// "2 guards", for a narrow place.
fn guard(t: &Target) -> String {
    match (t.level, t.guards) {
        (0, _) => tr("Unarmed"),
        (_, 0) => tr("Armed"),
        (_, n) => tr_args("{0} guards", &[&n.to_string()]),
    }
}

/// Under the title: what he works towards.
fn note(v: &View) -> String {
    if v.targets.iter().any(|t| t.taken) {
        return tr("Your target is on your map");
    }
    match (v.more, v.wait) {
        (Some((1, l)), _) => tr_args("1 more {0} job unlocks {1}", &[&tr(LEVELS[l]), &tr(LEVELS[l + 1])]),
        (Some((n, l)), _) => tr_args("{0} more {1} jobs unlock {2}", &[&n.to_string(), &tr(LEVELS[l]), &tr(LEVELS[l + 1])]),
        (None, Some(h)) => tr_args("Next {0} job in {1} in-game hours", &[&tr(LEVELS[3]), &h.to_string()]),
        _ => tr("Pick a target"),
    }
}

/// The boxes at the top: what is behind him, where he is, what is locked.
fn tiers(v: &View) -> Vec<(String, HitStep)> {
    let (left, open) = v.more.unwrap_or((0, 3));
    LEVELS.iter().enumerate().map(|(i, name)| {
        let step = match v.more {
            _ if i < open => HitStep::Done(tr("Done")),
            _ if i > open => HitStep::Locked,
            Some(_) => HitStep::On(3u32.saturating_sub(left)),
            None => HitStep::Last(v.wait.map_or_else(|| tr("Open"), |h| tr_args("{0} h", &[&h.to_string()]))),
        };
        (tr(name), step)
    }).collect()
}

/// What can be done with `t`; None: only go back.
fn acts(v: &View, t: &Target) -> Vec<(&'static str, Option<Press>)> {
    if t.taken {
        vec![("Call it off", Some(Press::Drop(t.id))), ("Back to the list", None)]
    } else if v.targets.iter().any(|x| x.taken) {
        vec![("Finish your other job first", None)]
    } else {
        vec![("Take the job", Some(Press::Take(t.id))), ("Back to the list", None)]
    }
}

impl Browser {
    fn input(&mut self, v: &View, act: u32) -> Option<Press> {
        if let Some(id) = self.who {
            let Some(t) = v.targets.iter().find(|t| t.id == id) else {
                (self.who, self.act) = (None, 0);
                return None;
            };
            let all = acts(v, t);
            self.act = self.act.min(all.len() - 1);
            if act & BACK != 0 {
                (self.who, self.act) = (None, 0);
            } else if act & (UP | DOWN) != 0 {
                self.act = moved(self.act, all.len(), act & (UP | DOWN));
            } else if act & CONFIRM != 0 {
                let press = all[self.act].1;
                // (Taken: its page stays, and says where.)
                if !matches!(press, Some(Press::Take(_))) {
                    self.who = None;
                }
                // Never on "Call it off" by a second press.
                self.act = usize::from(self.who.is_some());
                return press;
            }
            return None;
        }
        let n = v.targets.len();
        self.at = self.at.min(n.saturating_sub(1));
        if act & BACK != 0 {
            self.open = false;
        } else if act & (UP | DOWN | LEFT | RIGHT) != 0 {
            // (They are side by side.)
            self.at = moved(self.at, n, if act & (UP | LEFT) != 0 { UP } else { DOWN });
        } else if act & CONFIRM != 0 && let Some(t) = v.targets.get(self.at) {
            (self.who, self.act) = (Some(t.id), usize::from(t.taken));
        }
        None
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.hits.open {
        return false;
    }
    if let Some(press) = a.hits.input(&hitlist::view(), act) {
        hitlist::ask(press);
        tracing::info!("phone shop: Assassination Market: {press:?}");
    }
    true
}

pub(super) fn page(a: &App, notice: Option<String>) -> Page {
    Page { hits: Some(draw(&a.hits, &hitlist::view(), notice)), ..Page::default() }
}

fn draw(b: &Browser, v: &View, notice: Option<String>) -> Hits {
    let line = |t: &Target| HitLine {
        face: t.face,
        photo: t.photo.clone(),
        name: t.name.into(),
        place: tr(t.area),
        away: tr_args("{0} away", &[&t.away]),
        far: t.away.clone(),
        pay: money(t.pay.into()),
        taken: t.taken,
        risk: risk(t),
        tier: tr(LEVELS[t.level]),
        guard: guard(t),
    };
    let base = Hits { title: NAME.into(), hints: [if v.targets.is_empty() { String::new() } else { tr("A  Open file") }, tr("B  Back")], open: tr("Open file"), why: tr("Why"), notice, ..Hits::default() };
    if let Some(t) = b.who.and_then(|id| v.targets.iter().find(|t| t.id == id)) {
        let who = line(t);
        return Hits {
            file: Some(HitFile {
                about: tr(t.about),
                facts: vec![
                    (tr("Client"), tr(t.client)),
                    (tr("Where"), who.place.clone()),
                    (tr("Distance"), who.away.clone()),
                    (tr("Risk"), who.risk.clone()),
                ],
                who,
            }),
            acts: acts(v, t).iter().map(|x| tr(x.0)).collect(),
            chosen: b.act,
            hints: [tr("A  Choose"), tr("B  Back")],
            ..base
        };
    }
    Hits {
        note: note(v),
        tiers: tiers(v),
        lines: v.targets.iter().map(line).collect(),
        chosen: b.at,
        empty: [tr("No targets right now."), tr("New ones come in soon.")],
        ..base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(taken: Option<u32>) -> View {
        let t = |id, face, name, client, about, pay, area, away: &str, level| Target { id, face, photo: None, name, about, client, pay, area, away: away.into(), level, guards: [0, 0, 2, 3][level], taken: taken == Some(id) };
        View {
            ready: true,
            targets: vec![
                t(1, 12, "Judge Renfield", "A man he jailed", "Took a bribe to give him ten years. He served all of them.", 36_250, "Vice City Courthouse", "12.4 mi", 2),
                t(2, 16, "Warden Teague", "A former guard", "Fired him for talking about the missing money.", 14_000, "Little Cuba", "0.8 mi", 1),
                t(3, 15, "Mayor Glenn Abbot", "His deputy", "Runs again in the fall. His deputy is tired of waiting.", 66_250, "Vice City Hall", "2.1 mi", 3),
                t(4, 18, "Sgt. Dale Mercer", "A gun runner", "Sold rifles from the base, then asked for twice the price.", 22_000, "Mile Zero Air Base", "4.5 mi", 1),
            ],
            done: 0,
            more: Some((2, 2)),
            wait: None,
        }
    }

    #[test]
    fn he_looks_takes_one_and_calls_it_off() {
        let v = view(None);
        let mut b = Browser { open: true, ..Browser::default() };
        b.input(&v, LEFT);
        assert_eq!(b.at, 3);
        b.input(&v, RIGHT);
        b.input(&v, RIGHT);
        assert_eq!((b.input(&v, CONFIRM), b.who), (None, Some(2)));
        assert_eq!((b.input(&v, CONFIRM), b.who), (Some(Press::Take(2)), Some(2)));
        // A second press at once does not call it off.
        let v = view(Some(2));
        assert_eq!((b.input(&v, CONFIRM), b.who, b.open), (None, None, true));
        b.input(&v, CONFIRM);
        b.input(&v, UP);
        assert_eq!((b.input(&v, CONFIRM), b.who), (Some(Press::Drop(2)), None));
        // Another cannot be taken meanwhile.
        b.input(&v, DOWN);
        b.input(&v, CONFIRM);
        assert_eq!((b.who, b.input(&v, CONFIRM)), (Some(3), None));
        // One that is gone from the list.
        b.who = Some(77);
        assert_eq!((b.input(&v, CONFIRM), b.who, b.open), (None, None, true));
        b.input(&v, BACK);
        assert!(!b.open);
        assert_eq!(Browser { open: true, ..Browser::default() }.input(&View::default(), CONFIRM), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn hit_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let show = |name: &str, b: Browser, v: &View| {
            let p = Page { hits: Some(draw(&b, v, None)), ..Page::default() };
            let raw: Vec<u8> = larp_gpu::phonescreen::draw(&p, 512, 1024).iter().flatten().copied().collect();
            std::fs::write(out.join(format!("hits-{name}.raw")), raw).unwrap();
        };
        let open = || Browser { open: true, ..Browser::default() };
        show("1", open(), &view(None));
        show("2", Browser { who: Some(1), ..open() }, &view(None));
        show("3", Browser { who: Some(3), act: 1, ..open() }, &view(Some(3)));
        show("4", open(), &View::default());
        show("5", Browser { at: 2, ..open() }, &View { more: None, wait: Some(31), ..view(Some(3)) });
        assert_eq!(tiers(&view(None)).into_iter().map(|t| t.1).collect::<Vec<_>>(), [HitStep::Done("Done".into()), HitStep::Done("Done".into()), HitStep::On(1), HitStep::Locked]);
    }
}
