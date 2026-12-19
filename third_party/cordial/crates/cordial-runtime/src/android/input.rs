use std::ffi::{c_ulong, c_void};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

pub const BUTTON_PRIMARY: i32 = 1;
pub const BUTTON_SECONDARY: i32 = 2;
pub const BUTTON_TERTIARY: i32 = 4;
pub const BUTTON_BACK: i32 = 8;
pub const BUTTON_FORWARD: i32 = 16;

pub fn roblox_mouse_button(android_button: i32) -> Option<i32> {
    match android_button {
        BUTTON_PRIMARY => Some(0),
        BUTTON_SECONDARY => Some(1),
        BUTTON_TERTIARY => Some(2),

        BUTTON_BACK | BUTTON_FORWARD => None,
        _ => None,
    }
}
pub const ACTION_DOWN: i32 = 0;
pub const ACTION_UP: i32 = 1;
pub const ACTION_MOVE: i32 = 2;
pub const ACTION_HOVER_MOVE: i32 = 7;
pub const ACTION_BUTTON_PRESS: i32 = 11;
pub const ACTION_BUTTON_RELEASE: i32 = 12;

pub const ACTION_SCROLL: i32 = 8;

pub const META_SHIFT_ON: i32 = 1;
pub const META_ALT_ON: i32 = 2;
pub const META_CTRL_ON: i32 = 0x1000;
pub const META_CAPS_LOCK_ON: i32 = 0x100000;

pub fn keysym_to_android(keysym: c_ulong) -> Option<i32> {
    let k = keysym as u32;
    Some(match k {
        0x30..=0x39 => 7 + (k - 0x30) as i32,
        0x61..=0x7a => 29 + (k - 0x61) as i32,
        0x41..=0x5a => 29 + (k - 0x41) as i32,

        0xffbe..=0xffc9 => 131 + (k - 0xffbe) as i32,
        0x0020 => 62,
        0xff0d | 0xff8d => 66,
        0xff08 => 67,
        0xff09 => 61,
        0xff1b => 111,
        0xff51 => 21,
        0xff52 => 19,
        0xff53 => 22,
        0xff54 => 20,
        0xffe1 => 59,
        0xffe2 => 60,
        0xffe3 => 113,
        0xffe4 => 114,
        0xffe9 => 57,
        0xffea => 58,
        0xffe5 => 115,
        0xffff => 112,
        0xff50 => 122,
        0xff57 => 123,
        0xff55 => 92,
        0xff56 => 93,
        0xff63 => 124,
        0x002c => 55,
        0x002e => 56,
        0x002f => 76,
        0x003b => 74,
        0x0027 => 75,
        0x0060 => 68,
        0x002d => 69,
        0x003d => 70,
        0x005b => 71,
        0x005d => 72,
        0x005c => 73,
        _ => return None,
    })
}

pub fn keysym_to_char(keysym: c_ulong) -> Option<char> {
    let k = keysym as u32;
    if (0x01000100..=0x0110ffff).contains(&k) {
        return char::from_u32(k - 0x01000000);
    }
    if (0x0020..=0x007e).contains(&k) || (0x00a0..=0x00ff).contains(&k) {
        return char::from_u32(k);
    }
    static FN: std::sync::OnceLock<Option<unsafe extern "C" fn(u32) -> u32>> =
        std::sync::OnceLock::new();
    let f = FN.get_or_init(|| {
        extern "C" {
            fn dlopen(
                filename: *const std::ffi::c_char,
                flag: std::ffi::c_int,
            ) -> *mut std::ffi::c_void;
            fn dlsym(
                handle: *mut std::ffi::c_void,
                symbol: *const std::ffi::c_char,
            ) -> *mut std::ffi::c_void;
        }
        unsafe {
            let lib = dlopen(
                b"libxkbcommon.so.0\0".as_ptr() as *const std::ffi::c_char,
                2,
            );
            if lib.is_null() {
                None
            } else {
                let p = dlsym(
                    lib,
                    b"xkb_keysym_to_utf32\0".as_ptr() as *const std::ffi::c_char,
                );
                if p.is_null() {
                    None
                } else {
                    Some(std::mem::transmute(p))
                }
            }
        }
    });
    if let Some(to_utf32) = f {
        let cp = unsafe { to_utf32(k) };
        if cp != 0 {
            return char::from_u32(cp);
        }
    }
    None
}

