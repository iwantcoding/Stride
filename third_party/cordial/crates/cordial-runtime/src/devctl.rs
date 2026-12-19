use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone)]
pub enum Cmd {
    Move {
        x: f32,
        y: f32,
    },

    PadConnect {
        id: i32,
        gamepad_type: Option<i32>,
    },

    PadAxis {
        id: i32,
        axis: i32,
        x: f32,
        y: f32,
        z: f32,
    },

    PadJs {
        id: i32,
        index: u8,
        value: i16,
    },

    PadButton {
        id: i32,
        key: i32,
        down: bool,
    },
    Button {
        x: f32,
        y: f32,
        down: bool,
        button: i32,
    },
    Key {
        down: bool,
        evdev: i32,
        modifiers: i32,
    },
    Text(String),
    Scroll {
        x: f32,
        y: f32,
        detents: f32,
    },

    Fullscreen(bool),

    PasteText(String),

    SetText(String),

    Redraw,

    UpdateSurface {
        app: bool,
        game: bool,
    },
}

static QUEUE: Mutex<Vec<Cmd>> = Mutex::new(Vec::new());

static ACCEPTED: AtomicU64 = AtomicU64::new(0);

static FAKE_FONT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

fn push(c: Cmd) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push(c);
    }
    ACCEPTED.fetch_add(1, Ordering::Relaxed);
}

pub fn drain() -> Vec<Cmd> {
    match QUEUE.lock() {
        Ok(mut q) if !q.is_empty() => std::mem::take(&mut *q),
        _ => Vec::new(),
    }
}

pub fn socket_path() -> PathBuf {
    if let Some(p) = std::env::var_os("CORDIAL_DEV_CONTROL_SOCKET") {
        return PathBuf::from(p);
    }
    crate::data::root().join("devctl.sock")
}

pub fn enabled() -> bool {
    matches!(std::env::var("CORDIAL_DEV_CONTROL").as_deref(), Ok(v) if v != "0" && !v.is_empty())
}

pub fn start() {
    if !enabled() {
        return;
    }
    let path = socket_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }

    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            println!(
                "  devctl: could not bind {} ({e}); continuing without it",
                path.display()
            );
            return;
        }
    };
    println!("  devctl: listening on {}", path.display());
    std::thread::Builder::new()
        .name("cordial-devctl".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                serve(stream);
            }
        })
        .ok();
}

fn serve(stream: UnixStream) {
    let reader = match stream.try_clone() {
        Ok(s) => BufReader::new(s),
        Err(_) => return,
    };
    let mut out = stream;
    for line in reader.lines().map_while(Result::ok) {
        let reply = handle(line.trim());
        if writeln!(out, "{reply}").is_err() {
            return;
        }
        let _ = out.flush();
    }
}

