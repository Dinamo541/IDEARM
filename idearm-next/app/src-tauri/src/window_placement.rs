//! Puts the window back where it was when the app was last closed, and remembers where it is now.
//!
//! What is kept is the place and size the window has when it is neither maximized, minimized nor in full
//! screen, plus whether it was maximized. Full screen and minimized are never restored. The rule that
//! decides whether a saved place can still be reached is `WindowPlacement::reachable_on`, in the domain.

use std::sync::{Arc, Mutex};

use idearm_domain::model::WindowPlacement;
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent};

use crate::backend::Backend;

/// Applies the saved placement and follows the window from then on. Call once, when the window exists.
pub fn install(window: &WebviewWindow) {
    let backend = Arc::clone(&window.state::<Arc<Backend>>());
    let saved = backend.window_placement().filter(|placement| placement.reachable_on(&screens(window)));
    if let Some(placement) = saved {
        let _ = window.set_position(PhysicalPosition::new(placement.x, placement.y));
        let _ = window.set_size(PhysicalSize::new(placement.width, placement.height));
        if placement.maximized {
            let _ = window.maximize();
        }
    }

    // The window cannot be asked where it is once it is gone, so its last normal place is followed.
    let last = Arc::new(Mutex::new(saved.or_else(|| current(window, None))));
    let followed = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            let mut last = last.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            *last = current(&followed, *last).or(*last);
        }
        WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
            if let Some(placement) = *last.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) {
                backend.save_window_placement(&placement);
            }
        }
        _ => {}
    });
}

/// The screens of this machine, each as its left, top, width and height in physical pixels.
fn screens(window: &WebviewWindow) -> Vec<(i32, i32, u32, u32)> {
    let monitors = window.available_monitors().unwrap_or_default();
    monitors
        .iter()
        .map(|monitor| (monitor.position().x, monitor.position().y, monitor.size().width, monitor.size().height))
        .collect()
}

/// Where the window is now. While it is maximized, minimized or in full screen its place and size are not
/// its own, so the ones of `before` are kept and only the maximized state is taken.
fn current(window: &WebviewWindow, before: Option<WindowPlacement>) -> Option<WindowPlacement> {
    let maximized = window.is_maximized().ok()?;
    let own = !maximized && !window.is_minimized().ok()? && !window.is_fullscreen().ok()?;
    if !own {
        return before.map(|placement| WindowPlacement { maximized, ..placement });
    }
    let position = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some(WindowPlacement { x: position.x, y: position.y, width: size.width, height: size.height, maximized })
}