pub(crate) fn report_unregistered(name: &'static str) {
    crate::unimplemented::record(crate::unimplemented::Kind::NativeNotRegistered, name);
    static DROPPED: Mutex<Vec<(&'static str, u64)>> = Mutex::new(Vec::new());
    let n = {
        let mut seen = DROPPED.lock().unwrap_or_else(|e| e.into_inner());
        match seen.iter_mut().find(|(k, _)| *k == name) {
            Some((_, count)) => {
                *count += 1;
                *count
            }
            None => {
                seen.push((name, 1));
                1
            }
        }
    };
    let decade = {
        let mut d = 1u64;
        while d < n {
            d = d.saturating_mul(10);
        }
        d == n
    };
    if decade {
        eprintln!(
            "[android] {name} is not registered in the natives table (or was not \
             resolved at load); {n} input event(s) dropped so far, reported at \
             each power of ten. A single line early in startup is the normal \
             race against initializeNativeCode; a line that keeps returning is not."
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn deliver_mouse(
    handle: i64,
    action: i32,
    x: f32,
    y: f32,
    button_state: i32,
    action_button: i32,
    event_time_ms: i64,
    down_time_ms: i64,
) {
    if no_agdk_touch() {
        return;
    }

    if trace_mouse() && action != ACTION_MOVE && action != ACTION_HOVER_MOVE {
        eprintln!(
            "[cordial] onTouchEventNative(action={action}, buttons={button_state}, \
             action_button={action_button})"
        );
    }
    match cordial_linker_sys::game_activity::touch(
        handle,
        action,
        x,
        y,
        button_state,
        action_button,
        event_time_ms,
        down_time_ms,
    ) {
        Ok(Some(consumed)) => super::trace(format_args!(
            "onTouchEventNative(action={action}) -> {consumed}"
        )),
        Ok(None) => report_unregistered("onTouchEventNative"),
        Err(e) => super::trace(format_args!(
            "onTouchEventNative(action={action}) failed: {e}"
        )),
    }
}

pub fn mouse_button_events(press: bool, held_before: i32, button: i32) -> Vec<(i32, i32, i32)> {
    if press {
        let after = held_before | button;
        let mut out = Vec::with_capacity(2);
        if held_before == 0 {
            out.push((ACTION_DOWN, after, 0));
        }
        out.push((ACTION_BUTTON_PRESS, after, button));
        out
    } else {
        let after = held_before & !button;
        let mut out = vec![(ACTION_BUTTON_RELEASE, after, button)];
        if after == 0 {
            out.push((ACTION_UP, after, 0));
        }
        out
    }
}

#[allow(clippy::too_many_arguments)]
pub fn deliver_mouse_button(
    handle: i64,
    press: bool,
    held_before: i32,
    button: i32,
    x: f32,
    y: f32,
    event_time_ms: i64,
    down_time_ms: i64,
) {
    for (action, state, action_button) in mouse_button_events(press, held_before, button) {
        deliver_mouse(
            handle,
            action,
            x,
            y,
            state,
            action_button,
            event_time_ms,
            down_time_ms,
        );
    }
}

fn deliver_scroll(handle: i64, x: f32, y: f32, hscroll: f32, vscroll: f32, event_time_ms: i64) {
    if no_agdk_touch() {
        return;
    }
    match cordial_linker_sys::game_activity::scroll(handle, x, y, hscroll, vscroll, event_time_ms) {
        Ok(Some(consumed)) => super::trace(format_args!(
            "onTouchEventNative(ACTION_SCROLL h={hscroll} v={vscroll}) -> {consumed}"
        )),
        Ok(None) => report_unregistered("onTouchEventNative"),
        Err(e) => super::trace(format_args!(
            "onTouchEventNative(ACTION_SCROLL) failed: {e}"
        )),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyntheticDevice {
    Mouse,
    Finger,
}

fn input_touch_override() -> Option<bool> {
    static OVERRIDE: OnceLock<Option<bool>> = OnceLock::new();
    *OVERRIDE.get_or_init(|| {
        let raw = std::env::var_os("CORDIAL_INPUT_TOUCH");
        parse_touch_override(raw.map(|v| v.to_string_lossy().into_owned()))
    })
}

fn parse_touch_override(value: Option<String>) -> Option<bool> {
    let v = value?;
    let v = v.trim().to_ascii_lowercase();

    if v.is_empty() {
        return None;
    }
    Some(!matches!(v.as_str(), "0" | "false" | "no" | "off"))
}

fn touchscreen_reported(seat_has_touch: bool, no_touch: bool, over: Option<bool>) -> bool {
    if no_touch {
        return false;
    }
    over.unwrap_or(seat_has_touch)
}

pub fn synthetic_device() -> SyntheticDevice {
    if no_touch() {
        return SyntheticDevice::Mouse;
    }
    match input_touch_override() {
        Some(true) => SyntheticDevice::Finger,
        _ => SyntheticDevice::Mouse,
    }
}

const SYNTHETIC_CONTACT: i64 = i64::MIN;

pub fn report_touchscreen(seat_has_touch: bool) {
    let present = touchscreen_reported(seat_has_touch, no_touch(), input_touch_override());
    let why = match (no_touch(), input_touch_override()) {
        (true, _) => "CORDIAL_NO_TOUCH=1",
        (_, Some(_)) => "forced by CORDIAL_INPUT_TOUCH",

        (_, None) => "as the display backend found it",
    };
    println!("[android] touchscreen: {present} ({why}); PlatformParams.isTouchDevice follows");
    TOUCHSCREEN_REPORTED.store(present, Ordering::Release);
    cordial_linker_sys::game_activity::set_touchscreen_present(present);
}

static TOUCHSCREEN_REPORTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub const ACTION_CANCEL: i32 = 3;

pub const ACTION_POINTER_DOWN: i32 = 5;
pub const ACTION_POINTER_UP: i32 = 6;

const ACTION_POINTER_INDEX_SHIFT: u32 = 8;

const TOUCH_DOWN: i32 = 0;
const TOUCH_MOVE: i32 = 1;
const TOUCH_UP: i32 = 2;

const MAX_CONTACTS: usize = 16;

pub use cordial_linker_sys::game_activity::TouchContact;

fn pack_pointer_action(action: i32, index: usize) -> i32 {
    action | ((index as i32) << ACTION_POINTER_INDEX_SHIFT)
}

fn contact_down_action(index: usize) -> i32 {
    if index == 0 {
        ACTION_DOWN
    } else {
        pack_pointer_action(ACTION_POINTER_DOWN, index)
    }
}

fn contact_up_action(index: usize, contacts: usize) -> i32 {
    if contacts <= 1 {
        ACTION_UP
    } else {
        pack_pointer_action(ACTION_POINTER_UP, index)
    }
}

#[derive(Debug, PartialEq)]
struct TouchDispatch {
    action: i32,

    contacts: Vec<TouchContact>,

    down_time_ms: i64,

    pass: Vec<(TouchContact, i32)>,
}

#[derive(Default)]
struct TouchContacts {
    contacts: Vec<(i64, TouchContact)>,
    down_time_ms: i64,
}

impl TouchContacts {
    fn index_of(&self, platform_id: i64) -> Option<usize> {
        self.contacts.iter().position(|(id, _)| *id == platform_id)
    }

    fn free_pointer_id(&self) -> i32 {
        let mut id = 0;
        while self.contacts.iter().any(|(_, c)| c.id == id) {
            id += 1;
        }
        id
    }

    fn snapshot(&self) -> Vec<TouchContact> {
        self.contacts.iter().map(|(_, c)| *c).collect()
    }

    fn down(&mut self, platform_id: i64, x: f32, y: f32, time_ms: i64) -> Option<TouchDispatch> {
        if self.index_of(platform_id).is_some() || self.contacts.len() >= MAX_CONTACTS {
            return None;
        }
        if self.contacts.is_empty() {
            self.down_time_ms = time_ms;
        }
        let contact = TouchContact {
            id: self.free_pointer_id(),
            x,
            y,
        };
        self.contacts.push((platform_id, contact));
        let index = self.contacts.len() - 1;
        Some(TouchDispatch {
            action: contact_down_action(index),
            contacts: self.snapshot(),
            down_time_ms: self.down_time_ms,
            pass: vec![(contact, TOUCH_DOWN)],
        })
    }

    fn motion(&mut self, platform_id: i64, x: f32, y: f32) -> Option<TouchDispatch> {
        let index = self.index_of(platform_id)?;
        self.contacts[index].1.x = x;
        self.contacts[index].1.y = y;
        let contact = self.contacts[index].1;
        Some(TouchDispatch {
            action: ACTION_MOVE,
            contacts: self.snapshot(),
            down_time_ms: self.down_time_ms,
            pass: vec![(contact, TOUCH_MOVE)],
        })
    }

    fn up(&mut self, platform_id: i64) -> Option<TouchDispatch> {
        let index = self.index_of(platform_id)?;
        let contact = self.contacts[index].1;
        let dispatch = TouchDispatch {
            action: contact_up_action(index, self.contacts.len()),

            contacts: self.snapshot(),
            down_time_ms: self.down_time_ms,
            pass: vec![(contact, TOUCH_UP)],
        };
        self.contacts.remove(index);
        Some(dispatch)
    }

    fn cancel(&mut self) -> Option<TouchDispatch> {
        if self.contacts.is_empty() {
            return None;
        }
        let contacts = self.snapshot();
        let dispatch = TouchDispatch {
            action: ACTION_CANCEL,

            pass: contacts.iter().map(|c| (*c, TOUCH_UP)).collect(),
            contacts,
            down_time_ms: self.down_time_ms,
        };
        self.contacts.clear();
        Some(dispatch)
    }
}

static TOUCH: Mutex<Option<TouchContacts>> = Mutex::new(None);

static PASS_INPUT: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

pub fn set_pass_input_native(native: *mut c_void) {
    PASS_INPUT.store(native, std::sync::atomic::Ordering::Relaxed);
}

pub fn touch_down(
    handle: i64,
    platform_id: i64,
    x: f32,
    y: f32,
    surface: (i32, i32),
    time_ms: i64,
) {
    if no_touch() {
        return;
    }
    let dispatch = {
        let mut state = TOUCH.lock().unwrap_or_else(|e| e.into_inner());
        state
            .get_or_insert_with(TouchContacts::default)
            .down(platform_id, x, y, time_ms)
    };
    dispatch_touch(handle, dispatch, surface, time_ms, "down");
}

pub fn touch_motion(
    handle: i64,
    platform_id: i64,
    x: f32,
    y: f32,
    surface: (i32, i32),
    time_ms: i64,
) {
    if no_touch() {
        return;
    }
    let dispatch = {
        let mut state = TOUCH.lock().unwrap_or_else(|e| e.into_inner());
        state
            .get_or_insert_with(TouchContacts::default)
            .motion(platform_id, x, y)
    };
    dispatch_touch(handle, dispatch, surface, time_ms, "motion");
}

pub fn touch_up(handle: i64, platform_id: i64, surface: (i32, i32), time_ms: i64) {
    if no_touch() {
        return;
    }
    let dispatch = {
        let mut state = TOUCH.lock().unwrap_or_else(|e| e.into_inner());
        state
            .get_or_insert_with(TouchContacts::default)
            .up(platform_id)
    };
    dispatch_touch(handle, dispatch, surface, time_ms, "up");
}

pub fn touch_cancel(handle: i64, surface: (i32, i32), time_ms: i64) {
    if no_touch() {
        return;
    }
    let dispatch = {
        let mut state = TOUCH.lock().unwrap_or_else(|e| e.into_inner());
        state.get_or_insert_with(TouchContacts::default).cancel()
    };
    dispatch_touch(handle, dispatch, surface, time_ms, "cancel");
}

fn dispatch_touch(
    handle: i64,
    dispatch: Option<TouchDispatch>,
    surface: (i32, i32),
    time_ms: i64,
    what: &str,
) {
    let Some(d) = dispatch else {
        if trace_touch() {
            eprintln!("[cordial] touch {what} for an unknown contact; dropped");
        }
        return;
    };
    if handle != 0 && !no_agdk_touch() {
        if trace_touch() {
            eprintln!("[cordial] onTouchEventNative(action={:#x}) ...", d.action);
        }
        match cordial_linker_sys::game_activity::touch_multi(
            handle,
            d.action,
            &d.contacts,
            time_ms,
            d.down_time_ms,
        ) {
            Ok(Some(consumed)) => {
                if trace_touch() {
                    eprintln!(
                        "[cordial] onTouchEventNative(action={:#x}, contacts={}) -> {consumed}",
                        d.action,
                        d.contacts.len()
                    );
                }
            }
            Ok(None) => report_unregistered("onTouchEventNative"),
            Err(e) => super::trace(format_args!("onTouchEventNative(touch) failed: {e}")),
        }
    }

    if no_pass_input() {
        return;
    }
    let f = PASS_INPUT.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativePassInput");
        return;
    }
    let (w, h) = surface;
    for (contact, action) in d.pass {
        if trace_touch() {
            eprintln!(
                "[cordial] nativePassInput(id={}, action={action}) ...",
                contact.id
            );
        }

        let r = unsafe {
            cordial_linker_sys::game_activity::pass_input(
                f, contact.id, contact.x, contact.y, action, w, h,
            )
        };
        if trace_touch() {
            eprintln!(
                "[cordial] nativePassInput(id={}, x={}, y={}, action={action}, w={w}, h={h}) \
                 -> {r:?}",
                contact.id, contact.x, contact.y
            );
        }
    }
}

pub fn no_touch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_NO_TOUCH").is_some())
}

pub fn trace_touch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_TRACE_TOUCH").is_some())
}

pub fn deliver_key(
    handle: i64,
    down: bool,
    key_code: i32,
    scan_code: i32,
    meta_state: i32,
    repeat_count: i32,
    unicode_char: i32,
    event_time_ms: i64,
    down_time_ms: i64,
) {
    if no_agdk_key() {
        return;
    }
    let r = cordial_linker_sys::game_activity::key(
        handle,
        down,
        key_code,
        scan_code,
        meta_state,
        repeat_count,
        unicode_char,
        event_time_ms,
        down_time_ms,
    );
    if trace_keys() {
        let result = match &r {
            Ok(Some(_)) => "ok".to_string(),
            Ok(None) => "unregistered".to_string(),
            Err(e) => format!("err:{e}"),
        };
        emit_key_trace("agdk", down, None, Some(key_code), meta_state, &result);
    }
    match r {
        Ok(Some(consumed)) => super::trace(format_args!(
            "onKey{}Native(code={key_code}) -> {consumed}",
            if down { "Down" } else { "Up" }
        )),
        Ok(None) => report_unregistered(if down {
            "onKeyDownNative"
        } else {
            "onKeyUpNative"
        }),
        Err(e) => super::trace(format_args!(
            "onKey{}Native(code={key_code}) failed: {e}",
            if down { "Down" } else { "Up" }
        )),
    }
}

pub fn deliver_surface_redraw(handle: i64) {
    match cordial_linker_sys::game_activity::surface_redraw_needed(handle) {
        Ok(Some(())) => super::trace(format_args!("onSurfaceRedrawNeededNative")),
        Ok(None) => report_unregistered("onSurfaceRedrawNeededNative"),
        Err(e) => super::trace(format_args!("onSurfaceRedrawNeededNative failed: {e}")),
    }
}

static PASS_MOUSE_MOVE: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static PASS_MOUSE_BUTTON: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static PASS_MOUSE_WHEEL: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static PASS_KEY_EVENT: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static PASS_TEXT: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

static SYNC_TEXTBOX: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

static RETURN_PRESSED: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

static RETURN_PRESSED_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn set_return_pressed_native(native: *mut c_void) {
    RETURN_PRESSED.store(native, std::sync::atomic::Ordering::Relaxed);
}

pub fn return_pressed_calls() -> u64 {
    RETURN_PRESSED_CALLS.load(std::sync::atomic::Ordering::Relaxed)
}

static UPDATE_KEYBOARD_SIZE: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

static GET_MOUSE_LOCKED_CENTER: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

static KEYBOARD_REPORTED: Mutex<Option<u32>> = Mutex::new(None);

static GET_TEXTBOX_INFO: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

pub fn set_textbox_info_native(native: *mut c_void) {
    GET_TEXTBOX_INFO.store(native, std::sync::atomic::Ordering::Relaxed);
}

pub fn textbox_info_native() -> *mut c_void {
    GET_TEXTBOX_INFO.load(std::sync::atomic::Ordering::Relaxed)
}

#[allow(clippy::too_many_arguments)]
pub fn set_input_natives(
    mouse_move: *mut c_void,
    mouse_button: *mut c_void,
    mouse_wheel: *mut c_void,
    key_event: *mut c_void,
    pass_text: *mut c_void,
    sync_textbox: *mut c_void,
    update_keyboard_size: *mut c_void,
) {
    PASS_MOUSE_MOVE.store(mouse_move, std::sync::atomic::Ordering::Relaxed);
    PASS_MOUSE_BUTTON.store(mouse_button, std::sync::atomic::Ordering::Relaxed);
    PASS_MOUSE_WHEEL.store(mouse_wheel, std::sync::atomic::Ordering::Relaxed);
    PASS_KEY_EVENT.store(key_event, std::sync::atomic::Ordering::Relaxed);
    PASS_TEXT.store(pass_text, std::sync::atomic::Ordering::Relaxed);
    SYNC_TEXTBOX.store(sync_textbox, std::sync::atomic::Ordering::Relaxed);
    UPDATE_KEYBOARD_SIZE.store(update_keyboard_size, std::sync::atomic::Ordering::Relaxed);
}

static GAMEPAD_CONNECT: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static GAMEPAD_DISCONNECT: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static GAMEPAD_BUTTON: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static GAMEPAD_AXIS: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static GAMEPAD_SUPPORTED_KEY: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static GAMEPAD_SUPPORTED_MOTION: std::sync::atomic::AtomicPtr<c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

#[allow(clippy::too_many_arguments)]
pub fn set_gamepad_natives(
    connect: *mut c_void,
    disconnect: *mut c_void,
    button: *mut c_void,
    axis: *mut c_void,
    supported_key: *mut c_void,
    supported_motion: *mut c_void,
) -> Vec<&'static str> {
    let all = [
        ("nativeGamepadConnectEventWithGamepadType", connect),
        ("nativeGamepadDisconnectEvent", disconnect),
        ("nativeGamepadButtonEvent", button),
        ("nativeGamepadAxisEvent", axis),
        ("nativeSetGamepadSupportedKeyWithGamepadType", supported_key),
        (
            "nativeSetGamepadSupportedMotionWithGamepadType",
            supported_motion,
        ),
    ];
    let missing: Vec<&'static str> = all
        .iter()
        .filter(|(_, p)| p.is_null())
        .map(|(n, _)| *n)
        .collect();
    if !missing.is_empty() {
        return missing;
    }
    GAMEPAD_CONNECT.store(connect, std::sync::atomic::Ordering::Relaxed);
    GAMEPAD_DISCONNECT.store(disconnect, std::sync::atomic::Ordering::Relaxed);
    GAMEPAD_BUTTON.store(button, std::sync::atomic::Ordering::Relaxed);
    GAMEPAD_AXIS.store(axis, std::sync::atomic::Ordering::Relaxed);
    GAMEPAD_SUPPORTED_KEY.store(supported_key, std::sync::atomic::Ordering::Relaxed);
    GAMEPAD_SUPPORTED_MOTION.store(supported_motion, std::sync::atomic::Ordering::Relaxed);
    Vec::new()
}

pub fn gamepad_natives_ready() -> bool {
    !GAMEPAD_CONNECT
        .load(std::sync::atomic::Ordering::Relaxed)
        .is_null()
}

pub fn deliver_gamepad_connect(id: i32, gamepad_type: i32) {
    let f = GAMEPAD_CONNECT.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativeGamepadConnectEventWithGamepadType");
        return;
    }

    let r = unsafe { cordial_linker_sys::game_activity::gamepad_connect(f, id, gamepad_type) };
    if trace_gamepad() {
        eprintln!("[cordial] nativeGamepadConnect(id={id}, type={gamepad_type}) -> {r:?}");
    }
}

pub fn deliver_gamepad_disconnect(id: i32) {
    let f = GAMEPAD_DISCONNECT.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativeGamepadDisconnectEvent");
        return;
    }

    let r = unsafe { cordial_linker_sys::game_activity::gamepad_disconnect(f, id) };
    if trace_gamepad() {
        eprintln!("[cordial] nativeGamepadDisconnect(id={id}) -> {r:?}");
    }
}

const GAMEPAD_VALUE_HELD: i32 = 1;
const GAMEPAD_VALUE_RELEASED: i32 = 0;

