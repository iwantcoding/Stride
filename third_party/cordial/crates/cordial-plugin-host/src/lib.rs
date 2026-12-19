use cordial_plugins::broker::Broker;
use cordial_plugins::capability::Capability;
use cordial_plugins::core_events::{self, CoreEvent};
use cordial_plugins::events::EventRegistry;
use cordial_plugins::host::{
    authorise, kill_process_group, Delivered, Plugin as PluginProc, Pump, Writer,
};
use cordial_plugins::preferences;
use cordial_plugins::presence::{DiscordPresence, PresencePayload};
use cordial_plugins::protocol::{Push, Request, Response};
use cordial_plugins::settings::{self, Store};
use cordial_plugins::{denials, enablement, grants, manifest, notify, urlopen};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagEntry {
    pub key: String,
    pub value: String,

    pub source: String,
}

pub trait HostEnv: Send + Sync + 'static {
    fn profile(&self) -> PathBuf;

    fn plugin_dirs(&self) -> Vec<PathBuf>;

    fn resolved_flags(&self) -> Vec<FlagEntry>;

    fn write_plugin_flags(&self, id: &str, values: &BTreeMap<String, String>)
        -> Result<(), String>;

    fn session_state(&self) -> cordial_plugins::state::SessionState;

    fn register_overlay(&self, id: &str, dir: PathBuf);
    fn unregister_overlay(&self, id: &str);

    fn mirror_core_event(&self, name: &str, payload: &serde_json::Value);
}

static ENV: OnceLock<Box<dyn HostEnv>> = OnceLock::new();

pub fn install(env: Box<dyn HostEnv>) -> bool {
    ENV.set(env).is_ok()
}

fn env() -> &'static dyn HostEnv {
    ENV.get()
        .map(|b| b.as_ref())
        .expect("cordial_plugin_host::install must be called before the plugin host is used")
}

struct Listener {
    pump: Arc<Pump>,
    granted: BTreeSet<Capability>,
}

struct RunningPlugin {
    pid: u32,

    snapshot: cordial_plugins::reconcile::Snapshot,
}

#[derive(Clone)]
struct Shared {
    events: Arc<Mutex<EventRegistry>>,

    writers: Arc<Mutex<BTreeMap<String, Writer>>>,

    listeners: Arc<Mutex<BTreeMap<String, Listener>>>,

    running: Arc<Mutex<BTreeMap<String, RunningPlugin>>>,

    stopping: Arc<Mutex<BTreeSet<String>>>,

    blocked: Arc<Mutex<BTreeMap<String, BlockedEntry>>>,

    updating: Arc<Mutex<BTreeSet<String>>>,
}

struct BlockedEntry {
    blocked: cordial_plugins::reconcile::Blocked,

    announced: bool,
}

enum Spawn {
    Started,

    Failed {
        kind: cordial_plugins::reconcile::BlockKind,
        detail: String,
    },
}

impl Shared {
    fn new() -> Self {
        Shared {
            events: Arc::new(Mutex::new(EventRegistry::new())),
            writers: Arc::new(Mutex::new(BTreeMap::new())),
            listeners: Arc::new(Mutex::new(BTreeMap::new())),
            running: Arc::new(Mutex::new(BTreeMap::new())),
            stopping: Arc::new(Mutex::new(BTreeSet::new())),
            blocked: Arc::new(Mutex::new(BTreeMap::new())),
            updating: Arc::new(Mutex::new(BTreeSet::new())),
        }
    }
}

static SHARED: OnceLock<Shared> = OnceLock::new();

fn shared() -> &'static Shared {
    SHARED.get_or_init(Shared::new)
}

pub fn start_all() -> usize {
    let mut found = manifest::discover(&manifest::system_plugin_root());
    let builtin = found.len();
    for plugin in manifest::discover(&manifest::plugin_root()) {
        let id = plugin.manifest.id.clone();
        if found.iter().any(|p| p.manifest.id == id) {
            println!(
                "  plugin {id}: a built-in already has this id, so the copy at {} is not used",
                plugin.dir.display()
            );
            continue;
        }
        found.push(plugin);
    }
    if builtin > 0 {
        println!(
            "  plugins: {builtin} built-in, {} installed",
            found.len() - builtin
        );
    }

    for plugin in manifest::discover_unpacked() {
        let id = plugin.manifest.id.clone();
        if found.iter().any(|p| p.manifest.id == id) {
            println!(
                "  plugin {id}: an installed plugin already has this id, so the unpacked copy \
                 at {} is not used",
                plugin.dir.display()
            );
            continue;
        }
        found.push(plugin);
    }
    if found.is_empty() {
        return 0;
    }

    let profile = env().profile();
    let grants_path = grants::path_in(&profile);

    let health_path = cordial_plugins::health::path_in(&profile);
    let approved = grants::load(&grants_path);
    let store = Store::new(&profile);

    let shared = shared().clone();
    let mut started = 0usize;

    for plugin in found {
        let id = plugin.manifest.id.clone();

        if !enabled_in_profile(&profile, &id) {
            println!("  plugin {id}: disabled in Settings, not started");
            continue;
        }

        if !plugin.has_code() {
            println!("  plugin {id}: data only, nothing to start");
            continue;
        }

        let granted = approved.get(&id).cloned().unwrap_or_default();

        let withheld: Vec<_> = plugin
            .requested
            .iter()
            .filter(|c| !granted.contains(c))
            .copied()
            .collect();
        if !withheld.is_empty() {
            let names: Vec<_> = withheld.iter().map(|c| c.name()).collect();
            println!("  plugin {id}: not granted {}", names.join(", "));
        }
        if granted.is_empty() {
            println!("  plugin {id}: no capabilities granted, not started");
            continue;
        }

        let unpacked = manifest::unpacked_dirs().iter().any(|d| *d == plugin.dir);
        let want = cordial_plugins::reconcile::Desired {
            fingerprint: cordial_plugins::reconcile::fingerprint_of(&plugin),
            plugin: plugin.clone(),
            granted: granted.clone(),
        };
        let outcome = spawn_one(
            &plugin,
            granted.clone(),
            granted,
            unpacked,
            &grants_path,
            &health_path,
            &store,
            &shared,
        );
        if settle(
            &shared,
            &want,
            outcome,
            unpacked,
            std::time::Instant::now(),
            &|line| println!("{line}"),
        ) {
            started += 1;
        }
    }
    announce_waiting(&shared, &|line| println!("{line}"));
    started
}

fn settle(
    shared: &Shared,
    want: &cordial_plugins::reconcile::Desired,
    outcome: Spawn,
    unpacked: bool,
    now: std::time::Instant,
    say: &dyn Fn(&str),
) -> bool {
    use cordial_plugins::reconcile::{BlockKind, Blocked};
    let id = want.plugin.manifest.id.clone();
    match outcome {
        Spawn::Started => {
            shared
                .blocked
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&id);
            shared
                .updating
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&id);
            true
        }
        Spawn::Failed { kind, detail } => {
            if unpacked {
                say(&format!("  plugin {id}: {detail}"));
                return false;
            }
            let mut map = shared.blocked.lock().unwrap_or_else(|e| e.into_inner());
            let blocked =
                Blocked::record(kind.clone(), map.get(&id).map(|e| &e.blocked), want, now);
            match kind {
                BlockKind::RuntimeMissing => {}
                BlockKind::Permanent => say(&format!(
                    "  plugin {id}: {detail}; not retrying until its files or grant change"
                )),
                BlockKind::Transient => {
                    say(&format!("  plugin {id}: {detail}; retrying in {}s", blocked.wait().as_secs()))
                }
                BlockKind::NeedsApproval => say(&format!(
                    "  plugin {id}: {detail}; not running it until that is approved in Settings or its files change"
                )),
            }
            map.insert(
                id,
                BlockedEntry {
                    blocked,
                    announced: false,
                },
            );
            false
        }
    }
}

fn announce_waiting(shared: &Shared, say: &dyn Fn(&str)) {
    use cordial_plugins::reconcile::BlockKind;
    let mut map = shared.blocked.lock().unwrap_or_else(|e| e.into_inner());
    let waiting = |e: &BlockedEntry| *e.blocked.kind() == BlockKind::RuntimeMissing;
    if !map.values().any(|e| waiting(e) && !e.announced) {
        return;
    }
    let ids: Vec<String> = map
        .iter()
        .filter(|(_, e)| waiting(e))
        .map(|(id, _)| id.clone())
        .collect();
    for e in map.values_mut() {
        e.announced = true;
    }
    let how = if cordial_plugins::sandbox::in_flatpak() {
        "Open Settings \u{2192} Plugins and use Download to fetch it"
    } else {
        "Install your distribution's `deno` package, or from https://deno.com"
    };
    say(&format!(
        "  plugins waiting for Deno (plugins are Deno programs, ADR-008): {}. {how}; they start by themselves within a few seconds of it appearing, no restart needed.",
        ids.join(", ")
    ));
}

