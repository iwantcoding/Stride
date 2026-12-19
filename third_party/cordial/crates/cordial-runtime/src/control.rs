use cordial_protocol::msg::{self, ClientIdent, RuntimeIdent};
use cordial_protocol::settings::{Applies, Update};
use cordial_protocol::socket;
pub use cordial_runtime_core::{bound, now_ms, say, serve_in, Backend, Server, SESSION_DIR_ENV};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

pub use cordial_host::runtime_session::BUILTIN_RUNTIME_ID as RUNTIME_ID;

struct Engine;

impl Backend for Engine {
    fn apply(&self, update: &Update) -> Option<String> {
        crate::live_settings::apply(update)
    }

    fn current(&self) -> BTreeMap<String, Value> {
        crate::live_settings::current()
    }

    fn declared(&self) -> BTreeMap<String, Applies> {
        declared_settings()
    }

    fn stop(&self) {
        say("lifecycle.stop: asking the pump to stop");
        crate::android::looper::request_quit();
    }

    fn client(&self) -> ClientIdent {
        ClientIdent {
            name: "Roblox".into(),

            version: std::env::var("CORDIAL_ENGINE_VERSION")
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "unknown".into()),
            build: format!("android-{}", std::env::consts::ARCH),
        }
    }

    fn runtime(&self) -> RuntimeIdent {
        RuntimeIdent {
            id: RUNTIME_ID.into(),
            version: env!("CARGO_PKG_VERSION").into(),
        }
    }
}

pub fn declared_settings() -> BTreeMap<String, Applies> {
    let mut m: BTreeMap<String, Applies> = cordial_protocol::settings::KEYS
        .iter()
        .map(|k| (k.to_string(), Applies::Live))
        .collect();
    for key in NEXT_LAUNCH_KEYS {
        m.insert(key.to_string(), Applies::NextLaunch);
    }
    m
}

pub const NEXT_LAUNCH_KEYS: [&str; 6] = [
    "graphics",
    "graphics_optimization_mode",
    "present_mode",
    "mangohud",
    "vkbasalt",
    "unpacked_plugins",
];

static SERVER: OnceLock<Server> = OnceLock::new();

pub fn start() {
    if SERVER.get().is_some() {
        return;
    }
    let dir = cordial_runtime_core::session_dir(&crate::data::root());
    match serve_in(&dir, Arc::new(Engine)) {
        Ok(server) => {
            say(&format!(
                "cordial.runtime/1 listening on {}",
                socket::socket_path(&dir).display()
            ));
            let _ = SERVER.set(server);
        }
        Err(e) => say(&format!(
            "could not listen in {} ({e}); the launcher has no channel to this client",
            dir.display()
        )),
    }
}

pub fn game_joined(state: &cordial_plugins::state::SessionState) {
    let (Some(server), Some(place_id)) = (SERVER.get(), state.place_id) else {
        return;
    };
    let joined = msg::GameJoined {
        place_id,
        universe_id: state.universe_id,
        job_id: state.job_id.clone(),

        at: state.joined_at.map(|s| s * 1000).unwrap_or_else(now_ms),
    };

    let session = msg::SessionState {
        signed_in: state.user_id.is_some(),
        user_id: state.user_id,
    };
    server.publish_game_joined(joined, session);
}

pub fn game_left() {
    if let Some(server) = SERVER.get() {
        server.publish_game_left(msg::GameLeft { at: now_ms() });
    }
}

pub fn mirror_core_event(name: &str, payload: &Value) {
    let Some(server) = SERVER.get() else { return };
    match name {
        cordial_plugins::core_events::ENGINE_VERSION => {
            if let Some(v) = payload
                .get("version")
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty())
            {
                server.publish_engine_version(bound(v));
            }
        }
        cordial_plugins::core_events::GAME_PRESENCE => {
            server.publish_game_presence(presence_from(payload))
        }
        cordial_plugins::core_events::CLIENT_SHUTDOWN => server.shut_down(),
        _ => {}
    }
}

fn presence_from(payload: &Value) -> msg::GamePresence {
    let text = |k: &str| payload.get(k).and_then(Value::as_str).map(bound);
    msg::GamePresence {
        details: text("details"),
        state: text("state"),
        start: payload.get("start").and_then(Value::as_i64),
        end: payload.get("end").and_then(Value::as_i64),
        large_image_key: text("large_image_key"),
        large_text: text("large_text"),
        small_image_key: text("small_image_key"),
        small_text: text("small_text"),
    }
}
#[cfg(test)]
mod tests;
