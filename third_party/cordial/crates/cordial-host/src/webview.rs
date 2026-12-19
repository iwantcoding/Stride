use adw::prelude::*;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::glib;
use webkit6::prelude::*;

use crate::{webview_captcha, webview_policy};

const BRIDGE_EXECUTE_ROBLOX: &str = "executeRoblox";
const BRIDGE_ROBLOX_WK_HYBRID: &str = "RobloxWKHybrid";

const BRIDGE_PROBE: &str = "cordialBridgeProbe";

fn bridge_probe_enabled() -> bool {
    std::env::var_os("CORDIAL_WEBVIEW_BRIDGE_PROBE").is_some()
}

const HYBRID_LAUNCH_LOG: &str = "cordialHybridLaunchLog";

const HYBRID_LAUNCH_DISABLE_VAR: &str = "CORDIAL_WEBVIEW_DISABLE_HYBRID_LAUNCH";

fn hybrid_launch_enabled() -> bool {
    std::env::var_os(HYBRID_LAUNCH_DISABLE_VAR).is_none()
}

type BridgeSink = dyn Fn(&str) + Send + Sync;
static BRIDGE_SINK: std::sync::OnceLock<std::sync::Arc<BridgeSink>> = std::sync::OnceLock::new();

struct CurrentDialogCell(std::cell::RefCell<Option<adw::Dialog>>);

unsafe impl Send for CurrentDialogCell {}
unsafe impl Sync for CurrentDialogCell {}
static CURRENT_DIALOG: CurrentDialogCell = CurrentDialogCell(std::cell::RefCell::new(None));

pub fn close_current() -> bool {
    let dialog = CURRENT_DIALOG.0.borrow().clone();
    match dialog {
        Some(dialog) => {
            let accepted = dialog.close();
            if !accepted {
                eprintln!(
                    "[webview] close_current: the open dialog did not accept the close request"
                );
            }
            accepted
        }
        None => {
            eprintln!("[webview] close_current: no web window is currently open");
            false
        }
    }
}

#[derive(Clone, Copy)]
enum BridgeHandler {
    ExecuteRoblox,
    RobloxWkHybrid,
}

impl BridgeHandler {
    fn name(self) -> &'static str {
        match self {
            BridgeHandler::ExecuteRoblox => BRIDGE_EXECUTE_ROBLOX,
            BridgeHandler::RobloxWkHybrid => BRIDGE_ROBLOX_WK_HYBRID,
        }
    }
}

fn describe_value_shape(value: &webkit6::javascriptcore::Value) -> &'static str {
    if value.is_undefined() {
        "undefined"
    } else if value.is_null() {
        "null"
    } else if value.is_boolean() {
        "a boolean"
    } else if value.is_number() {
        "a number"
    } else if value.is_string() {
        "a string"
    } else if value.is_array() {
        "an array"
    } else if value.is_function() {
        "a function"
    } else if value.is_object() {
        "an object"
    } else {
        "an unrecognised JS value"
    }
}

fn forward_script_message(
    view: &webkit6::WebView,
    value: &webkit6::javascriptcore::Value,
    handler: BridgeHandler,
) {
    let command = match handler {
        BridgeHandler::ExecuteRoblox if value.is_object() => {
            value.to_json(0).map(|s| s.to_string())
        }
        BridgeHandler::RobloxWkHybrid if value.is_object() => value
            .object_get_property("command")
            .filter(|property| property.is_string())
            .and_then(|property| property.to_string_as_bytes())
            .and_then(|bytes| std::str::from_utf8(bytes.as_ref()).ok().map(str::to_owned)),
        _ => None,
    };

    let Some(command) = command.filter(|command| !command.is_empty()) else {
        eprintln!(
            "[webview] rejected a malformed {} bridge command (arrived as {})",
            handler.name(),
            describe_value_shape(value),
        );
        return;
    };

    let current_uri = view.uri().map(|u| u.to_string()).unwrap_or_default();
    let verdict = webview_policy::evaluate(&current_uri);
    if let Err(reason) = webview_policy::bridge_message_acceptable(&verdict, command.len()) {
        eprintln!(
            "[webview] rejected a bridge message (host {}): {reason}",
            verdict.host
        );
        return;
    }

    eprintln!(
        "[webview] bridge command {} ({} bytes, via {})",
        webview_policy::describe_command(&command)
            .as_deref()
            .unwrap_or("(not a hybrid command)"),
        command.len(),
        handler.name(),
    );
    match BRIDGE_SINK.get() {
        Some(sink) => sink(&command),
        None => eprintln!(
            "[webview] a bridge message passed policy (host {}, {} bytes), but no sink is \
             installed to forward it -- see set_bridge_sink's doc",
            verdict.host,
            command.len()
        ),
    }
    acknowledge_captcha_event(view, &command);
}

