use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicI64, AtomicU32, AtomicU64, AtomicU8, Ordering,
};
use std::sync::{Mutex, OnceLock};

use gtk4::prelude::GtkWindowExt;
use libadwaita as adw;

#[repr(C)]
struct WlInterface {
    name: *const c_char,
    version: c_int,
    method_count: c_int,
    methods: *const WlMessage,
    event_count: c_int,
    events: *const WlMessage,
}

unsafe impl Sync for WlInterface {}

#[repr(C)]
struct WlMessage {
    name: *const c_char,
    signature: *const c_char,
    types: *const *const WlInterface,
}

unsafe impl Sync for WlMessage {}

#[repr(C)]
struct NullTypes([*const WlInterface; 8]);

unsafe impl Sync for NullTypes {}
static NO_TYPES: NullTypes = NullTypes([std::ptr::null(); 8]);

static TEXT_INPUT_MANAGER_METHODS: [WlMessage; 2] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"get_text_input".as_ptr(),
        signature: c"no".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
];
static TEXT_INPUT_MANAGER_INTERFACE: WlInterface = WlInterface {
    name: c"zwp_text_input_manager_v3".as_ptr(),

    version: 2,
    method_count: 2,
    methods: TEXT_INPUT_MANAGER_METHODS.as_ptr(),
    event_count: 0,
    events: std::ptr::null(),
};

const TEXT_INPUT_MANAGER_GET_TEXT_INPUT: u32 = 1;

static TEXT_INPUT_METHODS: [WlMessage; 11] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"enable".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"disable".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"set_surrounding_text".as_ptr(),
        signature: c"sii".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"set_text_change_cause".as_ptr(),
        signature: c"u".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"set_content_type".as_ptr(),
        signature: c"uu".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"set_cursor_rectangle".as_ptr(),
        signature: c"iiii".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"commit".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"set_available_actions".as_ptr(),
        signature: c"2a".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"show_input_panel".as_ptr(),
        signature: c"2".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"hide_input_panel".as_ptr(),
        signature: c"2".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
];
static TEXT_INPUT_EVENTS: [WlMessage; 9] = [
    WlMessage {
        name: c"enter".as_ptr(),
        signature: c"o".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"leave".as_ptr(),
        signature: c"o".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"preedit_string".as_ptr(),
        signature: c"?sii".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"commit_string".as_ptr(),
        signature: c"?s".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"delete_surrounding_text".as_ptr(),
        signature: c"uu".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"done".as_ptr(),
        signature: c"u".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"action".as_ptr(),
        signature: c"2uu".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"language".as_ptr(),
        signature: c"2s".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"preedit_hint".as_ptr(),
        signature: c"2uuu".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
];
static TEXT_INPUT_INTERFACE: WlInterface = WlInterface {
    name: c"zwp_text_input_v3".as_ptr(),

    version: 2,
    method_count: 11,
    methods: TEXT_INPUT_METHODS.as_ptr(),
    event_count: 9,
    events: TEXT_INPUT_EVENTS.as_ptr(),
};

const TEXT_INPUT_ENABLE: u32 = 1;
const TEXT_INPUT_DISABLE: u32 = 2;
const TEXT_INPUT_SET_SURROUNDING_TEXT: u32 = 3;
const TEXT_INPUT_SET_CONTENT_TYPE: u32 = 5;
const TEXT_INPUT_SET_CURSOR_RECTANGLE: u32 = 6;
const TEXT_INPUT_COMMIT: u32 = 7;

static POINTER_CONSTRAINTS_METHODS: [WlMessage; 3] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"lock_pointer".as_ptr(),
        signature: c"noo?ou".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"confine_pointer".as_ptr(),
        signature: c"noo?ou".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
];
static POINTER_CONSTRAINTS_INTERFACE: WlInterface = WlInterface {
    name: c"zwp_pointer_constraints_v1".as_ptr(),
    version: 1,
    method_count: 3,
    methods: POINTER_CONSTRAINTS_METHODS.as_ptr(),
    event_count: 0,
    events: std::ptr::null(),
};

const POINTER_CONSTRAINTS_LOCK_POINTER: u32 = 1;

static LOCKED_POINTER_METHODS: [WlMessage; 3] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"set_cursor_position_hint".as_ptr(),
        signature: c"ff".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"set_region".as_ptr(),
        signature: c"?o".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
];
static LOCKED_POINTER_EVENTS: [WlMessage; 2] = [
    WlMessage {
        name: c"locked".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"unlocked".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
];
static LOCKED_POINTER_INTERFACE: WlInterface = WlInterface {
    name: c"zwp_locked_pointer_v1".as_ptr(),
    version: 1,
    method_count: 3,
    methods: LOCKED_POINTER_METHODS.as_ptr(),
    event_count: 2,
    events: LOCKED_POINTER_EVENTS.as_ptr(),
};

const LOCKED_POINTER_DESTROY: u32 = 0;
const LOCKED_POINTER_SET_CURSOR_POSITION_HINT: u32 = 1;

const POINTER_CONSTRAINT_LIFETIME_PERSISTENT: u32 = 2;

const WL_MARSHAL_FLAG_DESTROY: u32 = 1;

static RELATIVE_POINTER_MANAGER_METHODS: [WlMessage; 2] = [
    WlMessage {
        name: c"destroy".as_ptr(),
        signature: c"".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
    WlMessage {
        name: c"get_relative_pointer".as_ptr(),
        signature: c"no".as_ptr(),
        types: NO_TYPES.0.as_ptr(),
    },
];
static RELATIVE_POINTER_MANAGER_INTERFACE: WlInterface = WlInterface {
    name: c"zwp_relative_pointer_manager_v1".as_ptr(),
    version: 1,
    method_count: 2,
    methods: RELATIVE_POINTER_MANAGER_METHODS.as_ptr(),
    event_count: 0,
    events: std::ptr::null(),
};

const RELATIVE_POINTER_MANAGER_GET_RELATIVE_POINTER: u32 = 1;

static RELATIVE_POINTER_METHODS: [WlMessage; 1] = [WlMessage {
    name: c"destroy".as_ptr(),
    signature: c"".as_ptr(),
    types: NO_TYPES.0.as_ptr(),
}];
static RELATIVE_POINTER_EVENTS: [WlMessage; 1] = [WlMessage {
    name: c"relative_motion".as_ptr(),
    signature: c"uuffff".as_ptr(),
    types: NO_TYPES.0.as_ptr(),
}];
static RELATIVE_POINTER_INTERFACE: WlInterface = WlInterface {
    name: c"zwp_relative_pointer_v1".as_ptr(),
    version: 1,
    method_count: 1,
    methods: RELATIVE_POINTER_METHODS.as_ptr(),
    event_count: 1,
    events: RELATIVE_POINTER_EVENTS.as_ptr(),
};

const WL_SUBCOMPOSITOR_GET_SUBSURFACE: u32 = 1;
const WL_SUBSURFACE_SET_POSITION: u32 = 1;

const WL_SUBSURFACE_PLACE_ABOVE: u32 = 2;
const WL_SUBSURFACE_PLACE_BELOW: u32 = 3;
const WL_SUBSURFACE_SET_DESYNC: u32 = 5;

const WL_DISPLAY_GET_REGISTRY: u32 = 1;
const WL_REGISTRY_BIND: u32 = 0;
const WL_COMPOSITOR_CREATE_SURFACE: u32 = 0;

const WL_COMPOSITOR_CREATE_REGION: u32 = 1;
const WL_POINTER_SET_CURSOR: u32 = 0;
const WL_SURFACE_COMMIT: u32 = 6;

const WL_SURFACE_SET_OPAQUE_REGION: u32 = 4;

const WL_REGION_DESTROY: u32 = 0;
const WL_REGION_ADD: u32 = 1;
const WL_SEAT_GET_POINTER: u32 = 0;
const WL_SEAT_GET_KEYBOARD: u32 = 1;
const WL_SEAT_GET_TOUCH: u32 = 2;

const WL_SEAT_CAPABILITY_POINTER: u32 = 1;
const WL_SEAT_CAPABILITY_KEYBOARD: u32 = 2;
const WL_SEAT_CAPABILITY_TOUCH: u32 = 4;

static SEAT_CAPS: AtomicU32 = AtomicU32::new(0);

#[repr(C)]
struct SeatListener {
    capabilities: unsafe extern "C" fn(*mut c_void, *mut c_void, u32),
    name: unsafe extern "C" fn(*mut c_void, *mut c_void, *const std::ffi::c_char),
}

unsafe extern "C" fn seat_capabilities(_data: *mut c_void, seat: *mut c_void, caps: u32) {
    let previous = SEAT_CAPS.swap(caps, Ordering::SeqCst);
    if previous == caps {
        return;
    }

    let _ = seat;
    let Some(w) = current() else { return };
    if caps & WL_SEAT_CAPABILITY_TOUCH != 0 {
        w.bind_touch();
    } else if previous & WL_SEAT_CAPABILITY_TOUCH != 0 {
        eprintln!("[android] wayland: the seat withdrew its touch capability");
        let (cw, ch, _) = w.geometry();
        super::input::touch_cancel(
            w.active_handle.load(Ordering::Relaxed),
            (cw, ch),
            w.now_ms(),
        );
    }
}

unsafe extern "C" fn seat_name(
    _data: *mut c_void,
    _seat: *mut c_void,
    _name: *const std::ffi::c_char,
) {
}

static SEAT_LISTENER: SeatListener = SeatListener {
    capabilities: seat_capabilities,
    name: seat_name,
};

type ProxyMarshalFlags =
    unsafe extern "C" fn(*mut c_void, u32, *const WlInterface, u32, u32, ...) -> *mut c_void;

struct WlClient {
    get_fd: unsafe extern "C" fn(*mut c_void) -> c_int,
    flush: unsafe extern "C" fn(*mut c_void) -> c_int,
    dispatch_pending: unsafe extern "C" fn(*mut c_void) -> c_int,
    prepare_read: unsafe extern "C" fn(*mut c_void) -> c_int,
    read_events: unsafe extern "C" fn(*mut c_void) -> c_int,
    cancel_read: unsafe extern "C" fn(*mut c_void) -> c_int,
    roundtrip: unsafe extern "C" fn(*mut c_void) -> c_int,
    marshal_flags: ProxyMarshalFlags,
    add_listener: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> c_int,

    get_version: unsafe extern "C" fn(*mut c_void) -> u32,

    set_user_data: unsafe extern "C" fn(*mut c_void, *mut c_void),

    get_error: unsafe extern "C" fn(*mut c_void) -> c_int,
    get_protocol_error: unsafe extern "C" fn(*mut c_void, *mut *const WlInterface, *mut u32) -> u32,

    registry_interface: *const WlInterface,
    compositor_interface: *const WlInterface,
    subcompositor_interface: *const WlInterface,
    subsurface_interface: *const WlInterface,
    surface_interface: *const WlInterface,
    seat_interface: *const WlInterface,
    pointer_interface: *const WlInterface,
    keyboard_interface: *const WlInterface,
    touch_interface: *const WlInterface,

    region_interface: *const WlInterface,
}

unsafe impl Send for WlClient {}
unsafe impl Sync for WlClient {}

struct WlEgl {
    create: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> *mut c_void,
    resize: unsafe extern "C" fn(*mut c_void, c_int, c_int, c_int, c_int),
}
unsafe impl Send for WlEgl {}
unsafe impl Sync for WlEgl {}

struct Xkb {
    context_new: unsafe extern "C" fn(u32) -> *mut c_void,
    context_unref: unsafe extern "C" fn(*mut c_void),
    keymap_new_from_string:
        unsafe extern "C" fn(*mut c_void, *const c_char, u32, u32) -> *mut c_void,
    keymap_unref: unsafe extern "C" fn(*mut c_void),
    keymap_mod_get_index: unsafe extern "C" fn(*mut c_void, *const c_char) -> u32,
    state_new: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    state_unref: unsafe extern "C" fn(*mut c_void),

    state_update_mask: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, u32) -> u32,
    state_key_get_one_sym: unsafe extern "C" fn(*mut c_void, u32) -> u32,
    state_key_get_utf8: unsafe extern "C" fn(*mut c_void, u32, *mut c_char, usize) -> c_int,
    state_mod_index_is_active: unsafe extern "C" fn(*mut c_void, u32, u32) -> c_int,
}
unsafe impl Send for Xkb {}
unsafe impl Sync for Xkb {}

const RTLD_NOW: c_int = 2;

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn mmap(
        addr: *mut c_void,
        len: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        off: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> c_int;
    fn close(fd: c_int) -> c_int;
}

impl WlClient {
    fn load() -> Result<Self, String> {
        let lib = unsafe { dlopen(c"libwayland-client.so.0".as_ptr(), RTLD_NOW) };
        if lib.is_null() {
            return Err("libwayland-client.so.0 is not available".into());
        }
        macro_rules! sym {
            ($name:literal) => {{
                let name = CString::new($name).unwrap();

                let p = unsafe { dlsym(lib, name.as_ptr()) };
                if p.is_null() {
                    return Err(format!("libwayland-client has no {}", $name));
                }
                unsafe { std::mem::transmute(p) }
            }};
        }
        Ok(WlClient {
            get_fd: sym!("wl_display_get_fd"),
            flush: sym!("wl_display_flush"),
            dispatch_pending: sym!("wl_display_dispatch_pending"),
            prepare_read: sym!("wl_display_prepare_read"),
            read_events: sym!("wl_display_read_events"),
            cancel_read: sym!("wl_display_cancel_read"),
            roundtrip: sym!("wl_display_roundtrip"),
            marshal_flags: sym!("wl_proxy_marshal_flags"),
            add_listener: sym!("wl_proxy_add_listener"),
            get_version: sym!("wl_proxy_get_version"),
            set_user_data: sym!("wl_proxy_set_user_data"),
            get_error: sym!("wl_display_get_error"),
            get_protocol_error: sym!("wl_display_get_protocol_error"),
            registry_interface: sym!("wl_registry_interface"),
            compositor_interface: sym!("wl_compositor_interface"),
            subcompositor_interface: sym!("wl_subcompositor_interface"),
            subsurface_interface: sym!("wl_subsurface_interface"),
            surface_interface: sym!("wl_surface_interface"),
            seat_interface: sym!("wl_seat_interface"),
            pointer_interface: sym!("wl_pointer_interface"),
            keyboard_interface: sym!("wl_keyboard_interface"),
            touch_interface: sym!("wl_touch_interface"),
            region_interface: sym!("wl_region_interface"),
        })
    }
}

impl WlEgl {
    fn load() -> Result<Self, String> {
        let lib = unsafe { dlopen(c"libwayland-egl.so.1".as_ptr(), RTLD_NOW) };
        if lib.is_null() {
            return Err("libwayland-egl.so.1 is not available".into());
        }
        macro_rules! sym {
            ($name:literal) => {{
                let name = CString::new($name).unwrap();
                let p = unsafe { dlsym(lib, name.as_ptr()) };
                if p.is_null() {
                    return Err(format!("libwayland-egl has no {}", $name));
                }
                unsafe { std::mem::transmute(p) }
            }};
        }
        Ok(WlEgl {
            create: sym!("wl_egl_window_create"),
            resize: sym!("wl_egl_window_resize"),
        })
    }
}

const XKB_CONTEXT_NO_FLAGS: u32 = 0;

const XKB_KEYMAP_FORMAT_TEXT_V1: u32 = 1;

const XKB_STATE_MODS_EFFECTIVE: u32 = 1 << 3;

impl Xkb {
    fn load() -> Result<Self, String> {
        let lib = unsafe { dlopen(c"libxkbcommon.so.0".as_ptr(), RTLD_NOW) };
        if lib.is_null() {
            return Err("libxkbcommon.so.0 is not available".into());
        }
        macro_rules! sym {
            ($name:literal) => {{
                let name = CString::new($name).unwrap();
                let p = unsafe { dlsym(lib, name.as_ptr()) };
                if p.is_null() {
                    return Err(format!("libxkbcommon has no {}", $name));
                }
                unsafe { std::mem::transmute(p) }
            }};
        }
        Ok(Xkb {
            context_new: sym!("xkb_context_new"),
            context_unref: sym!("xkb_context_unref"),
            keymap_new_from_string: sym!("xkb_keymap_new_from_string"),
            keymap_unref: sym!("xkb_keymap_unref"),
            keymap_mod_get_index: sym!("xkb_keymap_mod_get_index"),
            state_new: sym!("xkb_state_new"),
            state_unref: sym!("xkb_state_unref"),
            state_update_mask: sym!("xkb_state_update_mask"),
            state_key_get_one_sym: sym!("xkb_state_key_get_one_sym"),
            state_key_get_utf8: sym!("xkb_state_key_get_utf8"),
            state_mod_index_is_active: sym!("xkb_state_mod_index_is_active"),
        })
    }
}

#[repr(C)]
struct RegistryListener {
    global: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *const c_char, u32),
    global_remove: unsafe extern "C" fn(*mut c_void, *mut c_void, u32),
}

#[repr(C)]
struct PointerListener {
    enter: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void, i32, i32),
    leave: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void),
    motion: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, i32, i32),
    button: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, u32, u32),
    axis: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, i32),
    frame: unsafe extern "C" fn(*mut c_void, *mut c_void),
    axis_source: unsafe extern "C" fn(*mut c_void, *mut c_void, u32),
    axis_stop: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32),
    axis_discrete: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, i32),
    axis_value120: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, i32),
    axis_relative_direction: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32),
}

#[repr(C)]
struct WlArray {
    size: usize,
    alloc: usize,
    data: *mut c_void,
}

#[repr(C)]
struct TouchListener {
    down: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, *mut c_void, i32, i32, i32),
    up: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, i32),
    motion: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, i32, i32, i32),
    frame: unsafe extern "C" fn(*mut c_void, *mut c_void),
    cancel: unsafe extern "C" fn(*mut c_void, *mut c_void),
    shape: unsafe extern "C" fn(*mut c_void, *mut c_void, i32, i32, i32),
    orientation: unsafe extern "C" fn(*mut c_void, *mut c_void, i32, i32),
}

#[repr(C)]
struct KeyboardListener {
    keymap: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, c_int, u32),
    enter: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void, *const WlArray),
    leave: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void),
    key: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, u32, u32),
    modifiers: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, u32, u32, u32),
    repeat_info: unsafe extern "C" fn(*mut c_void, *mut c_void, i32, i32),
}

#[repr(C)]
struct LockedPointerListener {
    locked: unsafe extern "C" fn(*mut c_void, *mut c_void),
    unlocked: unsafe extern "C" fn(*mut c_void, *mut c_void),
}

#[repr(C)]
struct RelativePointerListener {
    relative_motion: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, i32, i32, i32, i32),
}

#[repr(C)]
struct TextInputListener {
    enter: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void),
    leave: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void),
    preedit_string: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char, i32, i32),
    commit_string: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char),
    delete_surrounding_text: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32),
    done: unsafe extern "C" fn(*mut c_void, *mut c_void, u32),
    action: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32),
    language: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char),
    preedit_hint: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, u32, u32),
}

struct Geometry {
    width: i32,
    height: i32,
    format: i32,
}