pub fn gamepad_button_value(action: i32) -> i32 {
    if action == ACTION_DOWN {
        GAMEPAD_VALUE_HELD
    } else {
        GAMEPAD_VALUE_RELEASED
    }
}

pub fn deliver_gamepad_button(id: i32, key_code: i32, action: i32) {
    let f = GAMEPAD_BUTTON.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativeGamepadButtonEvent");
        return;
    }
    let value = gamepad_button_value(action);

    let r = unsafe { cordial_linker_sys::game_activity::gamepad_button(f, id, key_code, value) };
    if trace_gamepad() {
        eprintln!(
            "[cordial] nativeGamepadButton(id={id}, key={key_code}, action={action}, \
             value={value}) -> {r:?}"
        );
    }
}

pub fn deliver_gamepad_axis(id: i32, axis: i32, x: f32, y: f32, z: f32) {
    let f = GAMEPAD_AXIS.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativeGamepadAxisEvent");
        return;
    }

    let r = unsafe { cordial_linker_sys::game_activity::gamepad_axis(f, id, axis, x, y, z) };
    if trace_gamepad() {
        eprintln!("[cordial] nativeGamepadAxis(id={id}, axis={axis}, {x}, {y}, {z}) -> {r:?}");
    }
}

pub fn deliver_gamepad_supported_key(id: i32, key_code: i32, supported: bool, gamepad_type: i32) {
    let f = GAMEPAD_SUPPORTED_KEY.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativeSetGamepadSupportedKeyWithGamepadType");
        return;
    }

    let r = unsafe {
        cordial_linker_sys::game_activity::gamepad_supported_key(
            f,
            id,
            key_code,
            supported,
            gamepad_type,
        )
    };
    if trace_gamepad() {
        eprintln!(
            "[cordial] nativeSetGamepadSupportedKey(id={id}, key={key_code}, \
             supported={supported}, type={gamepad_type}) -> {r:?}"
        );
    }
}

pub fn deliver_gamepad_supported_motion(
    id: i32,
    axis: i32,
    source: i32,
    supported: bool,
    gamepad_type: i32,
) {
    let f = GAMEPAD_SUPPORTED_MOTION.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativeSetGamepadSupportedMotionWithGamepadType");
        return;
    }

    let r = unsafe {
        cordial_linker_sys::game_activity::gamepad_supported_motion(
            f,
            id,
            axis,
            source,
            supported,
            gamepad_type,
        )
    };
    if trace_gamepad() {
        eprintln!(
            "[cordial] nativeSetGamepadSupportedMotion(id={id}, axis={axis}, source={source}, \
             supported={supported}, type={gamepad_type}) -> {r:?}"
        );
    }
}

pub fn trace_gamepad() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_TRACE_GAMEPAD").is_some())
}

pub fn set_mouse_lock_native(native: *mut c_void) {
    GET_MOUSE_LOCKED_CENTER.store(native, std::sync::atomic::Ordering::Relaxed);
}

pub static FAKE_ENGINE_LOCK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn engine_wants_pointer_lock() -> Option<bool> {
    match FAKE_ENGINE_LOCK.load(std::sync::atomic::Ordering::Relaxed) {
        1 => return Some(false),
        2 => return Some(true),
        _ => {}
    }
    let f = GET_MOUSE_LOCKED_CENTER.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        return None;
    }

    static FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if FAILED.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }

    match unsafe {
        cordial_linker_sys::game_activity::call_static_bare_bool(
            f,
            "com/roblox/engine/jni/NativeInputInterface",
        )
    } {
        Ok(v) => {
            if trace_mouse() {
                static LAST: Mutex<Option<bool>> = Mutex::new(None);
                let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
                if *last != Some(v) {
                    *last = Some(v);
                    eprintln!("[cordial] nativeGetMainWindowIsMouseLockedCenter() -> {v}");
                }
            }
            Some(v)
        }
        Err(e) => {
            FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
            eprintln!(
                "[cordial] nativeGetMainWindowIsMouseLockedCenter() failed ({e}); \
                 not asking again this session. Pointer capture now depends on the \
                 mouse button alone."
            );
            None
        }
    }
}

pub fn report_keyboard_state(current_geometry: (i32, i32)) {
    if !keyboard_report_enabled() {
        return;
    }
    let f = UPDATE_KEYBOARD_SIZE.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        return;
    }
    let generation = cordial_linker_sys::game_activity::textbox_generation();
    {
        let mut seen = KEYBOARD_REPORTED.lock().unwrap_or_else(|e| e.into_inner());
        if *seen == Some(generation) {
            return;
        }
        *seen = Some(generation);
    }

    let (w, h) = current_geometry;

    let r =
        unsafe { cordial_linker_sys::game_activity::update_keyboard_size(f, false, 0, h, w, 0) };
    if trace_text() {
        eprintln!("[cordial] updateKeyboardSize(visible=false, x=0, y={h}, w={w}, h=0) -> {r:?}");
    }
}

fn evdev_is_text_key(code: i32) -> bool {
    matches!(code, 2..=13 | 16..=27 | 30..=41 | 44..=53 | 57)
}

fn keys_to_game_while_typing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_KEYS_TO_GAME_WHILE_TYPING").is_some())
}

const PUMP_STALL_MS: u64 = 1000;

fn pump_gap_is_a_stall(gap_ms: u64, since_first_pump_ms: u64) -> bool {
    gap_ms >= PUMP_STALL_MS && since_first_pump_ms >= 60_000
}

pub fn note_pump_tick() {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    static LAST_MS: AtomicU64 = AtomicU64::new(u64::MAX);
    let start = *START.get_or_init(std::time::Instant::now);
    let now = start.elapsed().as_millis() as u64;
    let last = LAST_MS.swap(now, Ordering::Relaxed);
    if last != u64::MAX && pump_gap_is_a_stall(now.saturating_sub(last), now) {
        eprintln!(
            "[cordial] input pump: the loop that delivers input did not run for {} ms; keys and \
             mouse that arrived meanwhile were queued and are being delivered now, none were dropped{}",
            now - last,
            pump_phase_note(now - last)
        );
    }
}

static LAST_PUMP_GTK_MS: AtomicU64 = AtomicU64::new(0);
static LAST_PUMP_TOTAL_MS: AtomicU64 = AtomicU64::new(0);

pub fn note_pump_phases(gtk_ms: u64, total_ms: u64) {
    LAST_PUMP_GTK_MS.store(gtk_ms, Ordering::Relaxed);
    LAST_PUMP_TOTAL_MS.store(total_ms, Ordering::Relaxed);
}

fn pump_phase_note(gap_ms: u64) -> String {
    pump_phase_sentence(
        gap_ms,
        LAST_PUMP_GTK_MS.load(Ordering::Relaxed),
        LAST_PUMP_TOTAL_MS.load(Ordering::Relaxed),
    )
}

fn pump_phase_sentence(gap_ms: u64, gtk_ms: u64, total_ms: u64) -> String {
    format!(
        "; the pump before it ran for {total_ms} ms ({gtk_ms} ms of that in GTK's main loop), \
         so {} ms of the gap were outside the pump",
        gap_ms.saturating_sub(total_ms)
    )
}
pub fn pass_key_event(down: bool, evdev_code: i32, modifiers: i32) {
    if no_pass_key() {
        return;
    }

    let would_suppress = !keys_to_game_while_typing()
        && evdev_is_text_key(evdev_code)
        && cordial_linker_sys::game_activity::focused_textbox().is_some();

    let release_of_a_forwarded_press = !down && take_forwarded_press(evdev_code);

    if would_suppress && !release_of_a_forwarded_press {
        track_key_held(down, evdev_code);
        if trace_keys() {
            emit_key_trace(
                "native",
                down,
                Some(evdev_code),
                None,
                modifiers,
                "suppressed",
            );
        }
        if trace_text() {
            eprintln!(
                "[cordial] pass_key_event suppressed: code={evdev_code} down={down} \
                 (a text box has focus and would eat this)"
            );
        }
        return;
    }
    if down {
        remember_forwarded_press(evdev_code);
    }
    if trace_text() && release_of_a_forwarded_press && would_suppress {
        eprintln!(
            "[cordial] pass_key_event code={evdev_code} up: forwarded anyway, \
             its press reached the engine before the box took focus"
        );
    }
    track_key_held(down, evdev_code);
    let key_code = evdev_code;
    let f = PASS_KEY_EVENT.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        if trace_keys() {
            emit_key_trace(
                "native",
                down,
                Some(evdev_code),
                None,
                modifiers,
                "unregistered",
            );
        }
        report_unregistered("nativePassKeyEvent");
        return;
    }

    let r = unsafe {
        cordial_linker_sys::game_activity::pass_key_event(f, down, key_code, modifiers, false)
    };
    if trace_keys() {
        let result = match &r {
            Ok(()) => "ok".to_string(),
            Err(e) => format!("err:{e}"),
        };
        emit_key_trace("native", down, Some(evdev_code), None, modifiers, &result);
    }
    super::trace(format_args!(
        "nativePassKeyEvent(down={down}, keyCode={key_code}, modifiers={modifiers:#x}) -> {r:?}"
    ));

    if trace_text() {
        eprintln!(
            "[cordial] pass_key_event down={down} code={key_code} mods={modifiers:#x} \
             focus={:?} gen={}",
            cordial_linker_sys::game_activity::focused_textbox(),
            cordial_linker_sys::game_activity::textbox_generation(),
        );
    }
}

static KEYS_HELD: Mutex<Vec<i32>> = Mutex::new(Vec::new());

static FORWARDED_PRESSES: Mutex<Vec<i32>> = Mutex::new(Vec::new());

fn remember_forwarded_press(evdev_code: i32) {
    let mut sent = FORWARDED_PRESSES.lock().unwrap_or_else(|e| e.into_inner());
    if !sent.contains(&evdev_code) {
        sent.push(evdev_code);
    }
}

fn take_forwarded_press(evdev_code: i32) -> bool {
    let mut sent = FORWARDED_PRESSES.lock().unwrap_or_else(|e| e.into_inner());
    match sent.iter().position(|&c| c == evdev_code) {
        Some(i) => {
            sent.remove(i);
            true
        }
        None => false,
    }
}