#[allow(clippy::too_many_arguments)]
fn spawn_one(
    plugin: &manifest::Plugin,
    effective_granted: BTreeSet<Capability>,
    tracked_granted: BTreeSet<Capability>,
    unpacked: bool,
    grants_path: &Path,
    health_path: &Path,
    store: &Store,
    shared: &Shared,
) -> Spawn {
    use cordial_plugins::reconcile::BlockKind;
    let id = plugin.manifest.id.clone();
    let entry = match plugin.entry_path() {
        Ok(e) => e,
        Err(e) => {
            let detail = e.to_string();
            let _ = cordial_plugins::health::record(health_path, &id, &detail);
            return Spawn::Failed {
                kind: BlockKind::Permanent,
                detail,
            };
        }
    };
    match PluginProc::spawn_with(&id, &entry, unpacked) {
        Ok(mut proc) => {
            let pid = proc.pid();

            let _ = proc.push(&settings::init_push(
                Some(store),
                &plugin.manifest.preferences,
                &id,
                &effective_granted,
            ));

            shared
                .writers
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(id.clone(), proc.writer());

            shared
                .listeners
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(
                    id.clone(),
                    Listener {
                        pump: Arc::new(Pump::start(proc.writer())),
                        granted: effective_granted.clone(),
                    },
                );

            shared
                .running
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(
                    id.clone(),
                    RunningPlugin {
                        pid,
                        snapshot: cordial_plugins::reconcile::Snapshot {
                            fingerprint: cordial_plugins::reconcile::fingerprint_of(plugin),
                            granted: tracked_granted,
                            version: plugin.manifest.version.clone(),
                        },
                    },
                );

            let mut broker = Broker::new();
            broker.grant(&id, effective_granted);
            let store = store.clone();
            let shared = shared.clone();
            let plugin_dir = plugin.dir.clone();
            let declared = plugin.manifest.preferences.clone();
            let grants_path = grants_path.to_path_buf();
            std::thread::Builder::new()
                .name(format!("plugin:{id}"))
                .spawn(move || {
                    serve(
                        proc,
                        broker,
                        store,
                        shared,
                        plugin_dir,
                        declared,
                        grants_path,
                    )
                })
                .ok();
            println!("  plugin {id}: started");

            let _ = cordial_plugins::health::clear(health_path, &id);
            Spawn::Started
        }
        Err(e) => {
            let missing = e.kind() == std::io::ErrorKind::NotFound
                && !cordial_plugins::sandbox::interpreter_present();
            let (kind, detail) = if missing {
                let how = if cordial_plugins::sandbox::in_flatpak() {
                    "Open Settings \u{2192} Plugins and use Download to fetch it"
                } else {
                    "Install your distribution's `deno` package, or from https://deno.com"
                };
                (
                    BlockKind::RuntimeMissing,
                    format!(
                        "Deno is not installed; plugins are Deno programs (ADR-008). {how}; this plugin starts by itself once it is there."
                    ),
                )
            } else {
                (BlockKind::Transient, format!("could not start: {e}"))
            };
            let _ = cordial_plugins::health::record(health_path, &id, &detail);
            Spawn::Failed { kind, detail }
        }
    }
}

pub fn register_static_overlays() -> usize {
    let profile = env().profile();
    let mut claimed: std::collections::BTreeSet<String> = Default::default();
    let mut registered = 0usize;
    for root in env().plugin_dirs() {
        for plugin in manifest::discover(&root) {
            let id = plugin.manifest.id.clone();
            if !claimed.insert(id.clone()) {
                continue;
            }
            if !enabled_in_profile(&profile, &id) {
                continue;
            }
            let overlay = plugin.dir.join("overlay");
            if !overlay.is_dir() {
                continue;
            }
            env().register_overlay(&id, overlay);
            registered += 1;
        }
    }
    registered
}

fn enabled_in_profile(profile_dir: &std::path::Path, id: &str) -> bool {
    enablement::is_enabled(profile_dir, id)
}

pub fn start_reconciler() {
    if std::env::var("CORDIAL_PLUGIN_RECONCILE").as_deref() == Ok("0") {
        println!("  plugins: hot-swap reconciler disabled (CORDIAL_PLUGIN_RECONCILE=0)");
        return;
    }

    let interval_ms: u64 = std::env::var("CORDIAL_PLUGIN_RECONCILE_INTERVAL_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    let system_root = manifest::system_plugin_root();
    let user_root = manifest::plugin_root();
    let profile = env().profile();
    let grants_path = grants::path_in(&profile);
    let health_path = cordial_plugins::health::path_in(&profile);
    let store = Store::new(&profile);
    let shared = shared().clone();
    std::thread::Builder::new()
        .name("plugin-reconcile".into())
        .spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(interval_ms));
            reconcile_tick(
                &system_root,
                &user_root,
                &profile,
                &grants_path,
                &health_path,
                &store,
                &shared,
            );
        })
        .ok();
}

fn reconcile_tick(
    system_root: &Path,
    user_root: &Path,
    profile: &Path,
    grants_path: &Path,
    health_path: &Path,
    store: &Store,
    shared: &Shared,
) {
    reconcile_tick_with(
        system_root,
        user_root,
        profile,
        &Hooks {
            runtime_present: &cordial_plugins::sandbox::interpreter_present,
            spawn: &|plugin, effective, tracked| {
                spawn_one(
                    plugin,
                    effective,
                    tracked,
                    false,
                    grants_path,
                    health_path,
                    store,
                    shared,
                )
            },
            say: &|line| println!("{line}"),
            now: &std::time::Instant::now,
            health: &|id, message| {
                let _ = match message {
                    Some(m) => cordial_plugins::health::record(health_path, id, m),
                    None => cordial_plugins::health::clear(health_path, id),
                };
            },
        },
        shared,
    );
}

type SpawnHook<'a> =
    dyn Fn(&manifest::Plugin, BTreeSet<Capability>, BTreeSet<Capability>) -> Spawn + 'a;

struct Hooks<'a> {
    runtime_present: &'a dyn Fn() -> bool,
    spawn: &'a SpawnHook<'a>,
    say: &'a dyn Fn(&str),

    now: &'a dyn Fn() -> std::time::Instant,

    health: &'a dyn Fn(&str, Option<&str>),
}

fn wait_for_approval(want: &cordial_plugins::reconcile::Desired, shared: &Shared, hooks: &Hooks) {
    let detail =
        cordial_plugins::reconcile::approval_message(&want.plugin.requested, &want.granted);
    (hooks.health)(&want.plugin.manifest.id, Some(&detail));
    settle(
        shared,
        want,
        Spawn::Failed {
            kind: cordial_plugins::reconcile::BlockKind::NeedsApproval,
            detail,
        },
        false,
        (hooks.now)(),
        hooks.say,
    );
}

fn reconcile_tick_with(
    system_root: &Path,
    user_root: &Path,
    profile: &Path,
    hooks: &Hooks,
    shared: &Shared,
) {
    {
        let running = shared.running.lock().unwrap_or_else(|e| e.into_inner());
        let stopping = shared.stopping.lock().unwrap_or_else(|e| e.into_inner());
        for id in stopping.iter() {
            if let Some(r) = running.get(id) {
                kill_process_group(r.pid);
            }
        }
    }

    let mut desired = cordial_plugins::reconcile::desired_state(system_root, user_root, profile);
    let mut previous: BTreeMap<String, cordial_plugins::reconcile::Snapshot> = shared
        .running
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(id, running)| (id.clone(), running.snapshot.clone()))
        .collect();

    let busy = shared
        .stopping
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if !busy.is_empty() {
        previous.retain(|id, _| !busy.contains(id));
        desired.retain(|id, _| !busy.contains(id));
    }

    let dropped: Vec<String> = {
        let mut blocked = shared.blocked.lock().unwrap_or_else(|e| e.into_inner());
        let gone = blocked
            .iter()
            .filter(|(id, e)| {
                !desired.contains_key(*id)
                    && *e.blocked.kind() == cordial_plugins::reconcile::BlockKind::NeedsApproval
            })
            .map(|(id, _)| id.clone())
            .collect();
        blocked.retain(|id, _| desired.contains_key(id));
        gone
    };

    for id in &dropped {
        (hooks.health)(id, None);
    }
    shared
        .updating
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|id| desired.contains_key(id) || busy.contains(id));

    let mut runtime_seen: Option<bool> = None;
    let mut runtime_present = || *runtime_seen.get_or_insert_with(|| (hooks.runtime_present)());

    for (id, change) in cordial_plugins::reconcile::diff(&previous, &desired) {
        match change {
            cordial_plugins::reconcile::Change::Start => {
                let Some(want) = desired.get(&id) else {
                    continue;
                };

                let retry = shared
                    .blocked
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(&id)
                    .is_none_or(|e| {
                        e.blocked
                            .allows_retry(want, &mut runtime_present, (hooks.now)())
                    });
                if !retry {
                    continue;
                }

                let effective = if shared
                    .updating
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .contains(&id)
                {
                    let narrowed = cordial_plugins::reconcile::intersect_for_restart(
                        &want.granted,
                        &want.plugin.requested,
                    );
                    if narrowed.is_empty() {
                        wait_for_approval(want, shared, hooks);
                        continue;
                    }
                    narrowed
                } else {
                    want.granted.clone()
                };
                (hooks.say)(&format!(
                    "  plugin {id}: now wanted (installed, enabled or granted while running), starting"
                ));
                let outcome = (hooks.spawn)(&want.plugin, effective, want.granted.clone());
                settle(shared, want, outcome, false, (hooks.now)(), hooks.say);
            }
            cordial_plugins::reconcile::Change::Stop => {
                stop_one(
                    &id,
                    shared,
                    "no longer wanted (removed, disabled, or nothing left granted)",
                );
            }
            cordial_plugins::reconcile::Change::Restart {
                from_version,
                to_version,
            } => {
                let Some(want) = desired.get(&id) else {
                    continue;
                };
                let reason = match (&from_version, &to_version) {
                    (Some(from), Some(to)) if from != to => format!("updated {from} \u{2192} {to}"),
                    _ => "updated (content changed)".to_string(),
                };

                shared
                    .updating
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(id.clone());
                if !stop_one(&id, shared, &reason) {
                    continue;
                }

                let effective = cordial_plugins::reconcile::intersect_for_restart(
                    &want.granted,
                    &want.plugin.requested,
                );
                if effective.is_empty() {
                    wait_for_approval(want, shared, hooks);
                    continue;
                }
                let outcome = (hooks.spawn)(&want.plugin, effective, want.granted.clone());
                settle(shared, want, outcome, false, (hooks.now)(), hooks.say);
            }
            cordial_plugins::reconcile::Change::Regrant => {
                (hooks.say)(&format!(
                    "  plugin {id}: capability grant changed; already in effect for its next call"
                ));
            }
        }
    }
    announce_waiting(shared, hooks.say);
}