#[derive(Default)]
struct PendingImeGroup {
    commit: Option<Option<String>>,

    preedit: Option<Option<(String, i32, i32)>>,
    delete: Option<(u32, u32)>,
}

struct ImeState {
    preedit: Option<(String, i32, i32)>,
    pending: PendingImeGroup,

    enabled: bool,

    synced_generation: Option<u32>,

    ime_producing: bool,
}
struct XkbState {
    xkb: Xkb,
    context: *mut c_void,
    keymap: *mut c_void,
    state: *mut c_void,
    shift_idx: u32,
    ctrl_idx: u32,
    alt_idx: u32,
    caps_idx: u32,
}

unsafe impl Send for XkbState {}
unsafe impl Sync for XkbState {}

struct HostWindowCell(cordial_host::host_window::HostWindow);

unsafe impl Send for HostWindowCell {}
unsafe impl Sync for HostWindowCell {}

struct TouchStandIn(#[allow(dead_code)] gtk4::gdk::Surface);

unsafe impl Send for TouchStandIn {}
unsafe impl Sync for TouchStandIn {}

pub struct WaylandWindow {
    wl: WlClient,
    egl: Option<WlEgl>,
    display: *mut c_void,
    host: HostWindowCell,

    _touch_stand_in: TouchStandIn,

    compositor: *mut c_void,
    #[allow(dead_code)]
    subcompositor: *mut c_void,
    surface: *mut c_void,
    subsurface: *mut c_void,

    parent_surface: *mut c_void,

    seat: *mut c_void,
    #[allow(dead_code)]
    pointer: *mut c_void,

    capture_pointer: *mut c_void,
    #[allow(dead_code)]
    keyboard: *mut c_void,

    touch: std::sync::atomic::AtomicPtr<c_void>,
    text_input: *mut c_void,

    pointer_constraints: *mut c_void,

    relative_pointer: *mut c_void,

    locked_pointer: Mutex<*mut c_void>,

    lock_requested_at: Mutex<Option<std::time::Instant>>,

    lock_inactive_since: Mutex<Option<std::time::Instant>>,
    conn_fd: c_int,

    buffers: Mutex<Geometry>,

    placed_at: Mutex<(i32, i32)>,
    egl_window: Mutex<*mut c_void>,

    xkb: Mutex<Option<XkbState>>,

    pointer_pos: AtomicU64,
    pointer_buttons: AtomicI32,
    down_time_ms: AtomicI64,
    clock: std::time::Instant,

    ime: Mutex<ImeState>,

    active_handle: AtomicI64,

    open_web_view_dialogs: AtomicI32,
    text_overlay_visible: AtomicBool,

    stacking_gate: Mutex<cordial_host::stacking_gate::Gate>,

    presentation_reported: bool,
    text_overlay_cache: Mutex<
        Option<(
            u32,
            u64,
            String,
            i32,
            cordial_linker_sys::game_activity::RawTextBoxInfo,
        )>,
    >,

    polled_textbox_info: Mutex<Option<PolledTextBoxInfo>>,

    last_placement: Mutex<Option<LastPlacement>>,
}

pub(crate) static LAST_EDITOR_RECT: Mutex<Option<(f32, f32, f32, f32, &'static str)>> =
    Mutex::new(None);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Placed {
    Engine,

    Carried,

    Fallback,
}

impl Placed {
    fn source(self) -> &'static str {
        match self {
            Placed::Engine => "engine geometry",
            Placed::Carried => "the previous box, while this one lays out",
            Placed::Fallback => "fallback bar",
        }
    }

    fn token(self) -> &'static str {
        match self {
            Placed::Engine => "engine",
            Placed::Carried => "carried",
            Placed::Fallback => "fallback",
        }
    }
}

struct LastPlacement {
    info: cordial_linker_sys::game_activity::RawTextBoxInfo,
    at: std::time::Instant,

    canvas: (i32, i32),
}

struct PolledTextBoxInfo {
    generation: u32,

    property_generation: u32,

    asked: std::time::Instant,

    usable: Option<cordial_linker_sys::game_activity::RawTextBoxInfo>,

    pending: Option<cordial_linker_sys::game_activity::RawTextBoxInfo>,
}

unsafe impl Send for WaylandWindow {}
unsafe impl Sync for WaylandWindow {}

static WINDOW: OnceLock<WaylandWindow> = OnceLock::new();

fn instr_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_INSTR").is_some())
}

fn redraw_nudge_disabled() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("CORDIAL_NO_REDRAW_NUDGE").is_some())
}

#[derive(Default)]
struct Globals {
    compositor: Option<(u32, u32)>,
    subcompositor: Option<(u32, u32)>,
    seat: Option<(u32, u32)>,
    text_input_manager: Option<(u32, u32)>,
    pointer_constraints: Option<(u32, u32)>,
    relative_pointer_manager: Option<(u32, u32)>,

    presentation: bool,
}

unsafe extern "C" fn registry_global(
    data: *mut c_void,
    _registry: *mut c_void,
    name: u32,
    interface: *const c_char,
    version: u32,
) {
    let globals = unsafe { &mut *(data as *mut Globals) };

    let iface = unsafe { CStr::from_ptr(interface) }.to_string_lossy();
    match iface.as_ref() {
        "wl_compositor" => globals.compositor = Some((name, version)),
        "wl_subcompositor" => globals.subcompositor = Some((name, version)),
        "wl_seat" => globals.seat = Some((name, version)),
        "zwp_text_input_manager_v3" => globals.text_input_manager = Some((name, version)),
        "zwp_pointer_constraints_v1" => globals.pointer_constraints = Some((name, version)),
        "zwp_relative_pointer_manager_v1" => {
            globals.relative_pointer_manager = Some((name, version))
        }
        "wp_presentation" => globals.presentation = true,
        _ => {}
    }
}

unsafe extern "C" fn registry_global_remove(
    _data: *mut c_void,
    _registry: *mut c_void,
    _name: u32,
) {
    super::trace(format_args!("wayland: a global was removed; not handled"));
}

static REGISTRY_LISTENER: RegistryListener = RegistryListener {
    global: registry_global,
    global_remove: registry_global_remove,
};

fn attach_touch_stand_in(
    wl: &WlClient,
    host: &cordial_host::host_window::HostWindow,
    canvas: *mut c_void,
) -> TouchStandIn {
    use gtk4::glib::prelude::ObjectType;
    use gtk4::prelude::{SurfaceExt, WidgetExt};
    let stand_in = gtk4::gdk::Surface::new_toplevel(&host.window().display());

    stand_in.set_cursor(gtk4::gdk::Cursor::from_name("none", None).as_ref());

    unsafe { (wl.set_user_data)(canvas, stand_in.as_ptr() as *mut c_void) };
    TouchStandIn(stand_in)
}

pub fn open(width: u32, height: u32, title: &str) -> Result<&'static WaylandWindow, String> {
    if let Some(w) = WINDOW.get() {
        return Ok(w);
    }
    let wl = WlClient::load()?;

    cordial_host::gtk_renderer::settle();
    cordial_host::host_window::init_wayland()?;
    let host =
        cordial_host::host_window::HostWindow::with_canvas(title, width as i32, height as i32);

    cordial_host::window_state::remember(host.window(), crate::data::root());

    host.present();
    host.wait_until_mapped(std::time::Duration::from_secs(5))?;

    let display = host
        .wl_display()
        .ok_or_else(|| "GTK's display is not a Wayland display (GDK_BACKEND?)".to_string())?;
    let parent_surface = host
        .wl_surface()
        .ok_or_else(|| "GTK's window has no wl_surface".to_string())?;

    let capture_pointer = host.wl_pointer().unwrap_or(std::ptr::null_mut());
    if !capture_pointer.is_null() {
        eprintln!(
            "[android] wayland: pointer capture uses GDK's own wl_pointer on the GTK \
             toplevel; locking any other pointer object is acknowledged while leaving the \
             desktop cursor free"
        );
    }
    let (cx, cy, cw, ch) = host
        .content_rect()
        .ok_or_else(|| "GTK's window has no content allocation".to_string())?;

    let registry = unsafe {
        (wl.marshal_flags)(
            display,
            WL_DISPLAY_GET_REGISTRY,
            wl.registry_interface,
            1,
            0,
            std::ptr::null_mut::<c_void>(),
        )
    };
    if registry.is_null() {
        return Err("wl_display_get_registry failed".into());
    }

    let globals: &'static mut Globals = Box::leak(Box::new(Globals::default()));
    unsafe {
        (wl.add_listener)(
            registry,
            &REGISTRY_LISTENER as *const RegistryListener as *const c_void,
            globals as *mut Globals as *mut c_void,
        );
        if (wl.roundtrip)(display) < 0 {
            return Err("wl_display_roundtrip failed while enumerating globals".into());
        }
    }

    let Some((compositor_name, compositor_ver)) = globals.compositor else {
        return Err("compositor advertises no wl_compositor".into());
    };
    let Some((subcompositor_name, subcompositor_ver)) = globals.subcompositor else {
        return Err(
            "compositor advertises no wl_subcompositor; the engine's surface cannot be embedded"
                .into(),
        );
    };
    let Some((seat_name, seat_ver)) = globals.seat else {
        return Err("compositor advertises no wl_seat".into());
    };

    let text_input_manager_global = globals.text_input_manager;
    let presentation_reported = globals.presentation;
    if text_input_manager_global.is_none() {
        eprintln!(
            "[android] wayland: compositor advertises no zwp_text_input_manager_v3; \
             text entry will not have IME composition (see ADR-011)"
        );
    }

    let bind = |name: u32,
                want_version: u32,
                target_ver: u32,
                interface: &WlInterface,
                iface_name: &str| unsafe {
        let version = want_version.min(target_ver);
        let iface_c = CString::new(iface_name).unwrap();
        (wl.marshal_flags)(
            registry,
            WL_REGISTRY_BIND,
            interface as *const WlInterface,
            version,
            0,
            name,
            iface_c.as_ptr(),
            version,
            std::ptr::null_mut::<c_void>(),
        )
    };

    let compositor = bind(
        compositor_name,
        1,
        compositor_ver,
        unsafe { &*wl.compositor_interface },
        "wl_compositor",
    );
    if compositor.is_null() {
        return Err("binding wl_compositor failed".into());
    }
    let subcompositor = bind(
        subcompositor_name,
        1,
        subcompositor_ver,
        unsafe { &*wl.subcompositor_interface },
        "wl_subcompositor",
    );
    if subcompositor.is_null() {
        return Err("binding wl_subcompositor failed".into());
    }
    let seat = bind(
        seat_name,
        1,
        seat_ver,
        unsafe { &*wl.seat_interface },
        "wl_seat",
    );
    if seat.is_null() {
        return Err("binding wl_seat failed".into());
    }

    unsafe {
        (wl.add_listener)(
            seat,
            &SEAT_LISTENER as *const SeatListener as *const c_void,
            std::ptr::null_mut(),
        );
        if (wl.roundtrip)(display) < 0 {
            return Err(
                "wl_display_roundtrip failed while asking wl_seat for its capabilities".into(),
            );
        }
    }

    let text_input_manager = text_input_manager_global.and_then(|(name, ver)| {
        let want = TEXT_INPUT_MANAGER_INTERFACE.version as u32;
        let m = bind(
            name,
            want,
            ver,
            &TEXT_INPUT_MANAGER_INTERFACE,
            "zwp_text_input_manager_v3",
        );
        (!m.is_null()).then_some(m)
    });

    let surface = unsafe {
        (wl.marshal_flags)(
            compositor,
            WL_COMPOSITOR_CREATE_SURFACE,
            wl.surface_interface,
            1,
            0,
            std::ptr::null_mut::<c_void>(),
        )
    };
    if surface.is_null() {
        return Err("wl_compositor.create_surface failed".into());
    }
    let touch_stand_in = attach_touch_stand_in(&wl, &host, surface);
    let subsurface = unsafe {
        (wl.marshal_flags)(
            subcompositor,
            WL_SUBCOMPOSITOR_GET_SUBSURFACE,
            wl.subsurface_interface,
            1,
            0,
            std::ptr::null_mut::<c_void>(),
            surface,
            parent_surface,
        )
    };
    if subsurface.is_null() {
        return Err("wl_subcompositor.get_subsurface failed".into());
    }
    unsafe {
        (wl.marshal_flags)(subsurface, WL_SUBSURFACE_SET_DESYNC, std::ptr::null(), 1, 0);
        (wl.marshal_flags)(
            subsurface,
            WL_SUBSURFACE_SET_POSITION,
            std::ptr::null(),
            1,
            0,
            cx,
            cy,
        );
        (wl.marshal_flags)(surface, WL_SURFACE_COMMIT, std::ptr::null(), 1, 0);
    }

    host.queue_commit();
    host.pump();

    println!("[android] wayland: canvas {cw}x{ch} at ({cx},{cy}) as a subsurface of the libadwaita window");

    let caps = SEAT_CAPS.load(Ordering::SeqCst);
    let pointer = if caps & WL_SEAT_CAPABILITY_POINTER != 0 {
        unsafe {
            (wl.marshal_flags)(
                seat,
                WL_SEAT_GET_POINTER,
                wl.pointer_interface,
                1,
                0,
                std::ptr::null_mut::<c_void>(),
            )
        }
    } else {
        eprintln!("[android] wayland: the seat advertises no pointer; running without one");
        std::ptr::null_mut()
    };
    let keyboard = if caps & WL_SEAT_CAPABILITY_KEYBOARD != 0 {
        unsafe {
            (wl.marshal_flags)(
                seat,
                WL_SEAT_GET_KEYBOARD,
                wl.keyboard_interface,
                1,
                0,
                std::ptr::null_mut::<c_void>(),
            )
        }
    } else {
        eprintln!("[android] wayland: the seat advertises no keyboard; running without one");
        std::ptr::null_mut()
    };

    let watch_pointer = if on_hyprland()
        && drag_lock_allowed(true, std::env::var("CORDIAL_DRAG_LOCK").ok().as_deref())
        && !no_drag_lock()
        && caps & WL_SEAT_CAPABILITY_POINTER != 0
        && seat_ver >= 5
    {
        let watch_seat = bind(
            seat_name,
            5,
            seat_ver,
            unsafe { &*wl.seat_interface },
            "wl_seat",
        );
        if watch_seat.is_null() {
            std::ptr::null_mut()
        } else {
            unsafe {
                (wl.marshal_flags)(
                    watch_seat,
                    WL_SEAT_GET_POINTER,
                    wl.pointer_interface,
                    5,
                    0,
                    std::ptr::null_mut::<c_void>(),
                )
            }
        }
    } else {
        std::ptr::null_mut()
    };

    let touch = if caps & WL_SEAT_CAPABILITY_TOUCH != 0 && !super::input::no_touch() {
        unsafe {
            (wl.marshal_flags)(
                seat,
                WL_SEAT_GET_TOUCH,
                wl.touch_interface,
                1,
                0,
                std::ptr::null_mut::<c_void>(),
            )
        }
    } else {
        if super::input::no_touch() {
            eprintln!(
                "[android] wayland: CORDIAL_NO_TOUCH=1; not asking the seat for a touchscreen"
            );
        } else {
            eprintln!("[android] wayland: the seat advertises no touchscreen; running without one");
        }
        std::ptr::null_mut()
    };

    super::input::report_touchscreen(caps & WL_SEAT_CAPABILITY_TOUCH != 0);

    let relative_pointer = globals.relative_pointer_manager.and_then(|(name, ver)| {
        let mgr = bind(
            name,
            1,
            ver,
            &RELATIVE_POINTER_MANAGER_INTERFACE,
            "zwp_relative_pointer_manager_v1",
        );
        if mgr.is_null() || capture_pointer.is_null() {
            return None;
        }

        let rp = unsafe {
            (wl.marshal_flags)(
                mgr,
                RELATIVE_POINTER_MANAGER_GET_RELATIVE_POINTER,
                &RELATIVE_POINTER_INTERFACE,
                1,
                0,
                std::ptr::null_mut::<c_void>(),
                capture_pointer,
            )
        };
        (!rp.is_null()).then_some(rp)
    });
    let pointer_constraints = match (globals.pointer_constraints, relative_pointer) {
        (Some((name, ver)), Some(_)) => bind(
            name,
            1,
            ver,
            &POINTER_CONSTRAINTS_INTERFACE,
            "zwp_pointer_constraints_v1",
        ),
        _ => {
            if capture_pointer.is_null() {
                eprintln!(
                    "[android] wayland: GDK exposed no wl_pointer for its default seat; \
                     pointer capture is disabled rather than attaching a false lock to \
                     Cordial's secondary pointer"
                );
            } else {
                eprintln!(
                    "[android] wayland: this compositor advertises no \
                     zwp_pointer_constraints_v1/zwp_relative_pointer_manager_v1 pair; \
                     the pointer cannot be captured, so first person and camera drags \
                     will let the cursor leave the window"
                );
            }
            std::ptr::null_mut()
        }
    };

    let text_input = text_input_manager.and_then(|mgr| {
        let version = unsafe { (wl.get_version)(mgr) };
        let ti = unsafe {
            (wl.marshal_flags)(
                mgr,
                TEXT_INPUT_MANAGER_GET_TEXT_INPUT,
                &TEXT_INPUT_INTERFACE,
                version,
                0,
                std::ptr::null_mut::<c_void>(),
                seat,
            )
        };
        (!ti.is_null()).then_some(ti)
    });

    let conn_fd = unsafe { (wl.get_fd)(display) };

    let egl = match WlEgl::load() {
        Ok(e) => Some(e),
        Err(e) => {
            eprintln!("[android] wayland: {e}; GLES window surfaces will not be available");
            None
        }
    };

    let host = WaylandWindow {
        wl,
        egl,
        display,
        host: HostWindowCell(host),
        _touch_stand_in: touch_stand_in,
        compositor,
        subcompositor,
        surface,
        subsurface,
        parent_surface,
        seat,
        pointer,
        capture_pointer,
        keyboard,
        touch: std::sync::atomic::AtomicPtr::new(touch),
        text_input: text_input.unwrap_or(std::ptr::null_mut()),
        pointer_constraints,
        relative_pointer: relative_pointer.unwrap_or(std::ptr::null_mut()),
        locked_pointer: Mutex::new(std::ptr::null_mut()),
        lock_requested_at: Mutex::new(None),
        lock_inactive_since: Mutex::new(None),
        conn_fd,
        buffers: Mutex::new(Geometry {
            width: cw,
            height: ch,
            format: super::window::WINDOW_FORMAT_RGBA_8888,
        }),
        placed_at: Mutex::new((cx, cy)),
        egl_window: Mutex::new(std::ptr::null_mut()),
        xkb: Mutex::new(None),
        pointer_pos: AtomicU64::new(pack_pointer_position(0.0, 0.0)),
        pointer_buttons: AtomicI32::new(0),
        down_time_ms: AtomicI64::new(0),
        clock: std::time::Instant::now(),
        ime: Mutex::new(ImeState {
            preedit: None,
            pending: PendingImeGroup::default(),
            enabled: false,
            synced_generation: None,
            ime_producing: false,
        }),
        active_handle: AtomicI64::new(0),
        open_web_view_dialogs: AtomicI32::new(0),
        text_overlay_visible: AtomicBool::new(false),
        stacking_gate: Mutex::new(cordial_host::stacking_gate::Gate::new(
            cordial_host::stacking_gate::Mode::from_env(),
        )),
        presentation_reported,
        text_overlay_cache: Mutex::new(None),
        polled_textbox_info: Mutex::new(None),
        last_placement: Mutex::new(None),
    };
    let host = WINDOW.get_or_init(|| host);

    host.host
        .0
        .set_editor_font_family(super::editor_font::install().map(str::to_owned));

    host.host.0.connect_editor_changed(|text, caret| {
        let Some(w) = WINDOW.get() else { return };

        let Some(which) = cordial_linker_sys::game_activity::focused_textbox() else {
            return;
        };

        super::input::adopt_editor_text(text, caret);
        let handle = w.active_handle.load(Ordering::Relaxed);
        if handle != 0 {
            let _ = cordial_linker_sys::game_activity::text_input(handle, text, caret, caret);
        }
        w.send_current_text(which);
        if handle != 0 {
            super::input::deliver_surface_redraw(handle);
        }
    });

    host.host.0.connect_editor_activate(|| {
        let Some(w) = WINDOW.get() else { return };
        let Some(which) = cordial_linker_sys::game_activity::focused_textbox() else {
            return;
        };
        w.send_current_text(which);
        super::input::return_pressed(which);
    });

    unsafe {
        if !pointer.is_null() {
            (host.wl.add_listener)(
                pointer,
                &POINTER_LISTENER as *const PointerListener as *const c_void,
                std::ptr::null_mut(),
            );
        }
        if !watch_pointer.is_null() {
            (host.wl.add_listener)(
                watch_pointer,
                &WATCH_POINTER_LISTENER as *const PointerListener as *const c_void,
                std::ptr::null_mut(),
            );
            FRAME_WATCH_ACTIVE.store(true, Ordering::Release);
            println!(
                "[android] wayland: Hyprland takes the camera button away when the pointer lock \
                 activates and never reports its release; a version-5 pointer is watching for \
                 the frame that does, so right-drag can hold the lock"
            );
        }
        if !keyboard.is_null() {
            (host.wl.add_listener)(
                keyboard,
                &KEYBOARD_LISTENER as *const KeyboardListener as *const c_void,
                std::ptr::null_mut(),
            );
        }
        if !touch.is_null() {
            (host.wl.add_listener)(
                touch,
                &TOUCH_LISTENER as *const TouchListener as *const c_void,
                std::ptr::null_mut(),
            );
            println!("[android] wayland: the seat has a touchscreen; wl_touch bound");
        }
        if !host.relative_pointer.is_null() {
            (host.wl.add_listener)(
                host.relative_pointer,
                &RELATIVE_POINTER_LISTENER as *const RelativePointerListener as *const c_void,
                std::ptr::null_mut(),
            );
        }
        if !host.text_input.is_null() {
            (host.wl.add_listener)(
                host.text_input,
                &TEXT_INPUT_LISTENER as *const TextInputListener as *const c_void,
                std::ptr::null_mut(),
            );
        }
        (host.wl.flush)(display);
    }

    if !host.pointer_constraints.is_null()
        && !no_pointer_lock()
        && WaylandWindow::constrain_toplevel()
    {
        host.host.0.set_canvas_in_input_region(true);
    }

    Ok(host)
}