fn track_key_held(down: bool, evdev_code: i32) {
    let mut held = KEYS_HELD.lock().unwrap_or_else(|e| e.into_inner());
    if down {
        if !held.contains(&evdev_code) {
            held.push(evdev_code);
        }
    } else {
        held.retain(|&c| c != evdev_code);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThrottleWhen {
    Visible,
    Unfocused,
    Off,
}

pub fn throttle_policy() -> ThrottleWhen {
    match throttle_cell().load(std::sync::atomic::Ordering::Relaxed) {
        1 => ThrottleWhen::Unfocused,
        2 => ThrottleWhen::Off,
        _ => ThrottleWhen::Visible,
    }
}

fn throttle_cell() -> &'static std::sync::atomic::AtomicU8 {
    static POLICY: std::sync::OnceLock<std::sync::atomic::AtomicU8> = std::sync::OnceLock::new();
    POLICY.get_or_init(|| {
        std::sync::atomic::AtomicU8::new(match std::env::var("CORDIAL_THROTTLE").as_deref() {
            Ok("unfocused") => 1,
            Ok("off") => 2,
            _ => 0,
        })
    })
}

pub fn set_throttle_policy(policy: ThrottleWhen) {
    let code = match policy {
        ThrottleWhen::Visible => 0,
        ThrottleWhen::Unfocused => 1,
        ThrottleWhen::Off => 2,
    };
    throttle_cell().store(code, std::sync::atomic::Ordering::Relaxed);
}

pub fn keepalive_wanted(
    policy: ThrottleWhen,
    focused: Option<bool>,
    visible: Option<bool>,
) -> bool {
    match policy {
        ThrottleWhen::Off => true,
        ThrottleWhen::Unfocused => focused != Some(false),

        ThrottleWhen::Visible => visible != Some(false) || focused == Some(true),
    }
}

pub fn idle_keepalive() {
    let any_held = !KEYS_HELD
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_empty();
    if !any_held {
        return;
    }
    if let Some((x, y)) = mouse_last_position() {
        pass_mouse_move_delta(x, y, 0.0, 0.0);
    }
}

#[derive(Debug, Default)]
pub struct NewGameSeed {
    seen_bumps: u32,
    since: Option<std::time::Instant>,
    sent: u32,
}

pub const NEW_GAME_SEED_SECONDS: u64 = 8;

pub const NEW_GAME_SEED_INTERVAL_MS: u64 = 250;

#[derive(Debug, PartialEq, Eq)]
pub enum SeedDue {
    No,

    First,
    Again,
}

impl NewGameSeed {
    pub const fn new() -> Self {
        Self {
            seen_bumps: 0,
            since: None,
            sent: 0,
        }
    }

    pub fn due(&mut self, bumps: u32, now: std::time::Instant) -> SeedDue {
        if bumps != self.seen_bumps {
            self.seen_bumps = bumps;
            self.since = Some(now);
            self.sent = 0;
        }
        let Some(since) = self.since else {
            return SeedDue::No;
        };
        let elapsed = now.saturating_duration_since(since).as_millis() as u64;

        if elapsed >= NEW_GAME_SEED_SECONDS * 1000 + NEW_GAME_SEED_INTERVAL_MS {
            return SeedDue::No;
        }

        let owed = elapsed / NEW_GAME_SEED_INTERVAL_MS + 1;
        if u64::from(self.sent) >= owed {
            return SeedDue::No;
        }
        let first = self.sent == 0;
        self.sent = owed as u32;
        if first {
            SeedDue::First
        } else {
            SeedDue::Again
        }
    }
}

static GAME_SEED_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_game_seed(on: bool) {
    GAME_SEED_ON.store(on, Ordering::Release);
}

fn game_seed_enabled() -> bool {
    static ENV_OFF: OnceLock<bool> = OnceLock::new();
    !*ENV_OFF.get_or_init(|| std::env::var_os("CORDIAL_NO_GAME_SEED").is_some())
        && GAME_SEED_ON.load(Ordering::Acquire)
}

pub fn seed_pointer_for_new_game(first: bool) -> bool {
    seed_pointer_on(super::canvas_size(), first)
}

fn seed_pointer_on(canvas: (i32, i32), first: bool) -> bool {
    if !game_seed_enabled() {
        return false;
    }
    let seen = pointer_seen_at();
    let touch = TOUCHSCREEN_REPORTED.load(Ordering::Acquire);
    let Some((x, y)) = seed_position(seen, touch, canvas) else {
        return false;
    };
    if first {
        let at = if seen.is_some() {
            ""
        } else {
            " (no pointer seen yet: the window centre)"
        };
        println!(
            "[android] a game is starting: handing the engine pointer hovers at ({x:.0}, {y:.0}){at} so its \
             input state is not left at the phone default (#29)"
        );
    }

    send_mouse_move(x, y, 0.0, 0.0);
    true
}

fn seed_position(
    seen: Option<(f32, f32)>,
    touch_reported: bool,
    canvas: (i32, i32),
) -> Option<(f32, f32)> {
    if seen.is_some() {
        return seen;
    }
    let (w, h) = canvas;
    (!touch_reported && w > 0 && h > 0).then(|| (w as f32 / 2.0, h as f32 / 2.0))
}

pub fn return_pressed(which: i64) {
    let n = RETURN_PRESSED_CALLS.fetch_add(1, Ordering::Relaxed) + 1;
    let synthetic = which == cordial_linker_sys::game_activity::SYNTHETIC_TEXTBOX_HANDLE;
    if trace_text() {
        let spec = cordial_linker_sys::game_activity::focused_textbox_info();
        eprintln!(
            "[cordial] return pressed #{n} handle={which}{} multiline={} returnKeyType={} \
             manualFocusRelease={}",
            if synthetic { " (synthetic)" } else { "" },
            spec.map_or(-1, |i| i.multiline),
            spec.map_or(-1, |i| i.return_key_type),
            spec.map_or(-1, |i| i.manual_focus_release),
        );
    }
    if synthetic {
        if trace_text() {
            eprintln!("[cordial] nativeReturnPressedFromOnScreenKeyboard not sent: synthetic box");
        }
        return;
    }
    let f = RETURN_PRESSED.load(Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativeReturnPressedFromOnScreenKeyboard");
        return;
    }

    let r = unsafe { cordial_linker_sys::game_activity::return_pressed(f, which) };
    if trace_text() {
        eprintln!("[cordial] nativeReturnPressedFromOnScreenKeyboard({which}) -> {r:?}");
    }

    if r.is_ok() && finish_text_after_return(spec_release_flag(), return_passtext_enabled()) {
        let pass = PASS_TEXT.load(Ordering::Relaxed);
        if pass.is_null() {
            report_unregistered("nativePassText");
        } else {
            let (text, caret) = text_buffer_snapshot();

            let p = unsafe {
                cordial_linker_sys::game_activity::pass_text(pass, which, &text, true, caret)
            };
            if trace_text() {
                eprintln!(
                    "[cordial] nativePassText({which}, <{} bytes>, finished=true) -> {p:?}",
                    text.len()
                );
            }
        }
    }
}

fn spec_release_flag() -> Option<i32> {
    cordial_linker_sys::game_activity::focused_textbox_info().map(|i| i.manual_focus_release)
}

fn return_passtext_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CORDIAL_RETURN_PASSTEXT").map_or(true, |v| v != "0"))
}

fn finish_text_after_return(manual_focus_release: Option<i32>, enabled: bool) -> bool {
    enabled && manual_focus_release.unwrap_or(0) == 0
}

fn evdev_is_enter(code: i32) -> bool {
    matches!(code, 28 | 96)
}

fn enter_belongs_to_editor(
    evdev: i32,
    box_focused: bool,
    multiline: bool,
    can_return: bool,
) -> bool {
    evdev_is_enter(evdev) && box_focused && (multiline || can_return)
}

static WITHHELD_ENTERS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

pub fn editor_consumes_enter(down: bool, evdev: i32) -> bool {
    if !evdev_is_enter(evdev) || keys_to_game_while_typing() {
        return false;
    }
    let consumed = if down {
        let spec = cordial_linker_sys::game_activity::focused_textbox_info();
        let take = enter_belongs_to_editor(
            evdev,
            cordial_linker_sys::game_activity::focused_textbox().is_some(),
            spec.is_some_and(|i| i.multiline != 0),
            !RETURN_PRESSED.load(Ordering::Relaxed).is_null(),
        );
        if take {
            let mut w = WITHHELD_ENTERS.lock().unwrap_or_else(|e| e.into_inner());
            if !w.contains(&evdev) {
                w.push(evdev);
            }
        }
        take
    } else {
        let mut w = WITHHELD_ENTERS.lock().unwrap_or_else(|e| e.into_inner());
        match w.iter().position(|&c| c == evdev) {
            Some(i) => {
                w.remove(i);
                true
            }
            None => false,
        }
    };
    if consumed {
        if trace_keys() {
            emit_key_trace(
                "wayland",
                down,
                Some(evdev),
                None,
                0,
                "withheld: the editor owns Enter",
            );
        }
        if trace_text() {
            eprintln!("[cordial] Enter code={evdev} down={down} withheld from the engine: the editor owns it");
        }
    }
    consumed
}

pub fn pass_text(which: i64, text: &str, cursor: i32) {
    echo_guard(|g| g.note_sent(text, std::time::Instant::now()));

    let sync = SYNC_TEXTBOX.load(std::sync::atomic::Ordering::Relaxed);
    if !sync.is_null() {
        if let Err(e) =
            unsafe { cordial_linker_sys::game_activity::sync_textbox(sync, text, cursor) }
        {
            if trace_text() {
                eprintln!("[cordial] syncTextbox failed: {e}");
            }
        }
    }

    static PASS_TEXT_ON_KEY: OnceLock<bool> = OnceLock::new();
    let f = if *PASS_TEXT_ON_KEY
        .get_or_init(|| std::env::var_os("CORDIAL_PASS_TEXT_ON_KEY").is_some())
    {
        PASS_TEXT.load(std::sync::atomic::Ordering::Relaxed)
    } else {
        std::ptr::null_mut()
    };
    if !f.is_null() {
        static PASS_TEXT_FLAG: OnceLock<bool> = OnceLock::new();
        let flag =
            *PASS_TEXT_FLAG.get_or_init(|| std::env::var_os("CORDIAL_PASSTEXT_FLAG").is_some());

        if let Err(e) =
            unsafe { cordial_linker_sys::game_activity::pass_text(f, which, text, flag, cursor) }
        {
            if trace_text() {
                eprintln!("[cordial] passText failed: {e}");
            }
        }
    }
    if trace_text() {
        eprintln!(
            "[cordial] text -> {} caret={cursor} sync={} passText={}",
            redacted(text),
            !sync.is_null(),
            !f.is_null()
        );
    }
}

const NO_MOUSE_POSITION: u64 = u64::MAX;
static MOUSE_LAST: AtomicU64 = AtomicU64::new(NO_MOUSE_POSITION);

fn pack_mouse_position(x: f32, y: f32) -> u64 {
    ((x.to_bits() as u64) << 32) | y.to_bits() as u64
}

fn unpack_mouse_position(position: u64) -> (f32, f32) {
    (
        f32::from_bits((position >> 32) as u32),
        f32::from_bits(position as u32),
    )
}

fn mouse_last_position() -> Option<(f32, f32)> {
    let position = MOUSE_LAST.load(Ordering::Acquire);
    (position != NO_MOUSE_POSITION).then(|| unpack_mouse_position(position))
}

static POINTER_SEEN_AT: AtomicU64 = AtomicU64::new(NO_MOUSE_POSITION);

fn pointer_seen_at() -> Option<(f32, f32)> {
    let position = POINTER_SEEN_AT.load(Ordering::Acquire);
    (position != NO_MOUSE_POSITION).then(|| unpack_mouse_position(position))
}

static PENDING_UNLOCKED_DELTA: AtomicU64 = AtomicU64::new(NO_MOUSE_POSITION);

pub fn reset_mouse_delta() {
    MOUSE_LAST.store(NO_MOUSE_POSITION, Ordering::Release);
}

pub fn forget_pending_unlocked_delta() {
    PENDING_UNLOCKED_DELTA.store(NO_MOUSE_POSITION, Ordering::Release);
}

fn mouse_delta(x: f32, y: f32) -> (f32, f32) {
    let previous = MOUSE_LAST.swap(pack_mouse_position(x, y), Ordering::AcqRel);
    if previous == NO_MOUSE_POSITION {
        (0.0, 0.0)
    } else {
        let (px, py) = unpack_mouse_position(previous);
        (x - px, y - py)
    }
}

pub fn accumulate_unlocked_delta(dx: f32, dy: f32) {
    let previous = PENDING_UNLOCKED_DELTA.load(Ordering::Acquire);
    let (px, py) = if previous == NO_MOUSE_POSITION {
        (0.0, 0.0)
    } else {
        unpack_mouse_position(previous)
    };
    PENDING_UNLOCKED_DELTA.store(pack_mouse_position(px + dx, py + dy), Ordering::Release);
}

fn take_pending_unlocked_delta() -> Option<(f32, f32)> {
    let previous = PENDING_UNLOCKED_DELTA.swap(NO_MOUSE_POSITION, Ordering::AcqRel);
    (previous != NO_MOUSE_POSITION).then(|| unpack_mouse_position(previous))
}

fn resolve_mouse_delta(pending: Option<(f32, f32)>, from_position_diff: (f32, f32)) -> (f32, f32) {
    pending.unwrap_or(from_position_diff)
}

pub fn pass_mouse_move(x: f32, y: f32) {
    let from_position_diff = mouse_delta(x, y);
    let (dx, dy) = resolve_mouse_delta(take_pending_unlocked_delta(), from_position_diff);
    pass_mouse_move_delta(x, y, dx, dy);
}

pub fn pass_mouse_move_delta(x: f32, y: f32, dx: f32, dy: f32) {
    POINTER_SEEN_AT.store(pack_mouse_position(x, y), Ordering::Release);
    send_mouse_move(x, y, dx, dy);
}

fn send_mouse_move(x: f32, y: f32, dx: f32, dy: f32) {
    let f = PASS_MOUSE_MOVE.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativePassMouseMove");
        return;
    }

    let r = unsafe { cordial_linker_sys::game_activity::pass_mouse_move(f, x, y, dx, dy) };
    if trace_mouse() {
        eprintln!("[cordial] nativePassMouseMove(x={x}, y={y}, dx={dx}, dy={dy}) -> {r:?}");
    }
}

pub fn pass_mouse_button(x: f32, y: f32, down: bool, android_button: i32) {
    let Some(button) = roblox_mouse_button(android_button) else {
        return;
    };
    let f = PASS_MOUSE_BUTTON.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativePassMouseButton");
        return;
    }

    let r = unsafe { cordial_linker_sys::game_activity::pass_mouse_button(f, x, y, down, button) };
    if trace_mouse() {
        eprintln!(
            "[cordial] nativePassMouseButton(x={x}, y={y}, down={down}, \
             android={android_button}, roblox={button}) -> {r:?}"
        );
    }
}

