use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    User,

    Plugin(String),

    Builtin,

    Performance,

    FrameRateLimit,
}

impl Source {
    pub fn describe(&self) -> String {
        match self {
            Source::User => "user".into(),
            Source::Plugin(id) => format!("plugin:{id}"),
            Source::Builtin => "built-in".into(),
            Source::Performance => "performance mode".into(),
            Source::FrameRateLimit => "frame rate limit".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Resolved {
    pub value: String,
    pub source: Source,

    pub overridden: Vec<(Source, String)>,
}

pub struct Layer {
    pub source: Source,
    pub values: BTreeMap<String, String>,
}

pub fn read_layer(path: &Path, source: Source) -> Option<Layer> {
    let text = std::fs::read_to_string(path).ok()?;
    let parsed: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            println!(
                "  flags: {} is not valid JSON ({e}); ignoring",
                path.display()
            );
            return None;
        }
    };
    let Some(obj) = parsed.as_object() else {
        println!("  flags: {} is not a JSON object; ignoring", path.display());
        return None;
    };
    let values = obj
        .iter()
        .map(|(k, v)| {
            let s = match v {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            (k.clone(), s)
        })
        .collect();
    Some(Layer { source, values })
}

pub fn resolve(layers: Vec<Layer>) -> BTreeMap<String, Resolved> {
    let mut out: BTreeMap<String, Resolved> = BTreeMap::new();
    for layer in layers {
        for (key, value) in layer.values {
            match out.get_mut(&key) {
                Some(existing) => {
                    let previous = std::mem::replace(&mut existing.value, value);
                    let previous_source =
                        std::mem::replace(&mut existing.source, layer.source.clone());
                    existing.overridden.push((previous_source, previous));
                }
                None => {
                    out.insert(
                        key,
                        Resolved {
                            value,
                            source: layer.source.clone(),
                            overridden: Vec::new(),
                        },
                    );
                }
            }
        }
    }
    out
}

pub fn user_path_in(data_dir: &Path) -> PathBuf {
    cordial_plugins::flag_document::path_in(data_dir)
}

pub fn user_path() -> PathBuf {
    user_path_in(&crate::data::root())
}

pub fn plugin_dir() -> PathBuf {
    std::env::var_os("CORDIAL_PLUGIN_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir().join("cordial/plugins"))
}

pub fn system_plugin_dir() -> PathBuf {
    cordial_plugins::manifest::system_plugin_root()
}

pub fn plugin_dirs() -> Vec<PathBuf> {
    vec![system_plugin_dir(), plugin_dir()]
}

const MAX_PLUGIN_FLAGS_BYTES: usize = 256 * 1024;

pub fn write_plugin_layer(id: &str, values: &BTreeMap<String, String>) -> Result<(), String> {
    if !cordial_plugins::manifest::is_valid_id(id) {
        return Err(format!("{id:?} is not a usable plugin id"));
    }
    let text = serde_json::to_string_pretty(values).map_err(|e| e.to_string())?;
    if text.len() > MAX_PLUGIN_FLAGS_BYTES {
        return Err(format!(
            "{} bytes of flags is more than the {MAX_PLUGIN_FLAGS_BYTES} byte limit",
            text.len()
        ));
    }
    let dir = plugin_dir().join(id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join("flags.json");
    let tmp = path.with_extension("json.new");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn parse_user_text(text: &str) -> Result<BTreeMap<String, String>, String> {
    cordial_plugins::flag_document::parse(text)
}

pub fn write_user_layer(data_dir: &Path, values: &BTreeMap<String, String>) -> Result<(), String> {
    cordial_plugins::flag_document::write(&user_path_in(data_dir), values)
}

fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir)
}

const BUILTIN: &[(&str, &str)] = &[("FFlagUserLaunchedWithBloxstrap", "True")];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Performance {
    #[default]
    Balanced,

    Throughput,

    Latency,
}

pub fn performance_flags(mode: Performance, physical_cores: usize) -> Vec<(String, String)> {
    let workers = physical_cores.max(1);
    let owned = |k: &str, v: String| (k.to_string(), v);
    match mode {
        Performance::Balanced => Vec::new(),

        Performance::Throughput => vec![
            owned("FIntTaskSchedulerThreadMin", "0".into()),
            owned(
                "FIntTaskSchedulerAsyncTasksMinimumThreadCount",
                workers.min(3).to_string(),
            ),
            owned("FIntTaskSchedulerAutoThreadLimit", workers.to_string()),
            owned(
                "FIntSmoothClusterTaskQueueMaxParallelTasks",
                workers.to_string(),
            ),
            owned(
                "FIntOcclusionWorkerThreadCount",
                workers.div_ceil(2).max(1).to_string(),
            ),
            owned("FFlagMovePrerenderV2", "True".into()),
            owned("FFlagGcInParallelWithRenderPrepare3", "True".into()),
            owned("DFIntSimMidPhaseContactPipelineBatchSize", "128".into()),
        ],
        Performance::Latency => vec![
            owned("DFIntSimMidPhaseContactPipelineBatchSize", "128".into()),
            owned("FIntTaskSchedulerThreadMin", "0".into()),
        ],
    }
}

pub const PERFORMANCE_ENV: &str = "CORDIAL_PERFORMANCE";

impl Performance {
    pub fn parse(text: &str) -> Option<Performance> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "balanced" => Some(Performance::Balanced),
            "throughput" => Some(Performance::Throughput),
            "latency" => Some(Performance::Latency),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Performance::Balanced => "balanced",
            Performance::Throughput => "throughput",
            Performance::Latency => "latency",
        }
    }
}

pub fn performance() -> Performance {
    let Ok(text) = std::env::var(PERFORMANCE_ENV) else {
        return Performance::Balanced;
    };
    if text.trim().is_empty() {
        return Performance::Balanced;
    }
    match Performance::parse(&text) {
        Some(m) => m,
        None => {
            println!(
                "  flags: {PERFORMANCE_ENV}={text:?} is not a performance mode; using balanced. \
                 Known: balanced, throughput, latency"
            );
            Performance::Balanced
        }
    }
}

fn performance_layer() -> Layer {
    let mode = performance();
    let values: BTreeMap<String, String> = performance_flags(mode, physical_cores())
        .into_iter()
        .collect();
    if !values.is_empty() {
        println!(
            "  flags: performance mode {} sets {} flag(s) for {} physical core(s)",
            mode.label(),
            values.len(),
            physical_cores()
        );
    }
    Layer {
        source: Source::Performance,
        values,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameRateLimit {
    #[default]
    Display,

    Cap(u32),
}

impl FrameRateLimit {
    pub fn parse(text: &str) -> Option<FrameRateLimit> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "display" | "auto" => Some(FrameRateLimit::Display),
            other => other
                .parse::<u32>()
                .ok()
                .filter(|n| *n > 0)
                .map(FrameRateLimit::Cap),
        }
    }

    pub fn label(self) -> String {
        match self {
            FrameRateLimit::Display => "display refresh".into(),
            FrameRateLimit::Cap(n) => format!("{n}"),
        }
    }
}

pub const FRAME_RATE_LIMIT_ENV: &str = "CORDIAL_FRAME_RATE_LIMIT";

pub const FRAME_RATE_LIMIT_KEY: &str = "CordialFrameRateLimit";

static LIVE_FRAME_RATE_LIMIT: std::sync::Mutex<Option<FrameRateLimit>> =
    std::sync::Mutex::new(None);

pub fn set_live_frame_rate_limit(choice: Option<FrameRateLimit>) -> bool {
    let before = frame_rate_limit();
    *LIVE_FRAME_RATE_LIMIT
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = choice;
    frame_rate_limit() != before
}

pub fn frame_rate_limit() -> FrameRateLimit {
    if let Some(choice) = *LIVE_FRAME_RATE_LIMIT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
    {
        return choice;
    }
    if let Ok(text) = std::env::var(FRAME_RATE_LIMIT_ENV) {
        if !text.trim().is_empty() {
            return match FrameRateLimit::parse(&text) {
                Some(choice) => choice,
                None => {
                    println!(
                        "  flags: {FRAME_RATE_LIMIT_ENV}={text:?} is not a frame rate limit; \
                         using display refresh. Known: display, or a number of fps"
                    );
                    FrameRateLimit::Display
                }
            };
        }
    }
    let resolved = resolve(collect_without_frame_rate_limit());
    match resolved
        .get(FRAME_RATE_LIMIT_KEY)
        .and_then(|r| FrameRateLimit::parse(&r.value))
    {
        Some(choice) => choice,
        None => FrameRateLimit::Display,
    }
}

pub fn frame_rate_limit_flags(choice: FrameRateLimit) -> Vec<(String, String)> {
    match choice {
        FrameRateLimit::Display => Vec::new(),
        FrameRateLimit::Cap(n) => {
            vec![("DFIntTaskSchedulerTargetFps".to_string(), n.to_string())]
        }
    }
}

pub fn frame_rate_limit_flags_for(
    choice: FrameRateLimit,
    display_hz: Option<f32>,
) -> Vec<(String, String)> {
    match choice {
        FrameRateLimit::Display => match crate::refresh::target_fps_for(display_hz) {
            Some(fps) => vec![("DFIntTaskSchedulerTargetFps".to_string(), fps.to_string())],
            None => Vec::new(),
        },
        FrameRateLimit::Cap(_) => frame_rate_limit_flags(choice),
    }
}

fn frame_rate_limit_layer() -> Layer {
    let choice = frame_rate_limit();
    let values: BTreeMap<String, String> =
        frame_rate_limit_flags_for(choice, crate::refresh::announced())
            .into_iter()
            .collect();
    if !values.is_empty() {
        println!(
            "  flags: frame rate limit set to {} ({} flag(s))",
            choice.label(),
            values.len()
        );
    }
    Layer {
        source: Source::FrameRateLimit,
        values,
    }
}

fn collect_without_frame_rate_limit() -> Vec<Layer> {
    let mut layers = vec![builtin_layer(), performance_layer()];
    let data_root = crate::data::root();
    let mut seen: std::collections::BTreeMap<String, PathBuf> = Default::default();
    for root in plugin_dirs() {
        let mut ids: Vec<String> = std::fs::read_dir(&root)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        ids.sort();
        for id in ids {
            if !seen.contains_key(&id) {
                seen.insert(id, root.clone());
            }
        }
    }
    for (id, root) in seen {
        if !cordial_plugins::enablement::is_enabled(&data_root, &id) {
            continue;
        }
        let shipped = root.join(&id).join("flags.json");
        let path = if shipped.is_file() {
            shipped
        } else {
            plugin_dir().join(&id).join("flags.json")
        };
        if let Some(layer) = read_layer(&path, Source::Plugin(id)) {
            layers.push(layer);
        }
    }
    if let Some(layer) = read_layer(&user_path(), Source::User) {
        layers.push(layer);
    }
    layers
}

pub fn physical_cores() -> usize {
    let mut seen = std::collections::BTreeSet::new();
    if let Ok(dir) = std::fs::read_dir("/sys/devices/system/cpu") {
        for entry in dir.flatten() {
            let base = entry.path().join("topology");
            let read = |name: &str| std::fs::read_to_string(base.join(name)).ok();
            if let (Some(pkg), Some(core)) = (read("physical_package_id"), read("core_id")) {
                seen.insert((pkg.trim().to_string(), core.trim().to_string()));
            }
        }
    }

    let available = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    if seen.is_empty() {
        available
    } else {
        seen.len().min(available)
    }
}

fn builtin_layer() -> Layer {
    Layer {
        source: Source::Builtin,
        values: BUILTIN
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

pub fn collect() -> Vec<Layer> {
    let mut layers = vec![builtin_layer(), performance_layer()];

    let mut seen: std::collections::BTreeMap<String, PathBuf> = Default::default();
    for root in plugin_dirs() {
        let mut ids: Vec<String> = std::fs::read_dir(&root)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        ids.sort();
        for id in ids {
            if let Some(kept) = seen.get(&id) {
                println!(
                    "  plugins: ignoring {} because the id {id} is already \
                     provided by {} -- a user plugin may not replace a \
                     first-party one, only be disabled",
                    root.join(&id).display(),
                    kept.display()
                );
                continue;
            }
            seen.insert(id, root.clone());
        }
    }

    let data_root = crate::data::root();
    for (id, root) in seen {
        if !cordial_plugins::enablement::is_enabled(&data_root, &id) {
            println!("  plugins: {id} is switched off; its flags.json is not read");
            continue;
        }
        let shipped = root.join(&id).join("flags.json");
        let path = if shipped.is_file() {
            shipped
        } else {
            plugin_dir().join(&id).join("flags.json")
        };
        if let Some(layer) = read_layer(&path, Source::Plugin(id)) {
            layers.push(layer);
        }
    }

    layers.push(frame_rate_limit_layer());

    if let Some(layer) = read_layer(&user_path(), Source::User) {
        layers.push(layer);
    }
    layers
}

pub const DEVICE_PROFILE_KEY: &str = "CordialDeviceProfile";

pub const DEVICE_PROFILE_ENV: &str = "CORDIAL_DEVICE_PROFILE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceProfile {
    RobloxApp,

    AndroidTablet,

    PcWindows11,

    MetaQuest,
}

impl DeviceProfile {
    pub fn parse(text: &str) -> Option<DeviceProfile> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "pc" | "pc-windows-11" | "windows" | "windows-11" => {
                Some(DeviceProfile::PcWindows11)
            }
            "roblox-app" | "app" | "roblox" => Some(DeviceProfile::RobloxApp),
            "android" | "android-tablet" | "tablet" => Some(DeviceProfile::AndroidTablet),
            "meta-quest" | "quest" | "metaos" => Some(DeviceProfile::MetaQuest),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DeviceProfile::RobloxApp => "roblox-app",
            DeviceProfile::AndroidTablet => "android-tablet",
            DeviceProfile::PcWindows11 => "pc-windows-11",
            DeviceProfile::MetaQuest => "meta-quest",
        }
    }
}

