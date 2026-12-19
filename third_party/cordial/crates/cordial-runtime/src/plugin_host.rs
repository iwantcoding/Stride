use cordial_plugin_host as host;
use cordial_plugin_host::{FlagEntry, HostEnv};
use cordial_plugins::host::Delivered;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Once;

pub use host::Undelivered;

struct AndroidEnv;

impl HostEnv for AndroidEnv {
    fn profile(&self) -> PathBuf {
        crate::data::root()
    }

    fn plugin_dirs(&self) -> Vec<PathBuf> {
        crate::flags::plugin_dirs()
    }

    fn resolved_flags(&self) -> Vec<FlagEntry> {
        crate::flags::resolve(crate::flags::collect())
            .into_iter()
            .map(|(key, r)| FlagEntry {
                key,
                value: r.value,
                source: r.source.describe(),
            })
            .collect()
    }

    fn write_plugin_flags(
        &self,
        id: &str,
        values: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        crate::flags::write_plugin_layer(id, values)
    }

    fn session_state(&self) -> cordial_plugins::state::SessionState {
        crate::game_log::session_state()
    }

    fn register_overlay(&self, id: &str, dir: PathBuf) {
        crate::android::asset::register_plugin_root(id, dir);
    }

    fn unregister_overlay(&self, id: &str) {
        crate::android::asset::unregister_plugin_root(id);
    }

    fn mirror_core_event(&self, name: &str, payload: &serde_json::Value) {
        crate::control::mirror_core_event(name, payload);
    }
}

fn ready() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        host::install(Box::new(AndroidEnv));
    });
}

pub fn start_all() -> usize {
    ready();
    host::start_all()
}

pub fn register_static_overlays() -> usize {
    ready();
    host::register_static_overlays()
}

pub fn start_reconciler() {
    ready();
    host::start_reconciler()
}

pub fn publish_core(name: &'static str, payload: serde_json::Value) -> Delivered {
    ready();
    host::publish_core(name, payload)
}

pub fn flush_core_events(limit: std::time::Duration) -> Vec<String> {
    ready();
    host::flush_core_events(limit)
}

pub fn undelivered_core_events() -> Vec<Undelivered> {
    ready();
    host::undelivered_core_events()
}

pub fn root() -> PathBuf {
    host::root()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_android_environment_registers_and_clears_asset_overlays() {
        let dir = std::env::temp_dir().join("cordial-plugin-host-android-env-overlay");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("textures")).unwrap();
        std::fs::write(dir.join("textures/wood.png"), b"fake texture bytes").unwrap();

        AndroidEnv.register_overlay("themer", dir.clone());
        assert_eq!(
            crate::android::asset::explain("textures/wood.png"),
            Some("plugin:themer".to_string())
        );

        AndroidEnv.unregister_overlay("themer");
        assert_eq!(crate::android::asset::explain("textures/wood.png"), None);
    }
}