pub fn wheel(handle: i64, x: f32, y: f32, hscroll: f32, vscroll: f32, event_time_ms: i64) {
    let scale = wheel_scale();
    let (h, v) = (hscroll * scale, vscroll * scale);
    if handle != 0 {
        deliver_scroll(handle, x, y, h, v, event_time_ms);
    }
    let f = PASS_MOUSE_WHEEL.load(std::sync::atomic::Ordering::Relaxed);
    if f.is_null() {
        report_unregistered("nativePassMouseWheel");
    }

    let passed = (!f.is_null())
        .then(|| unsafe { cordial_linker_sys::game_activity::pass_mouse_wheel(f, x, y, v) });
    if trace_wheel() {
        eprintln!(
            "[cordial] nativePassMouseWheel(x={x}, y={y}, delta={v}) -> {passed:?}; \
             AGDK ACTION_SCROLL h={h} v={v} handle={handle}"
        );
    }
}

fn wheel_scale() -> f32 {
    static SCALE: OnceLock<f32> = OnceLock::new();
    *SCALE.get_or_init(|| {
        let Some(v) = std::env::var_os("CORDIAL_WHEEL_SCALE") else {
            return 1.0;
        };
        match v.to_string_lossy().trim().parse::<f32>() {
            Ok(f) if f.is_finite() && f != 0.0 => f,
            _ => {
                eprintln!(
                    "[cordial] CORDIAL_WHEEL_SCALE={} is not a non-zero number; using 1.0",
                    v.to_string_lossy()
                );
                1.0
            }
        }
    })
}

pub fn trace_mouse() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_TRACE_MOUSE").is_some())
}

pub fn trace_wheel() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_TRACE_WHEEL").is_some())
}

fn no_agdk_touch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_NO_AGDK_TOUCH").is_some())
}

fn no_pass_input() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_NO_PASS_INPUT").is_some())
}

fn no_agdk_key() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();

    *ON.get_or_init(|| std::env::var_os("CORDIAL_AGDK_KEY").is_none())
}

fn no_pass_key() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_NO_PASS_KEY").is_some())
}

pub fn keyboard_report_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_KEYBOARD_REPORT").is_some())
}

pub fn trace_text() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_TRACE_TEXT").is_some())
}

pub fn trace_keys() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_TRACE_KEYS").is_some())
}

fn key_trace_line(
    path: &str,
    down: bool,
    evdev: Option<i32>,
    android: Option<i32>,
    mods: i32,
    result: &str,
    held: &[i32],
    t_ms: u128,
) -> String {
    let n = |v: Option<i32>| v.map_or_else(|| "-".to_string(), |v| v.to_string());
    let held: Vec<String> = held.iter().map(|c| c.to_string()).collect();
    format!(
        "[cordial] key path={path} down={} evdev={} android={} mods={mods:#x} \
         result={result} held=[{}] t={t_ms}",
        down as u8,
        n(evdev),
        n(android),
        held.join(","),
    )
}

fn emit_key_trace(
    path: &str,
    down: bool,
    evdev: Option<i32>,
    android: Option<i32>,
    mods: i32,
    result: &str,
) {
    static T0: OnceLock<std::time::Instant> = OnceLock::new();
    let t = T0
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis();
    let held = KEYS_HELD.lock().unwrap_or_else(|e| e.into_inner()).clone();
    eprintln!(
        "{}",
        key_trace_line(path, down, evdev, android, mods, result, &held, t)
    );
}

pub fn trace_gated_key(down: bool, evdev: i32) {
    if trace_keys() {
        emit_key_trace("gate", down, Some(evdev), None, 0, "gated");
    }
}

fn trace_text_contents() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_TRACE_TEXT_SHOW_PASSWORDS").is_some())
}

pub fn redacted(text: &str) -> String {
    if trace_text_contents() {
        format!("{text:?}")
    } else {
        format!("<{} bytes, {} chars>", text.len(), text.chars().count())
    }
}

pub fn is_paste_shortcut(keysym: c_ulong, meta: i32) -> bool {
    let ctrl_only = meta & META_CTRL_ON != 0 && meta & (META_SHIFT_ON | META_ALT_ON) == 0;
    ctrl_only && (keysym == 'v' as c_ulong || keysym == 'V' as c_ulong)
}

static TEXT_BUFFER: Mutex<TextField> = Mutex::new(TextField::new());

struct TextField {
    text: String,
    caret: usize,
}

impl TextField {
    const fn new() -> Self {
        TextField {
            text: String::new(),
            caret: 0,
        }
    }

    fn byte_offset(&self) -> usize {
        self.text
            .char_indices()
            .nth(self.caret)
            .map(|(i, _)| i)
            .unwrap_or(self.text.len())
    }

    fn len_chars(&self) -> usize {
        self.text.chars().count()
    }

    fn seed(&mut self, text: String) {
        self.caret = text.chars().count();
        self.text = text;
    }

    fn seed_with_caret(&mut self, text: String, caret_chars: i32) {
        let len = text.chars().count();
        self.caret = caret_chars.max(0) as usize;
        if self.caret > len {
            self.caret = len;
        }
        self.text = text;
    }

    fn insert(&mut self, s: &str) {
        let at = self.byte_offset();
        self.text.insert_str(at, s);
        self.caret += s.chars().count();
    }

    fn backspace(&mut self) -> bool {
        if self.caret == 0 {
            return false;
        }
        self.caret -= 1;
        let at = self.byte_offset();
        self.text.remove(at);
        true
    }

    fn delete(&mut self) -> bool {
        if self.caret >= self.len_chars() {
            return false;
        }
        let at = self.byte_offset();
        self.text.remove(at);
        true
    }

    fn move_caret(&mut self, to: Caret) -> bool {
        let before = self.caret;
        self.caret = match to {
            Caret::Left => self.caret.saturating_sub(1),
            Caret::Right => (self.caret + 1).min(self.len_chars()),
            Caret::Home => 0,
            Caret::End => self.len_chars(),
        };
        self.caret != before
    }

    fn delete_surrounding(&mut self, before: usize, after: usize) -> bool {
        let caret_byte = self.byte_offset();

        let start = if before == 0 {
            caret_byte
        } else {
            let want = caret_byte.saturating_sub(before);

            (want..=caret_byte)
                .find(|&i| self.text.is_char_boundary(i))
                .unwrap_or(caret_byte)
        };
        let end = if after == 0 {
            caret_byte
        } else {
            let want = (caret_byte + after).min(self.text.len());
            (caret_byte..=want)
                .rev()
                .find(|&i| self.text.is_char_boundary(i))
                .unwrap_or(caret_byte)
        };
        if start == end {
            return false;
        }

        let removed_chars_before_caret = self.text[start..caret_byte].chars().count();
        self.text.replace_range(start..end, "");
        self.caret = self.caret.saturating_sub(removed_chars_before_caret);
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Caret {
    Left,
    Right,
    Home,
    End,
}

static TEXT_GENERATION: Mutex<Option<u32>> = Mutex::new(None);

static TEXT_REVISION: AtomicU64 = AtomicU64::new(0);

pub enum Edit<'a> {
    Insert(&'a str),

    InsertLines(&'a str),
    Backspace,
    Delete,
    Move(Caret),

    DeleteSurrounding {
        before_bytes: usize,
        after_bytes: usize,
    },
}

fn reseed_if_needed(buf: &mut TextField) {
    let generation = cordial_linker_sys::game_activity::textbox_generation();
    let mut seen = TEXT_GENERATION.lock().unwrap_or_else(|e| e.into_inner());
    if *seen != Some(generation) {
        if trace_text() {
            eprintln!(
                "[cordial] textbox reseed gen={generation} ime_gen={} ime_len={} showkb_len={}",
                cordial_linker_sys::game_activity::ime_state_generation(),
                cordial_linker_sys::game_activity::ime_state_text()
                    .chars()
                    .count(),
                cordial_linker_sys::game_activity::textbox_text()
                    .chars()
                    .count(),
            );
        }
        if cordial_linker_sys::game_activity::ime_state_generation() > 0 {
            let text = cordial_linker_sys::game_activity::ime_state_text();
            let (_, selection_end) = cordial_linker_sys::game_activity::ime_state_selection();
            buf.seed_with_caret(text, selection_end);
        } else {
            buf.seed(cordial_linker_sys::game_activity::textbox_text());
        }
        *seen = Some(generation);
        TEXT_REVISION.fetch_add(1, Ordering::Relaxed);
    }
}

pub fn edit_text_buffer(edit: Edit<'_>) -> Option<(String, i32)> {
    let mut buf = TEXT_BUFFER.lock().unwrap_or_else(|e| e.into_inner());
    reseed_if_needed(&mut buf);

    let changed = match edit {
        Edit::Insert(s) => {
            if s.is_empty() || s.chars().any(|c| c.is_control()) {
                false
            } else {
                buf.insert(s);
                true
            }
        }
        Edit::InsertLines(s) => {
            if s.is_empty() || s.chars().any(|c| c.is_control() && c != '\n') {
                false
            } else {
                buf.insert(s);
                true
            }
        }
        Edit::Backspace => buf.backspace(),
        Edit::Delete => buf.delete(),
        Edit::Move(to) => buf.move_caret(to),
        Edit::DeleteSurrounding {
            before_bytes,
            after_bytes,
        } => buf.delete_surrounding(before_bytes, after_bytes),
    };

    changed.then(|| {
        TEXT_REVISION.fetch_add(1, Ordering::Relaxed);
        (buf.text.clone(), buf.caret as i32)
    })
}

pub fn flatten_for_field(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .map(|c| if c.is_control() && c != '\n' { ' ' } else { c })
        .collect()
}

fn compose_replacement(
    field: &mut TextField,
    text: &str,
    replace_all: bool,
    max_bytes: usize,
) -> Result<(), String> {
    if text.len() > max_bytes {
        return Err(format!("{} bytes; the limit is {max_bytes}", text.len()));
    }
    let flattened = flatten_for_field(text);
    if replace_all {
        field.delete_surrounding(1 << 30, 1 << 30);
    }
    if !flattened.is_empty() {
        field.insert(&flattened);
    }
    Ok(())
}

fn replace_if_focused(
    focused: Option<i64>,
    field: &mut TextField,
    text: &str,
    replace_all: bool,
    max_bytes: usize,
) -> Result<usize, String> {
    if focused.is_none() {
        return Ok(0);
    }
    compose_replacement(field, text, replace_all, max_bytes)?;
    Ok(field.len_chars())
}

pub fn devctl_replace_text(
    text: &str,
    replace_all: bool,
    max_bytes: usize,
) -> Result<Option<(i64, String, i32)>, String> {
    let focused = cordial_linker_sys::game_activity::focused_textbox();
    let mut buf = TEXT_BUFFER.lock().unwrap_or_else(|e| e.into_inner());
    reseed_if_needed(&mut buf);
    let n = replace_if_focused(focused, &mut buf, text, replace_all, max_bytes)?;
    if n == 0 {
        return Ok(None);
    }
    TEXT_REVISION.fetch_add(1, Ordering::Relaxed);
    Ok(Some((
        focused.expect("replace_if_focused only returns non-zero when focused is Some"),
        buf.text.clone(),
        buf.caret as i32,
    )))
}

pub fn text_buffer_revision() -> u64 {
    TEXT_REVISION.load(Ordering::Relaxed)
}

pub fn text_buffer_snapshot() -> (String, i32) {
    let mut buf = TEXT_BUFFER.lock().unwrap_or_else(|e| e.into_inner());
    reseed_if_needed(&mut buf);
    (buf.text.clone(), buf.caret as i32)
}

pub fn text_buffer_peek() -> (String, i32) {
    let buf = TEXT_BUFFER.lock().unwrap_or_else(|e| e.into_inner());
    (buf.text.clone(), buf.caret as i32)
}

pub fn adopt_editor_text(text: &str, caret: i32) {
    let mut buf = TEXT_BUFFER.lock().unwrap_or_else(|e| e.into_inner());
    let caret = caret.max(0) as usize;
    let caret = caret.min(text.chars().count());
    if buf.text == text && buf.caret == caret {
        return;
    }
    buf.text = text.to_owned();
    buf.caret = caret;
    *TEXT_GENERATION.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(cordial_linker_sys::game_activity::textbox_generation());
    TEXT_REVISION.fetch_add(1, Ordering::Relaxed);
}

const ECHO_WINDOW: std::time::Duration = std::time::Duration::from_millis(1000);

const ECHO_CAPACITY: usize = 8;

#[derive(Default)]
struct EchoGuard {
    sent: std::collections::VecDeque<(std::time::Instant, String)>,
}

impl EchoGuard {
    fn note_sent(&mut self, text: &str, now: std::time::Instant) {
        self.prune(now);

        if self.sent.back().is_some_and(|(_, t)| t == text) {
            return;
        }
        if self.sent.len() >= ECHO_CAPACITY {
            self.sent.pop_front();
        }
        self.sent.push_back((now, text.to_owned()));
    }

    fn consume_echo(&mut self, text: &str, now: std::time::Instant) -> bool {
        self.prune(now);
        match self.sent.iter().position(|(_, t)| t == text) {
            Some(i) => {
                self.sent.drain(..=i);
                true
            }
            None => false,
        }
    }

    fn prune(&mut self, now: std::time::Instant) {
        while self
            .sent
            .front()
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) > ECHO_WINDOW)
        {
            self.sent.pop_front();
        }
    }
}

static SENT_ECHOES: Mutex<Option<EchoGuard>> = Mutex::new(None);

fn echo_guard<R>(f: impl FnOnce(&mut EchoGuard) -> R) -> R {
    let mut g = SENT_ECHOES.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(EchoGuard::default))
}