impl WaylandWindow {
    fn apply_resize(&self, width: i32, height: i32) {
        if instr_on() {
            eprintln!("[instr] apply_resize(entry) requested {width}x{height}");
        }
        if width <= 0 || height <= 0 {
            if instr_on() {
                eprintln!("[instr] apply_resize(reject) non-positive {width}x{height}");
            }
            return;
        }
        let format = {
            let mut g = self.buffers.lock().unwrap_or_else(|e| e.into_inner());
            if g.width == width && g.height == height {
                if instr_on() {
                    eprintln!(
                        "[instr] apply_resize(early-return) already {}x{}; geometry() stays stale",
                        g.width, g.height
                    );
                }
                return;
            }
            if instr_on() {
                eprintln!(
                    "[instr] apply_resize(accept) {}x{} -> {width}x{height}",
                    g.width, g.height
                );
            }
            g.width = width;
            g.height = height;
            g.format
        };

        super::config::set_screen(width, height);
        let egl_win = *self.egl_window.lock().unwrap_or_else(|e| e.into_inner());
        if let (Some(egl), false) = (&self.egl, egl_win.is_null()) {
            unsafe { (egl.resize)(egl_win, width, height, 0, 0) };
        }
        let handle = self.active_handle.load(Ordering::Relaxed);
        if instr_on() {
            eprintln!("[instr] surface_resized -> {width}x{height}");
        }
        if handle != 0 {
            if let Err(e) =
                cordial_linker_sys::game_activity::surface_resized(handle, format, width, height)
            {
                super::trace(format_args!("wayland: surface resize failed: {e}"));
            }
        }
        if instr_on() {
            eprintln!("[instr] surface_resized {width}x{height} returned");
        }

        if handle != 0 && !redraw_nudge_disabled() {
            match cordial_linker_sys::game_activity::surface_redraw_needed(handle) {
                Ok(Some(())) => {}

                Ok(None) => {}
                Err(e) => super::trace(format_args!("wayland: redraw nudge failed: {e}")),
            }
            if instr_on() {
                eprintln!("[instr] redraw_needed sent after {width}x{height}");
            }
        }
    }

    fn sync_canvas_geometry(&self) {
        let Some((x, y, w, h)) = self.host.0.content_rect() else {
            if !NO_CONTENT_RECT.swap(true, Ordering::Relaxed) {
                println!("[android] wayland: no content rectangle to place the canvas by");
            }
            return;
        };

        self.host.0.set_canvas_cutout(x, y, w, h);

        if NO_CONTENT_RECT.swap(false, Ordering::Relaxed) {
            println!("[android] wayland: content rectangle is back, {w}x{h} at ({x}, {y})");
        }
        let moved = {
            let mut placed = self.placed_at.lock().unwrap_or_else(|e| e.into_inner());
            let moved = *placed != (x, y);
            *placed = (x, y);
            moved
        };

        let first = !EVER_PLACED.swap(true, Ordering::Relaxed);
        if moved || first {
            INSTR_SET_POSITIONS.fetch_add(1, Ordering::Relaxed);
            INSTR_QUEUE_COMMITS.fetch_add(1, Ordering::Relaxed);
            if instr_on() {
                eprintln!("[instr] set_position({x}, {y}) size={w}x{h}");
            }

            unsafe {
                (self.wl.marshal_flags)(
                    self.subsurface,
                    WL_SUBSURFACE_SET_POSITION,
                    std::ptr::null(),
                    1,
                    0,
                    x,
                    y,
                );
            }

            self.host.0.queue_commit();

            unsafe {
                (self.wl.marshal_flags)(
                    self.parent_surface,
                    WL_SURFACE_COMMIT,
                    std::ptr::null(),
                    1,
                    0,
                );
            }
        }

        self.apply_resize(w, h);
    }

    pub fn webview_dialog_opened(&self) {
        self.open_web_view_dialogs.fetch_add(1, Ordering::SeqCst);
        self.reconcile_stacking();

        self.host.0.set_dialog_up(true);

        super::input::forget_pending_unlocked_delta();
    }

    pub fn webview_dialog_closed(&self) {
        self.open_web_view_dialogs.fetch_sub(1, Ordering::SeqCst);
        self.reconcile_stacking();

        if self.open_web_view_dialogs.load(Ordering::SeqCst) == 0 {
            self.host.0.set_dialog_up(false);
        }

        super::input::forget_pending_unlocked_delta();
    }

    fn update_text_overlay(
        &self,
        generation: u32,
        revision: u64,
        text: &str,
        caret: i32,
        info: cordial_linker_sys::game_activity::RawTextBoxInfo,
        placed: Placed,
    ) {
        let mut cache = self
            .text_overlay_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let unchanged = cache
            .as_ref()
            .is_some_and(|(g, r, old, old_caret, old_info)| {
                *g == generation
                    && *r == revision
                    && old == text
                    && *old_caret == caret
                    && *old_info == info
            });
        if unchanged {
            return;
        }
        *cache = Some((generation, revision, text.to_owned(), caret, info));
        drop(cache);
        *LAST_EDITOR_RECT.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((info.x, info.y, info.width, info.height, placed.token()));

        let face = match (placed, super::editor_font::font_id(&info)) {
            (Placed::Fallback, _) | (_, None) => None,
            (_, Some(id)) => match super::editor_font::face_for_id(id) {
                Some(face) => Some((id, face)),
                None => {
                    let fallback = super::editor_font::default_face();
                    super::editor_font::log_unresolved(id, fallback);
                    fallback.map(|face| (id, face))
                }
            },
        };

        if super::input::trace_text() {
            let (slot, id, family, ratio) = match (super::editor_font::font_slot(), face.as_ref()) {
                (Some(slot), Some((id, face))) => (
                    slot.to_string(),
                    id.to_string(),
                    face.family.clone(),
                    face.from_rbx_font_ratio,
                ),
                (Some(slot), None) => (
                    slot.to_string(),
                    "n/a".to_owned(),
                    "(process default)".to_owned(),
                    1.0,
                ),
                (None, _) => (
                    "off".to_owned(),
                    "n/a".to_owned(),
                    "(process default)".to_owned(),
                    1.0,
                ),
            };
            eprintln!(
                "[cordial] text editor placed from {} x={} y={} w={} h={} \
                 xAlign={} yAlign={} multiline={} textInputType={} returnKeyType={} \
                 textWrapped={} fontSlot={slot} fontId={id} family={family:?} \
                 fontSize={} fromRbxFontRatio={ratio} drawnFontSize={}",
                placed.source(),
                info.x,
                info.y,
                info.width,
                info.height,
                info.x_alignment,
                info.y_alignment,
                info.multiline,
                info.text_input_type,
                info.return_key_type,
                info.text_wrapped,
                info.font_size,
                info.font_size * ratio,
            );
        }

        let font_size = match face.as_ref() {
            Some((_, f)) => info.font_size * f.from_rbx_font_ratio,
            None => info.font_size,
        };

        self.host
            .0
            .set_text_overlay(Some(cordial_host::host_window::TextOverlay {
                text,
                caret_chars: caret,
                x: info.x,
                y: info.y,
                width: info.width,
                height: info.height,
                font_size,
                text_color: info.text_color as u32,
                font_family: face.as_ref().map(|(_, f)| f.family.as_str()),
                font_weight: face.as_ref().map_or(400, |(_, f)| f.weight),
                font_italic: face.as_ref().is_some_and(|(_, f)| f.italic),

                password: matches!(info.text_input_type, 5 | 9 | 10),

                multiline: info.multiline != 0,
                text_wrapped: info.text_wrapped != 0,

                fallback: placed == Placed::Fallback,

                x_alignment: info.x_alignment,
                y_alignment: info.y_alignment,
            }));
        self.text_overlay_visible.store(true, Ordering::SeqCst);
        self.reconcile_stacking();
    }

    fn fallback_textbox_info(&self) -> cordial_linker_sys::game_activity::RawTextBoxInfo {
        let (w, h) = match self.host.0.content_rect() {
            Some((_, _, w, h)) => (w as f32, h as f32),

            None => (1280.0, 720.0),
        };
        let width = (w * 0.6).max(240.0);
        let height = 44.0;
        cordial_linker_sys::game_activity::RawTextBoxInfo {
            x: (w - width) / 2.0,
            y: (h * 0.72).min(h - height - 8.0).max(0.0),
            width,
            height,
            font_size: 18.0,

            text_color: 0x00FF_FFFFu32 as i32,

            y_alignment: 1,
            ..Default::default()
        }
    }

    fn polled_textbox_info(
        &self,
        generation: u32,
    ) -> Option<cordial_linker_sys::game_activity::RawTextBoxInfo> {
        const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

        let native = super::input::textbox_info_native();
        if native.is_null() {
            return None;
        }
        let mut state = self
            .polled_textbox_info
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let now = std::time::Instant::now();
        let property_generation = cordial_linker_sys::game_activity::textbox_property_generation();
        match state.as_ref() {
            Some(p)
                if p.generation == generation && p.property_generation == property_generation =>
            {
                if now.duration_since(p.asked) < POLL_INTERVAL {
                    return p.usable;
                }
            }

            _ => {
                *state = Some(PolledTextBoxInfo {
                    generation,
                    property_generation,
                    asked: now,
                    usable: None,
                    pending: None,
                });
            }
        }
        let carried = state.as_ref().and_then(|p| p.usable);
        let pending = state.as_ref().and_then(|p| p.pending);
        let canvas = super::canvas_size();

        let fresh = match unsafe { cordial_linker_sys::game_activity::textbox_info_now(native) } {
            Ok(Some(i))
                if i.width > 0.0 && i.height > 0.0 && Self::info_fits_canvas(&i, canvas) =>
            {
                Some(i)
            }
            Ok(_) => None,
            Err(e) => {
                if super::input::trace_text() {
                    eprintln!("[cordial] nativeGetTextBoxInfo failed: {e}");
                }
                None
            }
        };

        let (answer, new_pending) = match fresh {
            Some(i) if pending == Some(i) => (Some(i), Some(i)),
            Some(i) => (carried, Some(i)),

            None => (carried, pending),
        };
        *state = Some(PolledTextBoxInfo {
            generation,
            property_generation,
            asked: now,
            usable: answer,
            pending: new_pending,
        });
        answer
    }

    fn info_fits_canvas(
        info: &cordial_linker_sys::game_activity::RawTextBoxInfo,
        (canvas_w, canvas_h): (i32, i32),
    ) -> bool {
        if canvas_w <= 0 || canvas_h <= 0 {
            return true;
        }
        const MARGIN: f32 = 8.0;
        info.x >= -MARGIN
            && info.y >= -MARGIN
            && info.x + info.width <= canvas_w as f32 + MARGIN
            && info.y + info.height <= canvas_h as f32 + MARGIN
    }

    fn resolve_textbox_geometry(
        &self,
        generation: u32,
    ) -> (cordial_linker_sys::game_activity::RawTextBoxInfo, Placed) {
        const CARRY_OVER: std::time::Duration = std::time::Duration::from_millis(1_500);

        let canvas = super::canvas_size();

        let volunteered = match cordial_linker_sys::game_activity::focused_textbox_info() {
            Some(info)
                if info.width > 0.0
                    && info.height > 0.0
                    && Self::info_fits_canvas(&info, canvas) =>
            {
                Some(info)
            }
            _ => None,
        };
        let found = self.polled_textbox_info(generation).or(volunteered);
        let mut last = self
            .last_placement
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        let found = match (found, last.as_ref()) {
            (Some(info), Some(p)) if info == p.info && p.canvas != canvas => None,
            (found, _) => found,
        };
        if let Some(info) = found {
            *last = Some(LastPlacement {
                info,
                at: std::time::Instant::now(),
                canvas,
            });
            return (info, Placed::Engine);
        }

        if let Some(p) = last.as_ref() {
            if p.at.elapsed() < CARRY_OVER {
                return (p.info, Placed::Carried);
            }
        }
        (self.fallback_textbox_info(), Placed::Fallback)
    }

    fn sync_text_overlay(&self) {
        let Some(_which) = cordial_linker_sys::game_activity::focused_textbox() else {
            if self.text_overlay_visible.swap(false, Ordering::SeqCst) {
                *self
                    .text_overlay_cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = None;
                *LAST_EDITOR_RECT.lock().unwrap_or_else(|e| e.into_inner()) = None;
                self.host.0.set_text_overlay(None);
                self.reconcile_stacking();
            }
            return;
        };

        super::input::apply_engine_text();
        let generation = cordial_linker_sys::game_activity::textbox_generation();
        let revision = super::input::text_buffer_revision();

        let (info, placed) = self.resolve_textbox_geometry(generation);
        if self
            .text_overlay_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|(g, r, _, _, old_info)| {
                *g == generation && *r == revision && *old_info == info
            })
        {
            return;
        }
        let (text, caret) = super::input::text_buffer_snapshot();
        self.update_text_overlay(
            generation,
            super::input::text_buffer_revision(),
            &text,
            caret,
            info,
            placed,
        );
    }

    fn reconcile_stacking(&self) {
        use cordial_host::stacking_gate::Step;
        let want_below = self.text_overlay_visible.load(Ordering::SeqCst)
            || self.open_web_view_dialogs.load(Ordering::SeqCst) > 0;
        let mut gate = self.stacking_gate.lock().unwrap_or_else(|e| e.into_inner());
        let committed = gate.is_arming()
            && self
                .host
                .0
                .present_probe_committed(self.presentation_reported);
        let step = gate.poll(want_below, std::time::Instant::now(), committed);

        drop(gate);
        match step {
            Step::Idle => {}
            Step::Arm => {
                self.host.0.arm_present_probe();
                if super::input::trace_text() {
                    println!("[android] wayland: canvas lowering armed, waiting for a GTK frame");
                }
            }
            Step::Lower => {
                let prepared = self.host.0.is_probe_armed();
                if prepared {
                    println!(
                        "[android] wayland: GTK committed a frame ({}); lowering the canvas",
                        self.host.0.present_probe_report()
                    );
                    self.host.0.disarm_present_probe(false);
                }
                self.set_engine_stacking(false, prepared);
            }
            Step::GiveUp { attempt } => {
                let report = self.host.0.present_probe_report();
                self.host.0.disarm_present_probe(true);

                if attempt == 1 || attempt % 10 == 0 {
                    println!(
                        "[android] wayland: GTK committed no frame within {} ms of being asked (attempt {attempt}; {report}); the canvas stays above the window so the game stays visible, and the editor cannot be seen until GTK presents. GSK_RENDERER=cairo takes GTK off the GL path if that is the cause",
                        cordial_host::stacking_gate::CONFIRM_TIMEOUT.as_millis(),
                    );
                }
            }
            Step::Cancel => self.host.0.disarm_present_probe(true),
            Step::Raise => self.set_engine_stacking(true, false),
        }
    }

    fn set_engine_stacking(&self, above: bool, prepared: bool) {
        if !above && !prepared {
            self.host.0.set_canvas_see_through(true);
            self.host.0.repaint_now();
        }
        let opcode = if above {
            WL_SUBSURFACE_PLACE_ABOVE
        } else {
            WL_SUBSURFACE_PLACE_BELOW
        };

        unsafe {
            (self.wl.marshal_flags)(
                self.subsurface,
                opcode,
                std::ptr::null(),
                1,
                0,
                self.parent_surface,
            );
        }
        self.host.0.queue_commit();
        if !above {
            let rects = self.host.0.opaque_region_rects();
            let region = if rects.is_empty() {
                std::ptr::null_mut()
            } else {
                let region = unsafe {
                    (self.wl.marshal_flags)(
                        self.compositor,
                        WL_COMPOSITOR_CREATE_REGION,
                        self.wl.region_interface,
                        1,
                        0,
                        std::ptr::null_mut::<c_void>(),
                    )
                };
                if !region.is_null() {
                    for (x, y, w, h) in rects {
                        unsafe {
                            (self.wl.marshal_flags)(
                                region,
                                WL_REGION_ADD,
                                std::ptr::null(),
                                1,
                                0,
                                x,
                                y,
                                w,
                                h,
                            );
                        }
                    }
                }
                region
            };

            unsafe {
                (self.wl.marshal_flags)(
                    self.parent_surface,
                    WL_SURFACE_SET_OPAQUE_REGION,
                    std::ptr::null(),
                    1,
                    0,
                    region,
                );
            }
            if !region.is_null() {
                unsafe {
                    (self.wl.marshal_flags)(
                        region,
                        WL_REGION_DESTROY,
                        std::ptr::null(),
                        1,
                        WL_MARSHAL_FLAG_DESTROY,
                        std::ptr::null_mut::<c_void>(),
                    );
                }
            }
        }

        unsafe {
            (self.wl.marshal_flags)(
                self.parent_surface,
                WL_SURFACE_COMMIT,
                std::ptr::null(),
                1,
                0,
            );
        }

        if above {
            self.host.0.set_canvas_see_through(false);
        }
        println!(
            "[android] wayland: engine subsurface placed {} the host window (web-view dialogs open: {})",
            if above { "above" } else { "below" },
            self.open_web_view_dialogs.load(Ordering::SeqCst),
        );
    }

    pub fn geometry(&self) -> (i32, i32, i32) {
        let g = self.buffers.lock().unwrap_or_else(|e| e.into_inner());
        (g.width, g.height, g.format)
    }

    pub fn window(&self) -> &adw::Window {
        self.host.0.window()
    }

    pub fn connection_fd(&self) -> c_int {
        self.conn_fd
    }

    pub fn wl_display(&self) -> *mut c_void {
        self.display
    }

    pub fn wl_surface(&self) -> *mut c_void {
        self.surface
    }

    fn egl_window(&self) -> Option<*mut c_void> {
        let mut slot = self.egl_window.lock().unwrap_or_else(|e| e.into_inner());
        if !slot.is_null() {
            return Some(*slot);
        }
        let egl = self.egl.as_ref()?;
        let (w, h, _) = self.geometry();

        let win = unsafe { (egl.create)(self.surface, w, h) };
        if win.is_null() {
            return None;
        }
        *slot = win;
        Some(win)
    }
}