fn handle(line: &str) -> String {
    let mut it = line.split_whitespace();
    let Some(verb) = it.next() else {
        return "ok".into();
    };
    let num = |s: Option<&str>| s.and_then(|v| v.parse::<f32>().ok());
    match verb {
        "ping" => "ok".into(),
        "info" => info_line(),
        "textbox" => textbox_line(),

        "pointerlock" => crate::android::wayland::pointer_lock_report(),

        "fakeenginelock" => match it.next() {
            Some(v @ ("true" | "false" | "clear")) => {
                let code = match v {
                    "true" => 2,
                    "false" => 1,
                    _ => 0,
                };
                crate::android::input::FAKE_ENGINE_LOCK
                    .store(code, std::sync::atomic::Ordering::Relaxed);
                format!("ok fakeenginelock={v}")
            }
            _ => "err fakeenginelock <true|false|clear>".into(),
        },

        "fakefocus" => {
            let multiline = match it.next() {
                Some("1") => 1,
                Some("0") => 0,
                _ => return "err fakefocus <0|1> <x> <y> <w> <h> [text]".into(),
            };
            match (
                num(it.next()),
                num(it.next()),
                num(it.next()),
                num(it.next()),
            ) {
                (Some(x), Some(y), Some(w), Some(h)) => {
                    let rest = line
                        .splitn(7, char::is_whitespace)
                        .nth(6)
                        .unwrap_or("")
                        .trim();

                    const SYNTHETIC_HANDLE: i64 =
                        cordial_linker_sys::game_activity::SYNTHETIC_TEXTBOX_HANDLE;
                    let info = cordial_linker_sys::game_activity::RawTextBoxInfo {
                        x,
                        y,
                        width: w,
                        height: h,
                        font_size: 16.0,
                        multiline,
                        x_alignment: 0,
                        y_alignment: 1,

                        text_color: 0xffd5_d5ddu32 as i32,
                        font: FAKE_FONT.load(Ordering::Relaxed),
                        text_input_type: 0,
                        return_key_type: 0,
                        manual_focus_release: 1,
                        text_wrapped: 1,
                        z14: 0,
                    };
                    cordial_linker_sys::game_activity::test_focus_textbox(
                        SYNTHETIC_HANDLE,
                        rest,
                        info,
                    );
                    format!(
                        "ok fakefocus synthetic handle={SYNTHETIC_HANDLE} multiline={multiline} \
                         x={x} y={y} w={w} h={h} chars={}",
                        rest.chars().count()
                    )
                }
                _ => "err fakefocus <0|1> <x> <y> <w> <h> [text]".into(),
            }
        }

        "fakefont" => match it.next().and_then(|v| v.parse::<i32>().ok()) {
            Some(id) => {
                FAKE_FONT.store(id, Ordering::Relaxed);
                format!("ok fakefont synthetic id={id}")
            }
            None => "err fakefont <id>".into(),
        },
        "fakeblur" => {
            cordial_linker_sys::game_activity::test_blur_textbox();
            "ok fakeblur".into()
        }

        "enginetext" => {
            let rest = line
                .splitn(2, char::is_whitespace)
                .nth(1)
                .unwrap_or("")
                .trim();
            cordial_linker_sys::game_activity::test_engine_text(rest);
            format!("ok enginetext synthetic bytes={}", rest.len())
        }

        "natives" => match it.next() {
            Some(class) => {
                let list = cordial_linker_sys::game_activity::registered_natives(class);
                if list.is_empty() {
                    format!("ok class={class} natives=0")
                } else {
                    format!(
                        "ok class={class} natives={} {list}",
                        list.split_whitespace().count()
                    )
                }
            }
            None => "err natives <java/class/Name>".into(),
        },
        "loopers" => loopers_line(),

        "leavegame" => match crate::game_launch::request_leave() {
            Ok(()) => "ok leavegame queued for the looper".into(),
            Err(e) => format!("err leavegame: {e}"),
        },

        "joinplace" => match it.next().and_then(|v| v.parse::<u64>().ok()) {
            Some(place) => match crate::game_launch::request_join(place) {
                Ok(()) => "ok joinplace queued for the looper".into(),
                Err(e) => format!("err joinplace: {e}"),
            },
            None => "err joinplace <placeId>".into(),
        },
        "move" => match (num(it.next()), num(it.next())) {
            (Some(x), Some(y)) => {
                push(Cmd::Move { x, y });
                "ok".into()
            }
            _ => "err move <x> <y>".into(),
        },

        "click" => match (num(it.next()), num(it.next())) {
            (Some(x), Some(y)) => {
                let button = it.next().and_then(|b| b.parse::<i32>().ok()).unwrap_or(1);
                push(Cmd::Move { x, y });
                push(Cmd::Button {
                    x,
                    y,
                    down: true,
                    button,
                });
                push(Cmd::Button {
                    x,
                    y,
                    down: false,
                    button,
                });
                "ok".into()
            }
            _ => "err click <x> <y> [button]".into(),
        },

        "padconnect" => match it.next().and_then(|v| v.parse::<i32>().ok()) {
            Some(id) => {
                let gamepad_type = it.next().and_then(|v| v.parse::<i32>().ok());
                push(Cmd::PadConnect { id, gamepad_type });
                "ok".into()
            }
            None => "err padconnect <id> [gamepadType]".into(),
        },
        "padaxis" => match (
            it.next().and_then(|v| v.parse::<i32>().ok()),
            it.next().and_then(|v| v.parse::<i32>().ok()),
            num(it.next()),
            num(it.next()),
            num(it.next()),
        ) {
            (Some(id), Some(axis), Some(x), Some(y), Some(z)) => {
                push(Cmd::PadAxis { id, axis, x, y, z });
                "ok".into()
            }
            _ => "err padaxis <id> <android-axis> <x> <y> <z>".into(),
        },
        "padjs" => match (
            it.next().and_then(|v| v.parse::<i32>().ok()),
            it.next().and_then(|v| v.parse::<u8>().ok()),
            it.next().and_then(|v| v.parse::<i16>().ok()),
        ) {
            (Some(id), Some(index), Some(value)) => {
                push(Cmd::PadJs { id, index, value });
                "ok".into()
            }
            _ => "err padjs <id> <joydev-axis-index 0..7> <-32767..32767>".into(),
        },
        "padbutton" => match (
            it.next().and_then(|v| v.parse::<i32>().ok()),
            it.next().and_then(|v| v.parse::<i32>().ok()),
            it.next(),
        ) {
            (Some(id), Some(key), Some(a @ ("down" | "up"))) => {
                push(Cmd::PadButton {
                    id,
                    key,
                    down: a == "down",
                });
                "ok".into()
            }
            _ => "err padbutton <id> <android-keycode> <down|up>".into(),
        },
        "down" | "up" => match (num(it.next()), num(it.next())) {
            (Some(x), Some(y)) => {
                let button = it.next().and_then(|b| b.parse::<i32>().ok()).unwrap_or(1);
                push(Cmd::Button {
                    x,
                    y,
                    down: verb == "down",
                    button,
                });
                "ok".into()
            }
            _ => format!("err {verb} <x> <y> [button]"),
        },

        "key" => {
            let down = matches!(it.next(), Some("down"));
            match it.next().and_then(|v| v.parse::<i32>().ok()) {
                Some(evdev) => {
                    let modifiers = it.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                    push(Cmd::Key {
                        down,
                        evdev,
                        modifiers,
                    });
                    "ok".into()
                }
                None => "err key <down|up> <evdev-code> [modifiers]".into(),
            }
        }
        "tap" => match it.next().and_then(|v| v.parse::<i32>().ok()) {
            Some(evdev) => {
                let modifiers = it.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                push(Cmd::Key {
                    down: true,
                    evdev,
                    modifiers,
                });
                push(Cmd::Key {
                    down: false,
                    evdev,
                    modifiers,
                });
                "ok".into()
            }
            None => "err tap <evdev-code> [modifiers]".into(),
        },
        "text" => {
            let rest = line
                .splitn(2, char::is_whitespace)
                .nth(1)
                .unwrap_or("")
                .trim();
            if rest.is_empty() {
                return "err text <string>".into();
            }
            push(Cmd::Text(rest.to_string()));
            "ok".into()
        }

        "paste" | "settext" => {
            let path = line
                .splitn(2, char::is_whitespace)
                .nth(1)
                .unwrap_or("")
                .trim();
            if path.is_empty() {
                return format!("err {verb} <path>");
            }
            match std::fs::read_to_string(path) {
                Ok(text) => {
                    let n = text.chars().count();

                    let lines = text.lines().count();
                    push(if verb == "paste" {
                        Cmd::PasteText(text)
                    } else {
                        Cmd::SetText(text)
                    });
                    format!("ok queued chars={n} lines={lines}")
                }
                Err(e) => format!("err reading {path}: {e}"),
            }
        }
        "fullscreen" | "windowed" => {
            push(Cmd::Fullscreen(verb == "fullscreen"));
            "ok".into()
        }
        "scroll" => match (num(it.next()), num(it.next()), num(it.next())) {
            (Some(x), Some(y), Some(d)) => {
                push(Cmd::Scroll { x, y, detents: d });
                "ok".into()
            }
            _ => "err scroll <x> <y> <detents>".into(),
        },

        "redraw" => {
            push(Cmd::Redraw);
            "ok".into()
        }

        "gameseed" => match it.next() {
            Some("on") => {
                crate::android::input::set_game_seed(true);
                "ok gameseed on".into()
            }
            Some("off") => {
                crate::android::input::set_game_seed(false);
                "ok gameseed off".into()
            }
            _ => "err gameseed <on|off>".into(),
        },
        "updatesurface" => match it.next().unwrap_or("game") {
            "app" => {
                push(Cmd::UpdateSurface {
                    app: true,
                    game: false,
                });
                "ok".into()
            }
            "game" => {
                push(Cmd::UpdateSurface {
                    app: false,
                    game: true,
                });
                "ok".into()
            }
            "both" => {
                push(Cmd::UpdateSurface {
                    app: true,
                    game: true,
                });
                "ok".into()
            }
            _ => "err updatesurface [app|game|both]".into(),
        },

        "record" => {
            let rest = line
                .trim_start()
                .strip_prefix("record")
                .unwrap_or("")
                .trim();
            let (sub, arg) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            match sub {
                "start" => match crate::recording::start(arg) {
                    Ok(desc) => format!("ok {desc}"),
                    Err(e) => format!("err {e}"),
                },
                "stop" => match crate::recording::stop() {
                    Ok(summary) => format!("ok {summary}"),
                    Err(e) => format!("err {e}"),
                },
                "status" | "" => format!("ok {}", crate::recording::status()),
                _ => "err record <start [path]|stop|status>".into(),
            }
        }

        "tone" => {
            extern "C" {
                fn cordial_audio_dev_tone(hz: f64, amp: f64, seconds: f64) -> i32;
            }
            let num = |v: Option<&str>| v.and_then(|s| s.parse::<f64>().ok());
            match (num(it.next()), num(it.next()), num(it.next())) {
                (Some(hz), Some(secs), amp) => {
                    match unsafe { cordial_audio_dev_tone(hz, amp.unwrap_or(0.03), secs) } {
                        0 => "ok".into(),
                        -1 => "err tone: frequency 20-20000, seconds above 0, level above 0".into(),
                        _ => "err tone: the audio backend would not open a float stream".into(),
                    }
                }
                _ => "err tone <hz> <seconds> [level, at most 0.05]".into(),
            }
        }
        "screenshot" => match it.next() {
            Some(path) => match crate::android::vulkan::request_capture(path) {
                Ok(desc) => format!("ok {desc}"),
                Err(e) => format!("err {e}"),
            },
            None => "err screenshot <path>".into(),
        },
        _ => format!("err unknown verb {verb:?}"),
    }
}