fn caret_after_engine_text(old: &str, old_caret: usize, new: &str) -> usize {
    let new_len = new.chars().count();
    let old_len = old.chars().count();
    if !old.is_empty() && new.starts_with(old) && old_caret < old_len {
        old_caret.min(new_len)
    } else {
        new_len
    }
}

pub fn apply_engine_text() -> bool {
    static SEEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let generation = cordial_linker_sys::game_activity::engine_text_generation();
    if SEEN.swap(generation, Ordering::AcqRel) == generation {
        return false;
    }
    if cordial_linker_sys::game_activity::focused_textbox().is_none() {
        return false;
    }
    let (text, arrived_under) = cordial_linker_sys::game_activity::engine_text();
    if arrived_under != cordial_linker_sys::game_activity::textbox_generation() {
        if trace_text() {
            eprintln!("[cordial] engine text dropped: it was for a previous box");
        }
        return false;
    }
    let mut buf = TEXT_BUFFER.lock().unwrap_or_else(|e| e.into_inner());

    reseed_if_needed(&mut buf);

    if echo_guard(|g| g.consume_echo(&text, std::time::Instant::now())) {
        if trace_text() {
            eprintln!("[cordial] engine text is an echo of what was sent, ignored");
        }
        return false;
    }
    if buf.text == text {
        return false;
    }
    let caret = caret_after_engine_text(&buf.text, buf.caret, &text);
    if trace_text() {
        eprintln!(
            "[cordial] engine text applied: {} -> {} chars, caret {} -> {caret}",
            buf.text.chars().count(),
            text.chars().count(),
            buf.caret
        );
    }
    buf.text = text;
    buf.caret = caret;
    TEXT_REVISION.fetch_add(1, Ordering::Relaxed);
    true
}

fn ascii_to_evdev(c: char) -> Option<i32> {
    const LETTERS: [i32; 26] = [
        30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17,
        45, 21, 44,
    ];
    Some(match c {
        'a'..='z' => LETTERS[c as usize - 'a' as usize],
        '1'..='9' => 2 + (c as i32 - '1' as i32),
        '0' => 11,
        ' ' => 57,
        _ => return None,
    })
}

pub fn script_click(handle: i64, x: f32, y: f32, now_ms: i64) {
    if synthetic_device() == SyntheticDevice::Finger {
        let surface = super::canvas_size();
        touch_down(handle, SYNTHETIC_CONTACT, x, y, surface, now_ms);
        touch_up(handle, SYNTHETIC_CONTACT, surface, now_ms + 40);
        return;
    }

    deliver_mouse(handle, ACTION_HOVER_MOVE, x, y, 0, 0, now_ms, 0);
    pass_mouse_move(x, y);

    deliver_mouse(handle, ACTION_DOWN, x, y, BUTTON_PRIMARY, 0, now_ms, now_ms);
    deliver_mouse(
        handle,
        ACTION_BUTTON_PRESS,
        x,
        y,
        BUTTON_PRIMARY,
        BUTTON_PRIMARY,
        now_ms,
        now_ms,
    );
    pass_mouse_button(x, y, true, BUTTON_PRIMARY);

    let up = now_ms + 40;
    deliver_mouse(
        handle,
        ACTION_BUTTON_RELEASE,
        x,
        y,
        0,
        BUTTON_PRIMARY,
        up,
        now_ms,
    );
    deliver_mouse(handle, ACTION_UP, x, y, 0, 0, up, now_ms);
    pass_mouse_button(x, y, false, BUTTON_PRIMARY);
}

pub fn script_move(handle: i64, x: f32, y: f32, now_ms: i64) {
    match synthetic_device() {
        SyntheticDevice::Mouse => pass_mouse_move(x, y),
        SyntheticDevice::Finger => touch_motion(
            handle,
            SYNTHETIC_CONTACT,
            x,
            y,
            super::canvas_size(),
            now_ms,
        ),
    }
}

pub fn script_button(handle: i64, x: f32, y: f32, down: bool, android_button: i32, now_ms: i64) {
    match synthetic_device() {
        SyntheticDevice::Mouse => pass_mouse_button(x, y, down, android_button),
        SyntheticDevice::Finger if android_button == BUTTON_PRIMARY => {
            let surface = super::canvas_size();
            if down {
                touch_down(handle, SYNTHETIC_CONTACT, x, y, surface, now_ms);
            } else {
                touch_up(handle, SYNTHETIC_CONTACT, surface, now_ms);
            }
        }
        SyntheticDevice::Finger => {
            if trace_touch() {
                eprintln!(
                    "[cordial] scripted button {android_button:#x} has no meaning to a finger; \
                     dropped"
                );
            }
        }
    }
}

