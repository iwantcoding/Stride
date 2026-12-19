use crate::capability::Capability;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub fn path_in(data_dir: &Path) -> PathBuf {
    std::env::var_os("CORDIAL_PLUGIN_GRANTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join("plugin-grants.json"))
}

pub fn parse(text: &str) -> Result<BTreeMap<String, BTreeSet<Capability>>, String> {
    let raw: BTreeMap<String, Vec<String>> =
        serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    for (plugin, names) in raw {
        let mut caps = BTreeSet::new();
        for n in names {
            match Capability::parse(&n) {
                Some(c) => {
                    caps.insert(c);
                }
                None => return Err(format!("unknown capability {n:?} granted to {plugin:?}")),
            }
        }
        out.insert(plugin, caps);
    }
    Ok(out)
}

pub fn load(path: &Path) -> BTreeMap<String, BTreeSet<Capability>> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    match parse(&text) {
        Ok(g) => g,
        Err(e) => {
            println!(
                "  plugin grants: {} is not usable ({e}); granting nothing",
                path.display()
            );
            BTreeMap::new()
        }
    }
}

fn render(grants: &BTreeMap<String, BTreeSet<Capability>>) -> String {
    let raw: BTreeMap<&str, Vec<&str>> = grants
        .iter()
        .map(|(id, caps)| (id.as_str(), caps.iter().map(|c| c.name()).collect()))
        .collect();
    serde_json::to_string_pretty(&raw).expect("a set of capability names always serialises")
}

pub fn save(path: &Path, grants: &BTreeMap<String, BTreeSet<Capability>>) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.new");
    std::fs::write(&tmp, render(grants))?;
    std::fs::rename(&tmp, path)
}

pub fn set(path: &Path, plugin: &str, cap: Capability, on: bool) -> std::io::Result<()> {
    let mut grants = load(path);
    let entry = grants.entry(plugin.to_string()).or_default();
    if on {
        entry.insert(cap);
    } else {
        entry.remove(&cap);

        if entry.is_empty() {
            grants.remove(plugin);
        }
    }
    save(path, &grants)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV: Mutex<()> = Mutex::new(());

    fn scratch(tag: &str) -> (PathBuf, std::sync::MutexGuard<'static, ()>) {
        let guard = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("cordial-grants-test-{tag}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        std::env::remove_var("CORDIAL_PLUGIN_GRANTS");
        std::env::set_var("XDG_CONFIG_HOME", root.join("config"));
        (root, guard)
    }

    #[test]
    fn grants_parse() {
        let g = parse(r#"{"a":["log","flags.read"],"b":[]}"#).unwrap();
        assert!(g["a"].contains(&Capability::Log));
        assert!(g["a"].contains(&Capability::FlagsRead));
        assert!(g["b"].is_empty());
    }

    #[test]
    fn an_unknown_capability_is_refused() {
        assert!(parse(r#"{"a":["log","process.spawn"]}"#).is_err());
    }

    #[test]
    fn a_missing_file_grants_nothing() {
        assert!(load(Path::new("/nonexistent/plugin-grants.json")).is_empty());
    }

    #[test]
    fn a_malformed_file_grants_nothing_rather_than_everything() {
        let dir = std::env::temp_dir().join("cordial-grants-test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("bad.json");
        std::fs::write(&p, "{not json").unwrap();
        assert!(load(&p).is_empty());
    }

    #[test]
    fn granting_one_capability_persists_and_leaves_the_rest_of_the_file_alone() {
        let (root, _g) = scratch("set-grant");
        let dir = root.join("profile");
        std::fs::create_dir_all(&dir).unwrap();
        let path = path_in(&dir);
        std::fs::write(&path, r#"{"themer":["log"]}"#).unwrap();

        set(&path, "flag-inspector", Capability::FlagsRead, true).unwrap();

        let grants = load(&path);
        assert!(grants["flag-inspector"].contains(&Capability::FlagsRead));
        assert_eq!(
            grants["themer"],
            [Capability::Log].into_iter().collect(),
            "untouched"
        );
    }

    #[test]
    fn revoking_one_capability_leaves_its_siblings_granted() {
        let (root, _g) = scratch("set-revoke");
        let dir = root.join("profile");
        std::fs::create_dir_all(&dir).unwrap();
        let path = path_in(&dir);
        std::fs::write(&path, r#"{"flag-inspector":["flags.read","log"]}"#).unwrap();

        set(&path, "flag-inspector", Capability::FlagsRead, false).unwrap();

        let grants = load(&path);
        assert!(!grants["flag-inspector"].contains(&Capability::FlagsRead));
        assert!(
            grants["flag-inspector"].contains(&Capability::Log),
            "log should still be granted"
        );
    }

    #[test]
    fn revoking_the_last_capability_drops_the_plugin_from_the_file_rather_than_leaving_an_empty_list(
    ) {
        let (root, _g) = scratch("set-revoke-last");
        let dir = root.join("profile");
        std::fs::create_dir_all(&dir).unwrap();
        let path = path_in(&dir);
        std::fs::write(&path, r#"{"flag-inspector":["log"]}"#).unwrap();

        set(&path, "flag-inspector", Capability::Log, false).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("flag-inspector"), "{text}");
        assert!(load(&path).is_empty());
    }

    #[test]
    fn granting_a_capability_to_a_plugin_nobody_has_approved_yet_creates_its_entry() {
        let (root, _g) = scratch("set-new");
        let dir = root.join("profile");
        std::fs::create_dir_all(&dir).unwrap();
        let path = path_in(&dir);
        assert!(!path.exists());

        set(&path, "brand-new", Capability::Log, true).unwrap();

        assert!(load(&path)["brand-new"].contains(&Capability::Log));
    }

    #[test]
    fn a_capability_granted_in_one_profile_is_not_granted_in_another() {
        let (root, _g) = scratch("set-isolation");
        let throwaway = root.join("throwaway");
        let main = root.join("main");
        std::fs::create_dir_all(&throwaway).unwrap();
        std::fs::create_dir_all(&main).unwrap();

        set(
            &path_in(&throwaway),
            "sketchy-plugin",
            Capability::PresenceSet,
            true,
        )
        .unwrap();

        assert!(load(&path_in(&throwaway))["sketchy-plugin"].contains(&Capability::PresenceSet));
        assert!(
            load(&path_in(&main)).is_empty(),
            "a grant written in one profile must not be readable from another"
        );
    }

    #[test]
    fn saving_replaces_the_whole_document() {
        let (root, _g) = scratch("save-whole");
        let dir = root.join("profile");
        std::fs::create_dir_all(&dir).unwrap();
        let path = path_in(&dir);
        std::fs::write(&path, r#"{"stale-plugin":["log"]}"#).unwrap();

        let mut fresh = BTreeMap::new();
        fresh.insert(
            "themer".to_string(),
            [Capability::Log].into_iter().collect(),
        );
        save(&path, &fresh).unwrap();

        let grants = load(&path);
        assert!(!grants.contains_key("stale-plugin"), "{grants:?}");
        assert!(grants["themer"].contains(&Capability::Log));
    }
}