pub fn current() -> Option<&'static WaylandWindow> {
    WINDOW.get()
}

fn fixed_to_f32(v: i32) -> f32 {
    v as f32 / 256.0
}

fn pack_pointer_position(x: f32, y: f32) -> u64 {
    ((x.to_bits() as u64) << 32) | y.to_bits() as u64
}

fn unpack_pointer_position(position: u64) -> (f32, f32) {
    (
        f32::from_bits((position >> 32) as u32),
        f32::from_bits(position as u32),
    )
}

fn linux_button_to_android(button: u32) -> Option<i32> {
    const BTN_LEFT: u32 = 0x110;
    const BTN_RIGHT: u32 = 0x111;
    const BTN_MIDDLE: u32 = 0x112;
    const BTN_SIDE: u32 = 0x113;
    const BTN_EXTRA: u32 = 0x114;
    match button {
        BTN_LEFT => Some(super::input::BUTTON_PRIMARY),
        BTN_RIGHT => Some(super::input::BUTTON_SECONDARY),
        BTN_MIDDLE => Some(super::input::BUTTON_TERTIARY),
        BTN_SIDE => Some(super::input::BUTTON_BACK),
        BTN_EXTRA => Some(super::input::BUTTON_FORWARD),
        _ => None,
    }
}

impl WaylandWindow {
    fn now_ms(&self) -> i64 {
        self.clock.elapsed().as_millis() as i64
    }

    fn set_pointer_position(&self, x: f32, y: f32) {
        self.pointer_pos
            .store(pack_pointer_position(x, y), Ordering::Release);
    }

    fn pointer_position(&self) -> (f32, f32) {
        unpack_pointer_position(self.pointer_pos.load(Ordering::Acquire))
    }

    fn canvas_centre(&self) -> (f32, f32) {
        let (w, h, _) = self.geometry();
        (w as f32 / 2.0, h as f32 / 2.0)
    }

    fn dispatch_pointer_motion(&self, x: f32, y: f32) {
        self.set_pointer_position(x, y);
        let handle = self.active_handle.load(Ordering::Relaxed);
        let buttons = self.pointer_buttons.load(Ordering::Relaxed);
        let down_time = self.down_time_ms.load(Ordering::Relaxed);
        let now = self.now_ms();
        let action = if buttons != 0 {
            super::input::ACTION_MOVE
        } else {
            super::input::ACTION_HOVER_MOVE
        };
        if handle != 0 {
            super::input::deliver_mouse(handle, action, x, y, buttons, 0, now, down_time);
        }
        super::input::pass_mouse_move(x, y);
    }

    fn reconcile_pointer_buttons(&self) {
        let due = drag_hold().batch_end(
            self.now_ms(),
            POINTER_LOCK_ACTIVE.load(Ordering::Acquire),
            LAST_COUNTED_EVENT_MS.load(Ordering::Relaxed),
        );
        if due != 0 {
            self.release_buttons(due);
        }
        let owns_pointer = pointer_event_is_the_engines(
            POINTER_ON_CANVAS.load(Ordering::Acquire),
            POINTER_LOCK_ACTIVE.load(Ordering::Acquire),
        ) || drag_hold().holding();
        if !owns_pointer || dialog_in_front(self) || self.host.0.focused() == Some(false) {
            self.release_held_buttons();
        }
    }

    fn release_held_buttons(&self) {
        let held = self.pointer_buttons.load(Ordering::Relaxed);
        self.release_buttons(held);
    }

    fn release_buttons(&self, mask: i32) {
        let held = self.pointer_buttons.load(Ordering::Relaxed) & mask;
        if held == 0 {
            return;
        }
        for button in [
            super::input::BUTTON_PRIMARY,
            super::input::BUTTON_SECONDARY,
            super::input::BUTTON_TERTIARY,
            super::input::BUTTON_BACK,
            super::input::BUTTON_FORWARD,
        ] {
            if held & button != 0 {
                if super::input::trace_mouse() {
                    eprintln!("[cordial] pointer ownership lost holding {button}; releasing it");
                }
                self.dispatch_pointer_button(button, false);
            }
        }
    }

    fn dispatch_pointer_button(&self, android_button: i32, press: bool) {
        let (x, y) = self.pointer_position();
        let handle = self.active_handle.load(Ordering::Relaxed);
        let now = self.now_ms();

        if press {
            let before = self
                .pointer_buttons
                .fetch_or(android_button, Ordering::Relaxed);
            LAST_POINTER_BUTTONS.store(before | android_button, Ordering::Relaxed);
            if before == 0 {
                self.down_time_ms.store(now, Ordering::Relaxed);
            }
            let down_time = self.down_time_ms.load(Ordering::Relaxed);
            if handle != 0 {
                super::input::deliver_mouse_button(
                    handle,
                    true,
                    before,
                    android_button,
                    x,
                    y,
                    now,
                    down_time,
                );
            }
        } else {
            drag_hold().forget(android_button);
            let before = self
                .pointer_buttons
                .fetch_and(!android_button, Ordering::Relaxed);
            LAST_POINTER_BUTTONS.store(before & !android_button, Ordering::Relaxed);
            let down_time = self.down_time_ms.load(Ordering::Relaxed);
            if handle != 0 {
                super::input::deliver_mouse_button(
                    handle,
                    false,
                    before,
                    android_button,
                    x,
                    y,
                    now,
                    down_time,
                );
            }
        }

        super::input::pass_mouse_button(x, y, press, android_button);

        if android_button == super::input::BUTTON_SECONDARY {
            if press {
                let already = super::input::engine_wants_pointer_lock() == Some(true)
                    && !AWAIT_ENGINE_UNLOCK_AFTER_RIGHT_DRAG.load(Ordering::Acquire);
                LOCK_WANTED_BEFORE_RIGHT_DRAG.store(already, Ordering::Release);
                SHIFT_DURING_RIGHT_DRAG.store(false, Ordering::Release);
            } else {
                let shift_locked = SHIFT_DURING_RIGHT_DRAG.load(Ordering::Acquire)
                    && super::input::engine_wants_pointer_lock() == Some(true);
                let survives =
                    LOCK_WANTED_BEFORE_RIGHT_DRAG.load(Ordering::Acquire) || shift_locked;
                AWAIT_ENGINE_UNLOCK_AFTER_RIGHT_DRAG.store(!survives, Ordering::Release);
                RIGHT_DRAG_LATCH_SINCE
                    .store(if survives { 0 } else { self.now_ms() }, Ordering::Relaxed);
                if !survives && super::input::trace_mouse() {
                    eprintln!(
                        "[cordial] pointer lock: right drag ended without a lock behind it; \
                         disregarding the engine's request until it reads false once"
                    );
                }
                LOCK_WANTED_BEFORE_RIGHT_DRAG.store(false, Ordering::Release);
                SHIFT_DURING_RIGHT_DRAG.store(false, Ordering::Release);
            }
            self.sync_pointer_lock();
        } else if android_button == super::input::BUTTON_TERTIARY {
            self.sync_pointer_lock();
        }
    }

    fn dispatch_pointer_axis(&self, axis: u32, value: f32) {
        let Some((hscroll, vscroll)) = axis_to_notches(axis, value) else {
            return;
        };
        let (x, y) = self.pointer_position();
        let handle = self.active_handle.load(Ordering::Relaxed);
        super::input::wheel(handle, x, y, hscroll, vscroll, self.now_ms());
    }
}

fn axis_to_notches(axis: u32, value: f32) -> Option<(f32, f32)> {
    const AXIS_VERTICAL_SCROLL: u32 = 0;
    const AXIS_HORIZONTAL_SCROLL: u32 = 1;
    let notches = value / WHEEL_AXIS_STEP;
    match axis {
        AXIS_VERTICAL_SCROLL => Some((0.0, -notches)),
        AXIS_HORIZONTAL_SCROLL => Some((notches, 0.0)),
        _ => None,
    }
}

const WHEEL_AXIS_STEP: f32 = 10.0;

static POINTER_ON_CANVAS: AtomicBool = AtomicBool::new(false);

fn pointer_event_is_the_engines(on_canvas: bool, lock_active: bool) -> bool {
    on_canvas || lock_active
}

fn route_pointer_button(owns_pointer: bool, held: i32, button: i32, press: bool) -> bool {
    let was_down = held & button != 0;
    if press {
        owns_pointer && !was_down
    } else {
        was_down
    }
}

fn dialog_in_front(w: &WaylandWindow) -> bool {
    w.open_web_view_dialogs.load(Ordering::SeqCst) > 0
}

fn cordial_ui_in_front(w: &WaylandWindow) -> bool {
    dialog_in_front(w) || w.text_overlay_visible.load(Ordering::SeqCst)
}

unsafe extern "C" fn pointer_enter(
    _data: *mut c_void,
    pointer: *mut c_void,
    serial: u32,
    surface: *mut c_void,
    x: i32,
    y: i32,
) {
    let Some(w) = current() else { return };
    let ours = std::ptr::eq(surface, w.surface);
    POINTER_ON_CANVAS.store(ours, Ordering::Release);
    if !ours {
        return;
    }

    super::input::reset_mouse_delta();
    super::input::forget_pending_unlocked_delta();

    w.hide_pointer(pointer, serial);

    w.dispatch_pointer_motion(fixed_to_f32(x), fixed_to_f32(y));
}
unsafe extern "C" fn pointer_leave(
    _data: *mut c_void,
    _pointer: *mut c_void,
    _serial: u32,
    _surface: *mut c_void,
) {
    POINTER_ON_CANVAS.store(false, Ordering::Release);
    super::input::reset_mouse_delta();
    super::input::forget_pending_unlocked_delta();
    if let Some(w) = current() {
        let promoted = drag_hold().left_canvas(w.now_ms());
        if promoted != 0 && super::input::trace_mouse() {
            eprintln!(
                "[cordial] pointer lock: the canvas lost focus with the release ({promoted}); \
                 that was the compositor's, so the drag is still held"
            );
        }
    }
}
unsafe extern "C" fn pointer_motion(
    _data: *mut c_void,
    _pointer: *mut c_void,
    _time: u32,
    x: i32,
    y: i32,
) {
    if !POINTER_ON_CANVAS.load(Ordering::Acquire) {
        return;
    }
    if let Some(w) = current() {
        if dialog_in_front(&w) {
            return;
        }
        w.dispatch_pointer_motion(fixed_to_f32(x), fixed_to_f32(y));
    }
}
unsafe extern "C" fn pointer_button(
    _data: *mut c_void,
    _pointer: *mut c_void,
    _serial: u32,
    _time: u32,
    button: u32,
    state: u32,
) {
    let Some(w) = current() else { return };
    let Some(android_button) = linux_button_to_android(button) else {
        return;
    };
    let owns_pointer = pointer_event_is_the_engines(
        POINTER_ON_CANVAS.load(Ordering::Acquire),
        POINTER_LOCK_ACTIVE.load(Ordering::Acquire),
    ) && !dialog_in_front(w);

    if state == 1 {
        let stale = drag_hold().press(android_button);
        if stale != 0 {
            eprintln!(
                "[android] wayland: a camera button was pressed that was still believed held \
                 after the compositor released it for the lock; ending that drag first"
            );
            w.dispatch_pointer_button(stale, false);
        }
    }

    if !route_pointer_button(
        owns_pointer,
        w.pointer_buttons.load(Ordering::Relaxed),
        android_button,
        state == 1,
    ) {
        if state == 1 && dialog_in_front(w) && super::input::trace_mouse() {
            eprintln!("[cordial] click withheld from the engine: a web-view dialog is in front");
        }
        return;
    }

    if state == 0 {
        let pending = !w
            .locked_pointer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_null()
            && !POINTER_LOCK_ACTIVE.load(Ordering::Acquire);
        if drag_hold().release(
            android_button,
            pending,
            FRAME_WATCH_ACTIVE.load(Ordering::Acquire),
        ) {
            if super::input::trace_mouse() {
                eprintln!(
                    "[cordial] pointer lock: camera button released while the lock is pending; \
                     waiting to see whether the canvas loses focus with it"
                );
            }
            return;
        }
    }
    w.dispatch_pointer_button(android_button, state == 1);
}

unsafe extern "C" fn pointer_axis(
    _data: *mut c_void,
    _pointer: *mut c_void,
    _time: u32,
    axis: u32,
    value: i32,
) {
    if !pointer_event_is_the_engines(
        POINTER_ON_CANVAS.load(Ordering::Acquire),
        POINTER_LOCK_ACTIVE.load(Ordering::Acquire),
    ) {
        return;
    }
    if let Some(w) = current() {
        if dialog_in_front(&w) {
            return;
        }
        w.dispatch_pointer_axis(axis, fixed_to_f32(value));
    }
}

unsafe extern "C" fn pointer_frame(_data: *mut c_void, _pointer: *mut c_void) {}
unsafe extern "C" fn pointer_axis_source(
    _data: *mut c_void,
    _pointer: *mut c_void,
    _axis_source: u32,
) {
}
unsafe extern "C" fn pointer_axis_stop(
    _data: *mut c_void,
    _pointer: *mut c_void,
    _time: u32,
    _axis: u32,
) {
}
unsafe extern "C" fn pointer_axis_discrete(
    _data: *mut c_void,
    _pointer: *mut c_void,
    _axis: u32,
    _discrete: i32,
) {
}
unsafe extern "C" fn pointer_axis_value120(
    _data: *mut c_void,
    _pointer: *mut c_void,
    _axis: u32,
    _value120: i32,
) {
}
unsafe extern "C" fn pointer_axis_relative_direction(
    _data: *mut c_void,
    _pointer: *mut c_void,
    _axis: u32,
    _direction: u32,
) {
}

static POINTER_LISTENER: PointerListener = PointerListener {
    enter: pointer_enter,
    leave: pointer_leave,
    motion: pointer_motion,
    button: pointer_button,
    axis: pointer_axis,
    frame: pointer_frame,
    axis_source: pointer_axis_source,
    axis_stop: pointer_axis_stop,
    axis_discrete: pointer_axis_discrete,
    axis_value120: pointer_axis_value120,
    axis_relative_direction: pointer_axis_relative_direction,
};

unsafe extern "C" fn watch_enter(
    _: *mut c_void,
    _: *mut c_void,
    _: u32,
    _: *mut c_void,
    _: i32,
    _: i32,
) {
    count_pointer_event();
}
unsafe extern "C" fn watch_leave(_: *mut c_void, _: *mut c_void, _: u32, _: *mut c_void) {
    count_pointer_event();
}
unsafe extern "C" fn watch_motion(_: *mut c_void, _: *mut c_void, _: u32, _: i32, _: i32) {
    count_pointer_event();
}
unsafe extern "C" fn watch_button(_: *mut c_void, _: *mut c_void, _: u32, _: u32, _: u32, _: u32) {
    count_pointer_event();
}
unsafe extern "C" fn watch_axis(_: *mut c_void, _: *mut c_void, _: u32, _: u32, _: i32) {
    count_pointer_event();
}
unsafe extern "C" fn watch_axis_source(_: *mut c_void, _: *mut c_void, _: u32) {
    count_pointer_event();
}
unsafe extern "C" fn watch_axis_stop(_: *mut c_void, _: *mut c_void, _: u32, _: u32) {
    count_pointer_event();
}
unsafe extern "C" fn watch_axis_discrete(_: *mut c_void, _: *mut c_void, _: u32, _: i32) {
    count_pointer_event();
}
unsafe extern "C" fn watch_axis_value120(_: *mut c_void, _: *mut c_void, _: u32, _: i32) {
    count_pointer_event();
}
unsafe extern "C" fn watch_axis_relative_direction(_: *mut c_void, _: *mut c_void, _: u32, _: u32) {
    count_pointer_event();
}
unsafe extern "C" fn watch_frame(_: *mut c_void, _: *mut c_void) {
    let events = EVENTS_SINCE_FRAME.swap(0, Ordering::AcqRel);
    let Some(w) = current() else { return };
    let released = drag_hold().frame(events, POINTER_LOCK_ACTIVE.load(Ordering::Acquire));
    if released != 0 {
        if super::input::trace_mouse() {
            eprintln!(
                "[cordial] pointer lock: a frame with no event in it while a camera button is \
                 held for the lock ({released}); that is the physical release, ending the drag"
            );
        }
        w.release_buttons(released);
    }
}

static WATCH_POINTER_LISTENER: PointerListener = PointerListener {
    enter: watch_enter,
    leave: watch_leave,
    motion: watch_motion,
    button: watch_button,
    axis: watch_axis,
    frame: watch_frame,
    axis_source: watch_axis_source,
    axis_stop: watch_axis_stop,
    axis_discrete: watch_axis_discrete,
    axis_value120: watch_axis_value120,
    axis_relative_direction: watch_axis_relative_direction,
};

