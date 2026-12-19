pub mod accessibility;
pub mod asset;
pub mod capture;
pub mod clipboard;
pub mod config;
pub mod editor_font;
pub mod etc_decode;
pub mod frame_pacing;
pub mod gamepad;
pub mod gl;
pub mod glcount;
pub mod image_reader;
pub mod input;
pub mod looper;
pub mod surface_params;
pub mod system;
pub mod text_geometry;
pub mod vulkan;
pub mod vulkan_etc;
pub mod wayland;
pub mod window;
pub mod wl_dmabuf;
pub mod x11_text;

#[cfg(feature = "vr")]
pub mod xr_mirror;

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static TRACE: AtomicBool = AtomicBool::new(false);

pub fn set_trace(on: bool) {
    TRACE.store(on, Ordering::Relaxed);
}

pub(crate) fn tracing() -> bool {
    TRACE.load(Ordering::Relaxed)
}

pub(crate) fn trace(args: std::fmt::Arguments<'_>) {
    if TRACE.load(Ordering::Relaxed) {
        eprintln!("[android] {args}");
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Backend {
    X11,
    Wayland,
}

pub fn backend() -> Backend {
    static CHOSEN: OnceLock<Backend> = OnceLock::new();
    *CHOSEN.get_or_init(|| {



































        let forced = std::env::var_os("CORDIAL_X11").is_some();
        let b = if forced {
            Backend::X11
        } else if cordial_host::gamescope::wayland_usable_here() {
            Backend::Wayland
        } else {
            Backend::X11
        };
        match b {
            Backend::Wayland => {
                println!("[android] display backend: Wayland (set CORDIAL_X11=1 to force X11)")
            }
            Backend::X11 if forced => {
                println!("[android] display backend: X11 (forced by CORDIAL_X11; web views cannot be attached on this backend)")
            }
            Backend::X11 if cordial_host::gamescope::inside_here() => println!(
                "[android] display backend: X11 (inside gamescope, whose Wayland server cannot host the engine's surface; web views cannot be attached on this backend)"
            ),
            Backend::X11 => println!(
                "[android] display backend: X11 (no WAYLAND_DISPLAY; web views cannot be attached on this backend)"
            ),
        }
        b
    })
}

pub enum WindowHandle {
    X11(&'static window::HostWindow),
    Wayland(&'static wayland::WaylandWindow),
}

impl WindowHandle {
    pub fn geometry(&self) -> (i32, i32, i32) {
        match self {
            WindowHandle::X11(w) => w.geometry(),
            WindowHandle::Wayland(w) => w.geometry(),
        }
    }
}

pub fn open_window(width: u32, height: u32, title: &str) -> Result<WindowHandle, String> {
    match backend() {
        Backend::Wayland => wayland::open(width, height, title).map(WindowHandle::Wayland),
        Backend::X11 => window::open(width, height, title).map(WindowHandle::X11),
    }
}

pub fn canvas_size() -> (i32, i32) {
    let g = match backend() {
        Backend::Wayland => wayland::current().map(|w| w.geometry()),
        Backend::X11 => window::current().map(|w| w.geometry()),
    };
    g.map(|(w, h, _)| (w, h)).unwrap_or((0, 0))
}

pub fn connection_fd() -> Option<c_int> {
    match backend() {
        Backend::Wayland => wayland::current().map(|w| w.connection_fd()),
        Backend::X11 => window::current().map(|w| w.connection_fd()),
    }
}

pub fn display_physical_mm() -> Option<(i32, i32)> {
    match backend() {
        Backend::Wayland => wayland::display_physical_mm(),
        Backend::X11 => None,
    }
}

pub fn backend_instr_geometry() -> String {
    match backend() {
        Backend::Wayland => wayland::instr_geometry(),
        Backend::X11 => "x11".to_string(),
    }
}

pub fn backend_set_fullscreen(on: bool) {
    match backend() {
        Backend::Wayland => wayland::instr_set_fullscreen(on),

        Backend::X11 => {
            if let Some(w) = window::current() {
                w.set_fullscreen(on);
            }
        }
    }
}

pub fn backend_close_window() {
    if let Backend::Wayland = backend() {
        wayland::instr_close_window();
    }
}

pub fn window_closed() -> bool {
    match backend() {
        Backend::Wayland => wayland::window_closed(),
        Backend::X11 => window::window_closed(),
    }
}

pub fn backend_focused() -> Option<bool> {
    if !report_focus() {
        return None;
    }
    let focused = match backend() {
        Backend::Wayland => wayland::focused(),
        Backend::X11 => None,
    };

    focused
}

fn report_focus() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let off = matches!(
            std::env::var("CORDIAL_REPORT_FOCUS").as_deref(),
            Ok("0") | Ok("off")
        );
        if off {
            println!(
                "[android] CORDIAL_REPORT_FOCUS=0: the engine will never be told the window lost \
                 focus. It will keep simulating at full rate while you are switched away, which \
                 is what this costs. Set to compare against the default when movement keys stop \
                 working after alt-tabbing during a load."
            );
        }
        !off
    })
}

pub fn backend_visible() -> Option<bool> {
    match backend() {
        Backend::Wayland => wayland::visible(),
        Backend::X11 => None,
    }
}

pub fn pump_input_events(handle: i64) {
    match backend() {
        Backend::Wayland => wayland::pump_input_events(handle),
        Backend::X11 => window::pump_input_events(handle),
    }
}

pub fn pump_window_only() {
    if let Backend::Wayland = backend() {
        wayland::pump_window_only();
    }
}

pub fn overrides() -> Vec<(&'static str, *mut c_void)> {
    let mut v = asset::overrides();
    v.extend(config::overrides());
    v.extend(looper::overrides());
    v.extend(image_reader::overrides());

    v.extend(match backend() {
        Backend::Wayland => wayland::overrides(),
        Backend::X11 => window::overrides(),
    });
    if std::env::var_os("CORDIAL_COUNT_GL").is_some() {
        v.extend(glcount::overrides());
    }
    v
}