pub fn script_type(handle: i64, text: &str, now_ms: i64) -> usize {
    let mut delivered = 0;
    for (i, c) in text.chars().enumerate() {
        let keysym = c as c_ulong;
        let evdev = ascii_to_evdev(c);
        let t = now_ms + i as i64 * 60;
        if let (Some(keycode), Some(evdev)) = (keysym_to_android(keysym), evdev) {
            deliver_key(handle, true, keycode, evdev + 8, 0, 0, c as i32, t, t);
            pass_key_event(true, evdev, 0);
        }

        if let Some(which) = cordial_linker_sys::game_activity::focused_textbox() {
            let mut buf = [0u8; 4];
            if let Some((contents, caret)) = edit_text_buffer(Edit::Insert(c.encode_utf8(&mut buf)))
            {
                let _ =
                    cordial_linker_sys::game_activity::text_input(handle, &contents, caret, caret);
                pass_text(which, &contents, caret);
                delivered += 1;
            }
        } else if trace_text() {
            eprintln!("[cordial] script type: no focused textbox");
        }
        if let (Some(keycode), Some(evdev)) = (keysym_to_android(keysym), evdev) {
            deliver_key(handle, false, keycode, evdev + 8, 0, 0, c as i32, t + 30, t);
            pass_key_event(false, evdev, 0);
        }
    }
    delivered
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_second_mouse_button_neither_starts_nor_ends_the_gesture() {
        use super::{
            mouse_button_events as ev, ACTION_BUTTON_PRESS as PRESS,
            ACTION_BUTTON_RELEASE as RELEASE, ACTION_DOWN as DOWN, ACTION_UP as UP,
            BUTTON_PRIMARY as L, BUTTON_SECONDARY as R,
        };

        assert_eq!(ev(true, 0, L), vec![(DOWN, L, 0), (PRESS, L, L)]);
        assert_eq!(
            ev(true, L, R),
            vec![(PRESS, L | R, R)],
            "no second ACTION_DOWN"
        );
        assert_eq!(
            ev(false, L | R, R),
            vec![(RELEASE, L, R)],
            "no ACTION_UP while left is down"
        );
        assert_eq!(ev(false, L, L), vec![(RELEASE, 0, L), (UP, 0, 0)]);

        assert_eq!(ev(false, L | R, L), vec![(RELEASE, R, L)]);
        assert_eq!(ev(false, R, R), vec![(RELEASE, 0, R), (UP, 0, 0)]);
    }

    use super::*;

    #[test]
    fn a_gamepad_button_is_delivered_as_a_held_value_not_an_android_action() {
        assert_eq!(gamepad_button_value(ACTION_DOWN), 1, "a press is held");
        assert_eq!(gamepad_button_value(ACTION_UP), 0, "a release is not held");
    }

    #[test]
    fn scripted_typing_with_no_box_releases_its_keys() {
        script_type(0, "qq", 0);
        let held = KEYS_HELD.lock().unwrap_or_else(|e| e.into_inner());
        assert!(
            !held.contains(&16),
            "key 16 left held after script_type: {held:?}"
        );
    }

    #[test]
    fn enter_goes_to_the_editor_only_where_something_can_act_on_it() {
        assert!(enter_belongs_to_editor(28, true, true, false));
        assert!(enter_belongs_to_editor(96, true, true, true));
        assert!(enter_belongs_to_editor(28, true, false, true));

        assert!(!pump_gap_is_a_stall(999, 120_000));
        assert!(pump_gap_is_a_stall(1000, 120_000));
        assert!(
            !pump_gap_is_a_stall(30_000, 20_000),
            "loading the engine is not a stall"
        );
        let inside = pump_phase_sentence(3057, 3051, 3055);
        assert!(
            inside.contains("ran for 3055 ms (3051 ms of that in GTK's main loop)"),
            "{inside}"
        );
        assert!(
            inside.contains("so 2 ms of the gap were outside"),
            "{inside}"
        );
        let outside = pump_phase_sentence(3020, 0, 1);
        assert!(
            outside.contains("so 3019 ms of the gap were outside"),
            "{outside}"
        );
        assert!(finish_text_after_return(Some(0), true));
        assert!(finish_text_after_return(None, true));
        assert!(
            !finish_text_after_return(Some(1), true),
            "the box releases its own focus"
        );
        assert!(
            !finish_text_after_return(Some(0), false),
            "the control switch"
        );
        assert!(
            !enter_belongs_to_editor(28, true, false, false),
            "no native: the raw key is all there is"
        );
        assert!(
            !enter_belongs_to_editor(28, false, true, true),
            "no box, no editor"
        );
        assert!(!enter_belongs_to_editor(30, true, true, true), "only Enter");
    }

    fn at(ms: u64, base: std::time::Instant) -> std::time::Instant {
        base + std::time::Duration::from_millis(ms)
    }

    #[test]
    fn an_echo_of_what_was_sent_is_recognised_exactly_once() {
        let t0 = std::time::Instant::now();
        let mut g = EchoGuard::default();
        g.note_sent("ok", t0);
        assert!(g.consume_echo("ok", at(20, t0)));
        assert!(
            !g.consume_echo("ok", at(30, t0)),
            "an echo is used up by the first match"
        );
    }

    #[test]
    fn a_stale_echo_of_an_earlier_keystroke_is_still_an_echo() {
        let t0 = std::time::Instant::now();
        let mut g = EchoGuard::default();
        g.note_sent("o", t0);
        g.note_sent("ok", at(60, t0));
        assert!(g.consume_echo("o", at(90, t0)));
        assert!(g.consume_echo("ok", at(100, t0)));
    }

    #[test]
    fn a_newer_echo_retires_older_unreturned_ones() {
        let t0 = std::time::Instant::now();
        let mut g = EchoGuard::default();
        g.note_sent("o", t0);
        g.note_sent("ok", at(60, t0));
        assert!(g.consume_echo("ok", at(90, t0)));
        assert!(!g.consume_echo("o", at(95, t0)));
    }

    #[test]
    fn a_push_equal_to_an_old_send_is_genuine_once_the_entry_expires() {
        let t0 = std::time::Instant::now();
        let mut g = EchoGuard::default();
        g.note_sent("", t0);
        assert!(
            !g.consume_echo("x", at(10, t0)),
            "text never sent is never an echo"
        );
        assert!(
            !g.consume_echo("", at(1500, t0)),
            "expired entries do not match"
        );
    }

    #[test]
    fn the_guard_is_bounded_and_drops_the_oldest() {
        let t0 = std::time::Instant::now();
        let mut g = EchoGuard::default();
        for i in 0..(ECHO_CAPACITY + 3) {
            g.note_sent(&i.to_string(), at(i as u64, t0));
        }
        assert!(!g.consume_echo("0", at(50, t0)));
        assert!(g.consume_echo(&(ECHO_CAPACITY + 2).to_string(), at(50, t0)));
    }

    #[test]
    fn a_caret_move_that_resends_identical_text_takes_one_entry() {
        let t0 = std::time::Instant::now();
        let mut g = EchoGuard::default();
        for i in 0..20 {
            g.note_sent("same", at(i, t0));
        }
        g.note_sent("other", at(30, t0));
        assert!(g.consume_echo("same", at(40, t0)));
    }

    #[test]
    fn the_caret_follows_text_it_was_at_the_end_of() {
        assert_eq!(caret_after_engine_text("ok", 2, "okay"), 4);
    }

    #[test]
    fn a_mid_text_caret_survives_a_pure_extension() {
        assert_eq!(caret_after_engine_text("ab", 1, "abc"), 1);
    }

    #[test]
    fn a_rewrite_puts_the_caret_at_the_end_in_characters() {
        assert_eq!(caret_after_engine_text("ok", 2, ""), 0);

        assert_eq!(caret_after_engine_text("abc", 1, "xy"), 2);

        assert_eq!(caret_after_engine_text("a", 0, "h\u{e9}llo"), 5);

        assert_eq!(caret_after_engine_text("abcdef", 5, "ab"), 2);
    }

    #[test]
    fn the_keepalive_stops_only_where_the_setting_says_it_should() {
        use ThrottleWhen::*;

        for f in [None, Some(true), Some(false)] {
            for v in [None, Some(true), Some(false)] {
                assert!(
                    keepalive_wanted(Off, f, v),
                    "Off must keep going: {f:?} {v:?}"
                );
            }
        }

        assert!(!keepalive_wanted(Unfocused, Some(false), Some(true)));
        assert!(keepalive_wanted(Unfocused, Some(true), Some(false)));

        assert!(keepalive_wanted(Visible, Some(false), Some(true)));
        assert!(!keepalive_wanted(Visible, Some(false), Some(false)));

        assert!(
            keepalive_wanted(Visible, Some(true), Some(false)),
            "a focused window is being looked at, whatever a sticky SUSPENDED says"
        );

        assert!(!keepalive_wanted(Visible, Some(false), Some(false)));

        assert!(keepalive_wanted(Visible, None, None));
        assert!(keepalive_wanted(Unfocused, None, None));
    }

    #[test]
    fn paste_is_ctrl_v_and_not_its_neighbours() {
        assert!(is_paste_shortcut('v' as c_ulong, META_CTRL_ON));
        assert!(is_paste_shortcut(
            'V' as c_ulong,
            META_CTRL_ON | META_CAPS_LOCK_ON
        ));

        assert!(!is_paste_shortcut(
            'v' as c_ulong,
            META_CTRL_ON | META_SHIFT_ON
        ));
        assert!(!is_paste_shortcut(
            'v' as c_ulong,
            META_ALT_ON | META_CTRL_ON
        ));
        assert!(!is_paste_shortcut('v' as c_ulong, 0));
        assert!(!is_paste_shortcut('c' as c_ulong, META_CTRL_ON));
    }

    #[test]
    fn devctl_replace_with_no_focus_does_nothing() {
        let mut f = TextField::new();
        f.seed("hello".into());
        let n = replace_if_focused(None, &mut f, "ignored", true, 1 << 20).unwrap();
        assert_eq!(n, 0);
        assert_eq!(
            f.text, "hello",
            "no box focused must leave the field untouched"
        );
    }

    #[test]
    fn devctl_settext_clears_before_inserting() {
        let mut f = TextField::new();
        f.seed("old content".into());
        f.move_caret(Caret::Home);
        let n = replace_if_focused(Some(1), &mut f, "new", true, 1 << 20).unwrap();
        assert_eq!(f.text, "new");
        assert_eq!(f.caret, 3);
        assert_eq!(n, 3);
    }

    #[test]
    fn devctl_paste_inserts_at_the_caret_without_clearing() {
        let mut f = TextField::new();
        f.seed("hello".into());
        f.move_caret(Caret::Home);
        f.move_caret(Caret::Right);
        f.move_caret(Caret::Right);
        let n = replace_if_focused(Some(1), &mut f, "XY", false, 1 << 20).unwrap();
        assert_eq!(f.text, "heXYllo");
        assert_eq!(f.caret, 4);
        assert_eq!(n, 7);
    }

    #[test]
    fn devctl_replace_rejects_a_payload_over_the_limit() {
        let mut f = TextField::new();
        let err = replace_if_focused(Some(1), &mut f, "toolong", false, 3).unwrap_err();
        assert!(
            err.contains("7 bytes"),
            "error should name the size it saw: {err}"
        );
        assert_eq!(f.text, "", "a rejected payload must not touch the field");
    }

    #[test]
    fn devctl_replace_flattens_control_characters_but_keeps_newlines() {
        let mut f = TextField::new();
        let n = replace_if_focused(Some(1), &mut f, "a\nb\tc\r\nd", false, 1 << 20).unwrap();
        assert_eq!(
            f.text, "a\nb c\nd",
            "CRLF should collapse to one LF, not two lines"
        );
        assert_eq!(n, 7);
    }

    #[test]
    fn a_trace_line_does_not_carry_the_text_by_default() {
        let line = redacted("hunter2");
        assert!(
            !line.contains("hunter2"),
            "trace line leaked the text: {line}"
        );
        assert!(
            line.contains('7'),
            "trace line should still carry the size: {line}"
        );
    }

    #[test]
    fn evdev_codes_are_the_platforms_not_androids() {
        assert_eq!(ascii_to_evdev('d'), Some(32));
        assert_eq!(ascii_to_evdev('a'), Some(30));
        assert_eq!(keysym_to_android('a' as c_ulong), Some(29));
        assert_eq!(ascii_to_evdev('w'), Some(17));
        assert_eq!(ascii_to_evdev(' '), Some(57));
        assert_eq!(ascii_to_evdev('@'), None);
    }

    #[test]
    fn a_caret_edits_where_it_is_not_at_the_end() {
        let mut f = TextField::new();
        f.seed("hello".into());
        assert_eq!(f.caret, 5);
        assert!(f.move_caret(Caret::Home));
        assert_eq!(f.caret, 0);
        f.insert("say ");
        assert_eq!(f.text, "say hello");
        assert_eq!(f.caret, 4);
    }

    #[test]
    fn backspace_and_delete_are_not_the_same_key() {
        let mut f = TextField::new();
        f.seed("abc".into());
        f.move_caret(Caret::Home);
        assert!(!f.backspace());
        assert!(f.delete());
        assert_eq!(f.text, "bc");
        assert_eq!(f.caret, 0);
        f.move_caret(Caret::End);
        assert!(f.backspace());
        assert_eq!(f.text, "b");
    }

    #[test]
    fn the_caret_is_counted_in_characters_not_bytes() {
        let mut f = TextField::new();
        f.seed("héllo".into());
        assert_eq!(f.caret, 5);
        f.move_caret(Caret::Home);
        f.move_caret(Caret::Right);
        f.move_caret(Caret::Right);
        assert_eq!(f.caret, 2);
        f.insert("X");
        assert_eq!(f.text, "héXllo");
    }

    #[test]
    fn a_caret_move_that_goes_nowhere_reports_no_change() {
        let mut f = TextField::new();
        f.seed("ab".into());
        f.move_caret(Caret::Home);
        assert!(!f.move_caret(Caret::Left));
        assert!(f.move_caret(Caret::Right));
        f.move_caret(Caret::End);
        assert!(!f.move_caret(Caret::Right));
    }

    #[test]
    fn delete_surrounding_counts_bytes_not_chars() {
        let mut f = TextField::new();
        f.seed("café".into());
        assert_eq!(f.caret, 4);
        assert!(f.delete_surrounding(2, 0));
        assert_eq!(f.text, "caf");
        assert_eq!(f.caret, 3);
    }

    #[test]
    fn delete_surrounding_deletes_both_sides_of_the_caret() {
        let mut f = TextField::new();
        f.seed("hello world".into());
        f.move_caret(Caret::Home);
        for _ in 0..6 {
            f.move_caret(Caret::Right);
        }
        assert_eq!(f.caret, 6);
        assert!(f.delete_surrounding(6, 2));
        assert_eq!(f.text, "rld");
        assert_eq!(f.caret, 0);
    }

    #[test]
    fn delete_surrounding_clamps_to_a_char_boundary_rather_than_panicking() {
        let mut f = TextField::new();
        f.seed("café".into());

        assert!(!f.delete_surrounding(1, 0));
        assert_eq!(f.text, "café");
    }

    #[test]
    fn every_mouse_button_maps_to_its_own_index() {
        assert_eq!(roblox_mouse_button(BUTTON_PRIMARY), Some(0));
        assert_eq!(roblox_mouse_button(BUTTON_SECONDARY), Some(1));
        assert_eq!(roblox_mouse_button(BUTTON_TERTIARY), Some(2));
        assert_eq!(roblox_mouse_button(BUTTON_BACK), None);
        assert_eq!(roblox_mouse_button(BUTTON_FORWARD), None);
    }

    #[test]
    fn the_first_move_after_the_pointer_arrives_has_no_delta() {
        reset_mouse_delta();
        assert_eq!(mouse_delta(100.0, 50.0), (0.0, 0.0));
        assert_eq!(mouse_delta(103.0, 47.0), (3.0, -3.0));
        assert_eq!(mouse_delta(103.0, 47.0), (0.0, 0.0));
        reset_mouse_delta();
        assert_eq!(mouse_delta(900.0, 47.0), (0.0, 0.0));
        reset_mouse_delta();
    }

    #[test]
    fn unaccelerated_diff_is_only_a_fallback_for_a_relative_sample() {
        assert_eq!(
            resolve_mouse_delta(Some((5.0, -2.0)), (1.0, 1.0)),
            (5.0, -2.0)
        );
        assert_eq!(resolve_mouse_delta(None, (1.0, 1.0)), (1.0, 1.0));
    }

    #[test]
    fn pending_unlocked_delta_sums_until_taken_and_then_is_gone() {
        forget_pending_unlocked_delta();
        assert_eq!(
            take_pending_unlocked_delta(),
            None,
            "nothing accumulated yet"
        );
        accumulate_unlocked_delta(2.0, -1.0);
        accumulate_unlocked_delta(1.5, 0.5);
        assert_eq!(take_pending_unlocked_delta(), Some((3.5, -0.5)));
        assert_eq!(take_pending_unlocked_delta(), None, "taking drains it");

        accumulate_unlocked_delta(9.0, 9.0);
        forget_pending_unlocked_delta();
        assert_eq!(
            take_pending_unlocked_delta(),
            None,
            "reset discards a pending sample"
        );
    }

    #[test]
    fn a_relative_sample_delivered_after_its_own_absolute_report_corrupts_the_next_one() {
        forget_pending_unlocked_delta();
        reset_mouse_delta();

        let from_diff_a = mouse_delta(10.0, 10.0);
        let (dx_a, dy_a) = resolve_mouse_delta(take_pending_unlocked_delta(), from_diff_a);
        assert_eq!(
            (dx_a, dy_a),
            (0.0, 0.0),
            "first report has nothing to diff against"
        );

        accumulate_unlocked_delta(4.0, -2.0);

        let from_diff_b = mouse_delta(22.0, 18.0);
        assert_eq!(
            from_diff_b,
            (12.0, 8.0),
            "B's own true movement, computed correctly"
        );
        let (dx_b, dy_b) = resolve_mouse_delta(take_pending_unlocked_delta(), from_diff_b);
        assert_eq!(
            (dx_b, dy_b),
            (4.0, -2.0),
            "B is sent A's leftover delta instead of its own — the gap this test records"
        );

        forget_pending_unlocked_delta();
        reset_mouse_delta();
    }

    #[test]
    fn the_touch_override_can_say_no_and_not_only_yes() {
        assert_eq!(
            parse_touch_override(None),
            None,
            "unset lets the seat answer"
        );
        assert_eq!(parse_touch_override(Some("1".into())), Some(true));
        assert_eq!(parse_touch_override(Some("0".into())), Some(false));
        assert_eq!(parse_touch_override(Some("off".into())), Some(false));
        assert_eq!(parse_touch_override(Some("true".into())), Some(true));

        assert_eq!(parse_touch_override(Some("".into())), None);
        assert_eq!(parse_touch_override(Some("  ".into())), None);
    }

    #[test]
    fn what_the_engine_is_told_about_a_touchscreen_follows_the_seat_unless_overridden() {
        assert!(touchscreen_reported(true, false, None));
        assert!(!touchscreen_reported(false, false, None));

        assert!(
            touchscreen_reported(false, false, Some(true)),
            "a host with no touchscreen can still ask for the mobile interface"
        );
        assert!(
            !touchscreen_reported(true, false, Some(false)),
            "a hybrid laptop can ask for the desktop one"
        );

        assert!(!touchscreen_reported(true, true, Some(true)));
        assert!(!touchscreen_reported(true, true, None));
    }

    #[test]
    fn a_second_finger_arrives_and_leaves_as_a_pointer_action() {
        let mut t = TouchContacts::default();

        let first = t
            .down(7, 10.0, 20.0, 1_000)
            .expect("a first contact is accepted");
        assert_eq!(
            first.action, ACTION_DOWN,
            "the first contact is a plain down, not 0x0005"
        );
        assert_eq!(
            first.contacts,
            vec![TouchContact {
                id: 0,
                x: 10.0,
                y: 20.0
            }]
        );
        assert_eq!(first.down_time_ms, 1_000);

        let second = t
            .down(9, 30.0, 40.0, 1_050)
            .expect("a second contact is accepted");
        assert_eq!(second.action, ACTION_POINTER_DOWN | (1 << 8));
        assert_eq!(second.contacts.len(), 2);
        assert_eq!(
            second.down_time_ms, 1_000,
            "down time is the gesture's, not this contact's -- Android measures a \
             long press from the first finger"
        );

        let up = t.up(7).expect("a tracked contact can lift");
        assert_eq!(up.action, ACTION_POINTER_UP);
        assert_eq!(
            up.contacts.len(),
            2,
            "the departing pointer is reported in its own event"
        );

        let last = t.up(9).expect("the remaining contact can lift");
        assert_eq!(last.action, ACTION_UP);
        assert_eq!(last.contacts.len(), 1);
    }

    #[test]
    fn a_freed_pointer_id_is_reused_before_a_new_one_is_invented() {
        let mut t = TouchContacts::default();
        t.down(1, 0.0, 0.0, 0);
        t.down(2, 0.0, 0.0, 0);
        t.down(3, 0.0, 0.0, 0);
        assert_eq!(
            t.snapshot().iter().map(|c| c.id).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        t.up(2);
        let next = t
            .down(4, 0.0, 0.0, 0)
            .expect("a fourth contact is accepted");
        assert_eq!(
            next.pass[0].0.id, 1,
            "the middle id came free and is reused, not made 3"
        );

        assert_eq!(next.action, ACTION_POINTER_DOWN | (2 << 8));
    }

    #[test]
    fn an_event_for_an_untracked_contact_produces_nothing() {
        let mut t = TouchContacts::default();
        assert_eq!(t.motion(5, 1.0, 1.0), None);
        assert_eq!(t.up(5), None);
        assert_eq!(
            t.cancel(),
            None,
            "a cancel with nothing on the glass is not an event"
        );
        t.down(5, 1.0, 1.0, 0);
        assert_eq!(
            t.down(5, 2.0, 2.0, 0),
            None,
            "a second down for the same contact is dropped"
        );
    }

    #[test]
    fn a_cancel_closes_every_contact() {
        let mut t = TouchContacts::default();
        t.down(1, 0.0, 0.0, 0);
        t.down(2, 0.0, 0.0, 0);
        let c = t.cancel().expect("two contacts are on the glass");
        assert_eq!(c.action, ACTION_CANCEL);
        assert_eq!(c.contacts.len(), 2);
        assert_eq!(c.pass.len(), 2);
        assert!(c.pass.iter().all(|(_, action)| *action == TOUCH_UP));
        assert_eq!(t.snapshot(), vec![], "nothing is left tracked");
    }

    #[test]
    fn a_reported_snapshot_does_not_require_a_change_to_reflect_state() {
        let mut f = TextField::new();
        f.seed("draft".into());
        assert_eq!((f.text.clone(), f.caret as i32), ("draft".to_string(), 5));
    }

    #[test]
    fn a_release_is_paired_to_the_press_that_was_forwarded() {
        let code = 9001;
        assert!(!take_forwarded_press(code), "nothing was pressed yet");
        remember_forwarded_press(code);
        assert!(take_forwarded_press(code), "its press was forwarded");
    }

    #[test]
    fn one_press_releases_exactly_once() {
        let code = 9002;
        remember_forwarded_press(code);
        assert!(take_forwarded_press(code));
        assert!(
            !take_forwarded_press(code),
            "the record must not survive its release"
        );
    }

    #[test]
    fn repeated_presses_of_a_held_key_record_once() {
        let code = 9003;
        remember_forwarded_press(code);
        remember_forwarded_press(code);
        assert!(take_forwarded_press(code));
        assert!(!take_forwarded_press(code));
    }

    #[test]
    fn one_keys_release_does_not_answer_for_another() {
        let (a, b) = (9004, 9005);
        remember_forwarded_press(a);
        assert!(!take_forwarded_press(b), "b was never pressed");
        assert!(take_forwarded_press(a));
    }

    #[test]
    fn the_guard_covers_character_keys_and_not_the_ways_out_of_a_box() {
        assert!(evdev_is_text_key(53), "slash");
        assert!(evdev_is_text_key(57), "space");
        assert!(evdev_is_text_key(30), "a");
        assert!(!evdev_is_text_key(1), "escape");
        assert!(!evdev_is_text_key(28), "enter");
        assert!(!evdev_is_text_key(15), "tab");
    }

    #[test]
    fn keysym_to_char_agrees_with_libxkbcommon_everywhere() {
        extern "C" {
            fn dlopen(
                filename: *const std::ffi::c_char,
                flag: std::ffi::c_int,
            ) -> *mut std::ffi::c_void;
            fn dlsym(
                handle: *mut std::ffi::c_void,
                symbol: *const std::ffi::c_char,
            ) -> *mut std::ffi::c_void;
        }
        let to_utf32: unsafe extern "C" fn(u32) -> u32 = unsafe {
            let lib = dlopen(c"libxkbcommon.so.0".as_ptr(), 2);
            if lib.is_null() {
                eprintln!("libxkbcommon.so.0 not present; nothing to compare against");
                return;
            }
            let p = dlsym(lib, c"xkb_keysym_to_utf32".as_ptr());
            assert!(!p.is_null());
            std::mem::transmute(p)
        };

        let mut resolved = 0usize;
        for k in (0x0020u32..=0x20ff).chain(0x01000100..=0x0100faff) {
            let theirs = match unsafe { to_utf32(k) } {
                0 => None,
                cp => char::from_u32(cp),
            };
            let ours = super::keysym_to_char(k as std::ffi::c_ulong);
            assert_eq!(ours, theirs, "keysym {k:#x} disagrees with libxkbcommon");
            if theirs.is_some() {
                resolved += 1;
            }
        }

        assert!(
            resolved > 1000,
            "only {resolved} keysyms resolved; the comparison did not run"
        );
    }

    #[test]
    fn a_key_trace_line_names_every_field() {
        assert_eq!(
            key_trace_line("native", true, Some(17), None, 0, "ok", &[17, 42], 1250),
            "[cordial] key path=native down=1 evdev=17 android=- mods=0x0 \
             result=ok held=[17,42] t=1250"
        );
        assert_eq!(
            key_trace_line("agdk", false, None, Some(51), 0x1, "err:no handle", &[], 0),
            "[cordial] key path=agdk down=0 evdev=- android=51 mods=0x1 \
             result=err:no handle held=[] t=0"
        );
    }

    fn seed_at(base: std::time::Instant, ms: u64) -> std::time::Instant {
        base + std::time::Duration::from_millis(ms)
    }

    #[test]
    fn no_seed_before_any_game_has_started() {
        let base = std::time::Instant::now();
        let mut seed = NewGameSeed::new();
        for ms in [0, 500, 5_000, 60_000] {
            assert_eq!(seed.due(0, seed_at(base, ms)), SeedDue::No);
        }
    }

    #[test]
    fn an_announcement_owes_one_hover_at_once() {
        let base = std::time::Instant::now();
        let mut seed = NewGameSeed::new();
        assert_eq!(seed.due(1, seed_at(base, 0)), SeedDue::First);
        for ms in [1, 10, 100, NEW_GAME_SEED_INTERVAL_MS - 1] {
            assert_eq!(
                seed.due(1, seed_at(base, ms)),
                SeedDue::No,
                "{ms} ms is inside the first interval"
            );
        }
        assert_eq!(
            seed.due(1, seed_at(base, NEW_GAME_SEED_INTERVAL_MS)),
            SeedDue::Again
        );
    }

    #[test]
    fn hovers_continue_at_the_interval_then_stop() {
        let base = std::time::Instant::now();
        let mut seed = NewGameSeed::new();
        let mut sent = 0;
        let mut first = 0;
        for ms in (0..60_000).step_by(16) {
            match seed.due(3, seed_at(base, ms)) {
                SeedDue::No => {}
                SeedDue::First => {
                    first += 1;
                    sent += 1;
                }
                SeedDue::Again => sent += 1,
            }
        }
        assert_eq!(first, 1);
        assert_eq!(
            sent,
            NEW_GAME_SEED_SECONDS * 1000 / NEW_GAME_SEED_INTERVAL_MS + 1,
            "one at the start and one per interval after it"
        );
    }

    #[test]
    fn a_second_bump_restarts_the_window_and_a_later_game_gets_its_own() {
        let base = std::time::Instant::now();
        let mut seed = NewGameSeed::new();
        assert_eq!(seed.due(1, seed_at(base, 0)), SeedDue::First);
        assert_eq!(
            seed.due(2, seed_at(base, 40)),
            SeedDue::First,
            "a new count is a new window"
        );
        assert_eq!(seed.due(2, seed_at(base, 80)), SeedDue::No);

        let end = 40 + NEW_GAME_SEED_SECONDS * 1000;
        assert_eq!(
            seed.due(2, seed_at(base, end)),
            SeedDue::Again,
            "still inside the window"
        );
        assert_eq!(
            seed.due(2, seed_at(base, end + NEW_GAME_SEED_INTERVAL_MS + 1)),
            SeedDue::No
        );

        assert_eq!(seed.due(2, seed_at(base, 120_000)), SeedDue::No);
        assert_eq!(seed.due(3, seed_at(base, 120_001)), SeedDue::First);
    }

    #[test]
    fn a_late_tick_owes_one_hover_not_a_backlog() {
        let base = std::time::Instant::now();
        let mut seed = NewGameSeed::new();
        assert_eq!(seed.due(1, seed_at(base, 0)), SeedDue::First);
        assert_eq!(seed.due(1, seed_at(base, 4_100)), SeedDue::Again);
        assert_eq!(seed.due(1, seed_at(base, 4_101)), SeedDue::No);
    }

    #[test]
    fn where_the_seed_hovers() {
        let canvas = (1920, 1080);
        assert_eq!(
            seed_position(Some((10.0, 20.0)), true, canvas),
            Some((10.0, 20.0)),
            "a seen pointer wins, touch or not"
        );
        assert_eq!(
            seed_position(Some((10.0, 20.0)), false, canvas),
            Some((10.0, 20.0))
        );
        assert_eq!(
            seed_position(None, true, canvas),
            None,
            "touch-only: no invented mouse"
        );
        assert_eq!(seed_position(None, false, canvas), Some((960.0, 540.0)));
        assert_eq!(seed_position(None, false, (0, 0)), None, "no window yet");
    }

    #[test]
    fn the_seed_follows_the_reported_touchscreen_and_records_no_pointer() {
        let canvas = (1920, 1080);
        let saved = POINTER_SEEN_AT.swap(NO_MOUSE_POSITION, Ordering::AcqRel);
        report_touchscreen(true);
        assert!(
            !seed_pointer_on(canvas, false),
            "touchscreen reported, no pointer: no hover"
        );
        report_touchscreen(false);
        assert!(
            seed_pointer_on(canvas, false),
            "no touchscreen reported: the centre"
        );
        assert_eq!(pointer_seen_at(), None, "the centre is not a seen pointer");
        pass_mouse_move_delta(10.0, 20.0, 0.0, 0.0);
        assert_eq!(
            pointer_seen_at(),
            Some((10.0, 20.0)),
            "a real move still is"
        );
        POINTER_SEEN_AT.store(saved, Ordering::Release);
    }
}