unsafe extern "C" fn touch_down(
    _data: *mut c_void,
    _touch: *mut c_void,
    _serial: u32,
    _time: u32,
    surface: *mut c_void,
    id: i32,
    x: i32,
    y: i32,
) {
    let Some(w) = current() else { return };

    if !std::ptr::eq(surface, w.surface) {
        if super::input::trace_touch() {
            eprintln!(
                "[cordial] wl_touch.down id={id} on {surface:p} -- not our surface ({:p}); dropped",
                w.surface
            );
        }
        return;
    }

    if super::input::trace_touch() {
        eprintln!(
            "[cordial] wl_touch.down id={id} x={} y={}",
            fixed_to_f32(x),
            fixed_to_f32(y)
        );
    }
    let (cw, ch, _) = w.geometry();
    super::input::touch_down(
        w.active_handle.load(Ordering::Relaxed),
        id as i64,
        fixed_to_f32(x),
        fixed_to_f32(y),
        (cw, ch),
        w.now_ms(),
    );
}

unsafe extern "C" fn touch_up(
    _data: *mut c_void,
    _touch: *mut c_void,
    _serial: u32,
    _time: u32,
    id: i32,
) {
    let Some(w) = current() else { return };

    if super::input::trace_touch() {
        eprintln!("[cordial] wl_touch.up id={id}");
    }
    let (cw, ch, _) = w.geometry();
    super::input::touch_up(
        w.active_handle.load(Ordering::Relaxed),
        id as i64,
        (cw, ch),
        w.now_ms(),
    );
}

unsafe extern "C" fn touch_motion(
    _data: *mut c_void,
    _touch: *mut c_void,
    _time: u32,
    id: i32,
    x: i32,
    y: i32,
) {
    let Some(w) = current() else { return };

    if super::input::trace_touch() {
        eprintln!(
            "[cordial] wl_touch.motion id={id} x={} y={}",
            fixed_to_f32(x),
            fixed_to_f32(y)
        );
    }
    let (cw, ch, _) = w.geometry();
    super::input::touch_motion(
        w.active_handle.load(Ordering::Relaxed),
        id as i64,
        fixed_to_f32(x),
        fixed_to_f32(y),
        (cw, ch),
        w.now_ms(),
    );
}

unsafe extern "C" fn touch_frame(_data: *mut c_void, _touch: *mut c_void) {}

unsafe extern "C" fn touch_cancel(_data: *mut c_void, _touch: *mut c_void) {
    let Some(w) = current() else { return };

    if super::input::trace_touch() {
        eprintln!("[cordial] wl_touch.cancel");
    }
    let (cw, ch, _) = w.geometry();
    super::input::touch_cancel(
        w.active_handle.load(Ordering::Relaxed),
        (cw, ch),
        w.now_ms(),
    );
}

unsafe extern "C" fn touch_shape(
    _data: *mut c_void,
    _touch: *mut c_void,
    _id: i32,
    _major: i32,
    _minor: i32,
) {
}
unsafe extern "C" fn touch_orientation(
    _data: *mut c_void,
    _touch: *mut c_void,
    _id: i32,
    _orientation: i32,
) {
}

static TOUCH_LISTENER: TouchListener = TouchListener {
    down: touch_down,
    up: touch_up,
    motion: touch_motion,
    frame: touch_frame,
    cancel: touch_cancel,
    shape: touch_shape,
    orientation: touch_orientation,
};

impl WaylandWindow {
    fn bind_touch(&self) {
        if super::input::no_touch() || !self.touch.load(Ordering::Relaxed).is_null() {
            return;
        }

        let touch = unsafe {
            (self.wl.marshal_flags)(
                self.seat,
                WL_SEAT_GET_TOUCH,
                self.wl.touch_interface,
                1,
                0,
                std::ptr::null_mut::<c_void>(),
            )
        };
        if touch.is_null() {
            eprintln!("[android] wayland: wl_seat.get_touch returned nothing");
            return;
        }

        unsafe {
            (self.wl.add_listener)(
                touch,
                &TOUCH_LISTENER as *const TouchListener as *const c_void,
                std::ptr::null_mut(),
            );
            (self.wl.flush)(self.display);
        }
        self.touch.store(touch, Ordering::Relaxed);
        println!("[android] wayland: a touchscreen appeared on the seat; wl_touch bound");
    }
}

static POINTER_LOCK_ACTIVE: AtomicBool = AtomicBool::new(false);

static LOCK_WANTED_BEFORE_RIGHT_DRAG: AtomicBool = AtomicBool::new(false);

static AWAIT_ENGINE_UNLOCK_AFTER_RIGHT_DRAG: AtomicBool = AtomicBool::new(false);

static SHIFT_DURING_RIGHT_DRAG: AtomicBool = AtomicBool::new(false);

static RIGHT_DRAG_LATCH_SINCE: AtomicI64 = AtomicI64::new(0);

const CAMERA_BUTTONS: i32 = super::input::BUTTON_SECONDARY | super::input::BUTTON_TERTIARY;

#[derive(Default, Debug, PartialEq, Eq)]
struct DragHold {
    deferred: i32,

    held: i32,

    since_ms: i64,
}

impl DragHold {
    fn release(&mut self, button: i32, lock_pending: bool, watching: bool) -> bool {
        if !watching || !lock_pending || button & CAMERA_BUTTONS == 0 {
            return false;
        }
        self.deferred |= button;
        true
    }

    fn left_canvas(&mut self, now_ms: i64) -> i32 {
        let promoted = std::mem::take(&mut self.deferred);
        if promoted != 0 {
            self.held |= promoted;
            self.since_ms = now_ms;
        }
        promoted
    }

    fn batch_end(&mut self, now_ms: i64, lock_active: bool, last_event_ms: i64) -> i32 {
        let mut out = std::mem::take(&mut self.deferred);
        if self.held != 0 {
            let waited =
                now_ms.saturating_sub(self.since_ms) > DRAG_HOLD_CONFIRM_MS && !lock_active;
            let silent =
                now_ms.saturating_sub(self.since_ms.max(last_event_ms)) > DRAG_HOLD_SILENCE_MS;
            if waited || silent {
                out |= std::mem::take(&mut self.held);
            }
        }
        out
    }

    fn frame(&mut self, events: u32, lock_active: bool) -> i32 {
        if events == 0 && lock_active {
            return std::mem::take(&mut self.held);
        }
        0
    }

    fn press(&mut self, button: i32) -> i32 {
        let stale = self.held & button;
        self.held &= !button;
        stale
    }

    fn forget(&mut self, button: i32) {
        self.held &= !button;
        self.deferred &= !button;
    }

    fn lock_lost(&mut self) -> i32 {
        std::mem::take(&mut self.held) | std::mem::take(&mut self.deferred)
    }

    fn holding(&self) -> bool {
        self.held != 0 || self.deferred != 0
    }
}

const DRAG_HOLD_SILENCE_MS: i64 = 20_000;

const DRAG_HOLD_CONFIRM_MS: i64 = 1_000;

static DRAG_HOLD: Mutex<DragHold> = Mutex::new(DragHold {
    deferred: 0,
    held: 0,
    since_ms: 0,
});

static EVENTS_SINCE_FRAME: AtomicU32 = AtomicU32::new(0);

static LAST_COUNTED_EVENT_MS: AtomicI64 = AtomicI64::new(0);

fn count_pointer_event() {
    EVENTS_SINCE_FRAME.fetch_add(1, Ordering::AcqRel);
    if let Some(w) = current() {
        LAST_COUNTED_EVENT_MS.store(w.now_ms(), Ordering::Relaxed);
    }
}

static FRAME_WATCH_ACTIVE: AtomicBool = AtomicBool::new(false);

fn drag_hold() -> std::sync::MutexGuard<'static, DragHold> {
    DRAG_HOLD.lock().unwrap_or_else(|e| e.into_inner())
}

static ENGINE_OWNS_LOCK: AtomicBool = AtomicBool::new(false);

fn engine_owns_lock(
    toplevel_lock: bool,
    engine_wants: bool,
    dragging: bool,
    wanted_before_drag: bool,
    shift_during_drag: bool,
) -> bool {
    toplevel_lock && engine_wants && (!dragging || wanted_before_drag || shift_during_drag)
}

fn release_hint(toplevel: bool, canvas_pointer: (f32, f32), offset: (i32, i32)) -> (f32, f32) {
    if toplevel {
        (
            canvas_pointer.0 + offset.0 as f32,
            canvas_pointer.1 + offset.1 as f32,
        )
    } else {
        canvas_pointer
    }
}

fn release_commits_parent(owned: bool, gate_arming: bool) -> bool {
    owned && !gate_arming
}

fn no_pointer_lock() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_NO_POINTER_LOCK").is_some())
}

fn drag_takes_the_lock(
    no_drag_lock: bool,
    drag_lock_usable: bool,
    camera_button_held: bool,
    owns_pointer: bool,
) -> bool {
    !no_drag_lock && drag_lock_usable && camera_button_held && owns_pointer
}

fn chord_defeats_drag_lock(hyprland: bool, held: i32) -> bool {
    hyprland && held & !CAMERA_BUTTONS != 0
}

fn drag_lock_usable() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    let allowed = *ON.get_or_init(|| {
        drag_lock_allowed(
            on_hyprland(),
            std::env::var("CORDIAL_DRAG_LOCK").ok().as_deref(),
        )
    });
    allowed && (!on_hyprland() || FRAME_WATCH_ACTIVE.load(Ordering::Acquire))
}

fn drag_lock_allowed(hyprland: bool, var: Option<&str>) -> bool {
    !(hyprland && var == Some("0"))
}

fn on_hyprland() -> bool {
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    hyprland_from(
        &var("XDG_CURRENT_DESKTOP"),
        &var("XDG_SESSION_DESKTOP"),
        std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some(),
    )
}

fn hyprland_from(current_desktop: &str, session_desktop: &str, has_signature: bool) -> bool {
    current_desktop.to_ascii_lowercase().contains("hyprland")
        || session_desktop.to_ascii_lowercase().contains("hyprland")
        || has_signature
}

fn no_drag_lock() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_NO_DRAG_LOCK").is_some())
}

fn force_pointer_lock() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("CORDIAL_FORCE_POINTER_LOCK").is_some();
        if on {
            eprintln!(
                "[android] wayland: CORDIAL_FORCE_POINTER_LOCK=1 — the pointer will be \
                 captured as soon as it is over the canvas, with no button held. Escape \
                 releases it."
            );
        }
        on
    })
}

unsafe extern "C" fn locked_pointer_locked(_data: *mut c_void, _lp: *mut c_void) {
    POINTER_LOCK_ACTIVE.store(true, Ordering::Release);
    if let Some(w) = current() {
        *w.lock_requested_at
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        *w.lock_inactive_since
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
    }

    super::input::reset_mouse_delta();
    super::input::forget_pending_unlocked_delta();
    if ENGINE_OWNS_LOCK.load(Ordering::Acquire) && WaylandWindow::constrain_toplevel() {
        if let Some(w) = current() {
            let (cx, cy) = w.canvas_centre();
            w.set_pointer_position(cx, cy);
        }
    }
    if super::input::trace_mouse() {
        eprintln!("[cordial] pointer lock: compositor sent locked");
    }
}

unsafe extern "C" fn locked_pointer_unlocked(_data: *mut c_void, _lp: *mut c_void) {
    POINTER_LOCK_ACTIVE.store(false, Ordering::Release);
    if let Some(w) = current() {
        let lost = drag_hold().lock_lost();
        if lost != 0 {
            w.release_buttons(lost);
        }
        let mut since = w
            .lock_inactive_since
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if since.is_none() {
            *since = Some(std::time::Instant::now());
        }
    }
    super::input::reset_mouse_delta();
    super::input::forget_pending_unlocked_delta();
    if super::input::trace_mouse() {
        eprintln!("[cordial] pointer lock: compositor sent unlocked");
    }
}

static LOCKED_POINTER_LISTENER: LockedPointerListener = LockedPointerListener {
    locked: locked_pointer_locked,
    unlocked: locked_pointer_unlocked,
};

unsafe extern "C" fn relative_pointer_motion(
    _data: *mut c_void,
    _rp: *mut c_void,
    _utime_hi: u32,
    _utime_lo: u32,
    _dx: i32,
    _dy: i32,
    dx_unaccel: i32,
    dy_unaccel: i32,
) {
    count_pointer_event();

    if !pointer_event_is_the_engines(
        POINTER_ON_CANVAS.load(Ordering::Acquire),
        POINTER_LOCK_ACTIVE.load(Ordering::Acquire),
    ) {
        return;
    }
    let Some(w) = current() else { return };

    if dialog_in_front(&w) {
        return;
    }

    if POINTER_LOCK_ACTIVE.load(Ordering::Acquire) {
        let (dx, dy) = if pointer_acceleration() {
            (_dx, _dy)
        } else {
            (dx_unaccel, dy_unaccel)
        };
        w.dispatch_relative_motion(fixed_to_f32(dx), fixed_to_f32(dy));
        return;
    }

    super::input::accumulate_unlocked_delta(fixed_to_f32(_dx), fixed_to_f32(_dy));
}

fn pointer_acceleration() -> bool {
    pointer_acceleration_cell().load(std::sync::atomic::Ordering::Relaxed)
}

fn pointer_acceleration_cell() -> &'static std::sync::atomic::AtomicBool {
    static ON: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();
    ON.get_or_init(|| {
        std::sync::atomic::AtomicBool::new(!matches!(
            std::env::var("CORDIAL_POINTER_ACCEL").as_deref(),
            Ok("unlocked")
        ))
    })
}

pub fn set_pointer_acceleration(accelerated: bool) {
    pointer_acceleration_cell().store(accelerated, std::sync::atomic::Ordering::Relaxed);
}

pub fn current_pointer_acceleration() -> bool {
    pointer_acceleration()
}

static TITLE_BAR: AtomicU8 = AtomicU8::new(TITLE_BAR_UNSET);
const TITLE_BAR_UNSET: u8 = u8::MAX;

static TITLE_BAR_PENDING: AtomicBool = AtomicBool::new(false);

pub fn set_title_bar(choice: cordial_host::title_bar::TitleBar) {
    TITLE_BAR.store(choice.index() as u8, Ordering::Relaxed);
    TITLE_BAR_PENDING.store(true, Ordering::Relaxed);
}

pub fn current_title_bar() -> cordial_host::title_bar::TitleBar {
    match TITLE_BAR.load(Ordering::Relaxed) {
        TITLE_BAR_UNSET => cordial_host::title_bar::TitleBar::from_env(),
        v => cordial_host::title_bar::TitleBar::from_index(u32::from(v)),
    }
}

pub(crate) fn take_pending_title_bar() -> Option<cordial_host::title_bar::TitleBar> {
    TITLE_BAR_PENDING
        .swap(false, Ordering::Relaxed)
        .then(current_title_bar)
}

static RELATIVE_POINTER_LISTENER: RelativePointerListener = RelativePointerListener {
    relative_motion: relative_pointer_motion,
};

impl WaylandWindow {
    fn dispatch_relative_motion(&self, dx: f32, dy: f32) {
        let (x, y) = self.pointer_position();

        super::input::pass_mouse_move_delta(x, y, dx, dy);
    }