fn acknowledge_captcha_event(view: &webkit6::WebView, command: &str) {
    let Some(event) = webview_captcha::parse_captcha_event(command) else {
        return;
    };
    let name = event.kind.name();
    let Some(script) = webview_captcha::callback_script(&event.callback_id) else {
        eprintln!("[webview] {name} arrived with no callback id; there is nothing to answer");
        return;
    };
    let kind = event.kind;
    view.evaluate_javascript(
        &script,
        None,
        None,
        gtk4::gio::Cancellable::NONE,
        move |result| {
            let answered = matches!(&result, Ok(value) if value.is_boolean() && value.to_boolean());
            match &result {
                Ok(_) => eprintln!("[webview] {name} answered: {answered}"),
                Err(e) => eprintln!("[webview] {name} could not be answered: {e}"),
            }
            if answered && kind == webview_captcha::CaptchaEventKind::Success {
                close_current();
            }
        },
    );
}

pub fn set_bridge_sink(f: impl Fn(&str) + Send + Sync + 'static) {
    if BRIDGE_SINK.set(std::sync::Arc::new(f)).is_err() {
        eprintln!("[webview] set_bridge_sink called twice; keeping the first sink installed");
    }
}

#[derive(Debug, Clone, Default)]
pub struct WindowRequest {
    pub url: String,
    pub title: Option<String>,
    pub hide_header: bool,
    pub show_domain_as_title: bool,
    pub back_button_visible: bool,

    pub roblox_session_cookie: Option<String>,

    pub user_agent: Option<String>,
}

