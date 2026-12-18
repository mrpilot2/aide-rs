//! The main window: its geometry between sessions, full screen and closing.

use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use aide_core::{
    protocol::{EVENT_CLOSE_REQUESTED, EVENT_FULLSCREEN, SettingsScope},
    settings::keys,
};
use serde_json::{Value, json};
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, Runtime, Window, WindowEvent};

use crate::stores::Stores;

/// How long to wait for more moves before storing the geometry.
const SAVE_DELAY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Geometry {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

impl Geometry {
    fn from_json(json: &Value) -> Option<Self> {
        let number = |key: &str| json.get(key)?.as_i64();
        Some(Self {
            x: number("x")?.try_into().ok()?,
            y: number("y")?.try_into().ok()?,
            width: number("width")?
                .try_into()
                .ok()
                .filter(|width| *width > 0)?,
            height: number("height")?
                .try_into()
                .ok()
                .filter(|height| *height > 0)?,
            maximized: json.get("maximized")?.as_bool()?,
        })
    }

    fn to_json(self) -> Value {
        let Self {
            x,
            y,
            width,
            height,
            maximized,
        } = self;
        json!({"x": x, "y": y, "width": width, "height": height, "maximized": maximized})
    }

    /// Whether a window there could be seen and grabbed on a screen.
    fn is_on(&self, position: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> bool {
        const GRAB: i64 = 50;
        let overlap = |a: i32, a_len: u32, b: i32, b_len: u32| {
            let end = (i64::from(a) + i64::from(a_len)).min(i64::from(b) + i64::from(b_len));
            end - i64::from(a.max(b))
        };
        overlap(self.x, self.width, position.x, size.width) >= GRAB
            && overlap(self.y, self.height, position.y, size.height) >= GRAB
            && self.y >= position.y
    }
}

#[derive(Default)]
pub struct WindowState {
    /// Where the window is when it is neither maximized nor full screen.
    normal: Mutex<Option<Geometry>>,
    save_scheduled: AtomicBool,
    fullscreen: AtomicBool,
    /// The user interface runs and decides about closing.
    pub ready: AtomicBool,
    /// The user interface has not reacted to the last close request yet.
    pub close_pending: AtomicBool,
}

/// Restores the geometry and starts to watch the window.
pub fn manage<R: Runtime>(window: &Window<R>) {
    if let Err(error) = restore(window) {
        log::warn!("Could not restore the main window's geometry: {error}");
    }
    let watched = window.clone();
    window.on_window_event(move |event| on_event(&watched, event));
}

fn restore<R: Runtime>(window: &Window<R>) -> tauri::Result<()> {
    let stored = window
        .state::<Stores>()
        .value(SettingsScope::Unversionable, &keys::main_window_geometry())
        .and_then(|json| Geometry::from_json(&json));
    let Some(geometry) = stored else {
        return window.maximize();
    };
    let on_screen = window
        .available_monitors()?
        .iter()
        .any(|monitor| geometry.is_on(*monitor.position(), *monitor.size()));
    window.set_size(PhysicalSize::new(geometry.width, geometry.height))?;
    if on_screen {
        window.set_position(PhysicalPosition::new(geometry.x, geometry.y))?;
    }
    if geometry.maximized {
        window.maximize()?;
    }
    remember(window, geometry);
    Ok(())
}

fn remember<R: Runtime>(window: &Window<R>, geometry: Geometry) {
    let state = window.state::<WindowState>();
    *state.normal.lock().unwrap_or_else(PoisonError::into_inner) = Some(geometry);
}

fn on_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    let state = window.state::<WindowState>();
    match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            let fullscreen = window.is_fullscreen().unwrap_or(false);
            if state.fullscreen.swap(fullscreen, Ordering::Relaxed) != fullscreen {
                let _ = window.emit(EVENT_FULLSCREEN, fullscreen);
            }
            schedule_save(window);
        }
        WindowEvent::CloseRequested { api, .. } => {
            save(window);
            // A user interface that did not react to the last request never
            // will; the window must not become impossible to close.
            let responsive = !state.close_pending.swap(true, Ordering::Relaxed);
            if state.ready.load(Ordering::Relaxed)
                && responsive
                && window.emit(EVENT_CLOSE_REQUESTED, ()).is_ok()
            {
                api.prevent_close();
            }
        }
        _ => {}
    }
}

fn schedule_save<R: Runtime>(window: &Window<R>) {
    if window
        .state::<WindowState>()
        .save_scheduled
        .swap(true, Ordering::Relaxed)
    {
        return;
    }
    let window = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SAVE_DELAY);
        window
            .state::<WindowState>()
            .save_scheduled
            .store(false, Ordering::Relaxed);
        save(&window);
    });
}

fn current<R: Runtime>(window: &Window<R>) -> tauri::Result<Option<Geometry>> {
    let state = window.state::<WindowState>();
    if window.is_minimized()? || window.is_fullscreen()? {
        return Ok(None);
    }
    let maximized = window.is_maximized()?;
    let normal = *state.normal.lock().unwrap_or_else(PoisonError::into_inner);
    if let (true, Some(normal)) = (maximized, normal) {
        return Ok(Some(Geometry {
            maximized,
            ..normal
        }));
    }
    let (position, size) = (window.outer_position()?, window.inner_size()?);
    let (x, y, width, height) = (position.x, position.y, size.width, size.height);
    Ok(Some(Geometry {
        x,
        y,
        width,
        height,
        maximized,
    }))
}

/// Stores where the window is now.
pub fn save<R: Runtime>(window: &Window<R>) {
    // Fails once the window is gone, when there is nothing to store.
    let Ok(Some(geometry)) = current(window) else {
        return;
    };
    if !geometry.maximized {
        remember(window, geometry);
    }
    let key = keys::main_window_geometry();
    let stores = window.state::<Stores>();
    let json = geometry.to_json();
    if stores.value(SettingsScope::Unversionable, &key).as_ref() == Some(&json) {
        return;
    }
    let changes = [(key.name(), Some(json))].into();
    if let Err(error) = stores.change(SettingsScope::Unversionable, changes) {
        log::error!("Could not store the main window's geometry: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GEOMETRY: Geometry = Geometry {
        x: -10,
        y: 20,
        width: 800,
        height: 600,
        maximized: true,
    };

    #[test]
    fn geometry_round_trips() {
        assert_eq!(Geometry::from_json(&GEOMETRY.to_json()), Some(GEOMETRY));
        assert_eq!(Geometry::from_json(&json!({"x": 1})), None);
        let mut empty = GEOMETRY.to_json();
        empty["width"] = json!(0);
        assert_eq!(Geometry::from_json(&empty), None);
    }

    #[test]
    fn windows_off_the_screen_are_noticed() {
        let is_on = |x, y| {
            let size = PhysicalSize::new(1920, 1080);
            Geometry { x, y, ..GEOMETRY }.is_on(PhysicalPosition::new(0, 0), size)
        };
        assert!(is_on(-10, 20) && is_on(1800, 1000));
        assert!(!is_on(2000, 20) && !is_on(-790, 20) && !is_on(0, -100));
    }
}
