use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};

use cordial_linker_sys as linker;

const SET_CLIPBOARD_TEXT: &str = "ExternalContentSharing.setClipboardText";

const MAX_BYTES: usize = 64 * 1024;

pub fn enabled() -> bool {
    std::env::var_os("CORDIAL_SKIP_CLIPBOARD").is_none()
}

fn trace() -> bool {
    std::env::var_os("CORDIAL_TRACE_CLIPBOARD").is_some()
}

unsafe extern "C" {
    fn cordial_messagebus_subscribe(
        f: *mut c_void,
        message_id: *const c_char,
        sink: Option<extern "C" fn(*const c_char)>,
        err: *mut c_char,
        n: usize,
    ) -> c_int;
    fn cordial_messagebus_connection_ptr(message_id: *const c_char) -> i64;
    fn cordial_messagebus_is_connected(
        f: *mut c_void,
        ptr: i64,
        out_connected: *mut c_int,
        err: *mut c_char,
        n: usize,
    ) -> c_int;
}

fn take_err(err: Vec<u8>) -> String {
    let end = err.iter().position(|&b| b == 0).unwrap_or(err.len());
    String::from_utf8_lossy(&err[..end]).into_owned()
}

const CANDIDATES: &[&str] = &["content", "text", "value", "clipboardText", "data"];

pub struct Extracted {
    pub key: String,
    pub text: String,
}

impl std::fmt::Debug for Extracted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Extracted {{ key: {:?}, {} bytes }}",
            self.key,
            self.text.len()
        )
    }
}

pub fn text_from_payload(json: &str) -> Result<Extracted, String> {
    let value: serde_json::Value = serde_json::from_str(json)
        .map_err(|e| format!("the payload is not JSON ({} bytes): {e}", json.len()))?;

    if let Some(s) = value.as_str() {
        return Ok(Extracted {
            key: "(the whole payload)".into(),
            text: s.to_string(),
        });
    }

    let Some(object) = value.as_object() else {
        return Err(format!(
            "the payload is {} and carries no members",
            kind_of(&value)
        ));
    };

    for key in CANDIDATES {
        if let Some(s) = object.get(*key).and_then(|v| v.as_str()) {
            return Ok(Extracted {
                key: (*key).to_string(),
                text: s.to_string(),
            });
        }
    }

    let mut strings = object.iter().filter(|(_, v)| v.is_string());
    if let (Some((key, v)), None) = (strings.next(), strings.next()) {
        return Ok(Extracted {
            key: key.clone(),
            text: v.as_str().unwrap_or_default().to_string(),
        });
    }

    Err(format!(
        "no member of the payload looks like the text; it has {}",
        member_names(object)
    ))
}

fn kind_of(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "a boolean",
        serde_json::Value::Number(_) => "a number",
        serde_json::Value::String(_) => "a string",
        serde_json::Value::Array(_) => "an array",
        serde_json::Value::Object(_) => "an object",
    }
}

fn member_names(object: &serde_json::Map<String, serde_json::Value>) -> String {
    if object.is_empty() {
        return "no members".into();
    }
    object
        .iter()
        .map(|(k, v)| format!("{k} ({})", kind_of(v)))
        .collect::<Vec<_>>()
        .join(", ")
}

static PENDING: Mutex<Option<Extracted>> = Mutex::new(None);

extern "C" fn on_payload(json: *const c_char) {
    if json.is_null() {
        return;
    }

    let json = unsafe { CStr::from_ptr(json) };
    let Ok(json) = json.to_str() else {
        eprintln!("[clipboard] the engine published something that is not UTF-8; ignored");
        return;
    };
    match text_from_payload(json) {
        Ok(extracted) => {
            if extracted.text.len() > MAX_BYTES {
                eprintln!(
                    "[clipboard] refusing {} bytes from the engine; the limit is {MAX_BYTES}",
                    extracted.text.len()
                );
                return;
            }
            if trace() {
                eprintln!(
                    "[clipboard] engine -> host: {} bytes from the payload's {:?} member",
                    extracted.text.len(),
                    extracted.key
                );
            }
            *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(extracted);
        }

        Err(e) => eprintln!("[clipboard] cannot use the engine's setClipboardText payload: {e}"),
    }
}