pub fn open(
    parent: &(impl IsA<gtk4::Widget> + Clone),
    request: &WindowRequest,
) -> Option<adw::Dialog> {
    let policy = webview_policy::evaluate(&request.url);
    if !policy.allowed {
        eprintln!(
            "[webview] refused to open {} (scheme {}, host {})",
            if request.url.len() > 120 {
                "a very long address"
            } else {
                &request.url
            },
            policy.scheme,
            policy.host,
        );
        return None;
    }

    let network_session = webkit6::NetworkSession::new_ephemeral();
    if let Some(cookie_value) = &request.roblox_session_cookie {
        if let Some(cookie_manager) = network_session.cookie_manager() {
            let mut cookie =
                webkit6::soup::Cookie::new(".ROBLOSECURITY", cookie_value, ".roblox.com", "/", -1);
            cookie.set_secure(true);
            cookie.set_http_only(true);

            cookie_manager.add_cookie(&cookie, gtk4::gio::Cancellable::NONE, |result| {
                if let Err(e) = result {
                    eprintln!("[webview] could not seed the session cookie: {e}");
                }
            });
        }
    }

    let user_content = webkit6::UserContentManager::new();
    register_bridge(&user_content);

    let settings = webkit6::Settings::new();
    if let Some(ua) = &request.user_agent {
        settings.set_user_agent(Some(ua));
    }
    if console_log_enabled() {
        settings.set_enable_write_console_messages_to_stdout(true);
    }

    let view = webkit6::WebView::builder()
        .network_session(&network_session)
        .user_content_manager(&user_content)
        .settings(&settings)
        .hexpand(true)
        .vexpand(true)
        .build();

    wire_bridge_messages(&user_content, &view);

    install_navigation_policy(&view);
    install_nav_probe(&view);

    install_popup_handling(
        &view,
        Clone::clone(parent).upcast(),
        request.user_agent.clone(),
    );

    view.connect_load_changed(|v, event| {
        if event != webkit6::LoadEvent::Finished {
            return;
        }
        let view = v.clone();
        glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
            const ASK: &str = "(window.Roblox && Roblox.Hybrid && Roblox.Hybrid.Bridge) \
                ? String(Roblox.Hybrid.Bridge.isNative) : 'no Roblox.Hybrid.Bridge on this page'";
            view.evaluate_javascript(ASK, None, None, gtk4::gio::Cancellable::NONE, |r| match r {
                Ok(value) => eprintln!(
                    "[webview] the page's hybrid bridge is native: {}",
                    value.to_str()
                ),
                Err(e) => {
                    eprintln!("[webview] could not ask the page whether its bridge is native: {e}")
                }
            });
        });
    });

    view.connect_load_changed(|v, event| {
        if event != webkit6::LoadEvent::Finished {
            return;
        }
        static PROBED: std::sync::Once = std::sync::Once::new();
        PROBED.call_once(|| {




            const PROBE: &str = "[typeof PublicKeyCredential, typeof navigator.credentials, \
                String(window.isSecureContext)].join(' ')";






            const WORLD: &str = "cordial-capability-probe";
            v.evaluate_javascript(PROBE, Some(WORLD), None, gtk4::gio::Cancellable::NONE, |r| {
                match r {
                    Ok(value) => {
                        let answer = value.to_str();
                        if answer.starts_with("undefined") {
                            eprintln!(
                                "[webview] this WebKitGTK build has no WebAuthn \
                                 (PublicKeyCredential/navigator.credentials/isSecureContext = \
                                 {answer}) -- a passkey sign-in cannot complete in this window; \
                                 see docs/analysis/webview-surface.md section 9"
                            );
                        } else {
                            eprintln!("[webview] WebAuthn is present in this build ({answer})");
                        }
                    }
                    Err(e) => eprintln!("[webview] could not ask the page about WebAuthn: {e}"),
                }
            });































            if let Some(mode) = std::env::var_os("CORDIAL_WEBVIEW_BRIDGE_TEST") {
                const SELF_TEST: &str = r#"(() => {
  const bridge = window.__globalRobloxAndroidBridge__;
  if (!bridge || typeof bridge.executeRoblox !== "function") { return "no bridge on this page"; }
  bridge.executeRoblox(JSON.stringify({ cordial: "bridge-self-test" }));
  return "called";
})()"#;
                const HYBRID_TEST: &str = r#"(() => {
  const nav = window.Roblox && Roblox.Hybrid && Roblox.Hybrid.Navigation;
  if (!nav || typeof nav.navigateToFeature !== "function") { return "no Roblox.Hybrid.Navigation on this page"; }
  nav.navigateToFeature({ feature: "CaptchaShown" }, () => {});
  return "called the page's own navigateToFeature";
})()"#;
                let hybrid = mode == "hybrid";
                let view = v.clone();
                let run = move || {
                    view.evaluate_javascript(
                        if hybrid { HYBRID_TEST } else { SELF_TEST },
                        None,
                        None,
                        gtk4::gio::Cancellable::NONE,
                        |r| match r {
                            Ok(value) => eprintln!(
                                "[webview] bridge self-test: {} (a `forwarded a bridge message` \
                                 line below is the round trip; its absence is the finding)",
                                value.to_str()
                            ),
                            Err(e) => eprintln!("[webview] bridge self-test could not run: {e}"),
                        },
                    );
                };
                if hybrid {
                    glib::timeout_add_local_once(std::time::Duration::from_secs(3), run);
                } else {
                    run();
                }
            }









































            if std::env::var_os("CORDIAL_WEBVIEW_CLICK_PROBE").is_some() {
                const CLICK_PROBE: &str = r#"(() => {
  const candidates = Array.from(document.querySelectorAll("*")).filter((el) => {
    return el.children.length === 0 && (el.textContent || "").trim() === "Join";
  });
  for (const el of candidates) {
    let node = el, onCard = false;
    for (let i = 0; i < 6 && node; i++, node = node.parentElement) {
      if (/of\s+\d+\s+people max/i.test(node.textContent || "")) { onCard = true; break; }
    }
    if (onCard) {
      el.click();
      return "clicked a server-row Join element";
    }
  }
  return `no server-row Join element found yet (${candidates.length} bare "Join" text node(s) on the page)`;
})()"#;






                fn tick(v: webkit6::WebView, attempts_left: u32) {
                    v.evaluate_javascript(CLICK_PROBE, None, None, gtk4::gio::Cancellable::NONE, {
                        let v = v.clone();
                        move |r| {
                            let found = matches!(&r, Ok(value) if value.to_str().starts_with("clicked"));
                            match &r {
                                Ok(value) => eprintln!(
                                    "[webview] click probe (CORDIAL_WEBVIEW_CLICK_PROBE=1): {}",
                                    value.to_str()
                                ),
                                Err(e) => eprintln!("[webview] click probe could not run: {e}"),
                            }
                            if found || r.is_err() {
                                return;
                            }
                            if attempts_left == 0 {
                                eprintln!(
                                    "[webview] click probe: giving up after 5 attempts over ~7.5s"
                                );
                                return;
                            }
                            glib::timeout_add_local_once(
                                std::time::Duration::from_millis(1500),
                                move || tick(v, attempts_left - 1),
                            );
                        }
                    });
                }
                tick(v.clone(), 4);
            }
        });
    });

    let header = adw::HeaderBar::new();

    let title = if request.show_domain_as_title {
        policy.host.clone()
    } else {
        request.title.clone().unwrap_or_else(|| policy.host.clone())
    };
    header.set_title_widget(Some(&adw::WindowTitle::new(&title, "")));
    header.set_visible(!request.hide_header);
    header.set_show_start_title_buttons(request.back_button_visible);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&view));

    let dialog = adw::Dialog::new();
    dialog.set_child(Some(&toolbar));
    dialog.set_content_width(900);
    dialog.set_content_height(700);
    dialog.set_title(&title);

    view.load_uri(&request.url);
    dialog.present(Some(parent));

    *CURRENT_DIALOG.0.borrow_mut() = Some(dialog.clone());
    let tracked = dialog.clone();
    dialog.connect_closed(move |_| {
        let mut slot = CURRENT_DIALOG.0.borrow_mut();
        if slot.as_ref() == Some(&tracked) {
            *slot = None;
        }
    });

    Some(dialog)
}