    fn lock_went_dead(&self) -> bool {
        if POINTER_LOCK_ACTIVE.load(Ordering::Acquire) || !POINTER_ON_CANVAS.load(Ordering::Acquire)
        {
            return false;
        }
        self.lock_inactive_since
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|at| at.elapsed() > std::time::Duration::from_secs(1))
    }

    fn sync_pointer_lock(&self) {
        let engine_says = super::input::engine_wants_pointer_lock() == Some(true);

        if !engine_says {
            if AWAIT_ENGINE_UNLOCK_AFTER_RIGHT_DRAG.swap(false, Ordering::AcqRel)
                && super::input::trace_mouse()
            {
                eprintln!(
                    "[cordial] pointer lock: the engine's request went false, so the \
                     right-drag leftover has expired; honouring it again"
                );
            }
            RIGHT_DRAG_LATCH_SINCE.store(0, Ordering::Relaxed);
        }
        let mut ignoring = AWAIT_ENGINE_UNLOCK_AFTER_RIGHT_DRAG.load(Ordering::Acquire);

        if ignoring {
            let since = RIGHT_DRAG_LATCH_SINCE.load(Ordering::Relaxed);
            if since != 0 && self.now_ms().saturating_sub(since) > 1_000 {
                AWAIT_ENGINE_UNLOCK_AFTER_RIGHT_DRAG.store(false, Ordering::Release);
                RIGHT_DRAG_LATCH_SINCE.store(0, Ordering::Relaxed);
                ignoring = false;
                eprintln!(
                    "[android] wayland: the engine has wanted the pointer for a second \
                     since a right-button drag ended, which is longer than a leftover \
                     from the drag lasts. Treating it as a real request and capturing. \
                     If the camera stuck for that second, this is why."
                );
            }
        }
        let engine_wants = engine_says && !ignoring;
        if self.pointer_constraints.is_null() || no_pointer_lock() {
            return;
        }

        if self.host.0.focused() == Some(false) {
            return;
        }

        let dragging = drag_takes_the_lock(
            no_drag_lock(),
            drag_lock_usable(),
            self.pointer_buttons.load(Ordering::Relaxed) & CAMERA_BUTTONS != 0,
            pointer_event_is_the_engines(
                POINTER_ON_CANVAS.load(Ordering::Acquire),
                POINTER_LOCK_ACTIVE.load(Ordering::Acquire),
            ) || drag_hold().holding(),
        );
        let asked = engine_wants || dragging || force_pointer_lock();

        let asked = asked && !cordial_ui_in_front(self);

        let want = asked;
        if want {
            let owned = engine_owns_lock(
                Self::constrain_toplevel(),
                engine_wants,
                dragging,
                LOCK_WANTED_BEFORE_RIGHT_DRAG.load(Ordering::Acquire),
                SHIFT_DURING_RIGHT_DRAG.load(Ordering::Acquire),
            );
            ENGINE_OWNS_LOCK.store(owned, Ordering::Release);
            if owned && POINTER_LOCK_ACTIVE.load(Ordering::Acquire) {
                let (cx, cy) = self.canvas_centre();
                self.set_pointer_position(cx, cy);
            }
        }

        let held = !self
            .locked_pointer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_null();
        let lockable_here =
            !Self::constrain_toplevel() || POINTER_ON_CANVAS.load(Ordering::Acquire);

        let chord = !engine_wants
            && !force_pointer_lock()
            && chord_defeats_drag_lock(on_hyprland(), self.pointer_buttons.load(Ordering::Relaxed));
        if chord && want && !held && super::input::trace_mouse() {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Ordering::Relaxed) {
                eprintln!(
                    "[cordial] pointer lock: not taken for a camera button held beside another                      button; Hyprland would release the other one"
                );
            }
        }
        if want && !held {
            if lockable_here && !chord {
                self.lock_pointer();
            }
        } else if !want && held {
            self.release_pointer();
        } else if want && held && self.lock_went_dead() {
            println!("[cordial] pointer lock: deactivated and not restored; asking again");
            self.release_pointer();
            *self
                .lock_inactive_since
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
        }

        let mut requested = self
            .lock_requested_at
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(at) = *requested {
            if at.elapsed() > std::time::Duration::from_secs(1) {
                *requested = None;
                if !LOCK_REFUSAL_REPORTED.swap(true, Ordering::Relaxed) {
                    eprintln!(
                        "[android] wayland: asked the compositor to lock the pointer and it \
                         never answered with `locked`. The lock is the compositor's decision \
                         and it may decline; the cursor stays free and camera drags will run \
                         off the edge of the window."
                    );
                }
            }
        }
    }

    fn constrain_toplevel() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| {
            match std::env::var("CORDIAL_POINTER_LOCK_SURFACE").as_deref() {
                Ok("toplevel") => return true,
                Ok("canvas") => return false,
                _ => {}
            }
            let desktop = std::env::var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let session = std::env::var("XDG_SESSION_DESKTOP")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let kde = desktop.contains("kde")
                || desktop.contains("plasma")
                || session.contains("kde")
                || session.contains("plasma");
            kde || on_hyprland()
        })
    }

    fn lock_pointer(&self) {
        POINTER_LOCK_REQUESTED.store(true, Ordering::Release);
        let mut slot = self
            .locked_pointer
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !slot.is_null() {
            return;
        }

        let on_toplevel = Self::constrain_toplevel();
        let target = if on_toplevel {
            self.parent_surface
        } else {
            self.surface
        };

        let lp = unsafe {
            (self.wl.marshal_flags)(
                self.pointer_constraints,
                POINTER_CONSTRAINTS_LOCK_POINTER,
                &LOCKED_POINTER_INTERFACE,
                1,
                0,
                std::ptr::null_mut::<c_void>(),
                target,
                self.capture_pointer,
                std::ptr::null_mut::<c_void>(),
                POINTER_CONSTRAINT_LIFETIME_PERSISTENT,
            )
        };
        if lp.is_null() {
            return;
        }

        unsafe {
            (self.wl.add_listener)(
                lp,
                &LOCKED_POINTER_LISTENER as *const LockedPointerListener as *const c_void,
                std::ptr::null_mut(),
            );
            (self.wl.flush)(self.display);
        }
        *slot = lp;
        *self
            .lock_requested_at
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
        if super::input::trace_mouse() {
            let (x, y) = self.pointer_position();
            eprintln!("[cordial] pointer lock: requested at ({x}, {y})");
        }
    }

    fn release_pointer(&self) {
        POINTER_LOCK_REQUESTED.store(false, Ordering::Release);
        let mut slot = self
            .locked_pointer
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if slot.is_null() {
            return;
        }
        let toplevel = Self::constrain_toplevel();
        let centre = ENGINE_OWNS_LOCK.swap(false, Ordering::AcqRel) && toplevel;
        if centre {
            let (cx, cy) = self.canvas_centre();
            self.set_pointer_position(cx, cy);
        }
        let offset = *self.placed_at.lock().unwrap_or_else(|e| e.into_inner());
        let (x, y) = release_hint(toplevel, self.pointer_position(), offset);

        unsafe {
            (self.wl.marshal_flags)(
                *slot,
                LOCKED_POINTER_SET_CURSOR_POSITION_HINT,
                std::ptr::null(),
                1,
                0,
                f32_to_fixed(x),
                f32_to_fixed(y),
            );
            let gate_arming = self
                .stacking_gate
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_arming();
            if release_commits_parent(centre, gate_arming) {
                (self.wl.marshal_flags)(
                    self.parent_surface,
                    WL_SURFACE_COMMIT,
                    std::ptr::null(),
                    1,
                    0,
                );
            }
            (self.wl.marshal_flags)(
                *slot,
                LOCKED_POINTER_DESTROY,
                std::ptr::null(),
                1,
                WL_MARSHAL_FLAG_DESTROY,
            );
            (self.wl.flush)(self.display);
        }
        *slot = std::ptr::null_mut();
        POINTER_LOCK_ACTIVE.store(false, Ordering::Release);
        *self
            .lock_requested_at
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;

        super::input::reset_mouse_delta();
        super::input::forget_pending_unlocked_delta();
        if super::input::trace_mouse() {
            let how = if centre {
                " (canvas centre, committed)"
            } else {
                ""
            };
            eprintln!("[cordial] pointer lock: released, cursor hinted to ({x}, {y}){how}");
        }
    }
}

pub(crate) fn pointer_lock_report() -> String {
    let engine = match super::input::engine_wants_pointer_lock() {
        Some(v) => {
            if v {
                "true"
            } else {
                "false"
            }
        }
        None => "unavailable",
    };
    format!(
        "ok requested={} confirmed={} focused={} engine={engine} \
         awaiting_drag_unlock={} shift_in_drag={} on_canvas={} buttons={} held_for_lock={} \
         frame_watch={}",
        POINTER_LOCK_REQUESTED.load(Ordering::Acquire),
        POINTER_LOCK_ACTIVE.load(Ordering::Acquire),
        match current().and_then(|w| w.host.0.focused()) {
            Some(true) => "true",
            Some(false) => "false",
            None => "unknown",
        },
        AWAIT_ENGINE_UNLOCK_AFTER_RIGHT_DRAG.load(Ordering::Acquire),
        SHIFT_DURING_RIGHT_DRAG.load(Ordering::Acquire),
        POINTER_ON_CANVAS.load(Ordering::Acquire),
        LAST_POINTER_BUTTONS.load(Ordering::Relaxed),
        {
            let h = drag_hold();
            h.held | h.deferred
        },
        FRAME_WATCH_ACTIVE.load(Ordering::Acquire),
    )
}

static POINTER_LOCK_REQUESTED: AtomicBool = AtomicBool::new(false);

static LAST_POINTER_BUTTONS: AtomicI32 = AtomicI32::new(0);

static LOCK_REFUSAL_REPORTED: AtomicBool = AtomicBool::new(false);

fn f32_to_fixed(v: f32) -> i32 {
    (v * 256.0).round() as i32
}

const MAP_FAILED: *mut c_void = -1isize as *mut c_void;

unsafe extern "C" fn keyboard_keymap(
    _data: *mut c_void,
    _kb: *mut c_void,
    format: u32,
    fd: c_int,
    size: u32,
) {
    let Some(w) = current() else {
        unsafe { close(fd) };
        return;
    };
    if format != XKB_KEYMAP_FORMAT_TEXT_V1 {
        unsafe { close(fd) };
        return;
    }

    let map = unsafe { mmap(std::ptr::null_mut(), size as usize, 1, 2, fd, 0) };
    if map == MAP_FAILED {
        unsafe { close(fd) };
        return;
    }

    let xkb = match Xkb::load() {
        Ok(x) => x,
        Err(e) => {
            super::trace(format_args!("wayland: {e}"));
            unsafe {
                munmap(map, size as usize);
                close(fd);
            }
            return;
        }
    };

    let context = unsafe { (xkb.context_new)(XKB_CONTEXT_NO_FLAGS) };
    let keymap = if context.is_null() {
        std::ptr::null_mut()
    } else {
        unsafe {
            (xkb.keymap_new_from_string)(
                context,
                map as *const c_char,
                XKB_KEYMAP_FORMAT_TEXT_V1,
                0,
            )
        }
    };
    unsafe {
        munmap(map, size as usize);
        close(fd);
    }
    if keymap.is_null() {
        super::trace(format_args!("wayland: xkb_keymap_new_from_string failed"));
        if !context.is_null() {
            unsafe { (xkb.context_unref)(context) };
        }
        return;
    }
    let state = unsafe { (xkb.state_new)(keymap) };
    if state.is_null() {
        unsafe {
            (xkb.keymap_unref)(keymap);
            (xkb.context_unref)(context);
        }
        return;
    }

    let mod_index = |name: &CStr| unsafe { (xkb.keymap_mod_get_index)(keymap, name.as_ptr()) };
    let new = XkbState {
        shift_idx: mod_index(c"Shift"),
        ctrl_idx: mod_index(c"Control"),
        alt_idx: mod_index(c"Mod1"),
        caps_idx: mod_index(c"Lock"),
        xkb,
        context,
        keymap,
        state,
    };

    let mut slot = w.xkb.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = slot.take() {
        unsafe {
            (old.xkb.state_unref)(old.state);
            (old.xkb.keymap_unref)(old.keymap);
            (old.xkb.context_unref)(old.context);
        }
    }
    *slot = Some(new);
}

unsafe extern "C" fn keyboard_enter(
    _data: *mut c_void,
    _kb: *mut c_void,
    _serial: u32,
    surface: *mut c_void,
    _keys: *const WlArray,
) {
    LAST_ENTERED_SURFACE.store(surface as usize, Ordering::Release);
    let Some(w) = current() else { return };

    let live = w.host.0.wl_surface();
    let ours = std::ptr::eq(surface, w.parent_surface)
        || std::ptr::eq(surface, w.surface)
        || live.is_some_and(|s| std::ptr::eq(surface, s));
    if ours {
        KEYBOARD_FOCUSED.store(true, Ordering::Release);
    }

    if ours && !std::ptr::eq(surface, w.parent_surface) {
        let which = if std::ptr::eq(surface, w.surface) {
            "the engine's canvas subsurface"
        } else {
            "GTK's current toplevel surface"
        };
        println!(
            "[android] wayland: keyboard enter named {which} {surface:p}, not the toplevel \
             captured at start-up ({:p}); accepted",
            w.parent_surface
        );
    }
    println!(
        "[android] wayland: keyboard enter on {surface:p}{} (the window's own surface is {:p})",
        if ours {
            ""
        } else {
            " -- NOT the engine window; keys stay gated"
        },
        w.parent_surface
    );
}

static LAST_ENTERED_SURFACE: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

fn reconcile_keyboard_focus() {
    if KEYBOARD_FOCUSED.load(Ordering::Acquire) {
        return;
    }
    let entered = LAST_ENTERED_SURFACE.load(Ordering::Acquire);
    if entered == 0 {
        return;
    }
    if let Some(w) = current() {
        let live = w.host.0.wl_surface();
        if entered == w.parent_surface as usize
            || entered == w.surface as usize
            || live.is_some_and(|s| entered == s as usize)
        {
            KEYBOARD_FOCUSED.store(true, Ordering::Release);
        }
    }
}

static KEYBOARD_FOCUSED: AtomicBool = AtomicBool::new(false);

static HELD_KEYS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn hold_keys_unfocused() -> bool {
    static HOLD: OnceLock<bool> = OnceLock::new();
    *HOLD.get_or_init(|| {
        let on = std::env::var_os("CORDIAL_HOLD_KEYS_UNFOCUSED").is_some();
        if on {
            println!(
                "[android] wayland: CORDIAL_HOLD_KEYS_UNFOCUSED is set; keys held when the window \
                 loses focus stay held, so a character keeps walking while you are away. Unset it \
                 if movement keys stop responding after alt-tabbing."
            );
        }
        on
    })
}

unsafe extern "C" fn keyboard_leave(
    _data: *mut c_void,
    _kb: *mut c_void,
    _serial: u32,
    _surface: *mut c_void,
) {
    let stranded: Vec<u32> = {
        let mut held = HELD_KEYS.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *held)
    };
    if !stranded.is_empty() && !hold_keys_unfocused() {
        if let Some(w) = current() {
            for key in stranded {
                w.dispatch_key(key, false);
            }
        }
    }
    KEYBOARD_FOCUSED.store(false, Ordering::Release);
    println!("[android] wayland: keyboard leave; keys are gated until the next enter");

    LAST_ENTERED_SURFACE.store(0, Ordering::Release);

    if let Some(w) = current() {
        w.release_pointer();
    }
}

unsafe extern "C" fn keyboard_key(
    _data: *mut c_void,
    _kb: *mut c_void,
    _serial: u32,
    _time: u32,
    key: u32,
    state: u32,
) {
    reconcile_keyboard_focus();
    if !KEYBOARD_FOCUSED.load(Ordering::Acquire) {
        super::input::trace_gated_key(state == 1, key as i32);
        return;
    }
    if let Some(w) = current() {
        let pressed = state == 1;

        {
            let mut held = HELD_KEYS.lock().unwrap_or_else(|e| e.into_inner());
            match (pressed, held.iter().position(|&k| k == key)) {
                (true, None) => held.push(key),
                (false, Some(i)) => {
                    held.swap_remove(i);
                }
                _ => {}
            }
        }
        w.dispatch_key(key, pressed);
    }
}

unsafe extern "C" fn keyboard_modifiers(
    _data: *mut c_void,
    _kb: *mut c_void,
    _serial: u32,
    depressed: u32,
    latched: u32,
    locked: u32,
    group: u32,
) {
    let Some(w) = current() else { return };
    let guard = w.xkb.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(xk) = guard.as_ref() {
        unsafe { (xk.xkb.state_update_mask)(xk.state, depressed, latched, locked, 0, 0, group) };
    }
}

unsafe extern "C" fn keyboard_repeat_info(
    _data: *mut c_void,
    _kb: *mut c_void,
    _rate: i32,
    _delay: i32,
) {
}

static KEYBOARD_LISTENER: KeyboardListener = KeyboardListener {
    keymap: keyboard_keymap,
    enter: keyboard_enter,
    leave: keyboard_leave,
    key: keyboard_key,
    modifiers: keyboard_modifiers,
    repeat_info: keyboard_repeat_info,
};

impl WaylandWindow {
    const KEY_LEFTCTRL: u32 = 29;
    const KEY_LEFTSHIFT: u32 = 42;
    const KEY_RIGHTSHIFT: u32 = 54;
    const KEY_LEFTALT: u32 = 56;
    const KEY_RIGHTCTRL: u32 = 97;
    const KEY_RIGHTALT: u32 = 100;
    const KEY_F11: u32 = 87;

    fn dispatch_key(&self, evdev_key: u32, down: bool) {
        let xkbcode = evdev_key + 8;

        let (keysym, unicode, text_len, text_buf, meta) = {
            let guard = self.xkb.lock().unwrap_or_else(|e| e.into_inner());
            let Some(xk) = guard.as_ref() else { return };

            let keysym =
                unsafe { (xk.xkb.state_key_get_one_sym)(xk.state, xkbcode) } as std::ffi::c_ulong;
            let mut text_buf = [0u8; 8];
            let n = unsafe {
                (xk.xkb.state_key_get_utf8)(
                    xk.state,
                    xkbcode,
                    text_buf.as_mut_ptr() as *mut c_char,
                    text_buf.len(),
                )
            };
            let is_active = |idx: u32| -> bool {
                idx != 0xffff_ffff
                    && unsafe {
                        (xk.xkb.state_mod_index_is_active)(xk.state, idx, XKB_STATE_MODS_EFFECTIVE)
                    } == 1
            };
            let mut meta = 0;
            if is_active(xk.shift_idx) {
                meta |= super::input::META_SHIFT_ON;
            }
            if is_active(xk.ctrl_idx) {
                meta |= super::input::META_CTRL_ON;
            }
            if is_active(xk.alt_idx) {
                meta |= super::input::META_ALT_ON;
            }
            if is_active(xk.caps_idx) {
                meta |= super::input::META_CAPS_LOCK_ON;
            }

            let self_bit = match evdev_key {
                Self::KEY_LEFTSHIFT | Self::KEY_RIGHTSHIFT => super::input::META_SHIFT_ON,
                Self::KEY_LEFTCTRL | Self::KEY_RIGHTCTRL => super::input::META_CTRL_ON,
                Self::KEY_LEFTALT | Self::KEY_RIGHTALT => super::input::META_ALT_ON,
                _ => 0,
            };
            if self_bit != 0 {
                if down {
                    meta |= self_bit;
                } else {
                    meta &= !self_bit;
                }
            }
            let unicode = if n > 0 { text_buf[0] as i32 } else { 0 };
            (keysym, unicode, n.max(0) as usize, text_buf, meta)
        };

        if down
            && matches!(evdev_key, Self::KEY_LEFTSHIFT | Self::KEY_RIGHTSHIFT)
            && self.pointer_buttons.load(Ordering::Relaxed) & super::input::BUTTON_SECONDARY != 0
        {
            SHIFT_DURING_RIGHT_DRAG.store(true, Ordering::Release);
        }

        if evdev_key == Self::KEY_F11 {
            if down {
                self.host
                    .0
                    .set_fullscreen(!self.host.0.window().is_fullscreen());
            }
            return;
        }

        if crate::recording::hotkey_event(
            evdev_key as i32,
            down,
            meta & (super::input::META_CTRL_ON | super::input::META_ALT_ON) != 0,
        ) {
            return;
        }

        let handle = self.active_handle.load(Ordering::Relaxed);
        let now = self.now_ms();

        if super::input::trace_text() {
            eprintln!(
                "[cordial] wayland key {} keysym={keysym:#x} text={} keycode={:?} focus={:?}",
                if down { "down" } else { "up" },
                super::input::redacted(std::str::from_utf8(&text_buf[..text_len]).unwrap_or("")),
                super::input::keysym_to_android(keysym),
                cordial_linker_sys::game_activity::focused_textbox(),
            );
        }

        let enter_to_editor = super::input::editor_consumes_enter(down, evdev_key as i32);
        if let Some(keycode) = super::input::keysym_to_android(keysym) {
            if handle != 0 {
                if !enter_to_editor {
                    super::input::deliver_key(
                        handle,
                        down,
                        keycode,
                        evdev_key as i32,
                        meta,
                        0,
                        unicode,
                        now,
                        now,
                    );
                }
            } else {
                static COMPLAINED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
                let first = {
                    let mut seen = COMPLAINED.lock().unwrap_or_else(|e| e.into_inner());
                    if seen.contains(&evdev_key) {
                        false
                    } else {
                        seen.push(evdev_key);
                        true
                    }
                };

                if first {
                    eprintln!(
                        "[android] wayland: key {evdev_key} (Android {keycode}) has no activity \
                         handle, so AGDK's onKey{}Native did not see it; it still goes to \
                         nativePassKeyEvent. Not reported again for this key.",
                        if down { "Down" } else { "Up" }
                    );
                }
            }
        } else {
            super::trace(format_args!("wayland: unmapped keysym {keysym:#x}"));
        }

        if !enter_to_editor {
            super::input::pass_key_event(down, evdev_key as i32, meta);
        }

        if !down {
            return;
        }
        let Some(which) = cordial_linker_sys::game_activity::focused_textbox() else {
            return;
        };

        if std::env::var_os("CORDIAL_NO_TEXT_BUFFER").is_some() {
            return;
        }

        if self.editor_owns_text() {
            return;
        }

        if super::input::is_paste_shortcut(keysym, meta) {
            if let Err(e) = super::clipboard::paste_into_engine(handle) {
                super::trace(format_args!("wayland: clipboard paste failed: {e}"));
            }
            return;
        }

        let ime_owns_text = {
            let ime = self.ime.lock().unwrap_or_else(|e| e.into_inner());
            ime.ime_producing
        };

        let typed = std::str::from_utf8(&text_buf[..text_len]).unwrap_or("");

        let edit = match keysym {
            0xff08 => super::input::Edit::Backspace,
            0xffff => super::input::Edit::Delete,
            0xff51 => super::input::Edit::Move(super::input::Caret::Left),
            0xff53 => super::input::Edit::Move(super::input::Caret::Right),
            0xff50 => super::input::Edit::Move(super::input::Caret::Home),
            0xff57 => super::input::Edit::Move(super::input::Caret::End),
            _ if ime_owns_text => return,
            _ => super::input::Edit::Insert(typed),
        };
        if let Some((contents, caret)) = super::input::edit_text_buffer(edit) {
            if handle != 0 {
                let _ =
                    cordial_linker_sys::game_activity::text_input(handle, &contents, caret, caret);
            }
            self.send_current_text(which);
            if handle != 0 {
                super::input::deliver_surface_redraw(handle);
            }
        }
    }
}

