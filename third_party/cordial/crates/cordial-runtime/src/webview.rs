use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::OnceLock;

pub const CLASS: &str = "com/roblox/protocols/webview/WebViewProtocol";

const BUS: &str = "com/roblox/universalapp/messagebus/MessageBus";

const STRING_GETTERS: &[(&str, &str)] = &[
    ("protocol", "getProtocolName"),
    ("open-window", "getOpenWindowId"),
    ("close-window", "getCloseWindowId"),
    ("mutate-window", "getMutateWindowId"),
    ("handle-window-close", "getHandleWindowCloseId"),
    ("is-available", "getIsAvailableId"),
    ("key:url", "getUrlKey"),
    ("key:title", "getTitleKey"),
    ("key:window-type", "getWindowTypeKey"),
    ("key:search-params", "getSearchParamsKey"),
    ("key:search-type", "getSearchTypeKey"),
    ("key:is-visible", "getIsVisibleKey"),
    ("key:hide-header", "getHideHeaderKey"),
    ("key:back-button-visible", "getBackButtonVisibleKey"),
    ("key:show-domain-as-title", "getShowDomainAsTitleKey"),
    ("key:available", "getAvailableKey"),
];

pub struct Vocabulary {
    pub entries: Vec<(&'static str, String)>,
    pub missing: Vec<&'static str>,
}

pub fn read_vocabulary(mut symbol: impl FnMut(&str) -> Option<*mut c_void>) -> Vocabulary {
    let mut entries = Vec::new();
    let mut missing = Vec::new();
    for (label, getter) in STRING_GETTERS {
        let name = format!("Java_com_roblox_protocols_webview_WebViewProtocol_{getter}");
        match symbol(&name) {
            Some(f) => {
                match unsafe { cordial_linker_sys::game_activity::call_static_ret_string(f, CLASS) }
                {
                    Ok(v) => entries.push((*label, v)),

                    Err(e) => entries.push((*label, format!("<error: {e}>"))),
                }
            }
            None => missing.push(*getter),
        }
    }
    Vocabulary { entries, missing }
}

pub fn report(v: &Vocabulary) {
    if v.entries.is_empty() && v.missing.is_empty() {
        println!("  webview: WebViewProtocol is not exported by this build");
        return;
    }
    println!("  webview: protocol vocabulary, read from the engine");
    for (label, value) in &v.entries {
        println!("    {label:<26} {value}");
    }
    if !v.missing.is_empty() {
        println!("    not exported by this build: {}", v.missing.join(", "));
    }
}

pub struct BusNatives {
    pub get_message_id: bool,
    pub do_subscribe_raw: bool,
}

pub fn find_bus_natives(mut symbol: impl FnMut(&str) -> Option<*mut c_void>) -> BusNatives {
    BusNatives {
        get_message_id: symbol("Java_com_roblox_universalapp_messagebus_MessageBus_getMessageId")
            .is_some(),
        do_subscribe_raw: symbol(
            "Java_com_roblox_universalapp_messagebus_MessageBus_doSubscribeRaw",
        )
        .is_some(),
    }
}

pub fn report_bus_natives(n: &BusNatives) {
    println!(
        "  webview: MessageBus.getMessageId exported: {}",
        n.get_message_id
    );
    println!(
        "  webview: MessageBus.doSubscribeRaw exported: {}",
        n.do_subscribe_raw
    );
    if n.get_message_id && n.do_subscribe_raw {
        println!("  webview: both natives are present; openWindow is subscribed later, from arm()");
    }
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

unsafe extern "C" {
    fn cordial_build_user_agent(buf: *mut c_char, n: usize) -> usize;
    fn cordial_base_url(buf: *mut c_char, n: usize) -> usize;
}

pub fn base_url() -> Option<String> {
    let mut buf = vec![0u8; 256];

    let len = unsafe { cordial_base_url(buf.as_mut_ptr() as *mut c_char, buf.len()) };
    if len == 0 || len >= buf.len() {
        return None;
    }
    std::str::from_utf8(&buf[..len]).ok().map(str::to_string)
}

pub fn user_agent() -> Option<String> {
    let mut buf = vec![0u8; 2048];

    let len = unsafe { cordial_build_user_agent(buf.as_mut_ptr() as *mut c_char, buf.len()) };
    if len == 0 || len >= buf.len() {
        return None;
    }
    std::str::from_utf8(&buf[..len]).ok().map(str::to_string)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenWindowKeys {
    pub url: String,
    pub title: String,
    pub hide_header: String,
    pub back_button_visible: String,
    pub show_domain_as_title: String,
}

impl OpenWindowKeys {
    pub fn from_vocabulary(v: &Vocabulary) -> Result<Self, Vec<&'static str>> {
        let get = |label: &'static str| {
            v.entries
                .iter()
                .find(|(l, _)| *l == label)
                .map(|(_, value)| value.clone())
        };
        let fields: [(&'static str, Option<String>); 5] = [
            ("key:url", get("key:url")),
            ("key:title", get("key:title")),
            ("key:hide-header", get("key:hide-header")),
            ("key:back-button-visible", get("key:back-button-visible")),
            ("key:show-domain-as-title", get("key:show-domain-as-title")),
        ];
        let missing: Vec<&'static str> = fields
            .iter()
            .filter(|(_, v)| v.is_none())
            .map(|(label, _)| *label)
            .collect();
        if !missing.is_empty() {
            return Err(missing);
        }
        Ok(OpenWindowKeys {
            url: fields[0].1.clone().expect("checked above"),
            title: fields[1].1.clone().expect("checked above"),
            hide_header: fields[2].1.clone().expect("checked above"),
            back_button_visible: fields[3].1.clone().expect("checked above"),
            show_domain_as_title: fields[4].1.clone().expect("checked above"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenWindowRequest {
    pub url: String,
    pub title: Option<String>,
    pub hide_header: bool,
    pub back_button_visible: bool,
    pub show_domain_as_title: bool,

    pub native_bridge: bool,
}

pub fn parse_open_window(json: &str, keys: &OpenWindowKeys) -> Result<OpenWindowRequest, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("openWindow payload is not JSON: {e}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "openWindow payload is not a JSON object".to_string())?;
    let url = object
        .get(&keys.url)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("openWindow payload has no non-empty {:?} field", keys.url))?;
    let flag = |key: &str| object.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
    Ok(OpenWindowRequest {
        url: url.to_string(),
        title: object
            .get(&keys.title)
            .and_then(|v| v.as_str())
            .map(str::to_string),
        hide_header: flag(&keys.hide_header),
        back_button_visible: flag(&keys.back_button_visible),
        show_domain_as_title: flag(&keys.show_domain_as_title),
        native_bridge: false,
    })
}

pub const MAX_ROBLOSECURITY_COOKIE_BYTES: usize = 4096;

fn is_cookie_octet(byte: u8) -> bool {
    byte == 0x21
        || (0x23..=0x2b).contains(&byte)
        || (0x2d..=0x3a).contains(&byte)
        || (0x3c..=0x5b).contains(&byte)
        || (0x5d..=0x7e).contains(&byte)
}

pub fn extract_roblosecurity(jar: &str) -> Result<String, &'static str> {
    for pair in jar.split(';') {
        let Some((name, value)) = pair.trim().split_once('=') else {
            continue;
        };
        if name != ".ROBLOSECURITY" {
            continue;
        }
        if value.is_empty() {
            return Err(".ROBLOSECURITY is present but empty");
        }
        if value.len() > MAX_ROBLOSECURITY_COOKIE_BYTES {
            return Err(".ROBLOSECURITY is larger than this window will accept");
        }
        if !value.bytes().all(is_cookie_octet) {
            return Err(".ROBLOSECURITY contains a byte outside cookie-octet");
        }
        return Ok(value.to_string());
    }
    Err("no .ROBLOSECURITY pair in this jar")
}

pub fn roblox_session_cookie(dir: &std::path::Path) -> Option<String> {
    let jars = crate::cookies::load(dir);
    let (_, jar) = jars
        .iter()
        .find(|(host, _)| host == "roblox.com" || host == ".roblox.com")?;
    match extract_roblosecurity(jar.expose()) {
        Ok(value) => Some(value),
        Err(reason) => {
            println!("  webview: stored session is unusable for the web window: {reason}");
            None
        }
    }
}

type Presenter = dyn Fn(OpenWindowRequest) + Send + Sync;
static PRESENTER: OnceLock<std::sync::Arc<Presenter>> = OnceLock::new();

pub fn set_presenter(f: impl Fn(OpenWindowRequest) + Send + Sync + 'static) {
    if PRESENTER.set(std::sync::Arc::new(f)).is_err() {
        println!("  webview: set_presenter called twice; the first presenter installed is the one in effect");
    }
}

type CloseHandler = dyn Fn() + Send + Sync;
static CLOSE_HANDLER: OnceLock<std::sync::Arc<CloseHandler>> = OnceLock::new();

pub fn set_close_handler(f: impl Fn() + Send + Sync + 'static) {
    if CLOSE_HANDLER.set(std::sync::Arc::new(f)).is_err() {
        println!("  webview: set_close_handler called twice; keeping the first handler installed");
    }
}

extern "C" fn on_close_window(_json: *const c_char) {
    println!("[webview] closeWindow message arrived from the engine; closing the open web window");
    match CLOSE_HANDLER.get() {
        Some(close) => close(),
        None => println!(
            "[webview] no close handler installed (arm() ran before install_webview_presenter, \
             or the `webview` feature is off); the window the engine asked to close will stay open"
        ),
    }
}

pub fn dev_trigger_open_window(url: String) {
    match PRESENTER.get() {
        Some(present) => present(synthetic_open_window_request(url)),
        None => println!(
            "[webview] CORDIAL_WEBVIEW_TEST set, but no presenter is installed yet; nothing to \
             drive"
        ),
    }
}

fn synthetic_open_window_request(url: String) -> OpenWindowRequest {
    let screen = cordial_linker_sys::game_activity::last_app_ready();
    let native_bridge = std::env::var_os("CORDIAL_WEBVIEW_TEST_NATIVE").is_some()
        || screen_needs_native_bridge(screen.as_deref());
    println!(
        "[webview] synthetic openWindow: engine screen {}, native bridge {native_bridge}",
        screen.as_deref().unwrap_or("(none yet)")
    );
    OpenWindowRequest {
        url,
        title: Some("CORDIAL_WEBVIEW_TEST".to_string()),
        hide_header: false,
        back_button_visible: true,
        show_domain_as_title: true,
        native_bridge,
    }
}

pub const CHALLENGE_SCREEN: &str = "ChallengeHybridWebView";

pub fn screen_needs_native_bridge(screen: Option<&str>) -> bool {
    screen == Some(CHALLENGE_SCREEN)
}

pub fn native_bridge_user_agent(engine_ua: &str) -> Option<String> {
    if engine_ua.contains("ROBLOX Android App") && engine_ua.contains("Hybrid()") {
        return Some(engine_ua.to_string());
    }
    let after = engine_ua.split("RobloxApp/").nth(1)?;
    let version: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let well_formed = !version.is_empty()
        && version.len() <= 32
        && version.split('.').all(|part| !part.is_empty());
    well_formed.then(|| {
        format!(
            "Mozilla/5.0 AppleWebKit/605.1.15 (KHTML, like Gecko)  ROBLOX Android App \
             {version} Tablet Hybrid()  Cordial RobloxApp/{version} (GlobalDist; Cordial)"
        )
    })
}

pub const OPEN_CAPTCHA_VIEW: &str = "OPEN_CAPTCHA_VIEW";

const CAPTCHA_LOGIN_URL: &str = "https://www.roblox.com/captcha/app/login";
const CAPTCHA_SIGNUP_URL: &str = "https://www.roblox.com/captcha/app/signup";
const CAPTCHA_TITLE: &str = "Roblox verification";

const CAPTCHA_RETURN_QUERY: &str = "hybrid-return-token=1";
const MAX_CAPTCHA_PAYLOAD_BYTES: usize = 64 * 1024;
const MAX_CAPTCHA_CREDENTIAL_BYTES: usize = 4096;

static CAPTCHA_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const BROADCAST_EVENT_SYMBOL: &str =
    "Java_com_roblox_engine_jni_NativeGLInterface_nativeBroadcastEventWithNamespace";
const BROADCAST_EVENT_CLASS: &str = "com/roblox/engine/jni/NativeGLInterface";
static BROADCAST_EVENT_NATIVE: OnceLock<usize> = OnceLock::new();

fn escape_query_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for &byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn captcha_url(payload: &str) -> Result<String, String> {
    if payload.is_empty() || payload.len() > MAX_CAPTCHA_PAYLOAD_BYTES {
        return Err("the payload is empty or too large".into());
    }
    let value: serde_json::Value =
        serde_json::from_str(payload).map_err(|_| "the payload is not JSON".to_string())?;
    let object = value
        .as_object()
        .ok_or("the payload is not a JSON object")?;
    let captcha_type = object
        .get("captchaType")
        .and_then(|v| v.as_str())
        .ok_or("the payload has no captchaType")?;
    if captcha_type != "login" {
        return Ok(format!("{CAPTCHA_SIGNUP_URL}?{CAPTCHA_RETURN_QUERY}"));
    }
    let credential_type = match object.get("cvalueType").and_then(|v| v.as_str()) {
        Some("username") => "username",
        Some("email") => "email",
        Some("phone_number") => "phonenumber",
        Some(_) => return Err("the login check's credential type is not one Cordial knows".into()),
        None => return Err("the login check has no credential type".into()),
    };
    let credential = object
        .get("cvalue")
        .and_then(|v| v.as_str())
        .ok_or("the login check has no credential value")?;
    if credential.is_empty()
        || credential.len() > MAX_CAPTCHA_CREDENTIAL_BYTES
        || credential.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return Err("the login check's credential value is not usable".into());
    }
    Ok(format!(
        "{CAPTCHA_LOGIN_URL}?credentialsType={credential_type}&credentialsValue={}&{CAPTCHA_RETURN_QUERY}",
        escape_query_value(credential)
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppBridgeOutcome {
    Ignored,

    Presented,

    Refused(String),
}

pub fn dispatch_app_bridge(
    kind: &str,
    data: &str,
    present: impl FnOnce(OpenWindowRequest),
) -> AppBridgeOutcome {
    if kind != OPEN_CAPTCHA_VIEW {
        return AppBridgeOutcome::Ignored;
    }
    match captcha_url(data) {
        Ok(url) => {
            present(OpenWindowRequest {
                url,
                title: Some(CAPTCHA_TITLE.to_string()),
                hide_header: false,
                back_button_visible: false,
                show_domain_as_title: false,

                native_bridge: true,
            });
            AppBridgeOutcome::Presented
        }
        Err(reason) => AppBridgeOutcome::Refused(reason),
    }
}

extern "C" fn on_app_bridge(kind: *const c_char, data: *const c_char) {
    let (Some(kind), Some(data)) = (unsafe { crate::ffi_util::borrow_request(kind) }, unsafe {
        crate::ffi_util::borrow_request(data)
    }) else {
        println!("[webview] an app-bridge notification arrived with a null field");
        return;
    };
    let (Ok(kind), Ok(data)) = (kind.to_str(), data.to_str()) else {
        println!("[webview] an app-bridge notification was not valid UTF-8");
        return;
    };
    let outcome = dispatch_app_bridge(kind, data, |request| match PRESENTER.get() {
        Some(present) => {
            CAPTCHA_OPEN.store(true, Ordering::Release);
            println!("[webview] OPEN_CAPTCHA_VIEW: opening the security check");
            present(request);
        }
        None => println!(
            "[webview] OPEN_CAPTCHA_VIEW arrived, but no presenter is installed; the security \
             check cannot be shown"
        ),
    });
    if let AppBridgeOutcome::Refused(reason) = outcome {
        println!("[webview] OPEN_CAPTCHA_VIEW could not be opened: {reason}");
    }
}

pub fn install_app_bridge_sink() {
    cordial_linker_sys::game_activity::app_bridge_set_sink(Some(on_app_bridge));
}

pub fn dev_trigger_captcha(kind: &str) {
    if kind != "signup" {
        println!("[webview] CORDIAL_WEBVIEW_TEST_CAPTCHA={kind:?} is not a check this trigger sends (only `signup`)");
        return;
    }
    cordial_linker_sys::game_activity::app_bridge_test_fire(
        OPEN_CAPTCHA_VIEW,
        r#"{"captchaType":"signup"}"#,
    );
}

fn return_focus_to_engine() {
    let Some(native) = BROADCAST_EVENT_NATIVE.get() else {
        println!(
            "[webview] the security check closed, but {BROADCAST_EVENT_SYMBOL} was never \
             resolved; the engine will not be told focus is back"
        );
        return;
    };
    let f = *native as *mut c_void;

    match unsafe {
        cordial_linker_sys::game_activity::call_static_strings(
            f,
            BROADCAST_EVENT_CLASS,
            &["AppInput", "", "Focused"],
        )
    } {
        Ok(()) => {
            println!("[webview] the security check closed; the engine was told focus is back")
        }
        Err(e) => println!("[webview] telling the engine focus is back failed: {e}"),
    }
}

static KEYS: OnceLock<OpenWindowKeys> = OnceLock::new();

static CONNECTION: AtomicI64 = AtomicI64::new(0);
static IS_CONNECTED_NATIVE: OnceLock<usize> = OnceLock::new();

static CLOSE_BUS_ID: OnceLock<String> = OnceLock::new();
static PUBLISH_RAW_NATIVE: OnceLock<usize> = OnceLock::new();

static SIGNAL_JAVASCRIPT_CALLBACK_NATIVE: OnceLock<usize> = OnceLock::new();

pub fn trace_bridge() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CORDIAL_TRACE_BRIDGE").is_some())
}

extern "C" fn on_open_window(json: *const c_char) {
    let Some(request) = (unsafe { crate::ffi_util::borrow_request(json) }) else {
        println!("[webview] openWindow published with a null payload");
        return;
    };
    let bytes = request.to_bytes();
    let Ok(json) = std::str::from_utf8(bytes) else {
        println!(
            "[webview] openWindow message arrived: {} bytes, not valid UTF-8",
            bytes.len()
        );
        return;
    };
    let Some(keys) = KEYS.get() else {
        println!(
            "[webview] openWindow message arrived: {} bytes, but this build's key vocabulary was \
             never read (arm() must run first, and must find getUrlKey and friends)",
            bytes.len()
        );
        return;
    };
    match parse_open_window(json, keys) {
        Ok(request) => {
            CAPTCHA_OPEN.store(false, Ordering::Release);
            let mut request = request;
            let screen = cordial_linker_sys::game_activity::last_app_ready();
            request.native_bridge = screen_needs_native_bridge(screen.as_deref());
            let verdict = cordial_host::webview_policy::evaluate(&request.url);
            println!(
                "[webview] openWindow message arrived: {} bytes, host {} (scheme {}), path {}, \
                 privileged {}, hideHeader {}, backButtonVisible {}, showDomainAsTitle {}, \
                 engine screen {}, native bridge {}",
                bytes.len(),
                verdict.host,
                verdict.scheme,
                cordial_host::webview_policy::loggable_path(&request.url),
                verdict.privileged_bridge_allowed,
                request.hide_header,
                request.back_button_visible,
                request.show_domain_as_title,
                screen.as_deref().unwrap_or("(none yet)"),
                request.native_bridge,
            );
            match PRESENTER.get() {
                Some(present) => present(request),
                None => println!(
                    "[webview] no presenter installed; nothing will render this window. See \
                     `set_presenter`'s doc in this module for the one remaining call site."
                ),
            }
        }
        Err(reason) => {
            println!(
                "[webview] openWindow message arrived: {} bytes, but could not be parsed: {reason}",
                bytes.len()
            );
        }
    }
}

pub fn arm(mut symbol: impl FnMut(&str) -> Option<*mut c_void>) {
    match symbol(
        "Java_com_roblox_protocols_webview_WebViewProtocol_initializeAndroidWebViewProtocol",
    ) {
        Some(f) => match unsafe { cordial_linker_sys::game_activity::protocol_init(f, CLASS) } {
            Ok(()) => println!("  webview: initializeAndroidWebViewProtocol ok"),
            Err(e) => println!("  webview: initializeAndroidWebViewProtocol failed: {e}"),
        },
        None => {
            println!("  webview: initializeAndroidWebViewProtocol is not exported by this build")
        }
    }

    match symbol("Java_com_roblox_protocols_webview_WebViewProtocol_signalJavascriptCallback") {
        Some(f) => {
            let _ = SIGNAL_JAVASCRIPT_CALLBACK_NATIVE.set(f as usize);
            println!(
                "  webview: signalJavascriptCallback resolved; bridge messages can be forwarded"
            );
        }
        None => println!(
            "  webview: signalJavascriptCallback is not exported by this build; bridge messages \
             will not be forwarded to the engine"
        ),
    }

    match symbol(BROADCAST_EVENT_SYMBOL) {
        Some(f) => {
            let _ = BROADCAST_EVENT_NATIVE.set(f as usize);
        }
        None => println!(
            "  webview: {BROADCAST_EVENT_SYMBOL} is not exported by this build; a closed \
             security check will not hand focus back to the engine"
        ),
    }

    let vocabulary = read_vocabulary(&mut symbol);
    match OpenWindowKeys::from_vocabulary(&vocabulary) {
        Ok(keys) => {
            if KEYS.set(keys).is_err() {
                println!("  webview: arm() called twice; keeping the first build's key vocabulary");
            }
        }
        Err(missing) => println!(
            "  webview: this build is missing {} of openWindow's key getters ({}); a message will \
             arrive and cannot be parsed until they are",
            missing.len(),
            missing.join(", ")
        ),
    }
    let get = |label: &str| {
        vocabulary
            .entries
            .iter()
            .find(|(l, _)| *l == label)
            .map(|(_, v)| v.clone())
    };
    let (Some(protocol), Some(open_window_id)) = (get("protocol"), get("open-window")) else {
        println!(
            "  webview: cannot subscribe to openWindow without getProtocolName and \
             getOpenWindowId (see the vocabulary reported above)"
        );
        return;
    };

    let Some(get_message_id) =
        symbol("Java_com_roblox_universalapp_messagebus_MessageBus_getMessageId")
    else {
        println!("  webview: MessageBus.getMessageId is not exported; not subscribing");
        return;
    };

    let bus_id = match unsafe {
        cordial_linker_sys::game_activity::call_static_two_strings_ret_string(
            get_message_id,
            BUS,
            &protocol,
            &open_window_id,
        )
    } {
        Ok(id) => id,
        Err(e) => {
            println!("  webview: getMessageId({protocol:?}, {open_window_id:?}) failed: {e}");
            return;
        }
    };

    let Some(do_subscribe_raw) =
        symbol("Java_com_roblox_universalapp_messagebus_MessageBus_doSubscribeRaw")
    else {
        println!(
            "  webview: MessageBus.doSubscribeRaw is not exported; openWindow will do nothing"
        );
        return;
    };
    let Ok(id) = CString::new(bus_id.clone()) else {
        println!("  webview: the bus id getMessageId returned has a NUL in it: {bus_id:?}");
        return;
    };
    let mut err = vec![0u8; 512];

    let rc = unsafe {
        cordial_messagebus_subscribe(
            do_subscribe_raw,
            id.as_ptr(),
            Some(on_open_window),
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    if rc != 0 {
        println!("  webview: doSubscribeRaw failed: {}", take_err(err));
        return;
    }

    let ptr = unsafe { cordial_messagebus_connection_ptr(id.as_ptr()) };
    CONNECTION.store(ptr, Ordering::Relaxed);
    if let Some(f) = symbol("Java_com_roblox_universalapp_messagebus_Connection_isConnected") {
        let _ = IS_CONNECTED_NATIVE.set(f as usize);
    }
    match connected() {
        Some(true) => println!(
            "  webview: subscribed to {bus_id} ({protocol}.{open_window_id}); the bus says it \
             is live"
        ),
        Some(false) => println!(
            "  webview: subscribed to {bus_id}, but the bus says the connection is not live"
        ),
        None => println!(
            "  webview: subscribed to {bus_id}; nothing here can confirm it (no Connection came \
             back)"
        ),
    }

    match get("close-window") {
        Some(close_window_id) => {
            match unsafe {
                cordial_linker_sys::game_activity::call_static_two_strings_ret_string(
                    get_message_id,
                    BUS,
                    &protocol,
                    &close_window_id,
                )
            } {
                Ok(close_window_bus_id) => match CString::new(close_window_bus_id.clone()) {
                    Ok(id) => {
                        let mut err = vec![0u8; 512];

                        let rc = unsafe {
                            cordial_messagebus_subscribe(
                                do_subscribe_raw,
                                id.as_ptr(),
                                Some(on_close_window),
                                err.as_mut_ptr() as *mut c_char,
                                err.len(),
                            )
                        };
                        if rc == 0 {
                            println!(
                                "  webview: subscribed to {close_window_bus_id} \
                                 ({protocol}.{close_window_id}); a closeWindow message will now \
                                 close the open window"
                            );
                        } else {
                            println!(
                                "  webview: subscribing to {close_window_bus_id} failed: {}",
                                take_err(err)
                            );
                        }
                    }
                    Err(_) => println!(
                        "  webview: the close-window bus id getMessageId returned has a NUL in \
                         it: {close_window_bus_id:?}"
                    ),
                },
                Err(e) => println!(
                    "  webview: getMessageId({protocol:?}, {close_window_id:?}) failed: {e}"
                ),
            }
        }
        None => println!(
            "  webview: no getCloseWindowId in this build's vocabulary; a closeWindow message \
             cannot be subscribed to"
        ),
    }

    let Some(handle_close_id) = get("handle-window-close") else {
        println!(
            "  webview: no getHandleWindowCloseId in this build's vocabulary; a closed window \
             will not be reported to the engine"
        );
        return;
    };

    let close_bus_id = match unsafe {
        cordial_linker_sys::game_activity::call_static_two_strings_ret_string(
            get_message_id,
            BUS,
            &protocol,
            &handle_close_id,
        )
    } {
        Ok(id) => id,
        Err(e) => {
            println!("  webview: getMessageId({protocol:?}, {handle_close_id:?}) failed: {e}");
            return;
        }
    };
    let Some(publish_raw) = symbol("Java_com_roblox_universalapp_messagebus_MessageBus_publishRaw")
    else {
        println!(
            "  webview: MessageBus.publishRaw is not exported; a closed window will not be \
             reported to the engine"
        );
        return;
    };
    if CLOSE_BUS_ID.set(close_bus_id.clone()).is_err() {
        println!("  webview: arm() called twice; keeping the first build's close-report bus id");
    }
    let _ = PUBLISH_RAW_NATIVE.set(publish_raw as usize);
    println!(
        "  webview: armed to report a closed window on {close_bus_id} ({protocol}.{handle_close_id})"
    );
}

pub fn report_window_closed() {
    if CAPTCHA_OPEN.swap(false, Ordering::AcqRel) {
        return_focus_to_engine();
        return;
    }
    let (Some(bus_id), Some(publish_raw)) = (CLOSE_BUS_ID.get(), PUBLISH_RAW_NATIVE.get()) else {
        println!(
            "[webview] a window closed, but this build never armed a handle-window-close report \
             (see arm()'s log above); the engine will not be told"
        );
        return;
    };
    let f = *publish_raw as *mut c_void;

    match unsafe {
        cordial_linker_sys::game_activity::call_static_strings(f, BUS, &[bus_id.as_str(), "{}"])
    } {
        Ok(()) => println!("[webview] reported window closed on {bus_id}"),
        Err(e) => println!("[webview] reporting window closed on {bus_id} failed: {e}"),
    }
}

pub fn hybrid_launch_enabled() -> bool {
    std::env::var_os("CORDIAL_WEBVIEW_DISABLE_HYBRID_LAUNCH").is_none()
}

fn route_as_hybrid_launch(message: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(message) else {
        return false;
    };
    let Some(object) = value.as_object() else {
        return false;
    };

    if !matches!(
        object.get("requestType").and_then(|v| v.as_str()),
        Some("RequestGameJob" | "RequestPrivateGame" | "RequestGame")
    ) {
        return false;
    }
    let str_field = |k: &str| object.get(k).and_then(|v| v.as_str());
    let Some(place_id) = str_field("placeId") else {
        println!("[webview] hybrid launch payload has no string placeId; not publishing anything");
        return true;
    };
    match crate::deeplink::publish_hybrid_game_launch(&crate::deeplink::HybridLaunch {
        place_id,
        instance_id: str_field("instanceId"),
        join_attempt_id: str_field("joinAttemptId"),
        join_attempt_origin: str_field("joinAttemptOrigin"),
        browser_tracker_id: str_field("browserTrackerId"),
        access_code: str_field("accessCode"),
        link_code: str_field("linkCode"),
        reserved_server_access_code: str_field("reservedServerAccessCode"),
    }) {
        Ok(()) => {
            println!("[webview] hybrid launch: handed off to deeplink::publish_hybrid_game_launch");

            match CLOSE_HANDLER.get() {
                Some(close) => close(),
                None => println!(
                    "[webview] no close handler installed; the web window will stay open over \
                     the game that just started"
                ),
            }
        }
        Err(e) => println!("[webview] hybrid launch: could not publish: {e}"),
    }
    true
}

pub fn forward_bridge_message(message: &str) {
    if trace_bridge() {
        println!("[webview] bridge message (CORDIAL_TRACE_BRIDGE=1): {message}");
    }
    if hybrid_launch_enabled() && route_as_hybrid_launch(message) {
        return;
    }
    let Some(native) = SIGNAL_JAVASCRIPT_CALLBACK_NATIVE.get() else {
        println!(
            "[webview] a bridge message passed policy ({} bytes), but this build never resolved \
             signalJavascriptCallback (see arm()'s log above); the engine will not receive it",
            message.len()
        );
        return;
    };
    let f = *native as *mut c_void;

    match unsafe { cordial_linker_sys::game_activity::call_static_strings(f, CLASS, &[message]) } {
        Ok(()) => println!(
            "[webview] forwarded a bridge message to signalJavascriptCallback ({} bytes); \
             whether the engine acted on it is not established by this line",
            message.len()
        ),
        Err(e) => println!("[webview] forwarding a bridge message failed: {e}"),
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

#[cfg(feature = "webview")]
pub fn to_shell_request(
    request: &OpenWindowRequest,
    roblox_session_cookie: Option<String>,
) -> cordial_host::webview::WindowRequest {
    cordial_host::webview::WindowRequest {
        url: request.url.clone(),
        title: request.title.clone(),
        hide_header: request.hide_header,
        show_domain_as_title: request.show_domain_as_title,
        back_button_visible: request.back_button_visible,
        roblox_session_cookie,

        user_agent: window_user_agent(request.native_bridge, user_agent()),
    }
}

pub fn window_user_agent(native_bridge: bool, engine_ua: Option<String>) -> Option<String> {
    if !native_bridge {
        return engine_ua;
    }
    match engine_ua.as_deref().and_then(native_bridge_user_agent) {
        Some(ua) => {
            println!("[webview] this window runs with the app's native bridge (Android hybrid User-Agent)");
            Some(ua)
        }
        None => {
            println!(
                "[webview] this window needs the app's native bridge, but the engine's \
                 User-Agent has no version to build one from; it keeps the engine's own"
            );
            engine_ua
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn getter_symbols_are_spelled_the_way_the_engine_exports_them() {
        let mut asked = Vec::new();
        let _ = read_vocabulary(|name| {
            asked.push(name.to_string());
            None
        });
        assert_eq!(asked.len(), STRING_GETTERS.len());
        assert!(asked
            .contains(&"Java_com_roblox_protocols_webview_WebViewProtocol_getUrlKey".to_string()));
        assert!(asked.contains(
            &"Java_com_roblox_protocols_webview_WebViewProtocol_getOpenWindowId".to_string()
        ));
        assert!(asked
            .iter()
            .all(|n| n.starts_with("Java_com_roblox_protocols_webview_WebViewProtocol_")));
    }

    #[test]
    fn a_missing_getter_is_recorded_rather_than_silently_skipped() {
        let v = read_vocabulary(|_| None);
        assert!(v.entries.is_empty());
        assert_eq!(v.missing.len(), STRING_GETTERS.len());
    }

    #[test]
    fn bus_native_symbols_are_spelled_the_way_the_engine_exports_them() {
        let mut asked = Vec::new();
        let _ = find_bus_natives(|name| {
            asked.push(name.to_string());
            None
        });
        assert_eq!(asked.len(), 2);
        assert!(asked.contains(
            &"Java_com_roblox_universalapp_messagebus_MessageBus_getMessageId".to_string()
        ));
        assert!(asked.contains(
            &"Java_com_roblox_universalapp_messagebus_MessageBus_doSubscribeRaw".to_string()
        ));
    }

    #[test]
    fn missing_bus_natives_are_reported_as_missing() {
        let n = find_bus_natives(|_| None);
        assert!(!n.get_message_id);
        assert!(!n.do_subscribe_raw);
    }

    #[test]
    fn arm_does_nothing_when_the_vocabulary_is_not_exported() {
        arm(|_| None);
        assert!(
            connected().is_none(),
            "a bare arm() with nothing exported must not connect"
        );
    }

    fn stand_in_keys() -> OpenWindowKeys {
        OpenWindowKeys {
            url: "url".into(),
            title: "title".into(),
            hide_header: "hideHeader".into(),
            back_button_visible: "backButtonVisible".into(),
            show_domain_as_title: "showDomainAsTitle".into(),
        }
    }

    #[test]
    fn from_vocabulary_reads_every_key_by_its_label() {
        let v = Vocabulary {
            entries: vec![
                ("key:url", "u".into()),
                ("key:title", "t".into()),
                ("key:hide-header", "hh".into()),
                ("key:back-button-visible", "bbv".into()),
                ("key:show-domain-as-title", "sdat".into()),
            ],
            missing: Vec::new(),
        };
        let keys = OpenWindowKeys::from_vocabulary(&v).expect("all five present");
        assert_eq!(keys.url, "u");
        assert_eq!(keys.title, "t");
        assert_eq!(keys.hide_header, "hh");
        assert_eq!(keys.back_button_visible, "bbv");
        assert_eq!(keys.show_domain_as_title, "sdat");
    }

    #[test]
    fn from_vocabulary_names_every_missing_getter() {
        let v = Vocabulary {
            entries: vec![("key:url", "u".into())],
            missing: Vec::new(),
        };
        let missing = OpenWindowKeys::from_vocabulary(&v).unwrap_err();
        assert_eq!(missing.len(), 4);
        assert!(!missing.contains(&"key:url"));
        assert!(missing.contains(&"key:title"));
    }

    #[test]
    fn a_constructed_open_window_payload_parses() {
        let json = r#"{"url":"https://www.roblox.com/games/mock","hideHeader":false}"#;

        assert!(
            json.len() > 40 && json.len() < 200,
            "payload should be a small JSON object, was {} bytes",
            json.len()
        );
        let request =
            parse_open_window(json, &stand_in_keys()).expect("a well-formed payload parses");
        assert_eq!(request.url, "https://www.roblox.com/games/mock");
        assert!(!request.hide_header);
        assert!(
            !request.back_button_visible,
            "absent fields default to false"
        );
        assert!(request.title.is_none());
    }

    #[test]
    fn a_payload_with_no_url_is_refused() {
        let err = parse_open_window(r#"{"title":"Marketplace"}"#, &stand_in_keys()).unwrap_err();
        assert!(err.contains("url"), "{err}");
    }

    #[test]
    fn an_empty_url_is_refused_the_same_as_a_missing_one() {
        let err = parse_open_window(r#"{"url":""}"#, &stand_in_keys()).unwrap_err();
        assert!(err.contains("url"), "{err}");
    }

    #[test]
    fn malformed_json_is_refused_rather_than_panicking() {
        assert!(parse_open_window("not json", &stand_in_keys()).is_err());
        assert!(
            parse_open_window("[]", &stand_in_keys()).is_err(),
            "an array is not an object"
        );
    }

    #[test]
    fn a_valid_roblosecurity_pair_is_extracted() {
        let jar = ".ROBLOSECURITY=abc123-value; other=1";
        assert_eq!(extract_roblosecurity(jar).unwrap(), "abc123-value");
    }

    #[test]
    fn a_jar_with_no_roblosecurity_pair_is_refused() {
        assert!(extract_roblosecurity("other=1; another=2").is_err());
    }

    #[test]
    fn an_empty_roblosecurity_value_is_refused() {
        assert_eq!(
            extract_roblosecurity(".ROBLOSECURITY=; other=1").unwrap_err(),
            ".ROBLOSECURITY is present but empty"
        );
    }

    #[test]
    fn a_roblosecurity_value_with_an_unsafe_byte_is_refused() {
        assert!(extract_roblosecurity(".ROBLOSECURITY=abc\ndef").is_err());
        assert!(extract_roblosecurity(".ROBLOSECURITY=abc\"def").is_err());
    }

    #[test]
    fn an_oversized_roblosecurity_value_is_refused() {
        let huge = "a".repeat(MAX_ROBLOSECURITY_COOKIE_BYTES + 1);
        assert!(extract_roblosecurity(&format!(".ROBLOSECURITY={huge}")).is_err());
    }

    #[test]
    fn set_presenter_keeps_the_first_installation() {
        use std::sync::atomic::{AtomicUsize, Ordering as O};
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        set_presenter(|_req| {
            CALLS.fetch_add(1, O::SeqCst);
        });

        set_presenter(|_req| {
            CALLS.fetch_add(100, O::SeqCst);
        });
        if let Some(present) = PRESENTER.get() {
            present(OpenWindowRequest {
                url: "https://www.roblox.com/".into(),
                title: None,
                hide_header: false,
                back_button_visible: false,
                show_domain_as_title: false,
                native_bridge: false,
            });
        }
        assert_eq!(
            CALLS.load(O::SeqCst),
            1,
            "the second presenter must never run"
        );
    }

    #[test]
    fn set_close_handler_keeps_the_first_installation() {
        use std::sync::atomic::{AtomicUsize, Ordering as O};
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        set_close_handler(|| {
            CALLS.fetch_add(1, O::SeqCst);
        });
        set_close_handler(|| {
            CALLS.fetch_add(100, O::SeqCst);
        });
        on_close_window(std::ptr::null());
        assert_eq!(
            CALLS.load(O::SeqCst),
            1,
            "the second close handler must never run"
        );
    }

    #[test]
    fn a_login_check_carries_the_credential_escaped() {
        let url = captcha_url(
            r#"{"captchaType":"login","cvalueType":"email","cvalue":"a b+c@example.com"}"#,
        )
        .expect("a login payload");
        assert_eq!(
            url,
            "https://www.roblox.com/captcha/app/login?credentialsType=email\
             &credentialsValue=a%20b%2Bc%40example.com&hybrid-return-token=1"
        );
    }

    #[test]
    fn a_phone_number_is_named_phonenumber_in_the_address() {
        let url = captcha_url(
            r#"{"captchaType":"login","cvalueType":"phone_number","cvalue":"+15551234"}"#,
        )
        .unwrap();
        assert!(
            url.contains("credentialsType=phonenumber&credentialsValue=%2B15551234&"),
            "{url}"
        );
    }

    #[test]
    fn any_other_captcha_type_is_the_sign_up_check() {
        assert_eq!(
            captcha_url(r#"{"captchaType":"signup"}"#).unwrap(),
            "https://www.roblox.com/captcha/app/signup?hybrid-return-token=1"
        );
    }

    #[test]
    fn a_bad_payload_is_refused_without_echoing_the_credential() {
        for payload in [
            "",
            "not json",
            "[]",
            r#"{}"#,
            r#"{"captchaType":"login"}"#,
            r#"{"captchaType":"login","cvalueType":"fax","cvalue":"secret-name"}"#,
            r#"{"captchaType":"login","cvalueType":"username"}"#,
            r#"{"captchaType":"login","cvalueType":"username","cvalue":""}"#,
            r#"{"captchaType":"login","cvalueType":"username","cvalue":"se\ncret-name"}"#,
        ] {
            let err = captcha_url(payload).expect_err(payload);
            assert!(!err.contains("secret-name"), "{err}");
        }
        let long = format!(
            r#"{{"captchaType":"login","cvalueType":"username","cvalue":"{}"}}"#,
            "x".repeat(MAX_CAPTCHA_CREDENTIAL_BYTES + 1)
        );
        assert!(captcha_url(&long).is_err());
    }

    #[test]
    fn open_captcha_view_is_presented_as_a_window_and_nothing_else_is() {
        let mut seen = None;
        let outcome = dispatch_app_bridge(
            OPEN_CAPTCHA_VIEW,
            r#"{"captchaType":"login","cvalueType":"username","cvalue":"someone"}"#,
            |request| seen = Some(request),
        );
        assert_eq!(outcome, AppBridgeOutcome::Presented);
        let request = seen.expect("the presenter was called");
        assert!(request
            .url
            .starts_with("https://www.roblox.com/captcha/app/login?"));
        assert_eq!(request.title.as_deref(), Some("Roblox verification"));
        assert!(!request.hide_header);
        assert!(
            request.native_bridge,
            "the check reports its result through the app's bridge"
        );

        let mut called = false;
        for kind in ["APP_READY", "PURCHASE_ROBUX", ""] {
            assert_eq!(
                dispatch_app_bridge(kind, "{}", |_| called = true),
                AppBridgeOutcome::Ignored
            );
        }
        assert!(!called);
    }

    const DESKTOP_UA: &str = "Mozilla/5.0 (31440MB; 1720x1350; 160x160; 1720x1350; Cordial) \
        AppleWebKit/537.36 (KHTML, like Gecko)  ROBLOX Windows App 2.738.1397 Desktop Hybrid()  \
        Cordial RobloxApp/2.738.1397 (GlobalDist; Cordial)";

    #[test]
    fn only_the_challenge_screen_asks_for_the_native_bridge() {
        assert!(screen_needs_native_bridge(Some("ChallengeHybridWebView")));
        for other in [
            "Login",
            "Home",
            "Landing",
            "Startup",
            "",
            "challengehybridwebview",
        ] {
            assert!(!screen_needs_native_bridge(Some(other)), "{other:?}");
        }
        assert!(!screen_needs_native_bridge(None), "no screen reported yet");
    }

    #[test]
    fn the_native_bridge_user_agent_says_android_hybrid_and_keeps_the_cordial_channel() {
        let ua = native_bridge_user_agent(DESKTOP_UA).expect("the version is in the string");
        assert!(
            ua.contains("ROBLOX Android App 2.738.1397 Tablet Hybrid()"),
            "{ua}"
        );
        assert!(
            ua.ends_with("Cordial RobloxApp/2.738.1397 (GlobalDist; Cordial)"),
            "{ua}"
        );
        assert!(
            !ua.contains("Windows") && !ua.contains("GooglePlayStore"),
            "{ua}"
        );

        assert!(DESKTOP_UA.contains("Windows App"));
    }

    #[test]
    fn a_user_agent_that_is_already_android_hybrid_is_kept_as_it_is() {
        let already = "Mozilla/5.0 AppleWebKit/537.36 ROBLOX Android App 2.738.1397 Tablet \
            Hybrid()  GooglePlayStore RobloxApp/2.738.1397 (GlobalDist; GooglePlayStore)";
        assert_eq!(native_bridge_user_agent(already).as_deref(), Some(already));
    }

    #[test]
    fn no_version_means_no_native_user_agent_rather_than_an_invented_one() {
        for ua in [
            "",
            "Mozilla/5.0",
            "x RobloxApp/ (GlobalDist)",
            "x RobloxApp/2. y",
            "x RobloxApp/.2 y",
        ] {
            assert_eq!(native_bridge_user_agent(ua), None, "{ua:?}");
        }
    }

    #[test]
    fn a_window_gets_the_native_user_agent_only_when_it_asks() {
        let plain = window_user_agent(false, Some(DESKTOP_UA.into()));
        assert_eq!(plain.as_deref(), Some(DESKTOP_UA));
        let native = window_user_agent(true, Some(DESKTOP_UA.into())).expect("a string");
        assert!(
            native.contains("Android App") && native.contains("Hybrid()"),
            "{native}"
        );

        assert_eq!(
            window_user_agent(true, Some("no version".into())).as_deref(),
            Some("no version")
        );
        assert_eq!(window_user_agent(true, None), None);
        assert_eq!(window_user_agent(false, None), None);
    }

    #[test]
    fn a_parsed_open_window_never_asks_for_the_native_bridge() {
        let request =
            parse_open_window(r#"{"url":"https://www.roblox.com/x"}"#, &stand_in_keys()).unwrap();
        assert!(!request.native_bridge);
    }

    #[test]
    fn a_refused_open_captcha_view_never_reaches_the_presenter() {
        let mut called = false;
        let outcome = dispatch_app_bridge(OPEN_CAPTCHA_VIEW, "garbage", |_| called = true);
        assert!(
            matches!(outcome, AppBridgeOutcome::Refused(_)),
            "{outcome:?}"
        );
        assert!(!called);
    }

    #[test]
    fn the_synthetic_request_is_visibly_a_diagnostic() {
        let request = synthetic_open_window_request("https://www.roblox.com/home".to_string());
        assert_eq!(request.url, "https://www.roblox.com/home");
        assert_eq!(request.title.as_deref(), Some("CORDIAL_WEBVIEW_TEST"));
        assert!(
            !request.hide_header,
            "a hidden header would hide the fact this is synthetic"
        );
        assert!(request.back_button_visible);
        assert!(
            request.show_domain_as_title,
            "the title bar must show the real host, not a guess"
        );
    }
}