fn bridge_shim() -> String {
    let hybrid_launch_prelude = if hybrid_launch_enabled() {
        format!(
            r#"
  const __cordialHybridLog = (text) => {{
    try {{
      const h = window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.{log};
      if (h) h.postMessage(text);
    }} catch (_) {{ /* the fix must never be the reason the page breaks */ }}
  }};
  let __cordialHybridArmed = false;
  const __cordialTryIntercept = (hybrid) => {{
    try {{
      if (!hybrid || typeof hybrid !== "object") {{ return false; }}
      const game = hybrid.Game;
      if (!game || typeof game.launchGame !== "function") {{ return false; }}
      if (game.launchGame.__cordialIntercepted) {{ __cordialHybridArmed = true; return true; }}
      const original = game.launchGame;
      // Runs the page's own `launchGame` exactly as before -- its callback,
      // its analytics, its own promise resolution -- and additionally posts
      // the identical JSON payload through `executeRoblox`, the bridge this
      // file already owns end-to-end. This is Cordial implementing the layer
      // the page is already calling, not a patch to the page's own code: the
      // original function is never removed, only wrapped.
      const intercepted = function(payload, callback) {{
        try {{
          const bridge = window.__globalRobloxAndroidBridge__;
          // **Measured, not assumed:** round 6's own capture logged this
          // argument as a JSON-quoted string, which looked like proof it
          // always arrives pre-stringified -- but that capture went through
          // the diagnostic probe's own `__cordialDescribeArg`, which calls
          // `JSON.stringify` on anything that is not *already* a string, so
          // an object argument and a string argument were indistinguishable
          // in that log. A live call here, checked with a direct `typeof`,
          // arrived as a plain object, not a string. `executeRoblox` needs a
          // string (its own implementation calls `JSON.parse` on it), so
          // both shapes are handled rather than assuming either.
          let json = null;
          if (typeof payload === "string") {{
            json = payload;
          }} else if (payload && typeof payload === "object") {{
            try {{ json = JSON.stringify(payload); }} catch (_) {{ json = null; }}
          }}
          if (bridge && typeof bridge.executeRoblox === "function" && json !== null) {{
            bridge.executeRoblox(json);
          }} else {{
            __cordialHybridLog(
              "launchGame called but the bridge was not callable (bridge=" + typeof bridge +
              ", executeRoblox=" + (bridge && typeof bridge.executeRoblox) +
              ", payload=" + typeof payload + ")"
            );
          }}
        }} catch (e) {{
          // Logged, not swallowed silently -- AGENTS.md's rule against a stub
          // that lies applies here exactly: a call that looks like it
          // reached the bridge but actually threw must not read the same as
          // one that succeeded.
          __cordialHybridLog("launchGame's own bridge post threw: " + String(e && e.message));
        }}
        return original.apply(this, arguments);
      }};
      intercepted.__cordialIntercepted = true;
      game.launchGame = intercepted;
      __cordialHybridArmed = true;
      __cordialHybridLog("intercepted Roblox.Hybrid.Game.launchGame");
      return true;
    }} catch (e) {{
      __cordialHybridLog("could not intercept Roblox.Hybrid.Game.launchGame: " + String(e && e.message));
      return false;
    }}
  }};
  // `Hybrid` on the `Roblox` object gets the identical present-or-watch
  // treatment `Roblox` itself gets below, one level in: the website assigns
  // `Roblox` as one object literal with `Hybrid` already inside it in every
  // run measured so far, so the immediate check almost always succeeds --
  // but "almost always" is exactly the case this defends against, not the
  // common one.
  //
  // **Every backing store below is a closure-captured variable, never
  // `this.<something>`.** Measured directly on 2026-09-18: a first version
  // stored the watched value on `this` inside the getter (`this.
  // __cordialRobloxValue`), and `bundleVerifier.js` -- the same script round
  // 5 already found sensitive to exactly this kind of accessor -- calls the
  // installed getter with a receiver that is not `window`, or with none at
  // all, throwing `TypeError: undefined is not an object (evaluating
  // 'this.__cordialRobloxValue')` from inside the getter every time it did.
  // The diagnostic probe's own equivalent code never had this bug because it
  // takes a different shape on write (it replaces the accessor with a plain
  // data property immediately, so there is no getter left for anything to
  // call oddly); this needs the accessor to persist so a *later* read still
  // reports through it, so the fix is to stop depending on `this` at all.
  const __cordialArmHybrid = (roblox) => {{
    if (!roblox || typeof roblox !== "object") {{ return; }}
    if (__cordialTryIntercept(roblox.Hybrid)) {{ return; }}
    try {{
      const hdesc = Object.getOwnPropertyDescriptor(roblox, "Hybrid");
      if (!hdesc || hdesc.configurable) {{
        let hybridValue = hdesc ? hdesc.value : undefined;
        Object.defineProperty(roblox, "Hybrid", {{
          configurable: true,
          get() {{ return hybridValue; }},
          set(v) {{ hybridValue = v; __cordialTryIntercept(v); }},
        }});
      }}
    }} catch (e) {{
      __cordialHybridLog("could not watch Roblox.Hybrid for later assignment: " + String(e && e.message));
    }}
  }};
  try {{
    const rdesc = Object.getOwnPropertyDescriptor(window, "Roblox");
    if (rdesc && "value" in rdesc && rdesc.value) {{
      __cordialArmHybrid(rdesc.value);
    }} else if (!rdesc) {{
      let robloxValue;
      Object.defineProperty(window, "Roblox", {{
        configurable: true,
        get() {{ return robloxValue; }},
        set(v) {{ robloxValue = v; __cordialArmHybrid(v); }},
      }});
    }} else {{
      __cordialHybridLog("window.Roblox already has its own accessor; not watching it");
    }}
  }} catch (e) {{
    __cordialHybridLog("could not watch window.Roblox: " + String(e && e.message));
  }}
  setTimeout(() => {{
    if (!__cordialHybridArmed) {{
      __cordialHybridLog("Roblox.Hybrid.Game.launchGame never appeared within 5s; not installed");
    }}
  }}, 5000);
"#,
            log = HYBRID_LAUNCH_LOG,
        )
    } else {
        String::new()
    };

    let probe_prelude = if bridge_probe_enabled() {
        format!(
            r#"
  const __cordialProbePost = (kind, detail) => {{
    try {{
      const h = window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.{probe};
      if (h) h.postMessage(JSON.stringify({{kind, detail}}));
    }} catch (_) {{ /* the probe must never be the thing that breaks the page */ }}
  }};
  window.addEventListener("error", (e) => {{
    __cordialProbePost("window.onerror", {{
      message: String(e.message), filename: String(e.filename),
      lineno: e.lineno, colno: e.colno,
      stack: (e.error && e.error.stack) ? String(e.error.stack) : null,
    }});
  }});
  window.addEventListener("unhandledrejection", (e) => {{
    __cordialProbePost("unhandledrejection", {{
      reason: (e.reason && e.reason.stack) ? String(e.reason.stack) : String(e.reason),
    }});
  }});
  // `window.webkit.messageHandlers` is WebKit's own readonly IDL attribute,
  // not a plain data property -- reassigning it while "use strict" is active
  // (the whole shim runs strict, from the IIFE's own top line) throws a
  // TypeError, uncaught, right here, before a single line below this block
  // ever runs. Measured directly on 2026-09-18: with no try/catch, the very
  // first probe message on every popup was a same-origin-scrubbed
  // `{{"message":"Script error.","filename":"","lineno":0,"colno":0}}` --
  // the signature WebKit gives an exception thrown inside a UserScript's own
  // isolated world -- and the shim's remaining lines, including the bridge
  // install below, never executed at all. A follow-up Join click on that same
  // popup then produced `free(): corrupted unsorted chunks` in Cordial's own
  // log and the client stopped answering its devctl socket. Whether that
  // second failure is this throw or WebKitGTK's own handling of a Proxy over
  // a native host object is not established -- but an uncaught throw here is
  // reason enough on its own to guard it, since it was silently disabling the
  // bridge this switch exists to diagnose. `write` on the descriptor is
  // checked first so the common case (a build where this rejects) never
  // pays for a throw/catch at all.
  if (window.webkit && window.webkit.messageHandlers) {{
    const desc = Object.getOwnPropertyDescriptor(window.webkit, "messageHandlers");
    const replaceable = !desc || desc.writable || typeof desc.set === "function";
    if (replaceable) {{
      try {{
        window.webkit.messageHandlers = new Proxy(window.webkit.messageHandlers, {{
          get(target, prop, receiver) {{
            const value = Reflect.get(target, prop, receiver);
            if (prop !== "{probe}") {{
              __cordialProbePost("messageHandlers.get", {{ prop: String(prop), present: value !== undefined }});
            }}
            return value;
          }},
          has(target, prop) {{
            __cordialProbePost("messageHandlers.has", {{ prop: String(prop) }});
            return Reflect.has(target, prop);
          }},
        }});
      }} catch (e) {{
        __cordialProbePost("messageHandlers.wrap-failed", {{ message: String(e && e.message) }});
      }}
    }} else {{
      __cordialProbePost("messageHandlers.wrap-skipped", {{ reason: "not configurable/writable on this build" }});
    }}
  }}
  // Widened for issue #40 after `executeRoblox`/`RobloxWKHybrid` and
  // `__globalRobloxAndroidBridge__` all came back silent on a real Join
  // click: the analytics beacon Join fires
  // (`evt=playGameClicked`/`gamePlayIntent`, then
  // `privateServerJoin_Success`) proves the page believes it handed the join
  // off *successfully*, which rules out a dropped call and points at a
  // contract this file had never named at the time. That contract is now
  // known and implemented directly by [`hybrid_launch_enabled`]
  // (`Roblox.Hybrid.Game.launchGame`) -- found by watching `window.Roblox`
  // itself here, one level deep, until the page's own call to it was
  // visible. That `Roblox`/`Hybrid`/`Game`-specific wrapping is gone from
  // this probe now that the contract it found is shipped as the fix: keeping
  // two independent watchers on one page object, with the silent-conflict
  // wart the two used to have (see [`bridge_shim`]'s own doc), would be a
  // trap for the next person to read this file rather than a diagnostic
  // worth keeping. What is still here is the generic candidate-name sweep
  // below, which answers a different, still-open question -- whether the
  // page ever reaches for some *other* native-sounding global this file has
  // not yet named.
  //
  // Every name below is watched two ways: a name currently absent gets a
  // logging accessor installed in its place (a read is reported instead of
  // silently coming back `undefined`, which is the whole point -- a page
  // probing for a name Cordial never registered would otherwise look
  // identical to one not probing at all); a name already present gets
  // wrapped in a `Proxy` the same guarded way `messageHandlers` is above,
  // so reads of *its* properties are visible too.
  {{
    const CANDIDATES = [
      "RobloxWKHybrid", "AndroidBridge", "JSBridge", "ReactNativeWebView",
      "AndroidInterface", "NativeInterface", "WebViewJavascriptBridge",
      "Bridge", "external",
    ];
    // **The getter below must carry a setter, and this is not optional.**
    // Measured directly on 2026-09-18: a first version installed a bare
    // `get()` with no `set()` on every currently-absent name, including
    // `window.Roblox` below. `window.Roblox` is not a native candidate at
    // all -- it is the page's *own* namespace object, initialised by its own
    // bootstrap with something in the shape of `Roblox = Roblox || {{}}`. A
    // getter with no setter makes that assignment a silent no-op in
    // non-strict code (the property has no `[[Set]]`, so nothing is stored,
    // and the getter goes on returning `undefined` forever after). Every
    // later reference the page's own bootstrap makes to `Roblox.<anything>`
    // then throws `TypeError: undefined is not an object`, and the page dies
    // rendering a blank popup -- which round 4 first read as "the site
    // serves a broken bundle under an Android UA" before noticing the same
    // crash also now hit the default Windows identity, which round 3 had
    // exercised repeatedly with no such failure. The break was never the
    // page or the UA; it was this probe's own missing setter, installed one
    // round earlier. Every name below gets a real setter now: it replaces
    // the accessor with a plain, writable, configurable data property
    // holding whatever the page assigned, so a legitimate write behaves
    // exactly as it would with no probe installed at all, and is logged
    // rather than silently allowed to look identical to one that was not.
    for (const name of CANDIDATES) {{
      try {{
        const desc = Object.getOwnPropertyDescriptor(window, name);
        if (!desc) {{
          Object.defineProperty(window, name, {{
            configurable: true,
            get() {{
              __cordialProbePost("global.read", {{ name, present: false }});
              return undefined;
            }},
            set(v) {{
              __cordialProbePost("global.write", {{ name, type: typeof v }});
              Object.defineProperty(window, name, {{
                value: v, writable: true, configurable: true, enumerable: true,
              }});
            }},
          }});
        }} else {{
          __cordialProbePost("global.present", {{ name, type: typeof desc.value }});
        }}
      }} catch (e) {{
        __cordialProbePost("global.probe-failed", {{ name, message: String(e && e.message) }});
      }}
    }}
    // Free, per the switch's own doc: settles whether a user-agent gate
    // could be why Join never reaches for any of the above, without needing
    // to catch a read of it in the act.
    __cordialProbePost("navigator.userAgent", {{ value: String(navigator.userAgent) }});
  }}
"#,
            probe = BRIDGE_PROBE,
        )
    } else {
        String::new()
    };
    let bridge_object = if bridge_probe_enabled() {
        format!(
            r#"const bridgeImpl = {{}};
  Object.defineProperty(bridgeImpl, "{a}", {{
    value: (query) => handler.postMessage(JSON.parse(query)),
    enumerable: true, writable: false, configurable: false
  }});
  const bridge = new Proxy(bridgeImpl, {{
    get(target, prop, receiver) {{
      const value = Reflect.get(target, prop, receiver);
      __cordialProbePost("globalRobloxAndroidBridge.get", {{ prop: String(prop), present: value !== undefined }});
      return value;
    }},
    has(target, prop) {{
      __cordialProbePost("globalRobloxAndroidBridge.has", {{ prop: String(prop) }});
      return Reflect.has(target, prop);
    }},
  }});"#,
            a = BRIDGE_EXECUTE_ROBLOX,
        )
    } else {
        format!(
            r#"const bridge = {{}};
  Object.defineProperty(bridge, "{a}", {{
    value: (query) => handler.postMessage(JSON.parse(query)),
    enumerable: true, writable: false, configurable: false
  }});"#,
            a = BRIDGE_EXECUTE_ROBLOX,
        )
    };
    format!(
        r#"(() => {{
  "use strict";
{hybrid_launch_prelude}
{probe_prelude}
  const handlers = window.webkit && window.webkit.messageHandlers;
  const handler = handlers && handlers.{a};
  if (!handler) {{ return; }}
  {bridge_object}
  try {{
    Object.defineProperty(window, "__globalRobloxAndroidBridge__", {{
      value: bridge, enumerable: true, writable: false, configurable: false
    }});
  }} catch (_) {{ /* a page may not replace the native bridge */ }}
}})();"#,
        a = BRIDGE_EXECUTE_ROBLOX,
    )
}

