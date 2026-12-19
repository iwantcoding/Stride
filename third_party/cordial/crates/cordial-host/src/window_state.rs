use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct WindowState {
    pub fullscreen: bool,
    pub maximised: bool,
    pub width: Option<i32>,
    pub height: Option<i32>,
}

impl WindowState {
    fn sanitised(self) -> Self {
        const MAX_SIDE: i32 = 16384;
        Self {
            fullscreen: self.fullscreen,
            maximised: self.maximised,
            width: self.width.filter(|w| (1..=MAX_SIDE).contains(w)),
            height: self.height.filter(|h| (1..=MAX_SIDE).contains(h)),
        }
    }
}

pub fn path_in(data_dir: &Path) -> PathBuf {
    std::env::var_os("CORDIAL_WINDOW_STATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join("game-window.json"))
}

pub fn load(data_dir: &Path) -> WindowState {
    let path = path_in(data_dir);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return WindowState::default();
    };
    match serde_json::from_str::<WindowState>(&text) {
        Ok(state) => state.sanitised(),
        Err(error) => {
            println!(
                "  window: {} is not usable ({error}); starting windowed at the default size",
                path.display()
            );
            WindowState::default()
        }
    }
}

pub fn save(data_dir: &Path, state: &WindowState) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let text = serde_json::to_string_pretty(state).expect("WindowState always serialises");
    std::fs::write(path_in(data_dir), text)
}

pub fn remember(window: &libadwaita::Window, data_dir: PathBuf) {
    use libadwaita::glib;
    use libadwaita::prelude::*;

    let state = load(&data_dir);
    if let (Some(width), Some(height)) = (state.width, state.height) {
        window.set_default_size(width, height);
    }
    if state.maximised {
        window.maximize();
    }
    if state.fullscreen {
        window.fullscreen();
    }

    let write = {
        let data_dir = data_dir.clone();
        move |update: &dyn Fn(&mut WindowState)| {
            let mut state = load(&data_dir);
            update(&mut state);
            if let Err(error) = save(&data_dir, &state) {
                println!("  window: could not save game-window state: {error}");
            }
        }
    };

    {
        let write = write.clone();
        window.connect_maximized_notify(move |window| {
            let maximised = window.is_maximized();
            write(&move |state| state.maximised = maximised);
        });
    }
    {
        let write = write.clone();
        window.connect_fullscreened_notify(move |window| {
            let fullscreen = window.is_fullscreen();
            write(&move |state| state.fullscreen = fullscreen);
        });
    }

    let pending: std::rc::Rc<std::cell::Cell<Option<glib::SourceId>>> =
        std::rc::Rc::new(std::cell::Cell::new(None));
    let schedule = {
        let window = window.clone();
        let pending = pending.clone();
        let write = write.clone();
        move || {
            if let Some(id) = pending.take() {
                id.remove();
            }
            let window = window.clone();
            let write = write.clone();
            let timer = pending.clone();
            let id =
                glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
                    timer.set(None);
                    if window.is_fullscreen() || window.is_maximized() {
                        return;
                    }
                    let (width, height) = (window.default_width(), window.default_height());
                    write(&move |state| {
                        state.width = Some(width);
                        state.height = Some(height);
                    });
                });
            pending.set(Some(id));
        }
    };
    {
        let schedule = schedule.clone();
        window.connect_default_width_notify(move |_| schedule());
    }
    window.connect_default_height_notify(move |_| schedule());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("cordial-window-state-{tag}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn window_state_round_trips() {
        let path = scratch("roundtrip");
        let state = WindowState {
            fullscreen: true,
            maximised: false,
            width: Some(1024),
            height: Some(768),
        };
        save(&path, &state).unwrap();
        assert_eq!(load(&path), state);
        assert_eq!(path_in(&path), path.join("game-window.json"));
    }

    #[test]
    fn invalid_dimensions_are_discarded() {
        let path = scratch("invalid-dimensions");
        std::fs::write(
            path_in(&path),
            r#"{"fullscreen":false,"width":-1,"height":99999999}"#,
        )
        .unwrap();
        let state = load(&path);
        assert_eq!(state.width, None);
        assert_eq!(state.height, None);
    }

    #[test]
    fn older_state_documents_use_defaults_for_missing_fields() {
        let path = scratch("older-schema");
        std::fs::write(path_in(&path), r#"{"fullscreen":true}"#).unwrap();
        let state = load(&path);
        assert!(state.fullscreen);
        assert!(!state.maximised);
        assert_eq!(state.width, None);
    }
}
