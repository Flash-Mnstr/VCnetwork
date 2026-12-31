//! The speedometer in a small window of its own, at the bottom middle of the
//! game's: see through, never clicked, and drawn again only when what it shows
//! has changed. (Not in the shop page's window: both can show at once.)

use larp_gpu::phonescreen::Dash;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub mph: u32,
    /// How far up its range the engine is, and how full the tank: 0 to 1.
    pub revs: f32,
    pub fuel: f32,
    /// Fast enough for a star.
    pub over: bool,
}

static NOW: Mutex<Option<(Dash, Instant)>> = Mutex::new(None);
/// Without a new reading for so long he doesn't drive any more (or the game
/// stands, or loads): it goes away.
const STALE: Duration = Duration::from_millis(600);

/// He drives, and this is what it reads.
pub fn set(r: Reading) {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((Dash::new(r.mph, r.revs, r.fuel, r.over), Instant::now()));
    #[cfg(windows)]
    shown::start();
}

/// What to show now, if anything.
pub fn showing() -> Option<Dash> {
    NOW.lock().unwrap_or_else(|e| e.into_inner()).filter(|n| n.1.elapsed() < STALE).map(|n| n.0)
}

#[cfg(windows)]
mod shown {
    use super::super::window::{game_window, present, proc, wide};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetForegroundWindow, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, WNDCLASSW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    static STARTED: AtomicBool = AtomicBool::new(false);

    pub(super) fn start() {
        if !STARTED.load(Ordering::Relaxed) && !STARTED.swap(true, Ordering::AcqRel) {
            let _ = std::thread::Builder::new().name("phonemod speedometer".into()).spawn(run);
        }
    }

    fn run() {
        let class = wide("phonemod-speedometer");
        // SAFETY: a window class and window of our own, used on this thread only.
        let hwnd = unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW,
                class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 1, 1,
                std::ptr::null_mut(), std::ptr::null_mut(), module, std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            tracing::warn!("speedometer: no window could be made");
            return;
        }
        // The game's window is looked for twice a second.
        let mut game: Option<(usize, RECT, Instant)> = None;
        let mut drawn = None;
        let mut shown = false;
        let (mut times, mut spent) = (0u32, Duration::ZERO);
        loop {
            // SAFETY: our thread's message queue.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            let want = super::showing().filter(|_| !crate::settings::shop::desk::is_open());
            if want.is_some() && game.is_none_or(|g| g.2.elapsed() > Duration::from_millis(500)) {
                game = game_window(hwnd).map(|(w, r)| (w as usize, r, Instant::now()));
            }
            // (Never over another program.)
            // SAFETY: a plain window query.
            let front = unsafe { GetForegroundWindow() } as usize;
            match (want, game.filter(|g| g.0 == front)) {
                (Some(dash), Some((_, r, _))) => {
                    let high = r.bottom - r.top;
                    let look = (dash, r.left, r.top, r.right, r.bottom);
                    if drawn != Some(look) {
                        let begun = Instant::now();
                        let (w, h, px) = larp_gpu::phonescreen::speedo(&dash, high);
                        let up = high * 34 / 1080;
                        present(hwnd, r.left + (r.right - r.left - w) / 2, r.bottom - h - up, w, h, &px);
                        drawn = Some(look);
                        (times, spent) = (times + 1, spent + begun.elapsed());
                        if times == 1_000 {
                            tracing::info!("speedometer: drawn 1000 times, {:.2} ms each", spent.as_secs_f64());
                        }
                    }
                    if !shown {
                        // SAFETY: our window.
                        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
                        shown = true;
                    }
                }
                _ if shown => {
                    // SAFETY: our window.
                    unsafe { ShowWindow(hwnd, SW_HIDE) };
                    shown = false;
                }
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(if shown { 50 } else { 250 }));
        }
    }
}

#[test]
fn it_goes_away_when_nothing_is_read() {
    set(Reading { mph: 42, revs: 0.4, fuel: 0.7, over: false });
    assert_eq!(showing(), Some(Dash::new(42, 0.4, 0.7, false)));
    std::thread::sleep(STALE + Duration::from_millis(50));
    assert_eq!(showing(), None);
}