fn console_log_enabled() -> bool {
    std::env::var_os("CORDIAL_WEBVIEW_CONSOLE_LOG").is_some()
}

fn register_bridge(user_content: &webkit6::UserContentManager) {
    for handler in [BRIDGE_EXECUTE_ROBLOX, BRIDGE_ROBLOX_WK_HYBRID] {
        if !user_content.register_script_message_handler(handler, None) {
            eprintln!("[webview] could not register the {handler} bridge handler");
        }
    }

    if bridge_probe_enabled() && !user_content.register_script_message_handler(BRIDGE_PROBE, None) {
        eprintln!("[webview] could not register the {BRIDGE_PROBE} diagnostic handler");
    }

    if hybrid_launch_enabled()
        && !user_content.register_script_message_handler(HYBRID_LAUNCH_LOG, None)
    {
        eprintln!("[webview] could not register the {HYBRID_LAUNCH_LOG} handler");
    }

    let frames = if std::env::var_os("CORDIAL_WEBVIEW_BRIDGE_ALL_FRAMES").is_some() {
        eprintln!(
            "[webview] CORDIAL_WEBVIEW_BRIDGE_ALL_FRAMES=1: injecting the bridge shim into every \
             frame, diagnostic-only -- see register_bridge's doc before treating this as a fix"
        );
        webkit6::UserContentInjectedFrames::AllFrames
    } else {
        webkit6::UserContentInjectedFrames::TopFrame
    };
    user_content.add_script(&webkit6::UserScript::new(
        &bridge_shim(),
        frames,
        webkit6::UserScriptInjectionTime::Start,
        &[],
        &[],
    ));
}