fn stop_one(id: &str, shared: &Shared, why: &str) -> bool {
    let pid = shared
        .running
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(id)
        .map(|r| r.pid);
    let Some(pid) = pid else {
        shared
            .stopping
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
        return true;
    };
    println!("  plugin {id}: {why}, stopping");
    shared
        .stopping
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id.to_string());
    kill_process_group(pid);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        if !shared
            .running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(id)
        {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    println!("  plugin {id}: still tearing down after 2s; retrying next tick");
    false
}

fn serve(
    mut proc: PluginProc,
    mut broker: Broker,
    store: Store,
    shared: Shared,
    plugin_dir: PathBuf,
    declared: Vec<preferences::Declaration>,
    grants_path: PathBuf,
) {
    let id = proc.id.clone();

    let mut presence = DiscordPresence::new();

    let mut grants_seen: Option<std::time::SystemTime> = None;
    let denials_path = denials::path_in(store.profile_dir());

    let mut denied_already: BTreeSet<Capability> = BTreeSet::new();
    while let Some(req) = proc.next_request() {
        let req = match req {
            Ok(r) => r,
            Err(e) => {
                println!("  plugin {id}: sent something unreadable ({e})");
                break;
            }
        };

        refresh_grant(&grants_path, &id, &mut broker, &shared, &mut grants_seen);
        let auth = authorise(&mut broker, &id, &req);
        if let Err(Response::Denied { capability, .. }) = &auth {
            if let Some(cap) = Capability::parse(capability) {
                if denied_already.insert(cap) {
                    if let Err(e) = denials::record(&denials_path, &id, cap) {
                        println!("  plugin {id}: could not record the {capability} denial: {e}");
                    }
                }
            }
        }
        let response = match auth {
            Err(refusal) => refusal,
            Ok(()) => dispatch(
                &id,
                &req,
                &store,
                &mut presence,
                &shared,
                &plugin_dir,
                &declared,
            ),
        };
        if proc.reply(&response).is_err() {
            break;
        }
    }

    shared
        .writers
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id);

    shared
        .listeners
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id);

    shared
        .running
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id);

    shared
        .stopping
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id);
    env().unregister_overlay(&id);
    proc.kill();
}

fn refresh_grant(
    grants_path: &Path,
    id: &str,
    broker: &mut Broker,
    shared: &Shared,
    last_seen: &mut Option<std::time::SystemTime>,
) {
    let modified = std::fs::metadata(grants_path)
        .and_then(|m| m.modified())
        .ok();
    if modified == *last_seen {
        return;
    }
    *last_seen = modified;
    let granted = grants::load(grants_path)
        .get(id)
        .cloned()
        .unwrap_or_default();
    broker.grant(id, granted.clone());
    if let Some(listener) = shared
        .listeners
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_mut(id)
    {
        listener.granted = granted;
    }
}

fn dispatch(
    id: &str,
    req: &Request,
    store: &Store,
    presence: &mut DiscordPresence,
    shared: &Shared,
    plugin_dir: &Path,
    declared: &[preferences::Declaration],
) -> Response {
    match req.method.as_str() {
        "settings.get" | "settings.set" => settings::serve(Some(store), id, req),

        "preferences.get" => {
            let prefs = preferences::Store::new(store.profile_dir());
            preferences::serve(Some(&prefs), declared, id, req)
        }

        "presence.set" => match PresencePayload::parse(&req.params) {
            Ok(payload) => respond(req.id, presence.set(&payload)),
            Err(message) => Response::Error {
                id: req.id,
                message,
            },
        },
        "presence.clear" => respond(req.id, presence.clear()),

        "lifecycle.subscribe" => Response::Ok {
            id: req.id,
            result: serde_json::Value::Null,
        },

        "state.get" => Response::Ok {
            id: req.id,
            result: serde_json::to_value(env().session_state()).unwrap_or(serde_json::Value::Null),
        },
        "flags.list" => {
            let list: Vec<_> = env()
                .resolved_flags()
                .into_iter()
                .map(|f| serde_json::json!({ "key": f.key, "value": f.value, "source": f.source }))
                .collect();
            Response::Ok {
                id: req.id,
                result: serde_json::Value::Array(list),
            }
        }
        "flags.get" => {
            let key = req
                .params
                .get("key")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let value = env()
                .resolved_flags()
                .into_iter()
                .find(|f| f.key == key)
                .map(|f| serde_json::json!({ "value": f.value, "source": f.source }));
            Response::Ok {
                id: req.id,
                result: value.unwrap_or(serde_json::Value::Null),
            }
        }
        "log.write" => {
            let msg = req
                .params
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            println!("  [{id}] {msg}");
            append_plugin_log(store.profile_dir(), id, msg);
            Response::Ok {
                id: req.id,
                result: serde_json::Value::Null,
            }
        }

        "notify.send" => {
            let summary = req.params.get("summary").and_then(|v| v.as_str());
            let body = req
                .params
                .get("body")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            match summary {
                Some(summary) => respond(req.id, notify::send(summary, body)),
                None => Response::Error {
                    id: req.id,
                    message: "notify.send needs a summary".into(),
                },
            }
        }
        "url.open" => match req.params.get("url").and_then(|v| v.as_str()) {
            Some(url) => respond(req.id, urlopen::open(url)),
            None => Response::Error {
                id: req.id,
                message: "url.open needs a url".into(),
            },
        },

        "assets.override" => {
            if req.params.get("clear").and_then(|v| v.as_bool()) == Some(true) {
                env().unregister_overlay(id);
                return Response::Ok {
                    id: req.id,
                    result: serde_json::Value::Null,
                };
            }
            let rel = req
                .params
                .get("dir")
                .and_then(|v| v.as_str())
                .unwrap_or("overlay");
            match resolve_within(plugin_dir, rel) {
                Ok(resolved) => {
                    let shown = resolved.display().to_string();
                    env().register_overlay(id, resolved);
                    Response::Ok {
                        id: req.id,
                        result: serde_json::json!({"registered": shown}),
                    }
                }
                Err(message) => Response::Error {
                    id: req.id,
                    message,
                },
            }
        }

        "flags.set" => {
            let Some(values) = req.params.get("values").and_then(|v| v.as_object()) else {
                return Response::Error {
                    id: req.id,
                    message: "flags.set needs a values object".into(),
                };
            };
            let flat: BTreeMap<String, String> = values
                .iter()
                .map(|(k, v)| {
                    let s = match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    (k.clone(), s)
                })
                .collect();
            respond(req.id, env().write_plugin_flags(id, &flat))
        }

        "events.declare" => match req.params.get("name").and_then(|v| v.as_str()) {
            Some(name) => {
                let mut events = shared.events.lock().unwrap_or_else(|e| e.into_inner());
                match events.declare(id, name) {
                    Ok(event_type) => Response::Ok {
                        id: req.id,
                        result: serde_json::json!({"type": event_type}),
                    },
                    Err(message) => Response::Error {
                        id: req.id,
                        message,
                    },
                }
            }
            None => Response::Error {
                id: req.id,
                message: "events.declare needs a name".into(),
            },
        },
        "events.subscribe" => match req.params.get("type").and_then(|v| v.as_str()) {
            Some(event_type) => {
                let mut events = shared.events.lock().unwrap_or_else(|e| e.into_inner());
                match events.subscribe(id, event_type) {
                    Ok(()) => Response::Ok {
                        id: req.id,
                        result: serde_json::Value::Null,
                    },
                    Err(message) => Response::Error {
                        id: req.id,
                        message,
                    },
                }
            }
            None => Response::Error {
                id: req.id,
                message: "events.subscribe needs a type".into(),
            },
        },
        "events.publish" => {
            let Some(event_type) = req.params.get("type").and_then(|v| v.as_str()) else {
                return Response::Error {
                    id: req.id,
                    message: "events.publish needs a type".into(),
                };
            };
            let subscribers = {
                let events = shared.events.lock().unwrap_or_else(|e| e.into_inner());
                if !events.may_publish(id, event_type) {
                    return Response::Error {
                        id: req.id,
                        message: format!(
                            "{id:?} may not publish on {event_type:?}; it must declare that type before publishing on it"
                        ),
                    };
                }
                events
                    .subscribers(event_type)
                    .into_iter()
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            };
            let payload = req
                .params
                .get("payload")
                .cloned()
                .unwrap_or(serde_json::Value::Null);

            let writers = shared.writers.lock().unwrap_or_else(|e| e.into_inner());
            for subscriber in subscribers {
                if let Some(writer) = writers.get(&subscriber) {
                    let _ = writer.push(&Push {
                        event: event_type.to_string(),
                        payload: payload.clone(),
                    });
                }
            }
            Response::Ok {
                id: req.id,
                result: serde_json::Value::Null,
            }
        }

        other => Response::Error {
            id: req.id,
            message: format!("{other} is not implemented yet"),
        },
    }
}