pub fn pump_pending() {
    let Some(extracted) = PENDING.lock().unwrap_or_else(|e| e.into_inner()).take() else {
        return;
    };
    match set_host_text(&extracted.text) {
        Ok(()) => println!(
            "[clipboard] {} bytes onto the host clipboard (from the payload's {:?} member)",
            extracted.text.len(),
            extracted.key
        ),
        Err(e) => println!("[clipboard] could not reach the host clipboard: {e}"),
    }
}

fn host_clipboard() -> Result<gtk4::gdk::Clipboard, String> {
    use gtk4::prelude::DisplayExt;
    let display = gtk4::gdk::Display::default()
        .ok_or_else(|| "GTK has no display open (is this the X11 backend?)".to_string())?;
    Ok(display.clipboard())
}

fn set_host_text(text: &str) -> Result<(), String> {
    host_clipboard()?.set_text(text);
    Ok(())
}

fn host_text(timeout: std::time::Duration) -> Result<String, String> {
    use gtk4::glib;
    use std::cell::RefCell;
    use std::rc::Rc;

    let clipboard = host_clipboard()?;
    let answer: Rc<RefCell<Option<Result<String, String>>>> = Rc::new(RefCell::new(None));
    let sink = answer.clone();
    clipboard.read_text_async(gtk4::gio::Cancellable::NONE, move |r| {
        *sink.borrow_mut() = Some(match r {
            Ok(Some(text)) => Ok(text.to_string()),
            Ok(None) => Err("the host clipboard holds no text".to_string()),

            Err(e) => Err(e.to_string()),
        });
    });

    let context = glib::MainContext::default();
    let deadline = std::time::Instant::now() + timeout;
    while answer.borrow().is_none() {
        if std::time::Instant::now() >= deadline {
            return Err(format!(
                "the host clipboard did not answer within {} ms",
                timeout.as_millis()
            ));
        }

        if !context.iteration(false) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    let answered = answer.borrow_mut().take().expect("just checked it is Some");
    answered
}

pub fn paste_into_engine(handle: i64) -> Result<usize, String> {
    if !enabled() {
        return Err("the clipboard bridge is off (CORDIAL_SKIP_CLIPBOARD)".into());
    }
    let text = host_text(std::time::Duration::from_millis(400))?;
    if text.len() > MAX_BYTES {
        return Err(format!(
            "the host clipboard holds {} bytes and the limit is {MAX_BYTES}",
            text.len()
        ));
    }
    let Some(which) = linker::game_activity::focused_textbox() else {
        if trace() {
            eprintln!(
                "[clipboard] host -> engine: {} bytes, but no box has focus",
                text.len()
            );
        }
        return Ok(0);
    };

    let flattened: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let Some((contents, caret)) =
        super::input::edit_text_buffer(super::input::Edit::Insert(&flattened))
    else {
        return Err("the field refused the insert".into());
    };
    let _ = linker::game_activity::text_input(handle, &contents, caret, caret);
    super::input::pass_text(which, &contents, caret);
    super::input::deliver_surface_redraw(handle);
    let n = flattened.chars().count();
    if trace() {
        eprintln!("[clipboard] host -> engine: {n} characters into the focused box");
    }
    Ok(n)
}

pub fn paste_text(handle: i64, text: &str) -> Result<usize, String> {
    replace_focused_text(handle, text, false)
}

pub fn set_text(handle: i64, text: &str) -> Result<usize, String> {
    replace_focused_text(handle, text, true)
}

fn replace_focused_text(handle: i64, text: &str, replace_all: bool) -> Result<usize, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("{} bytes; the limit is {MAX_BYTES}", text.len()));
    }
    if linker::game_activity::focused_textbox().is_none() {
        return Ok(0);
    }
    if let Some(w) = super::wayland::current() {
        let flattened = super::input::flatten_for_field(text);
        return Ok(w.devctl_replace_editor_text(&flattened, replace_all));
    }

    if super::x11_text::available() {
        let flattened = super::input::flatten_for_field(text);
        if let Some(n) = super::x11_text::replace_text(&flattened, replace_all) {
            return Ok(n);
        }
    }

    match super::input::devctl_replace_text(text, replace_all, MAX_BYTES)? {
        None => Ok(0),
        Some((which, contents, caret)) => {
            let _ = linker::game_activity::text_input(handle, &contents, caret, caret);
            super::input::pass_text(which, &contents, caret);
            super::input::deliver_surface_redraw(handle);
            Ok(contents.chars().count())
        }
    }
}