fn info_line() -> String {
    let presents = crate::android::glcount::QUEUE_PRESENT.load(Ordering::Relaxed);
    let (w, h) = crate::android::vulkan::last_extent();
    format!(
        "ok presents={presents}{}{} accepted={} extent={w}x{h} pid={}",
        crate::android::frame_pacing::summary()
            .map(|s| format!(" {s}"))
            .unwrap_or_default(),
        xr_info(),
        ACCEPTED.load(Ordering::Relaxed),
        std::process::id(),
    )
}

fn xr_info() -> String {
    #[cfg(all(feature = "vr", target_arch = "x86_64"))]
    if let Some(s) = crate::guest_xr::info() {
        return format!(" {s}");
    }
    String::new()
}

fn textbox_line() -> String {
    let focus = cordial_linker_sys::game_activity::focused_textbox();
    let (text, caret) = crate::android::input::text_buffer_peek();

    let geometry = crate::android::wayland::LAST_EDITOR_RECT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .map(|(x, y, w, h, src)| format!(" x={x} y={y} w={w} h={h} placed={src}"))
        .unwrap_or_else(|| " x=none y=none w=none h=none placed=none".into());
    format!(
        "ok focus={} gen={} rev={} chars={} bytes={} caret={caret} returns={}{geometry}{} text={}",
        focus
            .map(|h| h.to_string())
            .unwrap_or_else(|| "none".into()),
        cordial_linker_sys::game_activity::textbox_generation(),
        crate::android::input::text_buffer_revision(),
        text.chars().count(),
        text.len(),
        crate::android::input::return_pressed_calls(),
        textbox_font_fields(),
        crate::android::input::redacted(&text),
    )
}

