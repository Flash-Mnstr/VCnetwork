//! The Assassination Market, for its page (hitpage.rs). The script side
//! (shophits.rs) keeps the list and the job.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const LEVELS: [&str; 4] = ["Tier 1", "Tier 2", "Tier 3", "Tier 4"];

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: u32,
    /// Which of the faces.
    pub face: usize,
    pub photo: Option<PathBuf>,
    pub name: &'static str,
    /// Why, and who pays for it.
    pub about: &'static str,
    pub client: &'static str,
    pub pay: u32,
    pub area: &'static str,
    /// How far off, "0.4 mi".
    pub away: String,
    /// How hard, by LEVELS, and how many bodyguards.
    pub level: usize,
    pub guards: usize,
    /// He took this one.
    pub taken: bool,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct View {
    pub ready: bool,
    pub targets: Vec<Target>,
    /// How many he has done.
    pub done: u32,
    /// How many more of which level till the next one is open.
    pub more: Option<(u32, usize)>,
    /// In-game hours till the next top job.
    pub wait: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Take(u32),
    Drop(u32),
}

static VIEW: Mutex<Option<Arc<View>>> = Mutex::new(None);
static ASKED: Mutex<Option<Press>> = Mutex::new(None);

pub fn publish(next: View) {
    {
        let mut view = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        if view.as_deref() == Some(&next) {
            return;
        }
        *view = Some(Arc::new(next));
    }
    // (Never while VIEW is held.)
    super::super::phoneapp::refresh();
}

pub fn view() -> Arc<View> {
    VIEW.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

pub fn ask(press: Press) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(press);
}

pub fn take_ask() -> Option<Press> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}