fn splice_preedit(
    committed: &str,
    committed_caret_chars: i32,
    preedit: Option<&(String, i32, i32)>,
) -> (String, i32) {
    let Some((preedit_text, cursor_begin, _cursor_end)) = preedit else {
        return (committed.to_string(), committed_caret_chars);
    };
    let caret_byte = committed
        .char_indices()
        .nth(committed_caret_chars.max(0) as usize)
        .map(|(i, _)| i)
        .unwrap_or(committed.len());

    let mut spliced = String::with_capacity(committed.len() + preedit_text.len());
    spliced.push_str(&committed[..caret_byte]);
    spliced.push_str(preedit_text);
    spliced.push_str(&committed[caret_byte..]);

    let want = if *cursor_begin < 0 {
        preedit_text.len()
    } else {
        (*cursor_begin as usize).min(preedit_text.len())
    };
    let boundary = (0..=want)
        .rev()
        .find(|&i| preedit_text.is_char_boundary(i))
        .unwrap_or(0);
    let preedit_chars_before_cursor = preedit_text[..boundary].chars().count() as i32;

    (spliced, committed_caret_chars + preedit_chars_before_cursor)
}

impl WaylandWindow {
    fn send_current_text(&self, which: i64) {
        let (committed, caret) = super::input::text_buffer_snapshot();
        let preedit = self
            .ime
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .preedit
            .clone();
        let (text, caret) = splice_preedit(&committed, caret, preedit.as_ref());
        super::input::pass_text(which, &text, caret);

        let generation = cordial_linker_sys::game_activity::textbox_generation();
        let (info, placed) = self.resolve_textbox_geometry(generation);
        self.update_text_overlay(
            generation,
            super::input::text_buffer_revision(),
            &text,
            caret,
            info,
            placed,
        );
    }

    fn editor_owns_text(&self) -> bool {
        cordial_linker_sys::game_activity::focused_textbox().is_some()
    }

    pub fn devctl_replace_editor_text(&self, text: &str, replace_all: bool) -> usize {
        if self.host.0.editor_multiline_active() {
            if replace_all {
                self.host.0.editor_multiline_set_text(text)
            } else {
                self.host.0.editor_multiline_paste_at_caret(text)
            }
        } else if replace_all {
            self.host.0.editor_set_text(text)
        } else {
            self.host.0.editor_paste_at_caret(text)
        }
    }

    fn sync_ime_focus(&self) {
        if self.text_input.is_null() {
            return;
        }
        let generation = cordial_linker_sys::game_activity::textbox_generation();
        let (was_enabled, just_focused, just_blurred) = {
            let mut ime = self.ime.lock().unwrap_or_else(|e| e.into_inner());
            if ime.synced_generation == Some(generation) {
                return;
            }
            ime.synced_generation = Some(generation);
            let now_focused = cordial_linker_sys::game_activity::focused_textbox().is_some();
            let was_enabled = ime.enabled;
            ime.enabled = now_focused;
            if now_focused != was_enabled {
                ime.preedit = None;
                ime.pending = PendingImeGroup::default();
            }
            (
                was_enabled,
                now_focused && !was_enabled,
                !now_focused && was_enabled,
            )
        };
        let _ = was_enabled;

        if just_focused {
            if !self.editor_owns_text() {
                self.ime_enable();
            }
        } else if just_blurred {
            self.ime_disable();
        }
    }

    fn ime_enable(&self) {
        unsafe {
            (self.wl.marshal_flags)(self.text_input, TEXT_INPUT_ENABLE, std::ptr::null(), 1, 0);

            (self.wl.marshal_flags)(
                self.text_input,
                TEXT_INPUT_SET_CONTENT_TYPE,
                std::ptr::null(),
                1,
                0,
                0u32,
                0u32,
            );
        }
        self.send_surrounding_text();
        self.send_cursor_rectangle();
        unsafe {
            (self.wl.marshal_flags)(self.text_input, TEXT_INPUT_COMMIT, std::ptr::null(), 1, 0)
        };
    }

    fn ime_disable(&self) {
        unsafe {
            (self.wl.marshal_flags)(self.text_input, TEXT_INPUT_DISABLE, std::ptr::null(), 1, 0);
            (self.wl.marshal_flags)(self.text_input, TEXT_INPUT_COMMIT, std::ptr::null(), 1, 0);
        }
    }

    fn send_surrounding_text(&self) {
        let (text, caret_chars) = super::input::text_buffer_snapshot();
        let caret_byte = text
            .char_indices()
            .nth(caret_chars.max(0) as usize)
            .map(|(i, _)| i)
            .unwrap_or(text.len()) as i32;

        let Ok(cstr) = CString::new(text) else { return };
        unsafe {
            (self.wl.marshal_flags)(
                self.text_input,
                TEXT_INPUT_SET_SURROUNDING_TEXT,
                std::ptr::null(),
                1,
                0,
                cstr.as_ptr(),
                caret_byte,
                caret_byte,
            );
        }
    }

    fn send_cursor_rectangle(&self) {
        let (x, y) = self.pointer_position();
        let (ox, oy) = *self.placed_at.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            (self.wl.marshal_flags)(
                self.text_input,
                TEXT_INPUT_SET_CURSOR_RECTANGLE,
                std::ptr::null(),
                1,
                0,
                x as i32 + ox,
                y as i32 + oy,
                100i32,
                24i32,
            );
        }
    }

    fn apply_ime_done(&self) {
        let Some(which) = cordial_linker_sys::game_activity::focused_textbox() else {
            let mut ime = self.ime.lock().unwrap_or_else(|e| e.into_inner());
            ime.pending = PendingImeGroup::default();
            return;
        };

        let (delete, commit, preedit_update) = {
            let mut ime = self.ime.lock().unwrap_or_else(|e| e.into_inner());
            let g = std::mem::take(&mut ime.pending);
            (g.delete, g.commit, g.preedit)
        };

        if delete.is_none() && commit.is_none() && preedit_update.is_none() {
            return;
        }

        if let Some((before, after)) = delete {
            let _ = super::input::edit_text_buffer(super::input::Edit::DeleteSurrounding {
                before_bytes: before as usize,
                after_bytes: after as usize,
            });
        }
        if let Some(text) = commit {
            let text = text.unwrap_or_default();
            if !text.is_empty() {
                let _ = super::input::edit_text_buffer(super::input::Edit::Insert(&text));
            }
        }
        if let Some(new_preedit) = preedit_update {
            let mut ime = self.ime.lock().unwrap_or_else(|e| e.into_inner());
            ime.preedit = new_preedit;
        }

        let handle = self.active_handle.load(Ordering::Relaxed);
        if handle != 0 {
            let (committed, caret) = super::input::text_buffer_snapshot();
            let _ = cordial_linker_sys::game_activity::text_input(handle, &committed, caret, caret);
        }
        self.send_current_text(which);
        if handle != 0 {
            super::input::deliver_surface_redraw(handle);
        }
    }
}

unsafe extern "C" fn ti_enter(_data: *mut c_void, _ti: *mut c_void, _surface: *mut c_void) {}
unsafe extern "C" fn ti_leave(_data: *mut c_void, _ti: *mut c_void, _surface: *mut c_void) {
    if let Some(w) = current() {
        let mut ime = w.ime.lock().unwrap_or_else(|e| e.into_inner());
        ime.ime_producing = false;
        ime.preedit = None;
    }
}

unsafe extern "C" fn ti_preedit_string(
    _data: *mut c_void,
    _ti: *mut c_void,
    text: *const c_char,
    cursor_begin: i32,
    cursor_end: i32,
) {
    let Some(w) = current() else { return };

    let text = (!text.is_null()).then(|| {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    });
    let mut ime = w.ime.lock().unwrap_or_else(|e| e.into_inner());

    ime.ime_producing = true;

    ime.pending.preedit = Some(text.map(|t| (t, cursor_begin, cursor_end)));
}

unsafe extern "C" fn ti_commit_string(_data: *mut c_void, _ti: *mut c_void, text: *const c_char) {
    let Some(w) = current() else { return };

    let text = (!text.is_null()).then(|| {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    });
    let mut ime = w.ime.lock().unwrap_or_else(|e| e.into_inner());
    ime.pending.commit = Some(text);
}

unsafe extern "C" fn ti_delete_surrounding_text(
    _data: *mut c_void,
    _ti: *mut c_void,
    before: u32,
    after: u32,
) {
    let Some(w) = current() else { return };
    let mut ime = w.ime.lock().unwrap_or_else(|e| e.into_inner());
    ime.pending.delete = Some((before, after));
}

unsafe extern "C" fn ti_done(_data: *mut c_void, _ti: *mut c_void, _serial: u32) {
    if let Some(w) = current() {
        w.apply_ime_done();
    }
}

unsafe extern "C" fn ti_action(_data: *mut c_void, _ti: *mut c_void, _action: u32, _serial: u32) {}

unsafe extern "C" fn ti_language(_data: *mut c_void, _ti: *mut c_void, _language: *const c_char) {}

unsafe extern "C" fn ti_preedit_hint(
    _data: *mut c_void,
    _ti: *mut c_void,
    _start: u32,
    _end: u32,
    _hint: u32,
) {
}

static TEXT_INPUT_LISTENER: TextInputListener = TextInputListener {
    enter: ti_enter,
    leave: ti_leave,
    preedit_string: ti_preedit_string,
    commit_string: ti_commit_string,
    delete_surrounding_text: ti_delete_surrounding_text,
    done: ti_done,
    action: ti_action,
    language: ti_language,
    preedit_hint: ti_preedit_hint,
};

impl WaylandWindow {
    fn hide_pointer(&self, pointer: *mut c_void, serial: u32) {
        if pointer.is_null() || std::env::var_os("CORDIAL_SHOW_CURSOR").is_some() {
            return;
        }

        unsafe {
            (self.wl.marshal_flags)(
                pointer,
                WL_POINTER_SET_CURSOR,
                std::ptr::null(),
                1,
                0,
                serial,
                std::ptr::null_mut::<c_void>(),
                0i32,
                0i32,
            );
        }
    }
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}
const POLLIN: i16 = 0x001;

extern "C" {
    fn poll(fds: *mut c_void, nfds: u64, timeout_ms: c_int) -> c_int;
}

static NO_CONTENT_RECT: AtomicBool = AtomicBool::new(false);

static EVER_PLACED: AtomicBool = AtomicBool::new(false);

static INSTR_SET_POSITIONS: AtomicI64 = AtomicI64::new(0);
static INSTR_QUEUE_COMMITS: AtomicI64 = AtomicI64::new(0);

pub fn instr_geometry() -> String {
    let Some(w) = current() else {
        return "no-wayland-window".into();
    };
    format!(
        "rect={:?} placed={:?} setpos={} qcommit={}",
        w.host.0.content_rect(),
        *w.placed_at.lock().unwrap_or_else(|e| e.into_inner()),
        INSTR_SET_POSITIONS.load(Ordering::Relaxed),
        INSTR_QUEUE_COMMITS.load(Ordering::Relaxed),
    )
}

pub fn instr_close_window() {
    use gtk4::prelude::GtkWindowExt;
    if let Some(w) = current() {
        println!("[instr] closing the window");
        w.host.0.window().close();
    }
}

pub fn instr_set_fullscreen(on: bool) {
    if let Some(w) = current() {
        w.host.0.set_fullscreen(on);
    }
}

impl WaylandWindow {
    fn pump(&self, handle: i64) {
        self.active_handle.store(handle, Ordering::Relaxed);
        if super::input::keyboard_report_enabled() {
            let (gw, gh, _) = self.geometry();
            super::input::report_keyboard_state((gw, gh));
        }
        self.pump_window(true);
    }

    fn pump_without_engine(&self) {
        self.pump_window(false);
    }

    fn pump_window(&self, engine: bool) {
        if let Some(choice) = take_pending_title_bar() {
            self.host.0.set_title_bar(choice);
            println!("[cordial] title bar: now {choice:?}");
        }

        if let Some(on) = crate::recording::take_indicator_change() {
            const MARK: &str = " \u{25cf} REC";
            let window = self.host.0.window();
            let base = window
                .title()
                .map(|t| t.trim_end_matches(MARK).to_string())
                .unwrap_or_default();
            window.set_title(Some(&if on { format!("{base}{MARK}") } else { base }));
        }
        let pump_started = std::time::Instant::now();
        self.host.0.pump();
        let gtk_ms = pump_started.elapsed().as_millis() as u64;

        let _phases = PumpPhases {
            started: pump_started,
            gtk_ms,
        };
        if self.host.0.wl_surface().is_none() {
            return;
        }
        self.sync_canvas_geometry();
        self.sync_ime_focus();
        self.sync_text_overlay();

        self.reconcile_stacking();
        if !engine {
            self.read_display();
            self.reconcile_pointer_buttons();
            return;
        }

        self.sync_pointer_lock();
        self.read_display();
        self.reconcile_pointer_buttons();
    }

    fn read_display(&self) {
        if unsafe { (self.wl.prepare_read)(self.display) } != 0 {
            unsafe { (self.wl.dispatch_pending)(self.display) };
            return;
        }
        unsafe { (self.wl.flush)(self.display) };

        let mut pfd = PollFd {
            fd: self.conn_fd,
            events: POLLIN,
            revents: 0,
        };

        let ready = unsafe { poll(&mut pfd as *mut PollFd as *mut c_void, 1, 0) };
        if ready > 0 {
            unsafe { (self.wl.read_events)(self.display) };
        } else {
            unsafe { (self.wl.cancel_read)(self.display) };
        }
        unsafe { (self.wl.dispatch_pending)(self.display) };
        self.report_display_error();
    }

    fn report_display_error(&self) {
        let err = unsafe { (self.wl.get_error)(self.display) };
        if err == 0 {
            return;
        }
        if DISPLAY_ERROR_REPORTED.swap(true, Ordering::Relaxed) {
            return;
        }
        let mut interface: *const WlInterface = std::ptr::null();
        let mut id: u32 = 0;
        let code = unsafe { (self.wl.get_protocol_error)(self.display, &mut interface, &mut id) };

        let name = if interface.is_null() {
            "(none)".to_string()
        } else {
            unsafe { CStr::from_ptr((*interface).name) }
                .to_string_lossy()
                .into_owned()
        };
        eprintln!(
            "[android] wayland: the display connection is dead (errno {err}); \
             compositor error on {name}#{id}, code {code}. \
             The compositor's own description of it is on stderr just above this line."
        );
    }
}

struct PumpPhases {
    started: std::time::Instant,
    gtk_ms: u64,
}

impl Drop for PumpPhases {
    fn drop(&mut self) {
        super::input::note_pump_phases(self.gtk_ms, self.started.elapsed().as_millis() as u64);
    }
}

static DISPLAY_ERROR_REPORTED: AtomicBool = AtomicBool::new(false);

pub fn pump_input_events(handle: i64) {
    super::input::note_pump_tick();
    if let Some(w) = current() {
        w.pump(handle);
    }
}

pub fn pump_window_only() {
    if let Some(w) = current() {
        w.pump_without_engine();
    }
}

pub fn focused() -> Option<bool> {
    current().and_then(|w| w.host.0.focused())
}

pub fn visible() -> Option<bool> {
    current().and_then(|w| w.host.0.visible())
}

pub fn display_physical_mm() -> Option<(i32, i32)> {
    current().and_then(|w| w.host.0.monitor_physical_mm())
}

pub fn instr_toplevel_state() -> String {
    match current().and_then(|w| w.host.0.toplevel_state()) {
        Some(s) => format!("{s:?}"),
        None => "no-toplevel".to_string(),
    }
}

pub fn instr_set_minimised(on: bool) {
    if let Some(w) = current() {
        w.host.0.set_minimised(on);
    }
}

pub fn window_closed() -> bool {
    if WINDOW_CLOSED.load(Ordering::Acquire) {
        return true;
    }
    let Some(w) = current() else { return false };
    if w.host.0.wl_surface().is_none() {
        WINDOW_CLOSED.store(true, Ordering::Release);

        println!("[android] wayland: the window was closed; shutting the engine down");
        return true;
    }
    false
}

static WINDOW_CLOSED: AtomicBool = AtomicBool::new(false);

fn handle_ptr() -> *mut c_void {
    WINDOW.get().map_or(std::ptr::null_mut(), |w| {
        w as *const WaylandWindow as *mut c_void
    })
}

fn as_window(p: *mut c_void) -> Option<&'static WaylandWindow> {
    (!p.is_null()).then(|| WINDOW.get()).flatten()
}

extern "C" fn native_window_from_surface(_env: *mut c_void, _surface: *mut c_void) -> *mut c_void {
    let w = handle_ptr();
    super::trace(format_args!("wayland: ANativeWindow_fromSurface -> {w:?}"));
    w
}
extern "C" fn native_window_acquire(_window: *mut c_void) {}
extern "C" fn native_window_release(_window: *mut c_void) {}
extern "C" fn native_window_get_width(window: *mut c_void) -> i32 {
    as_window(window).map_or(0, |w| w.geometry().0)
}
extern "C" fn native_window_get_height(window: *mut c_void) -> i32 {
    as_window(window).map_or(0, |w| w.geometry().1)
}
extern "C" fn native_window_get_format(window: *mut c_void) -> i32 {
    as_window(window).map_or(0, |w| w.geometry().2)
}
extern "C" fn native_window_set_buffers_geometry(
    window: *mut c_void,
    width: i32,
    height: i32,
    format: i32,
) -> i32 {
    let Some(w) = as_window(window) else {
        return -22;
    };
    let mut g = w.buffers.lock().unwrap_or_else(|e| e.into_inner());
    if width > 0 {
        g.width = width;
    }
    if height > 0 {
        g.height = height;
    }
    if format > 0 {
        g.format = format;
    }
    0
}
extern "C" fn native_window_lock(
    _window: *mut c_void,
    _buffer: *mut c_void,
    _dirty: *mut c_void,
) -> i32 {
    -38
}
extern "C" fn native_window_unlock_and_post(_window: *mut c_void) -> i32 {
    -38
}