fn textbox_font_fields() -> String {
    let Some(info) = cordial_linker_sys::game_activity::focused_textbox_info() else {
        return String::new();
    };
    let resolved = match crate::android::editor_font::font_id(&info) {
        Some(id) => match crate::android::editor_font::face_for_id(id) {
            Some(face) => format!(
                " fontId={id} family={:?} weight={}",
                face.family, face.weight
            ),

            None => format!(" fontId={id} family=unresolved"),
        },
        None => " fontId=off family=unresolved".to_owned(),
    };
    let slot = crate::android::editor_font::font_slot()
        .map_or_else(|| "off".to_owned(), |s| s.to_string());
    format!(
        " xAlign={} yAlign={} multiline={} font={} textInputType={} returnKeyType={} \
         textWrapped={} fontSlot={slot}{resolved}",
        info.x_alignment,
        info.y_alignment,
        info.multiline,
        info.font,
        info.text_input_type,
        info.return_key_type,
        info.text_wrapped
    )
}

fn loopers_line() -> String {
    let now = crate::android::looper::clock_ms();
    let stats = crate::android::looper::LOOPERS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut out = format!("ok now={now} loopers={}", stats.len());
    for s in stats.iter() {
        out.push_str(&format!(
            " | tid={} fds={} [{}] polls={} events={} wakes={} since_event={}ms since_wake={}ms",
            s.tid,
            s.registered.load(Ordering::Relaxed),
            s.registered_detail
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
            s.polls.load(Ordering::Relaxed),
            s.events.load(Ordering::Relaxed),
            s.wakes.load(Ordering::Relaxed),
            now.saturating_sub(s.last_event_ms.load(Ordering::Relaxed)),
            now.saturating_sub(s.last_wake_ms.load(Ordering::Relaxed)),
        ));
    }
    out
}