fn wire_bridge_messages(user_content: &webkit6::UserContentManager, view: &webkit6::WebView) {
    {
        let bridge_view = view.clone();
        user_content.connect_script_message_received(
            Some(BRIDGE_EXECUTE_ROBLOX),
            move |_manager, value| {
                forward_script_message(&bridge_view, value, BridgeHandler::ExecuteRoblox);
            },
        );
    }
    {
        let bridge_view = view.clone();
        user_content.connect_script_message_received(
            Some(BRIDGE_ROBLOX_WK_HYBRID),
            move |_manager, value| {
                forward_script_message(&bridge_view, value, BridgeHandler::RobloxWkHybrid);
            },
        );
    }

    if bridge_probe_enabled() {
        user_content.connect_script_message_received(Some(BRIDGE_PROBE), move |_manager, value| {
            let text = value
                .is_string()
                .then(|| value.to_string_as_bytes())
                .flatten()
                .and_then(|bytes| std::str::from_utf8(bytes.as_ref()).ok().map(str::to_owned));
            match text {
                Some(text) => {
                    println!("[webview] bridge probe (CORDIAL_WEBVIEW_BRIDGE_PROBE=1): {text}")
                }
                None => eprintln!("[webview] bridge probe message arrived in an unexpected shape"),
            }
        });
    }

    if hybrid_launch_enabled() {
        user_content.connect_script_message_received(
            Some(HYBRID_LAUNCH_LOG),
            move |_manager, value| {
                let text = value
                    .is_string()
                    .then(|| value.to_string_as_bytes())
                    .flatten()
                    .and_then(|bytes| std::str::from_utf8(bytes.as_ref()).ok().map(str::to_owned));
                match text {
                    Some(text) => println!("[webview] hybrid launch: {text}"),
                    None => eprintln!(
                        "[webview] hybrid launch status message arrived in an unexpected shape"
                    ),
                }
            },
        );
    }
}