impl Default for DeviceProfile {
    fn default() -> Self {
        DeviceProfile::PcWindows11
    }
}

fn device_profile_from_resolved(resolved: &BTreeMap<String, Resolved>) -> Option<DeviceProfile> {
    resolved
        .get(DEVICE_PROFILE_KEY)
        .and_then(|r| DeviceProfile::parse(&r.value))
}

pub fn device_profile() -> DeviceProfile {
    if let Ok(text) = std::env::var(DEVICE_PROFILE_ENV) {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            match DeviceProfile::parse(trimmed) {
                Some(p) => return p,
                None => {
                    println!(
                        "  flags: {DEVICE_PROFILE_ENV}={text:?} is not a device profile; \
                         using pc-windows-11. Known: roblox-app, android-tablet, \
                         pc-windows-11, meta-quest"
                    );
                    return DeviceProfile::PcWindows11;
                }
            }
        }
    }
    device_profile_from_resolved(&resolve(collect())).unwrap_or_default()
}

pub fn report(resolved: &BTreeMap<String, Resolved>) {
    if resolved.is_empty() {
        return;
    }
    let conflicts: Vec<_> = resolved
        .iter()
        .filter(|(_, r)| !r.overridden.is_empty())
        .collect();
    println!("  flags: {} override(s) applied", resolved.len());
    for (key, r) in conflicts {
        let losers = r
            .overridden
            .iter()
            .map(|(s, v)| format!("{}={v}", s.describe()))
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "  flags: {key} = {} from {} (overrides {losers})",
            r.value,
            r.source.describe()
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {

    #[test]
    fn the_bloxstrap_protocol_flag_is_a_default_the_user_can_overrule() {
        let builtin = super::builtin_layer();
        assert_eq!(
            builtin
                .values
                .get("FFlagUserLaunchedWithBloxstrap")
                .map(String::as_str),
            Some("True"),
            "games gate their presence output on this"
        );

        let mut mine = std::collections::BTreeMap::new();
        mine.insert(
            "FFlagUserLaunchedWithBloxstrap".to_string(),
            "False".to_string(),
        );
        let resolved = super::resolve(vec![
            builtin,
            super::Layer {
                source: super::Source::User,
                values: mine,
            },
        ]);
        assert_eq!(
            resolved["FFlagUserLaunchedWithBloxstrap"].value, "False",
            "the user layer must win, or the default is not opt-out"
        );
    }
    use super::*;

    #[test]
    fn a_written_document_round_trips_through_the_loader() {
        let dir = std::env::temp_dir().join(format!("cordial-flags-rt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let values = parse_user_text(r#"{"FFlagA": "True", "DFIntB": 12}"#).unwrap();
        write_user_layer(&dir, &values).expect("write");

        let layer = read_layer(&user_path_in(&dir), Source::User).expect("read back");
        assert_eq!(layer.values, values);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_flog_channels_value_survives_whichever_shape_it_was_written_in() {
        let dir = std::env::temp_dir().join("cordial-flags-test-flog-shape");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("flags.json");
        std::fs::write(
            &path,
            r#"{"FLogNativeDM":"Verbose","FLogAppShellReporter":9,"FLogNetwork":"7"}"#,
        )
        .unwrap();

        let layer = read_layer(&path, Source::User).expect("valid JSON should read");
        assert_eq!(layer.values["FLogNativeDM"], "Verbose");
        assert_eq!(layer.values["FLogAppShellReporter"], "9");
        assert_eq!(layer.values["FLogNetwork"], "7");
    }

    fn layer(source: Source, pairs: &[(&str, &str)]) -> Layer {
        Layer {
            source,
            values: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    #[test]
    fn the_user_beats_a_plugin() {
        let r = resolve(vec![
            layer(Source::Plugin("fps".into()), &[("DFFlagX", "false")]),
            layer(Source::User, &[("DFFlagX", "true")]),
        ]);
        assert_eq!(r["DFFlagX"].value, "true");
        assert_eq!(r["DFFlagX"].source, Source::User);
    }

    #[test]
    fn a_losing_value_is_kept_so_the_conflict_can_be_explained() {
        let r = resolve(vec![
            layer(Source::Plugin("fps".into()), &[("DFFlagX", "false")]),
            layer(Source::User, &[("DFFlagX", "true")]),
        ]);
        assert_eq!(
            r["DFFlagX"].overridden,
            vec![(Source::Plugin("fps".into()), "false".to_string())]
        );
    }

    #[test]
    fn two_plugins_disagreeing_is_recorded_not_hidden() {
        let r = resolve(vec![
            layer(Source::Plugin("a".into()), &[("FIntQ", "1")]),
            layer(Source::Plugin("b".into()), &[("FIntQ", "2")]),
        ]);

        assert_eq!(r["FIntQ"].value, "2");
        assert_eq!(r["FIntQ"].overridden.len(), 1);
        assert_eq!(r["FIntQ"].overridden[0].0, Source::Plugin("a".into()));
    }

    #[test]
    fn untouched_flags_carry_no_conflict() {
        let r = resolve(vec![layer(Source::User, &[("FFlagY", "true")])]);
        assert!(r["FFlagY"].overridden.is_empty());
        assert_eq!(r["FFlagY"].source, Source::User);
    }

    #[test]
    fn the_device_profile_key_carries_the_cordial_prefix_client_settings_filters_on() {
        assert!(DEVICE_PROFILE_KEY.starts_with("Cordial"));
    }

    #[test]
    fn device_profile_parses_every_spelling_and_nothing_else() {
        assert_eq!(DeviceProfile::parse(""), Some(DeviceProfile::PcWindows11));
        assert_eq!(
            DeviceProfile::parse("android-tablet"),
            Some(DeviceProfile::AndroidTablet)
        );
        assert_eq!(
            DeviceProfile::parse("PC-Windows-11"),
            Some(DeviceProfile::PcWindows11)
        );
        assert_eq!(
            DeviceProfile::parse("windows"),
            Some(DeviceProfile::PcWindows11)
        );
        assert_eq!(
            DeviceProfile::parse("roblox-app"),
            Some(DeviceProfile::RobloxApp)
        );
        assert_eq!(
            DeviceProfile::parse(" Roblox "),
            Some(DeviceProfile::RobloxApp)
        );
        assert_eq!(
            DeviceProfile::parse("meta-quest"),
            Some(DeviceProfile::MetaQuest)
        );
        assert_eq!(DeviceProfile::MetaQuest.label(), "meta-quest");
        assert_eq!(DeviceProfile::parse("ps5"), None);
    }

    #[test]
    fn the_default_profile_is_the_one_the_engine_gets_with_nothing_set() {
        assert_eq!(DeviceProfile::default(), DeviceProfile::PcWindows11);
    }

    #[test]
    fn an_absent_device_profile_flag_resolves_to_nothing_at_all() {
        let resolved = resolve(vec![layer(Source::User, &[("FFlagUnrelated", "true")])]);
        assert_eq!(device_profile_from_resolved(&resolved), None);
    }

    #[test]
    fn the_pc_identity_is_reachable_through_the_flag_layer_by_its_cordial_key() {
        let resolved = resolve(vec![layer(
            Source::User,
            &[(DEVICE_PROFILE_KEY, "pc-windows-11")],
        )]);
        assert_eq!(
            device_profile_from_resolved(&resolved),
            Some(DeviceProfile::PcWindows11)
        );
    }

    #[test]
    fn the_users_flag_file_beats_a_plugin_asking_for_the_other_identity() {
        let resolved = resolve(vec![
            layer(
                Source::Plugin("fps".into()),
                &[(DEVICE_PROFILE_KEY, "pc-windows-11")],
            ),
            layer(Source::User, &[(DEVICE_PROFILE_KEY, "android-tablet")]),
        ]);
        assert_eq!(
            device_profile_from_resolved(&resolved),
            Some(DeviceProfile::AndroidTablet)
        );
    }

    #[test]
    fn the_environment_variable_is_the_one_that_actually_reaches_the_engine_today() {
        let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());

        std::env::set_var(DEVICE_PROFILE_ENV, "pc-windows-11");
        assert_eq!(device_profile(), DeviceProfile::PcWindows11);

        std::env::set_var(DEVICE_PROFILE_ENV, "roblox-app");
        assert_eq!(device_profile(), DeviceProfile::RobloxApp);

        std::env::set_var(DEVICE_PROFILE_ENV, "amiga-500");
        assert_eq!(device_profile(), DeviceProfile::PcWindows11);

        std::env::remove_var(DEVICE_PROFILE_ENV);
    }

    pub(crate) static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    pub(crate) fn scratch(tag: &str) -> (PathBuf, std::sync::MutexGuard<'static, ()>) {
        let guard = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("cordial-flags-test-{tag}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::env::remove_var("CORDIAL_FLAGS");
        std::env::set_var("XDG_CONFIG_HOME", root.join("config"));
        std::env::set_var("XDG_DATA_HOME", root.join("data"));
        std::env::set_var("CORDIAL_DATA_DIR", &root);
        (root, guard)
    }

    fn scratch_plugin_dir(tag: &str) -> (PathBuf, std::sync::MutexGuard<'static, ()>) {
        let guard = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("cordial-flags-plugin-write-test-{tag}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::env::set_var("CORDIAL_PLUGIN_DIR", &root);
        (root, guard)
    }

    #[test]
    fn a_plugin_can_write_its_own_flags_layer_and_read_it_back() {
        let (root, _g) = scratch_plugin_dir("roundtrip");
        let values: BTreeMap<String, String> = [("FFlagFoo".to_string(), "true".to_string())]
            .into_iter()
            .collect();
        write_plugin_layer("tuner", &values).unwrap();

        let layer = read_layer(
            &root.join("tuner/flags.json"),
            Source::Plugin("tuner".into()),
        )
        .expect("the written file should read back");
        assert_eq!(layer.values["FFlagFoo"], "true");
    }

    #[test]
    fn writing_a_plugins_flags_replaces_rather_than_merges() {
        let (root, _g) = scratch_plugin_dir("replace");
        let first: BTreeMap<String, String> = [
            ("FFlagA".to_string(), "true".to_string()),
            ("FFlagStale".to_string(), "true".to_string()),
        ]
        .into_iter()
        .collect();
        write_plugin_layer("tuner", &first).unwrap();
        let second: BTreeMap<String, String> = [("FFlagA".to_string(), "false".to_string())]
            .into_iter()
            .collect();
        write_plugin_layer("tuner", &second).unwrap();

        let layer = read_layer(
            &root.join("tuner/flags.json"),
            Source::Plugin("tuner".into()),
        )
        .unwrap();
        assert_eq!(layer.values["FFlagA"], "false");
        assert!(
            layer.values.get("FFlagStale").is_none(),
            "{:?}",
            layer.values
        );
    }

    #[test]
    fn a_plugin_id_that_is_not_valid_is_refused_rather_than_used_as_a_path() {
        let (_root, _g) = scratch_plugin_dir("bad-id");
        let values = BTreeMap::new();
        for bad in ["..", "../../etc", "a/b", "/etc/passwd"] {
            assert!(
                write_plugin_layer(bad, &values).is_err(),
                "{bad:?} should be refused"
            );
        }
    }

    #[test]
    fn an_oversized_flags_layer_is_refused() {
        let (_root, _g) = scratch_plugin_dir("oversized");
        let huge: BTreeMap<String, String> = [(
            "FFlagHuge".to_string(),
            "x".repeat(MAX_PLUGIN_FLAGS_BYTES + 1),
        )]
        .into_iter()
        .collect();
        assert!(write_plugin_layer("tuner", &huge).is_err());
    }

    #[test]
    fn one_plugins_write_does_not_touch_another_plugins_flags_json() {
        let (root, _g) = scratch_plugin_dir("isolation");
        let a: BTreeMap<String, String> = [("FFlagA".to_string(), "true".to_string())]
            .into_iter()
            .collect();
        let b: BTreeMap<String, String> = [("FFlagB".to_string(), "true".to_string())]
            .into_iter()
            .collect();
        write_plugin_layer("plugin-a", &a).unwrap();
        write_plugin_layer("plugin-b", &b).unwrap();

        let layer_a = read_layer(
            &root.join("plugin-a/flags.json"),
            Source::Plugin("plugin-a".into()),
        )
        .unwrap();
        let layer_b = read_layer(
            &root.join("plugin-b/flags.json"),
            Source::Plugin("plugin-b".into()),
        )
        .unwrap();
        assert!(layer_a.values.get("FFlagB").is_none());
        assert!(layer_b.values.get("FFlagA").is_none());
    }

    #[test]
    fn a_user_plugin_cannot_shadow_a_first_party_id() {
        let (root, _g) = scratch("shadow");
        let sys = root.join("sys");
        let usr = root.join("usr");
        std::fs::create_dir_all(sys.join("studio-links")).unwrap();
        std::fs::create_dir_all(usr.join("studio-links")).unwrap();
        std::fs::create_dir_all(usr.join("mine")).unwrap();
        std::fs::write(
            sys.join("studio-links/flags.json"),
            r#"{"FFlagFirstParty":"true"}"#,
        )
        .unwrap();
        std::fs::write(
            usr.join("studio-links/flags.json"),
            r#"{"FFlagImposter":"true"}"#,
        )
        .unwrap();
        std::fs::write(usr.join("mine/flags.json"), r#"{"FFlagMine":"true"}"#).unwrap();

        unsafe {
            std::env::set_var("CORDIAL_SYSTEM_PLUGIN_DIR", &sys);
            std::env::set_var("CORDIAL_PLUGIN_DIR", &usr);
        }

        let resolved = resolve(collect());

        unsafe {
            std::env::remove_var("CORDIAL_SYSTEM_PLUGIN_DIR");
            std::env::remove_var("CORDIAL_PLUGIN_DIR");
        }
        assert!(
            resolved.contains_key("FFlagFirstParty"),
            "the system plugin should load"
        );
        assert!(
            !resolved.contains_key("FFlagImposter"),
            "a user plugin must not take a first-party id"
        );
        assert!(
            resolved.contains_key("FFlagMine"),
            "a user plugin with its own id still loads"
        );
    }
}

#[cfg(test)]
mod performance_tests {
    use super::*;

    #[test]
    fn balanced_changes_nothing_at_all() {
        assert!(performance_flags(Performance::Balanced, 8).is_empty());
        assert_eq!(Performance::default(), Performance::Balanced);
    }

    #[test]
    fn throughput_scales_with_cores_and_caps_the_async_floor() {
        let small = performance_flags(Performance::Throughput, 2);
        let big = performance_flags(Performance::Throughput, 16);
        let get = |v: &[(String, String)], k: &str| {
            v.iter()
                .find(|(a, _)| a == k)
                .map(|(_, b)| b.clone())
                .unwrap()
        };
        assert_eq!(get(&small, "FIntTaskSchedulerAutoThreadLimit"), "2");
        assert_eq!(get(&big, "FIntTaskSchedulerAutoThreadLimit"), "16");

        assert_eq!(
            get(&small, "FIntTaskSchedulerAsyncTasksMinimumThreadCount"),
            "2"
        );
        assert_eq!(
            get(&big, "FIntTaskSchedulerAsyncTasksMinimumThreadCount"),
            "3"
        );
    }

    #[test]
    fn a_machine_reporting_no_cores_still_gets_a_usable_number() {
        let v = performance_flags(Performance::Throughput, 0);
        for (k, val) in &v {
            if k.starts_with("FInt") && k != "FIntTaskSchedulerThreadMin" {
                assert_ne!(val, "0", "{k} sizes a pool and must not be zero");
            }
        }
        let min = v
            .iter()
            .find(|(k, _)| k == "FIntTaskSchedulerThreadMin")
            .unwrap();
        assert_eq!(min.1, "0", "the floor stays zero on purpose");
    }

    #[test]
    fn physical_cores_is_at_least_one_and_no_more_than_the_thread_count() {
        let p = physical_cores();
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        assert!(p >= 1, "{p}");
        assert!(p <= threads, "physical {p} cannot exceed threads {threads}");
    }
}

#[cfg(test)]
mod frame_rate_limit_tests {
    use super::*;

    #[test]
    fn display_is_the_default_and_sets_nothing() {
        assert_eq!(FrameRateLimit::default(), FrameRateLimit::Display);
        assert!(frame_rate_limit_flags(FrameRateLimit::Display).is_empty());
    }

    #[test]
    fn display_follows_a_fast_display_and_leaves_a_sixty_hertz_one_alone() {
        let target = |hz| frame_rate_limit_flags_for(FrameRateLimit::Display, hz);
        assert_eq!(
            target(Some(120.0)),
            vec![("DFIntTaskSchedulerTargetFps".to_string(), "120".to_string())],
            "a 120 Hz output must not stay at the engine's 60"
        );

        assert!(target(Some(60.0)).is_empty());
        assert!(target(None).is_empty());

        assert_eq!(
            frame_rate_limit_flags_for(FrameRateLimit::Cap(90), Some(144.0)),
            vec![("DFIntTaskSchedulerTargetFps".to_string(), "90".to_string())]
        );
    }

    #[test]
    fn a_cap_sets_exactly_the_target_fps_flag() {
        let v = frame_rate_limit_flags(FrameRateLimit::Cap(120));
        assert_eq!(
            v,
            vec![("DFIntTaskSchedulerTargetFps".to_string(), "120".to_string())]
        );
    }

    #[test]
    fn parse_recognises_every_spelling_the_setting_and_env_var_use() {
        assert_eq!(FrameRateLimit::parse(""), Some(FrameRateLimit::Display));
        assert_eq!(
            FrameRateLimit::parse("display"),
            Some(FrameRateLimit::Display)
        );
        assert_eq!(FrameRateLimit::parse("Auto"), Some(FrameRateLimit::Display));
        assert_eq!(FrameRateLimit::parse("120"), Some(FrameRateLimit::Cap(120)));
        assert_eq!(FrameRateLimit::parse(" 90 "), Some(FrameRateLimit::Cap(90)));
        assert_eq!(FrameRateLimit::parse("240"), Some(FrameRateLimit::Cap(240)));
    }

    #[test]
    fn the_shells_words_are_the_runtimes_words() {
        let shell = [
            ("display", FrameRateLimit::Display),
            ("90", FrameRateLimit::Cap(90)),
            ("120", FrameRateLimit::Cap(120)),
            ("144", FrameRateLimit::Cap(144)),
            ("165", FrameRateLimit::Cap(165)),
            ("240", FrameRateLimit::Cap(240)),
        ];
        for (word, want) in shell {
            assert_eq!(FrameRateLimit::parse(word), Some(want), "{word}");
        }
    }

    #[test]
    fn there_is_no_unlimited_spelling() {
        for word in ["unlimited", "uncapped", "off", "9999.5", "inf"] {
            assert_eq!(FrameRateLimit::parse(word), None, "{word}");
        }
    }

    #[test]
    fn a_zero_or_negative_cap_is_not_a_real_choice() {
        assert_eq!(FrameRateLimit::parse("0"), None);
        assert_eq!(FrameRateLimit::parse("-30"), None);
        assert_eq!(FrameRateLimit::parse("not-a-number"), None);
    }

    #[test]
    fn a_live_choice_beats_the_environment_and_reports_whether_it_changed_anything() {
        let (_root, _g) = super::tests::scratch("frame-rate-limit-live");
        std::env::set_var(FRAME_RATE_LIMIT_ENV, "144");
        assert!(
            set_live_frame_rate_limit(None) == false,
            "clearing nothing changes nothing"
        );
        assert_eq!(frame_rate_limit(), FrameRateLimit::Cap(144));

        assert!(
            set_live_frame_rate_limit(Some(FrameRateLimit::Cap(240))),
            "144 to 240 is a change"
        );
        assert_eq!(frame_rate_limit(), FrameRateLimit::Cap(240));
        assert_eq!(
            frame_rate_limit_flags(frame_rate_limit()),
            vec![("DFIntTaskSchedulerTargetFps".to_string(), "240".to_string())]
        );

        assert!(
            !set_live_frame_rate_limit(Some(FrameRateLimit::Cap(240))),
            "the same choice again is not"
        );

        assert!(
            set_live_frame_rate_limit(Some(FrameRateLimit::Display)),
            "back to the display is a change"
        );
        assert_eq!(
            frame_rate_limit(),
            FrameRateLimit::Display,
            "and it beats the environment's 144"
        );
        assert!(frame_rate_limit_flags(frame_rate_limit()).is_empty());

        set_live_frame_rate_limit(None);
        std::env::remove_var(FRAME_RATE_LIMIT_ENV);
    }

    #[test]
    fn the_environment_variable_wins_over_the_flag_layer_which_wins_over_the_default() {
        let (root, _g) = super::tests::scratch("frame-rate-limit-precedence");
        std::env::set_var("CORDIAL_DATA_DIR", &root);
        std::env::remove_var(FRAME_RATE_LIMIT_ENV);
        assert_eq!(
            frame_rate_limit(),
            FrameRateLimit::Display,
            "nothing set anywhere"
        );

        let data_root = crate::data::root();
        std::fs::create_dir_all(&data_root).unwrap();
        write_user_layer(
            &data_root,
            &[(FRAME_RATE_LIMIT_KEY.to_string(), "144".to_string())]
                .into_iter()
                .collect(),
        )
        .unwrap();
        assert_eq!(
            frame_rate_limit(),
            FrameRateLimit::Cap(144),
            "the flag layer should be read once the env var is absent"
        );

        std::env::set_var(FRAME_RATE_LIMIT_ENV, "165");
        assert_eq!(
            frame_rate_limit(),
            FrameRateLimit::Cap(165),
            "the environment must win over a flags.json entry, the same order \
             performance() and resolve_present_mode() already use"
        );

        std::env::remove_var(FRAME_RATE_LIMIT_ENV);
        std::env::remove_var("CORDIAL_DATA_DIR");
    }

    #[test]
    fn an_unparseable_env_value_falls_back_to_display_rather_than_the_flag_layer() {
        let _g = super::tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var(FRAME_RATE_LIMIT_ENV, "quite fast please");
        assert_eq!(frame_rate_limit(), FrameRateLimit::Display);
        std::env::remove_var(FRAME_RATE_LIMIT_ENV);
    }

    #[test]
    fn the_settings_row_beats_a_plugin_and_display_leaves_the_plugin_alone() {
        let (root, _g) = super::tests::scratch("frame-rate-limit-vs-plugin");
        std::env::set_var("CORDIAL_DATA_DIR", &root);
        let plugins = root.join("plugins");
        std::fs::create_dir_all(plugins.join("cap-plugin")).unwrap();
        std::fs::write(
            plugins.join("cap-plugin/flags.json"),
            r#"{"DFIntTaskSchedulerTargetFps": 240}"#,
        )
        .unwrap();
        std::env::set_var("CORDIAL_PLUGIN_DIR", &plugins);

        std::env::set_var(FRAME_RATE_LIMIT_ENV, "display");
        let resolved = resolve(collect());
        assert_eq!(resolved["DFIntTaskSchedulerTargetFps"].value, "240");
        assert_eq!(
            resolved["DFIntTaskSchedulerTargetFps"].source,
            Source::Plugin("cap-plugin".into())
        );

        std::env::set_var(FRAME_RATE_LIMIT_ENV, "120");
        let resolved = resolve(collect());
        assert_eq!(
            resolved["DFIntTaskSchedulerTargetFps"].value, "120",
            "the row is the user's choice"
        );
        assert_eq!(
            resolved["DFIntTaskSchedulerTargetFps"].source,
            Source::FrameRateLimit
        );
        assert_eq!(
            resolved["DFIntTaskSchedulerTargetFps"].overridden,
            vec![(Source::Plugin("cap-plugin".into()), "240".to_string())],
            "and the report can say what it displaced"
        );

        std::env::remove_var(FRAME_RATE_LIMIT_ENV);
        std::env::remove_var("CORDIAL_PLUGIN_DIR");
        std::env::remove_var("CORDIAL_DATA_DIR");
    }

    #[test]
    fn collect_includes_the_frame_rate_limit_layer_and_the_user_still_wins() {
        let (root, _g) = super::tests::scratch("frame-rate-limit-collect");
        std::env::set_var("CORDIAL_DATA_DIR", &root);
        std::env::set_var(FRAME_RATE_LIMIT_ENV, "90");

        let resolved = resolve(collect());
        assert_eq!(resolved["DFIntTaskSchedulerTargetFps"].value, "90");
        assert_eq!(
            resolved["DFIntTaskSchedulerTargetFps"].source,
            Source::FrameRateLimit
        );

        let data_root = crate::data::root();
        std::fs::create_dir_all(&data_root).unwrap();
        write_user_layer(
            &data_root,
            &[("DFIntTaskSchedulerTargetFps".to_string(), "30".to_string())]
                .into_iter()
                .collect(),
        )
        .unwrap();
        let resolved = resolve(collect());
        assert_eq!(resolved["DFIntTaskSchedulerTargetFps"].value, "30");
        assert_eq!(resolved["DFIntTaskSchedulerTargetFps"].source, Source::User);

        std::env::remove_var(FRAME_RATE_LIMIT_ENV);
        std::env::remove_var("CORDIAL_DATA_DIR");
    }
}