fn now_ms() -> i64 {
    static CLOCK: OnceLock<std::time::Instant> = OnceLock::new();
    CLOCK
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as i64
}

pub fn apply_queued(handle: i64) {
    for cmd in drain() {
        match cmd {
            Cmd::Move { x, y } => crate::android::input::script_move(handle, x, y, now_ms()),
            Cmd::PadConnect { id, gamepad_type } => {
                crate::android::gamepad::synthetic_connect(id, gamepad_type)
            }
            Cmd::PadAxis { id, axis, x, y, z } => {
                crate::android::input::deliver_gamepad_axis(id, axis, x, y, z)
            }
            Cmd::PadJs { id, index, value } => {
                crate::android::gamepad::synthetic_axis(id, index, value)
            }
            Cmd::PadButton { id, key, down } => {
                crate::android::input::deliver_gamepad_button(id, key, if down { 0 } else { 1 })
            }
            Cmd::Button { x, y, down, button } => {
                crate::android::input::script_button(handle, x, y, down, button, now_ms())
            }
            Cmd::Key {
                down,
                evdev,
                modifiers,
            } => {
                let chord = modifiers
                    & (crate::android::input::META_CTRL_ON | crate::android::input::META_ALT_ON)
                    != 0;
                if crate::recording::hotkey_event(evdev, down, chord) {
                    continue;
                }
                crate::android::input::pass_key_event(down, evdev, modifiers)
            }
            Cmd::Text(s) => {
                crate::android::input::script_type(handle, &s, now_ms());
            }
            Cmd::Scroll { x, y, detents } => {
                crate::android::input::wheel(handle, x, y, 0.0, detents, now_ms())
            }
            Cmd::Fullscreen(on) => crate::android::backend_set_fullscreen(on),
            Cmd::PasteText(text) => report_replace(
                "paste",
                &text,
                crate::android::clipboard::paste_text(handle, &text),
            ),
            Cmd::SetText(text) => report_replace(
                "settext",
                &text,
                crate::android::clipboard::set_text(handle, &text),
            ),
            Cmd::Redraw => crate::android::input::deliver_surface_redraw(handle),
            Cmd::UpdateSurface { app, game } => {
                for line in crate::android::surface_params::redeliver(app, game) {
                    println!("  devctl: updatesurface {line}");
                }
            }
        }
    }
}

fn report_replace(verb: &str, text: &str, result: Result<usize, String>) {
    match result {
        Ok(0) if !text.is_empty() => println!("  devctl: {verb}: no box has focus"),
        Ok(n) => println!("  devctl: {verb}: field now holds {n} characters"),
        Err(e) => println!("  devctl: {verb} failed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn redraw_verb_queues_exactly_one_redraw_command() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        drain();
        assert_eq!(handle("redraw"), "ok");
        let queued = drain();
        assert_eq!(
            queued.len(),
            1,
            "expected exactly one queued command, got {queued:?}"
        );
        assert!(
            matches!(queued[0], Cmd::Redraw),
            "expected Cmd::Redraw, got {:?}",
            queued[0]
        );
    }

    #[test]
    fn unknown_verb_is_rejected_not_queued() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        drain();
        let reply = handle("redrew");
        assert!(
            reply.starts_with("err"),
            "expected an error reply, got {reply:?}"
        );
        assert!(drain().is_empty());
    }
}
