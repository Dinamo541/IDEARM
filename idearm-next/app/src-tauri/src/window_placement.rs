//! Puts the window back where it was when the app was last closed, and remembers where it is now.
//!
//! What is kept is the place and size the window has when it is neither maximized, minimized nor in full
//! screen, plus whether it was maximized. Full screen and minimized are never restored. The rules are in
//! the domain: `WindowPlacement::reachable_on` and `WindowPlacement::following`.

use std::sync::{Arc, Mutex};

use idearm_domain::model::WindowPlacement;
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent};

use crate::backend::Backend;

/// Applies the saved placement and follows the window from then on. Call once, when the window exists.
pub fn install(window: &WebviewWindow) {
    let backend = Arc::clone(&window.state::<Arc<Backend>>());
    let saved = backend.window_placement();
    // A place that cannot be reached is left for the one the window opens in; it is still maximized there.
    let placed = saved.filter(|placement| placement.reachable_on(&screens(window)));
    if let Some(placement) = placed {
        let _ = window.set_position(PhysicalPosition::new(placement.x, placement.y));
        let _ = window.set_size(PhysicalSize::new(placement.width, placement.height));
    }
    // The window cannot be asked where it is once it is gone, so its last normal place is followed.
    let last = Arc::new(Mutex::new(placed.or_else(|| current(window, None))));
    if saved.is_some_and(|placement| placement.maximized) {
        let _ = window.maximize();
    }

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
        .map(|monitor| {
            (
                monitor.position().x,
                monitor.position().y,
                monitor.size().width,
                monitor.size().height,
            )
        })
        .collect()
}

/// The placement to remember now, given the one remembered `before`: `WindowPlacement::following` decides.
fn current(window: &WebviewWindow, before: Option<WindowPlacement>) -> Option<WindowPlacement> {
    let maximized = window.is_maximized().ok()?;
    let own = !maximized && !window.is_minimized().ok()? && !window.is_fullscreen().ok()?;
    let position = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    let now = WindowPlacement {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
        maximized,
    };
    WindowPlacement::following(before, now, own, &screens(window))
}