fn install_navigation_policy(view: &webkit6::WebView) {
    view.connect_decide_policy(|_, decision, kind| {
        if nav_probe_enabled() && kind == webkit6::PolicyDecisionType::Response {
            if let Some(resp) = decision.downcast_ref::<webkit6::ResponsePolicyDecision>() {
                let uri = resp
                    .response()
                    .and_then(|r| r.uri())
                    .map(|u| u.to_string())
                    .unwrap_or_default();
                let status = resp.response().map(|r| r.status_code());
                println!(
                    "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): decide-policy Response \
                     uri={uri} status={status:?}"
                );
            }
            return false;
        }
        if kind != webkit6::PolicyDecisionType::NavigationAction
            && kind != webkit6::PolicyDecisionType::NewWindowAction
        {
            return false;
        }
        let Some(nav) = decision.downcast_ref::<webkit6::NavigationPolicyDecision>() else {
            return false;
        };
        let uri = nav
            .navigation_action()
            .and_then(|a| a.request())
            .and_then(|r| r.uri())
            .map(|u| u.to_string())
            .unwrap_or_default();
        let verdict = webview_policy::evaluate(&uri);
        if verdict.allowed {
            if nav_probe_enabled() {
                println!(
                    "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): decide-policy {kind:?} \
                     ALLOWED uri={uri}"
                );
            }
            decision.use_();
        } else {
            let what = if kind == webkit6::PolicyDecisionType::NewWindowAction {
                "opening a new window"
            } else {
                "navigation"
            };

            eprintln!(
                "[webview] blocked {what} to scheme {} host {} path {}",
                verdict.scheme,
                verdict.host,
                webview_policy::loggable_path(&uri)
            );
            decision.ignore();
        }
        true
    });
}

fn nav_probe_enabled() -> bool {
    std::env::var_os("CORDIAL_WEBVIEW_NAV_PROBE").is_some()
}

fn install_nav_probe(view: &webkit6::WebView) {
    if !nav_probe_enabled() {
        return;
    }

    match (view.web_context(), webkit6::WebContext::default()) {
        (Some(a), Some(b)) => {
            use glib::translate::ToGlibPtr;
            let same = ToGlibPtr::<*mut webkit6::ffi::WebKitWebContext>::to_glib_none(&a).0
                == ToGlibPtr::<*mut webkit6::ffi::WebKitWebContext>::to_glib_none(&b).0;
            println!(
                "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): this view's WebContext is \
                 {} the default one the scheme handlers are registered on",
                if same {
                    "the same as"
                } else {
                    "DIFFERENT FROM"
                }
            );
        }
        (view_ctx, default_ctx) => println!(
            "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): WebContext check inconclusive \
             (view has one: {}, default exists: {})",
            view_ctx.is_some(),
            default_ctx.is_some()
        ),
    }
    view.connect_load_changed(|v, event| {
        let uri = v.uri().map(|u| u.to_string()).unwrap_or_default();
        println!(
            "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): load-changed {event:?} uri={uri}"
        );
    });

    view.connect_resource_load_started(|_v, resource, request| {
        let uri = request.uri().map(|u| u.to_string()).unwrap_or_default();
        println!(
            "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): resource-load-started uri={uri}"
        );
        resource.connect_finished({
            let uri = uri.clone();
            move |r| {
                let status = r.response().map(|resp| resp.status_code());
                println!(
                    "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): resource finished \
                     uri={uri} status={status:?}"
                );
            }
        });
        resource.connect_failed(move |_r, err| {
            println!(
                "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): resource FAILED uri={uri} \
                 error={err}"
            );
        });
    });
    install_scheme_probe();
}