static ARMED: AtomicBool = AtomicBool::new(false);
static CONNECTION: AtomicI64 = AtomicI64::new(0);
static IS_CONNECTED_NATIVE: OnceLock<usize> = OnceLock::new();

pub fn arm() {
    if ARMED.swap(true, Ordering::SeqCst) {
        return;
    }
    let lib = match linker::dlopen("libroblox.so", 0x2) {
        Ok(lib) => lib,
        Err(e) => {
            println!("[clipboard] cannot reach the engine's symbols: {e}");
            return;
        }
    };
    let Some(subscribe) =
        lib.symbol("Java_com_roblox_universalapp_messagebus_MessageBus_doSubscribeRaw")
    else {
        println!(
            "[clipboard] doSubscribeRaw is not exported; copying out of Roblox will do nothing"
        );
        return;
    };

    let sink = if enabled() {
        Some(on_payload as extern "C" fn(*const c_char))
    } else {
        println!(
            "[clipboard] bridge off (CORDIAL_SKIP_CLIPBOARD); subscribing anyway, as a control"
        );
        None
    };

    let id = CString::new(SET_CLIPBOARD_TEXT).expect("the message id has no NUL in it");
    let mut err = vec![0u8; 512];

    let rc = unsafe {
        cordial_messagebus_subscribe(
            subscribe,
            id.as_ptr(),
            sink,
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    if rc != 0 {
        println!("[clipboard] doSubscribeRaw failed: {}", take_err(err));
        return;
    }

    let ptr = unsafe { cordial_messagebus_connection_ptr(id.as_ptr()) };
    CONNECTION.store(ptr, Ordering::Relaxed);
    if let Some(f) = lib.symbol("Java_com_roblox_universalapp_messagebus_Connection_isConnected") {
        let _ = IS_CONNECTED_NATIVE.set(f as usize);
    }
    match connected() {
        Some(true) => println!("[clipboard] subscribed to {SET_CLIPBOARD_TEXT}; the bus says it is live"),
        Some(false) => println!(
            "[clipboard] subscribed to {SET_CLIPBOARD_TEXT}, but the bus says the connection is not live"
        ),
        None => println!(
            "[clipboard] subscribed to {SET_CLIPBOARD_TEXT}; nothing here can confirm it (no Connection came back)"
        ),
    }
}

pub fn connected() -> Option<bool> {
    let ptr = CONNECTION.load(Ordering::Relaxed);
    let f = *IS_CONNECTED_NATIVE.get()? as *mut c_void;
    if ptr == 0 {
        return None;
    }
    let mut out: c_int = -1;
    let mut err = vec![0u8; 256];

    let rc = unsafe {
        cordial_messagebus_is_connected(
            f,
            ptr,
            &mut out as *mut c_int,
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    (rc == 0).then_some(out != 0)
}

pub fn publish_probe(text: &str) -> Result<(), String> {
    let lib = linker::dlopen("libroblox.so", 0x2)
        .map_err(|e| format!("cannot reach the engine's symbols: {e}"))?;
    let publish = lib
        .symbol("Java_com_roblox_universalapp_messagebus_MessageBus_publishRaw")
        .ok_or_else(|| "publishRaw is not exported".to_string())?;
    let payload = serde_json::json!({ "content": text }).to_string();

    unsafe {
        linker::game_activity::call_static_strings(
            publish,
            "com/roblox/universalapp/messagebus/MessageBus",
            &[SET_CLIPBOARD_TEXT, &payload],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_documented_member_wins() {
        let e = text_from_payload(r#"{"content":"hello","text":"wrong"}"#).unwrap();
        assert_eq!(e.key, "content");
        assert_eq!(e.text, "hello");
    }

    #[test]
    fn a_later_candidate_is_taken_when_the_first_is_absent() {
        let e = text_from_payload(r#"{"kind":"text","text":"hello"}"#).unwrap();
        assert_eq!(e.key, "text");
        assert_eq!(e.text, "hello");
    }

    #[test]
    fn a_lone_string_is_taken_and_named() {
        let e = text_from_payload(r#"{"somethingNobodyPredicted":"hello","count":3}"#).unwrap();
        assert_eq!(e.key, "somethingNobodyPredicted");
        assert_eq!(e.text, "hello");
    }

    #[test]
    fn an_unreadable_payload_fails_rather_than_guessing() {
        let e = text_from_payload(r#"{"a":"one","b":"two"}"#).unwrap_err();
        assert!(e.contains("a (a string)"), "{e}");
        assert!(e.contains("b (a string)"), "{e}");
    }

    #[test]
    fn an_empty_object_fails_rather_than_clearing_the_clipboard() {
        assert!(text_from_payload("{}").is_err());
    }

    #[test]
    fn an_empty_string_is_a_value() {
        let e = text_from_payload(r#"{"content":""}"#).unwrap();
        assert_eq!(e.text, "");
    }

    #[test]
    fn not_json_at_all_says_so_without_quoting_it() {
        let e = text_from_payload("hunter2").unwrap_err();
        assert!(!e.contains("hunter2"), "the error quoted the payload: {e}");
        assert!(e.contains("7 bytes"), "{e}");
    }

    #[test]
    #[ignore = "opens a window and takes the display's clipboard"]
    fn a_round_trip_through_gdk() {
        if std::env::var_os("CORDIAL_CLIPBOARD_LIVE_TEST").is_none() {
            panic!("refusing to take a clipboard without CORDIAL_CLIPBOARD_LIVE_TEST=1");
        }
        cordial_host::host_window::init_wayland().expect("a Wayland compositor to talk to");
        let window =
            cordial_host::host_window::HostWindow::with_canvas("clipboard probe", 320, 200);
        window.present();
        window
            .wait_until_mapped(std::time::Duration::from_secs(5))
            .expect("a mapped window");

        let clipboard = host_clipboard().expect("a display");
        set_host_text("round-trip-probe").expect("set_text");
        let read = host_text(std::time::Duration::from_secs(2));
        println!(
            "is_local={} read={:?}",
            clipboard.is_local(),
            read.as_ref().map(|s| s.len())
        );
        assert_eq!(read.expect("the clipboard to answer"), "round-trip-probe");

        let payload = CString::new(r#"{"content":"published-probe"}"#).unwrap();
        on_payload(payload.as_ptr());
        pump_pending();
        assert_eq!(
            host_text(std::time::Duration::from_secs(2)).expect("the clipboard to answer"),
            "published-probe"
        );

        if let Some(secs) = std::env::var("CORDIAL_CLIPBOARD_LIVE_HOLD")
            .ok()
            .and_then(|s| s.parse().ok())
        {
            let context = gtk4::glib::MainContext::default();
            let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
            while std::time::Instant::now() < until {
                if !context.iteration(false) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        }
    }

    #[test]
    fn member_names_never_carry_values() {
        let v: serde_json::Value = serde_json::from_str(r#"{"a":"hunter2","b":"s3cret"}"#).unwrap();
        let names = member_names(v.as_object().unwrap());
        assert!(!names.contains("hunter2"), "{names}");
        assert!(!names.contains("s3cret"), "{names}");
        assert!(names.contains('a') && names.contains('b'), "{names}");
    }
}