fn append_plugin_log(profile_dir: &Path, id: &str, message: &str) {
    use std::io::Write;
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(profile_dir.join("plugin.log"))
    else {
        return;
    };
    let _ = writeln!(file, "[{id}] {message}");
}

fn resolve_within(base: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() || rel_path.components().any(|c| c.as_os_str() == "..") {
        return Err(format!(
            "{rel:?} must be a path inside the plugin's own directory"
        ));
    }
    Ok(base.join(rel_path))
}

fn respond(id: u64, result: Result<(), String>) -> Response {
    match result {
        Ok(()) => Response::Ok {
            id,
            result: serde_json::Value::Null,
        },
        Err(message) => Response::Error { id, message },
    }
}

pub fn publish_core(name: &'static str, payload: serde_json::Value) -> Delivered {
    env().mirror_core_event(name, &payload);
    let Some(needed) = core_events::capability_for(name) else {
        println!(
            "  plugin core event {name:?} is not in the capability table, so nobody receives it"
        );
        return Delivered::default();
    };
    let event = CoreEvent::new(name, payload);
    let push = Push {
        event: event.wire_name(),
        payload: event.payload,
    };

    let listeners = shared().listeners.lock().unwrap_or_else(|e| e.into_inner());
    let mut delivered = Delivered::default();
    for listener in listeners.values() {
        if !listener.granted.contains(&needed) {
            continue;
        }

        if listener.pump.offer(push.clone()) {
            delivered.sent += 1;
        } else {
            delivered.dropped += 1;
        }
    }
    delivered
}

pub fn flush_core_events(limit: std::time::Duration) -> Vec<String> {
    let deadline = std::time::Instant::now() + limit;
    let pumps: Vec<(String, Arc<Pump>)> = shared()
        .listeners
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(id, l)| (id.clone(), l.pump.clone()))
        .collect();

    let mut stuck = Vec::new();
    for (id, pump) in pumps {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if !pump.flush(left) {
            stuck.push(id);
        }
    }
    stuck
}

pub struct Undelivered {
    pub id: String,
    pub events: u64,

    pub plugin_gone: bool,
}

pub fn undelivered_core_events() -> Vec<Undelivered> {
    shared()
        .listeners
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(id, l)| Undelivered {
            id: id.clone(),
            events: l.pump.dropped(),
            plugin_gone: l.pump.plugin_gone(),
        })
        .filter(|u| u.events > 0)
        .collect()
}