fn install_scheme_probe() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let Some(ctx) = webkit6::WebContext::default() else {
            eprintln!(
                "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): no default WebContext, \
                 cannot register roblox/roblox-player scheme handlers"
            );
            return;
        };
        for scheme in ["roblox", "roblox-player"] {
            ctx.register_uri_scheme(scheme, |request| {
                let uri = request.uri().map(|u| u.to_string()).unwrap_or_default();
                println!(
                    "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): scheme request uri={uri}"
                );
                let mut err = glib::Error::new(
                    gtk4::gio::IOErrorEnum::Failed,
                    "Cordial's nav probe observed this request; it is not actually handled",
                );
                request.finish_error(&mut err);
            });
        }
        println!(
            "[webview] nav probe (CORDIAL_WEBVIEW_NAV_PROBE=1): registered scheme handlers for \
             roblox, roblox-player"
        );
    });
}

fn install_popup_handling(
    view: &webkit6::WebView,
    chrome_parent: gtk4::Widget,
    user_agent: Option<String>,
) {
    view.connect_create(move |parent_view, action| {
        let uri = action
            .request()
            .and_then(|r| r.uri())
            .map(|u| u.to_string())
            .unwrap_or_default();
        let verdict = webview_policy::evaluate(&uri);
        eprintln!(
            "[webview] the page asked to open a new window (host {}, scheme {}); {}",
            verdict.host,
            verdict.scheme,
            if verdict.allowed {
                "creating one"
            } else {
                "refusing"
            },
        );
        if !verdict.allowed {
            return None;
        }
        Some(create_popup_view(parent_view, chrome_parent.clone(), user_agent.clone()).upcast())
    });
}

fn create_popup_view(
    parent_view: &webkit6::WebView,
    chrome_parent: gtk4::Widget,
    user_agent: Option<String>,
) -> webkit6::WebView {
    let user_content = webkit6::UserContentManager::new();
    register_bridge(&user_content);

    let view = webkit6::WebView::builder()
        .related_view(parent_view)
        .user_content_manager(&user_content)
        .hexpand(true)
        .vexpand(true)
        .build();

    if let Some(settings) = webkit6::prelude::WebViewExt::settings(&view) {
        if let Some(ua) = &user_agent {
            settings.set_user_agent(Some(ua));
        }
        if console_log_enabled() {
            settings.set_enable_write_console_messages_to_stdout(true);
        }
    }

    wire_bridge_messages(&user_content, &view);
    install_navigation_policy(&view);
    install_nav_probe(&view);
    install_popup_handling(&view, chrome_parent.clone(), user_agent);

    let header = adw::HeaderBar::new();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&view));

    let dialog = adw::Dialog::new();
    dialog.set_child(Some(&toolbar));
    dialog.set_content_width(900);
    dialog.set_content_height(700);

    {
        let dialog = dialog.clone();
        let shown_view = view.clone();
        view.connect_ready_to_show(move |_| {
            let host = webview_policy::evaluate(
                &shown_view.uri().map(|u| u.to_string()).unwrap_or_default(),
            )
            .host;
            header.set_title_widget(Some(&adw::WindowTitle::new(&host, "")));
            dialog.set_title(&host);
            dialog.present(Some(&chrome_parent));
        });
    }

    {
        let dialog = dialog.clone();

        view.connect_close(move |_| {
            let _ = dialog.close();
        });
    }

    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_request_hides_nothing_and_forces_nothing() {
        let r = WindowRequest::default();
        assert!(!r.hide_header);
        assert!(!r.show_domain_as_title);
        assert!(!r.back_button_visible);
        assert!(r.title.is_none());

        assert!(r.roblox_session_cookie.is_none());

        assert!(r.user_agent.is_none());
    }

    #[test]
    fn the_bridge_handler_names_match_mocktails() {
        assert_eq!(BRIDGE_EXECUTE_ROBLOX, "executeRoblox");
        assert_eq!(BRIDGE_ROBLOX_WK_HYBRID, "RobloxWKHybrid");
    }

    #[test]
    fn bridge_handler_name_matches_its_registered_handler() {
        assert_eq!(BridgeHandler::ExecuteRoblox.name(), BRIDGE_EXECUTE_ROBLOX);
        assert_eq!(
            BridgeHandler::RobloxWkHybrid.name(),
            BRIDGE_ROBLOX_WK_HYBRID
        );
    }

    #[test]
    fn the_bridge_shim_installs_the_android_bridge_global() {
        let shim = bridge_shim();
        assert!(shim.contains("__globalRobloxAndroidBridge__"));
        assert!(shim.contains(BRIDGE_EXECUTE_ROBLOX));
    }
}