extern "C" fn egl_create_window_surface(
    dpy: *mut c_void,
    config: *mut c_void,
    _native_window: *mut c_void,
    attribs: *mut c_void,
) -> *mut c_void {
    crate::android::glcount::CREATE_WINDOW_SURFACE.fetch_add(1, Ordering::Relaxed);
    let name = c"eglCreateWindowSurface";

    let f = unsafe { dlsym(std::ptr::null_mut(), name.as_ptr()) };
    if f.is_null() {
        return std::ptr::null_mut();
    }
    type Fn_ = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> *mut c_void;

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    let Some(win) = current().and_then(|w| w.egl_window()) else {
        super::trace(format_args!(
            "wayland: eglCreateWindowSurface asked for a wl_egl_window that could not be created"
        ));
        return std::ptr::null_mut();
    };
    f(dpy, config, win, attribs)
}

const EGL_PLATFORM_WAYLAND_KHR: u32 = 0x31D8;

extern "C" fn egl_get_display(native_display: *mut c_void) -> *mut c_void {
    let plain_get_display = || {
        let name = c"eglGetDisplay";

        let f = unsafe { dlsym(std::ptr::null_mut(), name.as_ptr()) };
        if f.is_null() {
            return std::ptr::null_mut();
        }
        type Fn_ = extern "C" fn(*mut c_void) -> *mut c_void;

        let f: Fn_ = unsafe { std::mem::transmute(f) };
        f(native_display)
    };

    let Some(w) = current() else {
        return plain_get_display();
    };

    for name in [c"eglGetPlatformDisplay", c"eglGetPlatformDisplayEXT"] {
        let f = unsafe { dlsym(std::ptr::null_mut(), name.as_ptr()) };
        if f.is_null() {
            continue;
        }
        type Fn_ = extern "C" fn(u32, *mut c_void, *const c_void) -> *mut c_void;

        let f: Fn_ = unsafe { std::mem::transmute(f) };
        let d = f(EGL_PLATFORM_WAYLAND_KHR, w.wl_display(), std::ptr::null());
        if !d.is_null() {
            return d;
        }
    }
    super::trace(format_args!(
        "wayland: neither eglGetPlatformDisplay nor ...EXT resolved; falling back to eglGetDisplay, \
         buffer attachment will likely fail on swap"
    ));
    plain_get_display()
}

extern "C" fn egl_swap_interval(dpy: *mut c_void, _interval: c_int) -> u32 {
    extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }
    let name = std::ffi::CString::new("eglSwapInterval").unwrap_or_default();

    let f = unsafe { dlsym(std::ptr::null_mut(), name.as_ptr()) };
    if f.is_null() {
        return 0;
    }
    type Fn_ = extern "C" fn(*mut c_void, c_int) -> u32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    f(dpy, 0)
}

pub fn overrides() -> Vec<(&'static str, *mut c_void)> {
    macro_rules! f {
        ($name:literal, $fn:expr) => {
            ($name, $fn as *const () as *mut c_void)
        };
    }
    vec![
        f!("ANativeWindow_fromSurface", native_window_from_surface),
        f!("ANativeWindow_acquire", native_window_acquire),
        f!("ANativeWindow_release", native_window_release),
        f!("ANativeWindow_getWidth", native_window_get_width),
        f!("ANativeWindow_getHeight", native_window_get_height),
        f!("ANativeWindow_getFormat", native_window_get_format),
        f!(
            "ANativeWindow_setBuffersGeometry",
            native_window_set_buffers_geometry
        ),
        f!("ANativeWindow_lock", native_window_lock),
        f!("ANativeWindow_unlockAndPost", native_window_unlock_and_post),
        f!("eglCreateWindowSurface", egl_create_window_surface),
        f!("eglSwapInterval", egl_swap_interval),
        f!("eglGetDisplay", egl_get_display),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_takes_no_drag_lock_on_hyprland_and_nowhere_else() {
        use crate::android::input::{
            BUTTON_BACK, BUTTON_PRIMARY, BUTTON_SECONDARY, BUTTON_TERTIARY,
        };
        assert!(chord_defeats_drag_lock(
            true,
            BUTTON_PRIMARY | BUTTON_SECONDARY
        ));
        assert!(chord_defeats_drag_lock(true, BUTTON_BACK | BUTTON_TERTIARY));
        assert!(
            !chord_defeats_drag_lock(false, BUTTON_PRIMARY | BUTTON_SECONDARY),
            "other compositors keep their lock"
        );
        assert!(
            !chord_defeats_drag_lock(true, BUTTON_SECONDARY),
            "a lone right drag still locks"
        );
        assert!(
            !chord_defeats_drag_lock(true, BUTTON_SECONDARY | BUTTON_TERTIARY),
            "two camera buttons are DragHold's to find"
        );
        assert!(!chord_defeats_drag_lock(true, 0));
    }

    #[test]
    fn a_camera_drag_asks_for_the_lock_when_the_drag_lock_is_usable() {
        assert!(drag_takes_the_lock(false, true, true, true));
        assert!(
            !drag_takes_the_lock(false, false, true, true),
            "Hyprland with nothing watching for frames"
        );
        assert!(
            !drag_takes_the_lock(true, true, true, true),
            "CORDIAL_NO_DRAG_LOCK"
        );
        assert!(
            !drag_takes_the_lock(false, true, false, true),
            "no camera button down"
        );
        assert!(
            !drag_takes_the_lock(false, true, true, false),
            "the pointer is not the engine's"
        );
    }

    #[test]
    fn the_drag_lock_variable_only_turns_it_off_and_only_on_hyprland() {
        assert!(drag_lock_allowed(true, None));
        assert!(drag_lock_allowed(true, Some("1")));
        assert!(!drag_lock_allowed(true, Some("0")));
        assert!(
            drag_lock_allowed(false, Some("0")),
            "other compositors never lost the drag lock"
        );
    }

    const RIGHT: i32 = super::super::input::BUTTON_SECONDARY;

    #[test]
    fn a_drag_survives_hyprlands_release_and_ends_on_the_empty_frame() {
        let mut hold = DragHold::default();

        assert!(
            hold.release(RIGHT, true, true),
            "set aside rather than delivered"
        );
        assert!(hold.holding());

        assert_eq!(hold.left_canvas(100), RIGHT);

        assert_eq!(hold.batch_end(101, false, 100), 0);

        assert_eq!(hold.frame(3, false), 0);
        assert_eq!(
            hold.frame(0, false),
            0,
            "an empty frame before `locked` is the activation's"
        );

        assert_eq!(hold.frame(1, true), 0);
        assert!(hold.holding(), "still dragging");

        assert_eq!(hold.frame(0, true), RIGHT);
        assert!(!hold.holding());
    }

    #[test]
    fn a_release_with_no_leave_behind_it_is_delivered_at_the_batch_end() {
        let mut hold = DragHold::default();
        assert!(hold.release(RIGHT, true, true));
        assert_eq!(hold.batch_end(5, false, 0), RIGHT);
        assert!(!hold.holding());
    }

    #[test]
    fn nothing_is_set_aside_unless_it_could_be_hyprlands() {
        let mut hold = DragHold::default();
        assert!(
            !hold.release(RIGHT, false, true),
            "no lock pending: a normal release"
        );
        assert!(
            !hold.release(RIGHT, true, false),
            "nothing is watching for frames, so it could never end"
        );
        assert!(
            !hold.release(super::super::input::BUTTON_PRIMARY, true, true),
            "the primary button never takes the lock"
        );
        assert!(!hold.holding());
    }

    #[test]
    fn a_held_drag_cannot_outlive_the_things_that_make_it_possible() {
        let mut hold = DragHold::default();
        hold.release(RIGHT, true, true);
        hold.left_canvas(0);
        assert_eq!(
            hold.press(RIGHT),
            RIGHT,
            "a press means its release went by unseen"
        );
        assert!(!hold.holding());

        hold.release(RIGHT, true, true);
        hold.left_canvas(0);
        assert_eq!(
            hold.lock_lost(),
            RIGHT,
            "`unlocked` leaves nothing to report the release"
        );

        hold.release(RIGHT, true, true);
        hold.left_canvas(0);
        assert_eq!(
            hold.batch_end(DRAG_HOLD_CONFIRM_MS, false, 0),
            0,
            "within the wait"
        );
        assert_eq!(
            hold.batch_end(DRAG_HOLD_CONFIRM_MS + 1, false, 0),
            RIGHT,
            "the lock never confirmed"
        );
        assert!(!hold.holding());
    }

    #[test]
    fn the_release_hint_is_in_the_locked_surfaces_coordinates() {
        assert_eq!(release_hint(true, (640.0, 360.5), (25, 71)), (665.0, 431.5));
        assert_eq!(release_hint(true, (500.0, 300.0), (0, 46)), (500.0, 346.0));
        assert_eq!(
            release_hint(false, (640.0, 360.5), (25, 71)),
            (640.0, 360.5)
        );
    }

    #[test]
    fn a_confirmed_hold_lasts_while_events_come_and_gives_up_in_silence() {
        let mut hold = DragHold::default();
        hold.release(RIGHT, true, true);
        hold.left_canvas(0);
        assert_eq!(
            hold.batch_end(60_000, true, 59_000),
            0,
            "events a second ago"
        );
        assert!(hold.holding());
        assert_eq!(
            hold.batch_end(60_000, true, 30_000),
            RIGHT,
            "thirty seconds of nothing"
        );
        assert!(!hold.holding());
    }

    #[test]
    fn hyprland_is_recognised_from_the_session_variables() {
        assert!(!hyprland_from("", "", false));
        assert!(!hyprland_from("KDE", "plasma", false));
        assert!(hyprland_from("Hyprland", "", false));
        assert!(hyprland_from("", "hyprland", false));
        assert!(
            hyprland_from("sway", "", true),
            "the instance signature alone is enough"
        );
    }

    #[test]
    fn the_engine_owns_the_lock_only_on_the_toplevel_path() {
        for engine_wants in [false, true] {
            for dragging in [false, true] {
                for before in [false, true] {
                    for shift in [false, true] {
                        assert!(
                            !engine_owns_lock(false, engine_wants, dragging, before, shift),
                            "off KWin: engine_wants={engine_wants} dragging={dragging} \
                             before={before} shift={shift}"
                        );
                    }
                }
            }
        }
        assert!(engine_owns_lock(true, true, false, false, false));
        assert!(!engine_owns_lock(true, false, false, false, false));
    }

    #[test]
    fn a_cordial_started_drag_is_not_the_engines_lock() {
        assert!(!engine_owns_lock(true, true, true, false, false));
        assert!(engine_owns_lock(true, true, true, true, false));
        assert!(engine_owns_lock(true, true, true, false, true));
    }

    #[test]
    fn the_release_commit_waits_for_the_stacking_gate() {
        assert!(release_commits_parent(true, false));
        assert!(!release_commits_parent(true, true));
        assert!(!release_commits_parent(false, false));
        assert!(!release_commits_parent(false, true));
    }

    #[test]
    fn a_confirmed_lock_makes_a_pointer_event_the_engines() {
        assert!(pointer_event_is_the_engines(true, false));
        assert!(pointer_event_is_the_engines(true, true));

        assert!(pointer_event_is_the_engines(false, true));

        assert!(!pointer_event_is_the_engines(false, false));
    }

    #[test]
    fn a_release_follows_its_press_across_pointer_ownership_changes() {
        use super::super::input::{BUTTON_PRIMARY, BUTTON_SECONDARY};
        let mut held = 0;
        let mut event = |owns, button, press| {
            let routed = route_pointer_button(owns, held, button, press);
            if routed {
                if press {
                    held |= button;
                } else {
                    held &= !button;
                }
            }
            routed
        };
        assert!(event(true, BUTTON_PRIMARY, true));
        assert!(event(true, BUTTON_SECONDARY, true));

        assert!(event(false, BUTTON_SECONDARY, false));
        assert!(event(false, BUTTON_PRIMARY, false));
        assert!(!event(false, BUTTON_PRIMARY, false));

        assert!(!event(false, BUTTON_PRIMARY, true));
        assert!(!event(true, BUTTON_PRIMARY, false));

        assert!(event(true, BUTTON_PRIMARY, true));
        assert!(!event(true, BUTTON_PRIMARY, true));
        assert!(event(true, BUTTON_PRIMARY, false));
        assert_eq!(held, 0);
    }

    #[test]
    fn pointer_positions_and_side_buttons_keep_their_meaning() {
        let position = pack_pointer_position(123.5, -45.25);
        assert_eq!(unpack_pointer_position(position), (123.5, -45.25));

        assert_eq!(
            linux_button_to_android(0x110),
            Some(super::super::input::BUTTON_PRIMARY)
        );
        assert_eq!(
            linux_button_to_android(0x111),
            Some(super::super::input::BUTTON_SECONDARY)
        );
        assert_eq!(
            linux_button_to_android(0x112),
            Some(super::super::input::BUTTON_TERTIARY)
        );
        assert_eq!(
            linux_button_to_android(0x113),
            Some(super::super::input::BUTTON_BACK)
        );
        assert_eq!(
            linux_button_to_android(0x114),
            Some(super::super::input::BUTTON_FORWARD)
        );
    }

    #[test]
    fn the_text_input_listener_has_a_slot_for_every_event_declared() {
        assert_eq!(
            TEXT_INPUT_EVENTS.len() as c_int,
            TEXT_INPUT_INTERFACE.event_count
        );
        assert_eq!(
            TEXT_INPUT_METHODS.len() as c_int,
            TEXT_INPUT_INTERFACE.method_count
        );
        assert_eq!(
            std::mem::size_of::<TextInputListener>(),
            TEXT_INPUT_EVENTS.len() * std::mem::size_of::<*const c_void>(),
            "TextInputListener must be exactly one function pointer per declared event"
        );
    }

    #[test]
    fn pointer_capture_tables_match_wayland_scanner() {
        fn sig(m: &WlMessage) -> &str {
            unsafe { CStr::from_ptr(m.signature) }
                .to_str()
                .expect("ASCII literal")
        }

        assert_eq!(
            sig(&POINTER_CONSTRAINTS_METHODS[1]),
            "noo?ou",
            "lock_pointer"
        );
        assert_eq!(
            sig(&POINTER_CONSTRAINTS_METHODS[2]),
            "noo?ou",
            "confine_pointer"
        );
        assert_eq!(
            sig(&LOCKED_POINTER_METHODS[1]),
            "ff",
            "set_cursor_position_hint"
        );
        assert_eq!(sig(&LOCKED_POINTER_METHODS[2]), "?o", "set_region");
        assert_eq!(
            sig(&RELATIVE_POINTER_MANAGER_METHODS[1]),
            "no",
            "get_relative_pointer"
        );
        assert_eq!(
            sig(&RELATIVE_POINTER_EVENTS[0]),
            "uuffff",
            "relative_motion"
        );

        assert_eq!(POINTER_CONSTRAINTS_LOCK_POINTER, 1);
        assert_eq!(LOCKED_POINTER_DESTROY, 0);
        assert_eq!(LOCKED_POINTER_SET_CURSOR_POSITION_HINT, 1);
        assert_eq!(RELATIVE_POINTER_MANAGER_GET_RELATIVE_POINTER, 1);

        for (iface, methods, events) in [
            (
                &POINTER_CONSTRAINTS_INTERFACE,
                POINTER_CONSTRAINTS_METHODS.len(),
                0,
            ),
            (
                &LOCKED_POINTER_INTERFACE,
                LOCKED_POINTER_METHODS.len(),
                LOCKED_POINTER_EVENTS.len(),
            ),
            (
                &RELATIVE_POINTER_MANAGER_INTERFACE,
                RELATIVE_POINTER_MANAGER_METHODS.len(),
                0,
            ),
            (
                &RELATIVE_POINTER_INTERFACE,
                RELATIVE_POINTER_METHODS.len(),
                RELATIVE_POINTER_EVENTS.len(),
            ),
        ] {
            assert_eq!(iface.method_count, methods as c_int);
            assert_eq!(iface.event_count, events as c_int);

            assert_eq!(iface.version, 1);
        }

        assert_eq!(
            std::mem::size_of::<LockedPointerListener>(),
            LOCKED_POINTER_EVENTS.len() * std::mem::size_of::<*const c_void>(),
        );
        assert_eq!(
            std::mem::size_of::<RelativePointerListener>(),
            RELATIVE_POINTER_EVENTS.len() * std::mem::size_of::<*const c_void>(),
        );
    }

    #[test]
    fn a_cursor_position_hint_survives_the_fixed_point_conversion() {
        assert_eq!(f32_to_fixed(1.0), 256);
        assert_eq!(f32_to_fixed(0.0), 0);
        assert_eq!(fixed_to_f32(f32_to_fixed(640.5)), 640.5);
        assert_eq!(fixed_to_f32(f32_to_fixed(-3.25)), -3.25);
    }

    #[test]
    fn scrolling_down_reports_a_negative_vertical_notch() {
        let (h, v) = axis_to_notches(0, WHEEL_AXIS_STEP).expect("vertical axis is known");
        assert_eq!((h, v), (0.0, -1.0));
        let (h, v) = axis_to_notches(0, -WHEEL_AXIS_STEP).expect("vertical axis is known");
        assert_eq!((h, v), (0.0, 1.0));

        let (h, v) = axis_to_notches(1, WHEEL_AXIS_STEP).expect("horizontal axis is known");
        assert_eq!((h, v), (1.0, 0.0));

        assert!(axis_to_notches(2, WHEEL_AXIS_STEP).is_none());
    }

    #[test]
    fn the_text_input_and_its_manager_declare_the_same_version() {
        assert_eq!(
            TEXT_INPUT_INTERFACE.version,
            TEXT_INPUT_MANAGER_INTERFACE.version
        );

        assert_eq!(TEXT_INPUT_INTERFACE.version, 2);
    }

    #[test]
    fn no_preedit_leaves_committed_text_untouched() {
        let (text, caret) = splice_preedit("hello", 5, None);
        assert_eq!(text, "hello");
        assert_eq!(caret, 5);
    }

    #[test]
    fn preedit_is_spliced_at_the_caret_not_appended() {
        let (text, caret) = splice_preedit("hello", 2, Some(&("XX".to_string(), 2, 2)));
        assert_eq!(text, "heXXllo");

        assert_eq!(caret, 4);
    }

    #[test]
    fn preedit_cursor_can_land_inside_the_composing_text() {
        let (text, caret) = splice_preedit("run", 3, Some(&("ning".to_string(), 0, 0)));
        assert_eq!(text, "running");

        assert_eq!(caret, 3);
    }

    #[test]
    fn preedit_replaces_rather_than_appends_to_the_previous_one() {
        let after_first = splice_preedit("x", 1, Some(&("a".to_string(), 1, 1)));
        assert_eq!(after_first.0, "xa");
        let after_second = splice_preedit("x", 1, Some(&("ab".to_string(), 2, 2)));
        assert_eq!(after_second.0, "xab");
    }

    #[test]
    fn an_empty_preedit_still_splices_as_a_real_value() {
        let (text, caret) = splice_preedit("hi", 2, Some(&(String::new(), 0, 0)));
        assert_eq!(text, "hi");
        assert_eq!(caret, 2);
    }

    #[test]
    fn preedit_splicing_counts_the_committed_caret_in_characters() {
        let (text, caret) = splice_preedit("héllo", 2, Some(&("X".to_string(), 0, 0)));
        assert_eq!(text, "héXllo");
        assert_eq!(caret, 2);
    }
}