pub fn root() -> PathBuf {
    manifest::plugin_root()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(method: &str, params: serde_json::Value) -> Request {
        Request {
            id: 1,
            method: method.into(),
            params,
        }
    }

    fn scratch_store(tag: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("cordial-plugin-host-test-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Store::new(dir)
    }

    fn scratch_plugin_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cordial-plugin-host-dir-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn presence_set_fails_honestly_when_discord_is_not_running() {
        let _guard = ENV_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!(
            "cordial-plugin-host-no-discord-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_RUNTIME_DIR", &dir);

        let store = scratch_store("presence-set");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("presence-set");
        let req = call(
            "presence.set",
            serde_json::json!({"client_id": "1234567890123456", "details": "Playing Baseplate"}),
        );
        let res = dispatch(
            "discord-presence",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        match res {
            Response::Error { message, .. } => {
                assert!(message.contains("not running"), "{message}")
            }
            other => panic!("expected an honest failure with no Discord listening, got {other:?}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn presence_clear_is_a_quiet_no_op_when_nothing_was_ever_set() {
        let _guard = ENV_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!(
            "cordial-plugin-host-clear-noop-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_RUNTIME_DIR", &dir);

        let store = scratch_store("presence-clear");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("presence-clear");
        let req = call("presence.clear", serde_json::Value::Null);
        let res = dispatch(
            "discord-presence",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        assert!(matches!(res, Response::Ok { .. }), "{res:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_malformed_presence_payload_is_an_error_not_a_panic() {
        let store = scratch_store("presence-bad-payload");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("presence-bad-payload");
        let req = call(
            "presence.set",
            serde_json::json!({"client_id": "not-a-snowflake"}),
        );
        let res = dispatch(
            "discord-presence",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        match res {
            Response::Error { message, .. } => assert!(message.contains("snowflake"), "{message}"),
            other => panic!("expected a parse error, got {other:?}"),
        }
    }

    #[test]
    fn lifecycle_subscribe_acknowledges_the_capability() {
        let store = scratch_store("lifecycle-subscribe");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("lifecycle-subscribe");
        let req = call("lifecycle.subscribe", serde_json::Value::Null);
        let res = dispatch(
            "some-plugin",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        assert!(matches!(res, Response::Ok { .. }), "{res:?}");
    }

    #[test]
    fn an_unimplemented_method_still_says_so_rather_than_pretending() {
        let store = scratch_store("unimplemented");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("unimplemented");

        let req = call(
            "flags.setDynamic",
            serde_json::json!({"key": "DFFlagX", "value": "true"}),
        );
        let res = dispatch(
            "some-plugin",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        match res {
            Response::Error { message, .. } => {
                assert!(message.contains("not implemented yet"), "{message}")
            }
            other => panic!("expected the not-implemented-yet stub, got {other:?}"),
        }
    }

    #[test]
    fn notify_send_without_a_summary_is_refused_before_touching_the_bus() {
        let store = scratch_store("notify-no-summary");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("notify-no-summary");
        let req = call(
            "notify.send",
            serde_json::json!({"body": "no summary here"}),
        );
        let res = dispatch(
            "some-plugin",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        match res {
            Response::Error { message, .. } => assert!(message.contains("summary"), "{message}"),
            other => panic!("expected a shape refusal, got {other:?}"),
        }
    }

    #[test]
    fn url_open_refuses_a_non_http_scheme_through_the_real_dispatch() {
        let store = scratch_store("url-open-bad-scheme");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("url-open-bad-scheme");
        let req = call("url.open", serde_json::json!({"url": "file:///etc/passwd"}));
        let res = dispatch(
            "some-plugin",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        match res {
            Response::Error { message, .. } => assert!(message.contains("refused"), "{message}"),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    struct Fake {
        overlays: Mutex<BTreeMap<String, PathBuf>>,
        flag_writes: Mutex<Vec<(String, BTreeMap<String, String>)>>,
    }

    impl HostEnv for Fake {
        fn profile(&self) -> PathBuf {
            std::env::temp_dir().join("cordial-plugin-host-test-profile")
        }
        fn plugin_dirs(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn resolved_flags(&self) -> Vec<FlagEntry> {
            vec![FlagEntry {
                key: "FFlagFoo".into(),
                value: "true".into(),
                source: "user".into(),
            }]
        }
        fn write_plugin_flags(
            &self,
            id: &str,
            values: &BTreeMap<String, String>,
        ) -> Result<(), String> {
            self.flag_writes
                .lock()
                .unwrap()
                .push((id.to_string(), values.clone()));
            Ok(())
        }
        fn session_state(&self) -> cordial_plugins::state::SessionState {
            Default::default()
        }
        fn register_overlay(&self, id: &str, dir: PathBuf) {
            self.overlays.lock().unwrap().insert(id.to_string(), dir);
        }
        fn unregister_overlay(&self, id: &str) {
            self.overlays.lock().unwrap().remove(id);
        }
        fn mirror_core_event(&self, _: &str, _: &serde_json::Value) {}
    }

    static FAKE: OnceLock<&'static Fake> = OnceLock::new();

    fn fake() -> &'static Fake {
        FAKE.get_or_init(|| {
            struct Forward(&'static Fake);
            impl HostEnv for Forward {
                fn profile(&self) -> PathBuf {
                    self.0.profile()
                }
                fn plugin_dirs(&self) -> Vec<PathBuf> {
                    self.0.plugin_dirs()
                }
                fn resolved_flags(&self) -> Vec<FlagEntry> {
                    self.0.resolved_flags()
                }
                fn write_plugin_flags(
                    &self,
                    id: &str,
                    v: &BTreeMap<String, String>,
                ) -> Result<(), String> {
                    self.0.write_plugin_flags(id, v)
                }
                fn session_state(&self) -> cordial_plugins::state::SessionState {
                    self.0.session_state()
                }
                fn register_overlay(&self, id: &str, d: PathBuf) {
                    self.0.register_overlay(id, d)
                }
                fn unregister_overlay(&self, id: &str) {
                    self.0.unregister_overlay(id)
                }
                fn mirror_core_event(&self, n: &str, p: &serde_json::Value) {
                    self.0.mirror_core_event(n, p)
                }
            }
            let f: &'static Fake = Box::leak(Box::new(Fake {
                overlays: Mutex::new(BTreeMap::new()),
                flag_writes: Mutex::new(Vec::new()),
            }));
            install(Box::new(Forward(f)));
            f
        })
    }

    #[test]
    fn assets_override_registers_a_root_inside_the_plugins_own_directory() {
        fake();
        let store = scratch_store("assets-register");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("assets-register");
        std::fs::create_dir_all(plugin_dir.join("overlay/textures")).unwrap();
        std::fs::write(
            plugin_dir.join("overlay/textures/wood.png"),
            b"fake texture bytes",
        )
        .unwrap();

        let req = call("assets.override", serde_json::json!({}));
        let res = dispatch(
            "themer",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        assert!(matches!(res, Response::Ok { .. }), "{res:?}");

        assert_eq!(
            fake().overlays.lock().unwrap().get("themer"),
            Some(&plugin_dir.join("overlay")),
            "the environment should be handed the plugin's own overlay directory"
        );

        let clear = call("assets.override", serde_json::json!({"clear": true}));
        let res = dispatch(
            "themer",
            &clear,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        assert!(matches!(res, Response::Ok { .. }), "{res:?}");
        assert_eq!(fake().overlays.lock().unwrap().get("themer"), None);
    }

    #[test]
    fn assets_override_refuses_a_directory_that_would_escape_the_plugin() {
        let store = scratch_store("assets-escape");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("assets-escape");

        for bad in ["../../etc", "/etc"] {
            let req = call("assets.override", serde_json::json!({"dir": bad}));
            let res = dispatch(
                "themer",
                &req,
                &store,
                &mut presence,
                &shared,
                &plugin_dir,
                &[],
            );
            match res {
                Response::Error { message, .. } => {
                    assert!(message.contains("inside"), "{bad}: {message}")
                }
                other => panic!("{bad:?} should have been refused, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_plugin_removed_from_the_writer_map_stops_receiving_its_overlay() {
        fake();

        let store = scratch_store("assets-teardown");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("assets-teardown");
        std::fs::create_dir_all(plugin_dir.join("overlay")).unwrap();
        std::fs::write(plugin_dir.join("overlay/sound.ogg"), b"fake sound bytes").unwrap();

        let req = call("assets.override", serde_json::json!({}));
        dispatch(
            "sound-pack",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        assert!(fake().overlays.lock().unwrap().contains_key("sound-pack"));

        env().unregister_overlay("sound-pack");
        assert_eq!(fake().overlays.lock().unwrap().get("sound-pack"), None);
    }

    #[test]
    fn flags_set_hands_the_plugins_values_to_the_environment() {
        let store = scratch_store("flags-set");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("flags-set");
        fake();

        let req = call(
            "flags.set",
            serde_json::json!({"values": {"FFlagFoo": "true", "FIntBar": 3}}),
        );
        let res = dispatch(
            "tuner",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        assert!(matches!(res, Response::Ok { .. }), "{res:?}");

        let writes = fake().flag_writes.lock().unwrap();
        let (id, values) = writes
            .iter()
            .rev()
            .find(|(id, _)| id == "tuner")
            .expect("the write should reach the environment");
        assert_eq!(id, "tuner");
        assert_eq!(values["FFlagFoo"], "true");
        assert_eq!(
            values["FIntBar"], "3",
            "a non-string value is sent as its JSON text"
        );
    }

    #[test]
    fn events_publish_is_refused_before_a_declare_through_the_real_dispatch() {
        let store = scratch_store("events-undeclared");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("events-undeclared");
        let req = call(
            "events.publish",
            serde_json::json!({"type": "flag-manager/profile-changed", "payload": {}}),
        );
        let res = dispatch(
            "evil",
            &req,
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        match res {
            Response::Error { message, .. } => {
                assert!(message.contains("may not publish"), "{message}")
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_plugin_may_declare_then_publish_on_its_own_type_through_the_real_dispatch() {
        let store = scratch_store("events-declare-publish");
        let mut presence = DiscordPresence::new();
        let shared = Shared::new();
        let plugin_dir = scratch_plugin_dir("events-declare-publish");

        let declared = dispatch(
            "flag-manager",
            &call(
                "events.declare",
                serde_json::json!({"name": "profile-changed"}),
            ),
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );
        let event_type = match declared {
            Response::Ok { result, .. } => result["type"].as_str().unwrap().to_string(),
            other => panic!("expected declare to succeed, got {other:?}"),
        };
        assert_eq!(event_type, "flag-manager/profile-changed");

        let published = dispatch(
            "flag-manager",
            &call(
                "events.publish",
                serde_json::json!({"type": event_type, "payload": {"slot": 2}}),
            ),
            &store,
            &mut presence,
            &shared,
            &plugin_dir,
            &[],
        );

        assert!(matches!(published, Response::Ok { .. }), "{published:?}");
    }

    #[test]
    fn a_published_event_reaches_a_real_subscriber_through_the_shared_writer_map() {
        if std::process::Command::new("deno")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("skipping: deno is not installed");
            return;
        }

        let shared = Shared::new();
        let store = scratch_store("events-cross-process");
        let plugin_dir = scratch_plugin_dir("events-cross-process");

        let mut publisher_presence = DiscordPresence::new();
        let declared = dispatch(
            "flag-manager",
            &call(
                "events.declare",
                serde_json::json!({"name": "profile-changed"}),
            ),
            &store,
            &mut publisher_presence,
            &shared,
            &plugin_dir,
            &[],
        );
        let event_type = match declared {
            Response::Ok { result, .. } => result["type"].as_str().unwrap().to_string(),
            other => {
                panic!("flag-manager should have been able to declare its own type, got {other:?}")
            }
        };

        let entry = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../cordial-plugins/tests/fixtures/events_subscriber.ts");
        let mut launcher = PluginProc::spawn("launcher", &entry).expect("deno should start");
        shared
            .writers
            .lock()
            .unwrap()
            .insert("launcher".to_string(), launcher.writer());

        let mut launcher_presence = DiscordPresence::new();
        let mut logs: Vec<String> = Vec::new();
        let mut published = false;
        while let Some(Ok(req)) = launcher.next_request() {
            if req.method == "log.write" {
                let message = req.params["message"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                launcher
                    .reply(&Response::Ok {
                        id: req.id,
                        result: serde_json::Value::Null,
                    })
                    .unwrap();
                logs.push(message);
                if logs.len() >= 2 {
                    break;
                }
                continue;
            }

            let res = dispatch(
                "launcher",
                &req,
                &store,
                &mut launcher_presence,
                &shared,
                &plugin_dir,
                &[],
            );
            let subscribed_ok =
                req.method == "events.subscribe" && matches!(res, Response::Ok { .. });
            launcher.reply(&res).unwrap();

            if subscribed_ok && !published {
                published = true;

                let pub_res = dispatch(
                    "flag-manager",
                    &call(
                        "events.publish",
                        serde_json::json!({"type": event_type, "payload": {"slot": 3}}),
                    ),
                    &store,
                    &mut publisher_presence,
                    &shared,
                    &plugin_dir,
                    &[],
                );
                assert!(
                    matches!(pub_res, Response::Ok { .. }),
                    "publish should succeed: {pub_res:?}"
                );
            }
        }
        launcher.kill();

        assert!(
            published,
            "the test should have reached the point of publishing"
        );
        let joined = logs.join("\n");
        assert!(joined.contains("subscribed: ok"), "got:\n{joined}");
        assert!(
            joined.contains("push: flag-manager/profile-changed"),
            "got:\n{joined}"
        );
        assert!(joined.contains(r#""slot":3"#), "got:\n{joined}");
    }

    static GLOBAL_MAP: Mutex<()> = Mutex::new(());

    #[test]
    fn a_core_event_reaches_the_plugin_holding_its_capability_and_no_other() {
        if std::process::Command::new("deno")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("skipping: deno is not installed");
            return;
        }

        let _serialised = GLOBAL_MAP.lock().unwrap_or_else(|e| e.into_inner());
        let store = scratch_store("core-events");
        let plugin_dir = scratch_plugin_dir("core-events");
        let entry = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../cordial-plugins/tests/fixtures/events_subscriber.ts");

        let mut listener = PluginProc::spawn("core-listener", &entry).expect("deno should start");
        let mut deaf = PluginProc::spawn("core-deaf", &entry).expect("deno should start");

        let hearing: BTreeSet<Capability> = [Capability::LifecycleRead, Capability::Log]
            .into_iter()
            .collect();
        let deafened: BTreeSet<Capability> = Capability::all()
            .iter()
            .copied()
            .filter(|c| *c != Capability::LifecycleRead)
            .collect();

        register_for_test("core-listener", &listener, hearing);
        register_for_test("core-deaf", &deaf, deafened);

        let delivered = publish_core(
            cordial_plugins::core_events::CLIENT_LAUNCH,
            serde_json::json!({"profile": "default"}),
        );
        assert_eq!(
            delivered,
            Delivered {
                sent: 1,
                dropped: 0
            },
            "exactly the plugin holding lifecycle.read should have been offered it"
        );
        assert!(
            flush_core_events(std::time::Duration::from_secs(5)).is_empty(),
            "the queue should have drained well inside five seconds"
        );

        let sentinel = Push {
            event: "test/sentinel".into(),
            payload: serde_json::Value::Null,
        };
        for id in ["core-listener", "core-deaf"] {
            let writers = shared().writers.lock().unwrap_or_else(|e| e.into_inner());
            writers
                .get(id)
                .expect("registered above")
                .push(&sentinel)
                .unwrap();
        }

        let heard = drive_until_sentinel(&mut listener, "core-listener", &store, &plugin_dir);
        let ignored = drive_until_sentinel(&mut deaf, "core-deaf", &store, &plugin_dir);

        listener.kill();
        deaf.kill();
        let mut listeners = shared().listeners.lock().unwrap_or_else(|e| e.into_inner());
        let mut writers = shared().writers.lock().unwrap_or_else(|e| e.into_inner());
        for id in ["core-listener", "core-deaf"] {
            listeners.remove(id);
            writers.remove(id);
        }
        drop(listeners);
        drop(writers);

        let heard = heard.join("\n");
        assert!(
            heard.contains("push: cordial/client.launch"),
            "got:\n{heard}"
        );
        assert!(heard.contains(r#""profile":"default""#), "got:\n{heard}");

        let ignored = ignored.join("\n");
        assert!(
            !ignored.contains("cordial/client.launch"),
            "a plugin without lifecycle.read must hear nothing, got:\n{ignored}"
        );
        assert!(
            ignored.contains("push: test/sentinel"),
            "the control should still be alive, got:\n{ignored}"
        );
    }

    #[test]
    fn a_core_event_missing_from_the_capability_table_reaches_nobody() {
        fake();
        assert_eq!(
            publish_core("network.connected", serde_json::json!({"host": "example"})),
            Delivered::default()
        );
    }

    #[test]
    fn publishing_a_core_event_is_bounded_time_however_far_behind_the_plugin_is() {
        if std::process::Command::new("deno")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("skipping: deno is not installed");
            return;
        }
        let _serialised = GLOBAL_MAP.lock().unwrap_or_else(|e| e.into_inner());

        let entry = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../cordial-plugins/tests/fixtures/deaf_plugin.ts");
        let mut behind = PluginProc::spawn("core-behind", &entry).expect("deno should start");
        register_for_test(
            "core-behind",
            &behind,
            [Capability::LifecycleRead, Capability::Log]
                .into_iter()
                .collect(),
        );

        let big = serde_json::json!({ "pad": "x".repeat(4096) });
        let started = std::time::Instant::now();
        let mut dropped = 0usize;
        for _ in 0..4000 {
            dropped +=
                publish_core(cordial_plugins::core_events::CLIENT_LAUNCH, big.clone()).dropped;
        }
        let took = started.elapsed();

        let reported = undelivered_core_events();
        behind.kill();
        shared()
            .listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove("core-behind");
        shared()
            .writers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove("core-behind");

        assert!(
            took < std::time::Duration::from_secs(10),
            "publishing 4000 core events took {took:?}; the client's cost is tracking \
             the plugin's speed, which is the one property ADR-026 says this bus must have"
        );
        assert!(
            dropped > 0,
            "a plugin this far behind should have missed something"
        );

        assert_eq!(
            reported.iter().map(|u| u.id.as_str()).collect::<Vec<_>>(),
            vec!["core-behind"],
            "the drop should be attributed to the plugin that could not keep up"
        );
        eprintln!("published 4000 in {took:?}, {dropped} dropped");
    }

    #[test]
    fn the_shutdown_flush_is_bounded_once_rather_than_once_per_plugin() {
        if std::process::Command::new("deno")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("skipping: deno is not installed");
            return;
        }
        let _serialised = GLOBAL_MAP.lock().unwrap_or_else(|e| e.into_inner());

        let entry = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../cordial-plugins/tests/fixtures/deaf_plugin.ts");
        let hearing: BTreeSet<Capability> = [Capability::LifecycleRead, Capability::Log]
            .into_iter()
            .collect();
        let mut procs: Vec<PluginProc> = Vec::new();
        for id in ["core-stuck-a", "core-stuck-b"] {
            let proc = PluginProc::spawn(id, &entry).expect("deno should start");
            register_for_test(id, &proc, hearing.clone());
            procs.push(proc);
        }

        let big = serde_json::json!({ "pad": "x".repeat(4096) });
        for _ in 0..1000 {
            publish_core(cordial_plugins::core_events::CLIENT_LAUNCH, big.clone());
        }

        let budget = std::time::Duration::from_millis(400);
        let started = std::time::Instant::now();
        let stuck = flush_core_events(budget);
        let took = started.elapsed();

        for mut proc in procs {
            proc.kill();
        }
        let mut listeners = shared().listeners.lock().unwrap_or_else(|e| e.into_inner());
        let mut writers = shared().writers.lock().unwrap_or_else(|e| e.into_inner());
        for id in ["core-stuck-a", "core-stuck-b"] {
            listeners.remove(id);
            writers.remove(id);
        }
        drop(listeners);
        drop(writers);

        assert_eq!(
            stuck,
            vec!["core-stuck-a", "core-stuck-b"],
            "both should be named, and by name"
        );
        assert!(
            took < std::time::Duration::from_millis(600),
            "the flush took {took:?} against a 400 ms budget for two plugins; a deadline \
             per plugin rather than one shared is what that looks like"
        );
    }

    fn register_for_test(id: &str, proc: &PluginProc, granted: BTreeSet<Capability>) {
        shared()
            .writers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.to_string(), proc.writer());
        shared()
            .listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                id.to_string(),
                Listener {
                    pump: Arc::new(Pump::start(proc.writer())),
                    granted,
                },
            );
    }

    fn drive_until_sentinel(
        proc: &mut PluginProc,
        id: &str,
        store: &Store,
        plugin_dir: &Path,
    ) -> Vec<String> {
        let mut presence = DiscordPresence::new();
        let mut logs: Vec<String> = Vec::new();
        while let Some(Ok(req)) = proc.next_request() {
            if req.method == "log.write" {
                let message = req.params["message"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                let done = message.contains("test/sentinel");
                proc.reply(&Response::Ok {
                    id: req.id,
                    result: serde_json::Value::Null,
                })
                .unwrap();
                logs.push(message);
                if done {
                    break;
                }
                continue;
            }
            let res = dispatch(id, &req, store, &mut presence, shared(), plugin_dir, &[]);
            if proc.reply(&res).is_err() {
                break;
            }
        }
        logs
    }

    #[test]
    fn resolve_within_refuses_a_path_that_would_escape_the_base() {
        let base = std::env::temp_dir().join("cordial-plugin-host-resolve-within-test");
        for bad in ["..", "../elsewhere", "/etc/passwd", "a/../../b"] {
            assert!(
                resolve_within(&base, bad).is_err(),
                "{bad:?} should have been refused"
            );
        }
        assert_eq!(
            resolve_within(&base, "overlay").unwrap(),
            base.join("overlay")
        );
        assert_eq!(resolve_within(&base, "a/b").unwrap(), base.join("a/b"));
    }

    fn scratch_profile(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cordial-plugin-host-enablement-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_plugin_explicitly_disabled_does_not_start() {
        let dir = scratch_profile("disabled");
        enablement::set_enabled(&dir, "flag-inspector", false).unwrap();
        assert!(
            !enabled_in_profile(&dir, "flag-inspector"),
            "Settings turned this off; start_all must not spawn it"
        );
    }

    #[test]
    fn a_plugin_explicitly_enabled_does_start() {
        let dir = scratch_profile("enabled");

        enablement::set_enabled(&dir, "flag-inspector", false).unwrap();
        enablement::set_enabled(&dir, "flag-inspector", true).unwrap();
        assert!(enabled_in_profile(&dir, "flag-inspector"));
    }

    #[test]
    fn a_plugin_absent_from_the_file_defaults_to_enabled() {
        let dir = scratch_profile("absent");
        assert!(!std::path::Path::new(&enablement::path_in(&dir)).exists());
        assert!(enabled_in_profile(
            &dir,
            "a-plugin-nobody-has-an-opinion-about"
        ));
    }

    #[test]
    fn a_grant_written_after_the_broker_was_built_still_reaches_it() {
        let dir = scratch_profile("live-grant");
        let path = grants::path_in(&dir);
        let mut broker = Broker::new();
        let shared = Shared::new();
        let mut last_seen = None;
        refresh_grant(
            &path,
            "discord-presence",
            &mut broker,
            &shared,
            &mut last_seen,
        );
        assert!(!broker.allows("discord-presence", Capability::PresenceSet));

        std::thread::sleep(std::time::Duration::from_millis(1050));
        grants::set(&path, "discord-presence", Capability::PresenceSet, true).unwrap();

        refresh_grant(
            &path,
            "discord-presence",
            &mut broker,
            &shared,
            &mut last_seen,
        );
        assert!(
            broker.allows("discord-presence", Capability::PresenceSet),
            "a grant written after the broker existed must still reach it"
        );
    }

    #[test]
    fn refresh_grant_does_nothing_when_the_file_has_not_changed() {
        let dir = scratch_profile("live-grant-unchanged");
        let path = grants::path_in(&dir);
        grants::set(&path, "p", Capability::Log, true).unwrap();
        let mut broker = Broker::new();
        let shared = Shared::new();
        let mut last_seen = None;
        refresh_grant(&path, "p", &mut broker, &shared, &mut last_seen);
        assert!(broker.allows("p", Capability::Log));
        let seen_after_first = last_seen;

        refresh_grant(&path, "p", &mut broker, &shared, &mut last_seen);
        assert_eq!(
            last_seen, seen_after_first,
            "no write happened, so the recorded mtime must not move"
        );
    }

    #[test]
    fn a_denial_is_recorded_once_even_if_the_call_is_retried() {
        let dir = scratch_profile("denial-once");
        let path = denials::path_in(&dir);
        let mut denied_already: BTreeSet<Capability> = BTreeSet::new();

        for _ in 0..3 {
            if denied_already.insert(Capability::PresenceSet) {
                denials::record(&path, "discord-presence", Capability::PresenceSet).unwrap();
            }
        }
        assert_eq!(denials::load(&path)["discord-presence"].len(), 1);
    }

    #[test]
    fn a_log_line_is_appended_for_a_terminal_that_is_not_there_to_read_it() {
        let dir = scratch_profile("plugin-log");
        append_plugin_log(
            &dir,
            "discord-presence",
            "presence.set on launch came back: ok",
        );
        append_plugin_log(
            &dir,
            "discord-presence",
            "presence.set on ready came back: ok",
        );
        let text = std::fs::read_to_string(dir.join("plugin.log")).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("[discord-presence] presence.set on launch came back: ok"));
    }

    use std::cell::{Cell, RefCell};

    fn reconcile_fixture(tag: &str, ids: &[&str]) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("cordial-plugin-host-reconcile-{tag}"));
        let _ = std::fs::remove_dir_all(&root);
        let system = root.join("system");
        let user = root.join("user");
        let profile = root.join("profile");
        for d in [&system, &user, &profile] {
            std::fs::create_dir_all(d).unwrap();
        }
        let mut grants = serde_json::Map::new();
        for id in ids {
            let dir = user.join(id);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("plugin.json"),
                format!(r#"{{"id":"{id}","entry":"main.ts","capabilities":["log"]}}"#),
            )
            .unwrap();
            std::fs::write(dir.join("main.ts"), "// v1\n").unwrap();
            grants.insert((*id).into(), serde_json::json!(["log"]));
        }
        std::fs::write(
            grants::path_in(&profile),
            serde_json::Value::Object(grants).to_string(),
        )
        .unwrap();
        (root, system, user, profile)
    }

    fn pretend_running(shared: &Shared, plugin: &manifest::Plugin, granted: BTreeSet<Capability>) {
        shared.running.lock().unwrap().insert(
            plugin.manifest.id.clone(),
            RunningPlugin {
                pid: 0,
                snapshot: cordial_plugins::reconcile::Snapshot {
                    fingerprint: cordial_plugins::reconcile::fingerprint_of(plugin),
                    granted,
                    version: plugin.manifest.version.clone(),
                },
            },
        );
    }

    #[test]
    fn a_missing_runtime_is_tried_once_and_reported_once() {
        let (root, system, user, profile) = reconcile_fixture("no-runtime", &["alpha", "beta"]);
        let shared = Shared::new();
        let attempts = Cell::new(0usize);
        let log = RefCell::new(Vec::<String>::new());
        let hooks = Hooks {
            runtime_present: &|| false,
            spawn: &|_, _, _| {
                attempts.set(attempts.get() + 1);
                Spawn::Failed {
                    kind: cordial_plugins::reconcile::BlockKind::RuntimeMissing,
                    detail: "Deno is not installed".into(),
                }
            },
            say: &|line| log.borrow_mut().push(line.to_string()),
            now: &std::time::Instant::now,
            health: &|_, _| {},
        };

        for _ in 0..25 {
            reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        }

        assert_eq!(
            attempts.get(),
            2,
            "one attempt per plugin over 25 ticks, not one per tick"
        );
        let log = log.borrow();
        let starting = log.iter().filter(|l| l.contains("now wanted")).count();
        let waiting: Vec<_> = log
            .iter()
            .filter(|l| l.contains("waiting for Deno"))
            .collect();
        assert_eq!(starting, 2, "{log:#?}");
        assert_eq!(waiting.len(), 1, "one line for all of them: {log:#?}");
        assert!(
            waiting[0].contains("alpha") && waiting[0].contains("beta"),
            "{}",
            waiting[0]
        );
        assert_eq!(log.len(), 3, "nothing else is said: {log:#?}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_next_tick_after_the_runtime_appears_starts_the_plugin() {
        let (root, system, user, profile) = reconcile_fixture("runtime-appears", &["alpha"]);
        let shared = Shared::new();
        let present = Cell::new(false);
        let attempts = Cell::new(0usize);
        let log = RefCell::new(Vec::<String>::new());
        let hooks = Hooks {
            runtime_present: &|| present.get(),
            spawn: &|plugin, _, tracked| {
                attempts.set(attempts.get() + 1);
                if present.get() {
                    pretend_running(&shared, plugin, tracked);
                    Spawn::Started
                } else {
                    Spawn::Failed {
                        kind: cordial_plugins::reconcile::BlockKind::RuntimeMissing,
                        detail: "Deno is not installed".into(),
                    }
                }
            },
            say: &|line| log.borrow_mut().push(line.to_string()),
            now: &std::time::Instant::now,
            health: &|_, _| {},
        };

        for _ in 0..5 {
            reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        }
        assert_eq!(attempts.get(), 1);
        assert!(shared.blocked.lock().unwrap().contains_key("alpha"));

        present.set(true);
        reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        assert_eq!(
            attempts.get(),
            2,
            "the tick after Deno appears must start it: {:#?}",
            log.borrow()
        );
        assert!(shared.running.lock().unwrap().contains_key("alpha"));
        assert!(
            shared.blocked.lock().unwrap().is_empty(),
            "started, so no longer waiting"
        );

        for _ in 0..5 {
            reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        }
        assert_eq!(attempts.get(), 2, "running, so left alone");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_failure_the_same_files_cannot_get_past_waits_for_the_files_to_change() {
        let (root, system, user, profile) = reconcile_fixture("permanent", &["alpha"]);
        let shared = Shared::new();
        let attempts = Cell::new(0usize);
        let log = RefCell::new(Vec::<String>::new());
        let hooks = Hooks {
            runtime_present: &|| true,
            spawn: &|_, _, _| {
                attempts.set(attempts.get() + 1);
                Spawn::Failed {
                    kind: cordial_plugins::reconcile::BlockKind::Permanent,
                    detail: "entry must be a path inside the plugin directory".into(),
                }
            },
            say: &|line| log.borrow_mut().push(line.to_string()),
            now: &std::time::Instant::now,
            health: &|_, _| {},
        };

        for _ in 0..10 {
            reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        }
        assert_eq!(attempts.get(), 1);
        assert_eq!(
            log.borrow()
                .iter()
                .filter(|l| l.contains("not retrying"))
                .count(),
            1
        );

        std::fs::write(user.join("alpha").join("main.ts"), "// v2\n").unwrap();
        reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        assert_eq!(attempts.get(), 2);
        for _ in 0..10 {
            reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        }
        assert_eq!(attempts.get(), 2);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_passing_spawn_error_backs_off_instead_of_retrying_every_tick() {
        let (root, system, user, profile) = reconcile_fixture("transient", &["alpha"]);
        let shared = Shared::new();
        let attempts = Cell::new(0usize);
        let t0 = std::time::Instant::now();
        let clock = Cell::new(t0);
        let hooks = Hooks {
            runtime_present: &|| true,
            spawn: &|_, _, _| {
                attempts.set(attempts.get() + 1);
                Spawn::Failed {
                    kind: cordial_plugins::reconcile::BlockKind::Transient,
                    detail: "could not start: Resource temporarily unavailable".into(),
                }
            },
            say: &|_| {},
            now: &|| clock.get(),
            health: &|_, _| {},
        };

        for second in 0..=6u64 {
            clock.set(t0 + std::time::Duration::from_secs(second));
            reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        }
        assert_eq!(
            attempts.get(),
            3,
            "attempts at 0s, 2s and 6s out of seven ticks"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn disabling_and_re_enabling_a_waiting_plugin_is_a_fresh_attempt() {
        let (root, system, user, profile) = reconcile_fixture("toggle", &["alpha"]);
        let shared = Shared::new();
        let attempts = Cell::new(0usize);
        let hooks = Hooks {
            runtime_present: &|| false,
            spawn: &|_, _, _| {
                attempts.set(attempts.get() + 1);
                Spawn::Failed {
                    kind: cordial_plugins::reconcile::BlockKind::RuntimeMissing,
                    detail: "Deno is not installed".into(),
                }
            },
            say: &|_| {},
            now: &std::time::Instant::now,
            health: &|_, _| {},
        };
        reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        assert_eq!(attempts.get(), 1);

        std::fs::write(enablement::path_in(&profile), r#"{"alpha": false}"#).unwrap();
        reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        assert!(
            shared.blocked.lock().unwrap().is_empty(),
            "no longer wanted, so nothing to wait on"
        );

        std::fs::write(enablement::path_in(&profile), r#"{"alpha": true}"#).unwrap();
        reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        assert_eq!(attempts.get(), 2);
        let _ = std::fs::remove_dir_all(root);
    }

    struct Reaper {
        done: Arc<std::sync::atomic::AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Reaper {
        fn start(shared: &Shared) -> Reaper {
            let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let flag = done.clone();
            let shared = shared.clone();
            let thread = std::thread::spawn(move || {
                while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                    let ids: Vec<String> =
                        shared.stopping.lock().unwrap().iter().cloned().collect();
                    for id in ids {
                        shared.running.lock().unwrap().remove(&id);
                        shared.stopping.lock().unwrap().remove(&id);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            });
            Reaper {
                done,
                thread: Some(thread),
            }
        }
    }

    impl Drop for Reaper {
        fn drop(&mut self) {
            self.done.store(true, std::sync::atomic::Ordering::Relaxed);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    fn rewrite_manifest(user: &Path, id: &str, version: &str, caps: &[&str]) {
        let caps = caps
            .iter()
            .map(|c| format!("\"{c}\""))
            .collect::<Vec<_>>()
            .join(",");
        std::fs::write(
            user.join(id).join("plugin.json"),
            format!(
                r#"{{"id":"{id}","entry":"main.ts","version":"{version}","capabilities":[{caps}]}}"#
            ),
        )
        .unwrap();
    }

    fn grant(profile: &Path, id: &str, caps: &[&str]) {
        std::fs::write(
            grants::path_in(profile),
            serde_json::json!({ id: caps }).to_string(),
        )
        .unwrap();
    }

    struct Update {
        root: PathBuf,
        system: PathBuf,
        user: PathBuf,
        profile: PathBuf,
        shared: Shared,
        _reaper: Reaper,
        spawned: RefCell<Vec<(BTreeSet<Capability>, BTreeSet<Capability>)>>,
        health: RefCell<Vec<(String, Option<String>)>>,
        log: RefCell<Vec<String>>,
    }

    impl Update {
        fn new(tag: &str, granted: &[&str], requested: &[&str]) -> Update {
            let (root, system, user, profile) = reconcile_fixture(tag, &["alpha"]);
            grant(&profile, "alpha", granted);
            let shared = Shared::new();
            let plugin = manifest::discover(&user).remove(0);
            pretend_running(
                &shared,
                &plugin,
                granted
                    .iter()
                    .filter_map(|c| Capability::parse(c))
                    .collect(),
            );
            let _reaper = Reaper::start(&shared);
            rewrite_manifest(&user, "alpha", "2.0.0", requested);
            Update {
                root,
                system,
                user,
                profile,
                shared,
                _reaper,
                spawned: RefCell::new(Vec::new()),
                health: RefCell::new(Vec::new()),
                log: RefCell::new(Vec::new()),
            }
        }

        fn tick(&self, times: usize) {
            let hooks = Hooks {
                runtime_present: &|| true,
                spawn: &|plugin, effective, tracked| {
                    self.spawned.borrow_mut().push((effective, tracked.clone()));
                    pretend_running(&self.shared, plugin, tracked);
                    Spawn::Started
                },
                say: &|line| self.log.borrow_mut().push(line.to_string()),
                now: &std::time::Instant::now,
                health: &|id, message| {
                    self.health
                        .borrow_mut()
                        .push((id.to_string(), message.map(str::to_string)))
                },
            };
            for _ in 0..times {
                reconcile_tick_with(
                    &self.system,
                    &self.user,
                    &self.profile,
                    &hooks,
                    &self.shared,
                );
            }
        }

        fn running(&self) -> bool {
            self.shared.running.lock().unwrap().contains_key("alpha")
        }
    }

    impl Drop for Update {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn caps(names: &[&str]) -> BTreeSet<Capability> {
        names.iter().filter_map(|c| Capability::parse(c)).collect()
    }

    #[test]
    fn an_update_requesting_nothing_granted_does_not_start_on_a_later_tick() {
        let t = Update::new("update-bypass", &["log"], &["url.open"]);
        t.tick(8);
        assert!(
            t.spawned.borrow().is_empty(),
            "an update the profile has not approved was started with {:?}",
            t.spawned.borrow()
        );
        assert!(!t.running());
    }

    #[test]
    fn an_update_waiting_for_approval_says_what_it_needs_once() {
        let t = Update::new("update-message", &["log"], &["url.open"]);
        t.tick(8);
        assert_eq!(
            t.health.borrow().as_slice(),
            [(
                "alpha".to_string(),
                Some("Update needs approval: url.open".to_string())
            )],
            "one health entry, written when it was decided"
        );
        let log = t.log.borrow();
        assert_eq!(
            log.iter()
                .filter(|l| l.contains("Update needs approval"))
                .count(),
            1,
            "{log:#?}"
        );
        let entry = t.shared.blocked.lock().unwrap();
        assert_eq!(
            *entry["alpha"].blocked.kind(),
            cordial_plugins::reconcile::BlockKind::NeedsApproval
        );
    }

    #[test]
    fn approving_what_the_update_asks_for_starts_it_with_the_approved_grant() {
        let t = Update::new("update-approved", &["log", "flags.read"], &["url.open"]);
        t.tick(3);
        assert!(t.spawned.borrow().is_empty());

        grant(&t.profile, "alpha", &["log", "flags.read", "url.open"]);
        t.tick(1);
        assert_eq!(
            t.spawned.borrow().as_slice(),
            [(
                caps(&["url.open"]),
                caps(&["log", "flags.read", "url.open"])
            )]
        );
        assert!(t.running());
        assert!(t.shared.blocked.lock().unwrap().is_empty());
        assert!(t.shared.updating.lock().unwrap().is_empty());

        t.tick(5);
        assert_eq!(t.spawned.borrow().len(), 1, "running, so left alone");
    }

    #[test]
    fn granting_something_the_update_does_not_ask_for_does_not_start_it() {
        let t = Update::new("update-unrelated-grant", &["log"], &["url.open"]);
        t.tick(2);
        grant(&t.profile, "alpha", &["log", "notify.send"]);
        t.tick(6);
        assert!(
            t.spawned.borrow().is_empty(),
            "started with {:?}",
            t.spawned.borrow()
        );
        assert!(!t.running());
    }

    #[test]
    fn a_further_update_that_asks_for_something_granted_lifts_the_wait() {
        let t = Update::new("update-fixed-again", &["log"], &["url.open"]);
        t.tick(3);
        assert!(t.spawned.borrow().is_empty());
        rewrite_manifest(&t.user, "alpha", "2.0.1", &["log"]);
        t.tick(1);
        assert_eq!(
            t.spawned.borrow().as_slice(),
            [(caps(&["log"]), caps(&["log"]))]
        );
    }

    #[test]
    fn an_update_asking_for_nothing_new_restarts_as_before() {
        let t = Update::new("update-normal", &["log", "flags.read"], &["log"]);
        t.tick(1);

        assert_eq!(
            t.spawned.borrow().as_slice(),
            [(caps(&["log"]), caps(&["log", "flags.read"]))]
        );
        assert!(t.running());
        assert!(t.shared.blocked.lock().unwrap().is_empty());
        assert!(t.health.borrow().is_empty(), "nothing to warn about");
        t.tick(5);
        assert_eq!(t.spawned.borrow().len(), 1);
    }

    #[test]
    fn a_retried_update_is_still_narrowed_to_its_new_manifest() {
        let (root, system, user, profile) = reconcile_fixture("update-retry", &["alpha"]);
        grant(&profile, "alpha", &["log", "flags.read"]);
        let shared = Shared::new();
        let plugin = manifest::discover(&user).remove(0);
        pretend_running(&shared, &plugin, caps(&["log", "flags.read"]));
        let _reaper = Reaper::start(&shared);
        rewrite_manifest(&user, "alpha", "2.0.0", &["log", "url.open"]);

        let t0 = std::time::Instant::now();
        let clock = Cell::new(t0);
        let spawned = RefCell::new(Vec::<BTreeSet<Capability>>::new());
        let hooks = Hooks {
            runtime_present: &|| true,
            spawn: &|plugin, effective, tracked| {
                spawned.borrow_mut().push(effective);
                if spawned.borrow().len() == 1 {
                    Spawn::Failed {
                        kind: cordial_plugins::reconcile::BlockKind::Transient,
                        detail: "could not start: Resource temporarily unavailable".into(),
                    }
                } else {
                    pretend_running(&shared, plugin, tracked);
                    Spawn::Started
                }
            },
            say: &|_| {},
            now: &|| clock.get(),
            health: &|_, _| {},
        };
        for second in 0..=4u64 {
            clock.set(t0 + std::time::Duration::from_secs(second));
            reconcile_tick_with(&system, &user, &profile, &hooks, &shared);
        }
        assert_eq!(
            spawned.borrow().as_slice(),
            [caps(&["log"]), caps(&["log"])],
            "the retry must not widen to the raw grant"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_plugin_no_longer_wanted_takes_its_approval_notice_with_it() {
        let t = Update::new("update-disabled", &["log"], &["url.open"]);
        t.tick(2);
        std::fs::write(enablement::path_in(&t.profile), r#"{"alpha": false}"#).unwrap();
        t.tick(1);
        assert_eq!(t.health.borrow().last(), Some(&("alpha".to_string(), None)));
        assert!(t.shared.blocked.lock().unwrap().is_empty());
        assert!(t.shared.updating.lock().unwrap().is_empty());
    }

    #[test]
    fn the_waiting_message_does_not_send_anyone_to_restart() {
        let shared = Shared::new();
        let (root, _system, user, _profile) = reconcile_fixture("message", &["alpha"]);
        let plugin = manifest::discover(&user).remove(0);
        let want = cordial_plugins::reconcile::Desired {
            fingerprint: cordial_plugins::reconcile::fingerprint_of(&plugin),
            plugin,
            granted: BTreeSet::from([Capability::Log]),
        };
        let lines = RefCell::new(Vec::<String>::new());
        settle(
            &shared,
            &want,
            Spawn::Failed {
                kind: cordial_plugins::reconcile::BlockKind::RuntimeMissing,
                detail: "x".into(),
            },
            false,
            std::time::Instant::now(),
            &|l| lines.borrow_mut().push(l.to_string()),
        );
        assert!(
            lines.borrow().is_empty(),
            "settle leaves the announcement to announce_waiting"
        );
        announce_waiting(&shared, &|l| lines.borrow_mut().push(l.to_string()));
        announce_waiting(&shared, &|l| lines.borrow_mut().push(l.to_string()));
        let lines = lines.borrow();
        assert_eq!(lines.len(), 1, "announced once: {lines:#?}");
        assert!(
            lines[0].contains("alpha") && lines[0].contains("no restart needed"),
            "{}",
            lines[0]
        );
        assert!(!lines[0].contains("then restart"), "{}", lines[0]);
        let _ = std::fs::remove_dir_all(root);
    }
}
