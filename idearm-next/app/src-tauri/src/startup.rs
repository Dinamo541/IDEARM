//! Starting without a white flash, and how long the start takes.
//!
//! The window is created hidden (`tauri.conf.json`) with the colour of the theme last used. It is placed and
//! sized while hidden, and shown when the page says its first content is laid out: the skeleton that
//! `index.html` carries, which needs no script of the app. The page says a second time when the workbench
//! has restored its session. Both moments go to the session log, measured from the start of the process.
//!
//! A page that never speaks must not leave the app invisible: after `SHOW_ANYWAY` the window is shown as
//! it is.

use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tauri::window::Color;
use tauri::{Manager, WebviewWindow};

use crate::backend::Backend;

/// How long a page that says nothing is waited for.
const SHOW_ANYWAY: Duration = Duration::from_secs(4);

static STARTED: OnceLock<Instant> = OnceLock::new();
static SHOWN: AtomicBool = AtomicBool::new(false);
static SHOWN_AFTER_MS: AtomicU64 = AtomicU64::new(0);
static READY: AtomicBool = AtomicBool::new(false);

/// Call first in the program: the moment every time is measured from.
pub fn begin() {
    STARTED.get_or_init(Instant::now);
}

fn elapsed_ms() -> u64 {
    STARTED.get().map_or(0, |started| {
        u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
    })
}

/// Paints the hidden window with the colour of the theme last used and makes sure it is shown in the end.
/// Call once, after the window has its place and size.
pub fn install(window: &WebviewWindow) {
    let backend = Arc::clone(&window.state::<Arc<Backend>>());
    if let Some(color) = backend.window_background() {
        paint(window, color);
    }
    let waiting = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SHOW_ANYWAY);
        show(&waiting);
    });
}

fn paint(window: &WebviewWindow, [red, green, blue]: [u8; 3]) {
    let _ = window.set_background_color(Some(Color(red, green, blue, 255)));
    crate::window_chrome::set_edge_color([red, green, blue]);
}

/// Shows the window, once. True for the call that did it.
fn show(window: &WebviewWindow) -> bool {
    if SHOWN.swap(true, Ordering::SeqCst) {
        return false;
    }
    SHOWN_AFTER_MS.store(elapsed_ms(), Ordering::SeqCst);
    let _ = window.show();
    let _ = window.set_focus();
    true
}

/// The page has laid out its first content. `page_ms` is the page's own clock, from when it began to load.
pub fn painted(window: &WebviewWindow, page_ms: f64) {
    if show(window) {
        PAGE_PAINTED_MS.store(whole(page_ms), Ordering::SeqCst);
    }
}

static PAGE_PAINTED_MS: AtomicU64 = AtomicU64::new(0);

/// The workbench is ready to use: its session is back. Written once to the session log, with the build
/// kind, because a debug build starts slower than the one that is installed.
pub fn ready(backend: &Backend, page_ms: f64) {
    if READY.swap(true, Ordering::SeqCst) {
        return;
    }
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    backend.log(&format!(
        "startup ({build} build): window shown after {} ms, ready after {} ms; on the page's own clock, first content after {} ms and ready after {} ms",
        SHOWN_AFTER_MS.load(Ordering::SeqCst),
        elapsed_ms(),
        PAGE_PAINTED_MS.load(Ordering::SeqCst),
        whole(page_ms),
    ));
}

static PRESENTED: AtomicBool = AtomicBool::new(false);

/// The first frame and the first text of the page reached the screen, each so long after the page began to
/// load. "Shown" and "ready" are moments of the program and of the page's script and do not wait for the
/// screen; this one is what the user sees. Written once.
pub fn presented(backend: &Backend, first_frame_ms: f64, first_text_ms: f64) {
    if PRESENTED.swap(true, Ordering::SeqCst) {
        return;
    }
    backend.log(&format!(
        "startup: on screen {} ms after the start; on the page's own clock, first frame on screen after {} ms and first text after {} ms",
        elapsed_ms(),
        whole(first_frame_ms),
        whole(first_text_ms),
    ));
}

/// The colour behind the page in the theme in use, as `#rrggbb`: the window takes it now, so a resize
/// never shows another colour, and the next start begins with it.
pub fn set_background(window: &WebviewWindow, backend: &Backend, color: &str) {
    if let Some(color) = backend.save_window_background(color) {
        paint(window, color);
    }
}

fn whole(milliseconds: f64) -> u64 {
    if milliseconds.is_finite() && milliseconds > 0.0 {
        milliseconds.round() as u64
    } else {
        0
    }
}
