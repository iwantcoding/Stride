use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Joined {
        place_id: u64,
        universe_id: u64,
        user_id: u64,
    },

    Joining {
        job_id: String,
        place_id: u64,
    },

    Server {
        address: String,
        port: u16,
    },

    Left,

    Rpc(String),

    SettingsRefreshed,
}

pub fn parse_line(line: &str) -> Option<Event> {
    if line.contains(crate::bloxstrap_rpc::MARKER) {
        return Some(Event::Rpc(line.to_owned()));
    }
    if line.contains("[FLog::SingleSurfaceApp] leaveUGCGameInternal") {
        return Some(Event::Left);
    }

    if line.contains("[FLog::DynamicFastVariableReloader]")
        && (line.contains("finished flag fetch") || line.contains("Skipping flag cache write"))
    {
        return Some(Event::SettingsRefreshed);
    }
    if line.contains("[FLog::GameJoinLoadTime]") && line.contains("game_join_loadtime") {
        let place_id = field_u64(line, "placeid:")?;
        let universe_id = field_u64(line, "universeid:")?;
        let user_id = field_u64(line, "userid:")?;
        return Some(Event::Joined {
            place_id,
            universe_id,
            user_id,
        });
    }

    if line.contains("! Joining game '") {
        let job_id = field_after(line, "! Joining game '", &['\''])?.to_owned();

        if job_id.len() != 36 || !job_id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            return None;
        }
        let place_id = field_u64(line, "' place ")?;
        return Some(Event::Joining { job_id, place_id });
    }
    if line.contains("[FLog::Network] UDMUX Address") {
        let address = field_after(line, "UDMUX Address = ", &[',', ' ', '|'])?;
        let rest = line.split_once("UDMUX Address")?.1;
        let port = field_after(rest, "Port = ", &[',', ' ', '|'])?
            .parse()
            .ok()?;
        return Some(Event::Server {
            address: address.to_owned(),
            port,
        });
    }
    None
}

fn field_u64(line: &str, key: &str) -> Option<u64> {
    let rest = line.split_once(key)?.1;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn field_after<'a>(line: &'a str, key: &str, stop: &[char]) -> Option<&'a str> {
    let rest = line.split_once(key)?.1;
    let end = rest.find(|c| stop.contains(&c)).unwrap_or(rest.len());
    let value = &rest[..end];
    (!value.is_empty()).then_some(value)
}

const RESCAN: Duration = Duration::from_secs(1);

pub struct Watcher {
    dir: PathBuf,

    current: Option<(PathBuf, u64)>,
    last_scan: Option<Instant>,

    partial: String,
}

impl Watcher {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            current: None,
            last_scan: None,
            partial: String::new(),
        }
    }

    pub fn poll(&mut self) -> Vec<Event> {
        self.rescan_if_due();
        let Some((path, offset)) = self.current.clone() else {
            return Vec::new();
        };

        let Ok(file) = std::fs::File::open(&path) else {
            return Vec::new();
        };
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        if len < offset {
            self.current = Some((path.clone(), 0));
            self.partial.clear();
            return Vec::new();
        }
        if len == offset {
            return Vec::new();
        }

        let mut reader = BufReader::new(file);
        if reader.seek(SeekFrom::Start(offset)).is_err() {
            return Vec::new();
        }

        let mut events = Vec::new();
        let mut read = offset;
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(n) => {
                    read += n as u64;
                    if line.ends_with('\n') {
                        let whole = std::mem::take(&mut self.partial) + line.trim_end();
                        if let Some(event) = parse_line(&whole) {
                            events.push(event);
                        }
                    } else {
                        self.partial.push_str(&line);
                    }
                }
                Err(_) => break,
            }
        }
        self.current = Some((path, read));
        events
    }

    fn rescan_if_due(&mut self) {
        let now = Instant::now();
        if self
            .last_scan
            .is_some_and(|t| now.duration_since(t) < RESCAN)
        {
            return;
        }
        self.last_scan = Some(now);

        let Some(newest) = newest_log(&self.dir) else {
            return;
        };
        if self.current.as_ref().is_some_and(|(p, _)| *p == newest) {
            return;
        }

        self.current = Some((newest, 0));
        self.partial.clear();
    }
}

fn newest_log(dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "log") {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        if best.as_ref().is_none_or(|(t, _)| modified > *t) {
            best = Some((modified, path));
        }
    }
    best.map(|(_, p)| p)
}

fn logs_dir() -> PathBuf {
    crate::data::engine_data().join("files/appData/logs")
}

fn close_on_leave() -> bool {
    close_on_leave_cell().load(std::sync::atomic::Ordering::Relaxed)
}

fn close_on_leave_cell() -> &'static std::sync::atomic::AtomicBool {
    static ON: OnceLock<std::sync::atomic::AtomicBool> = OnceLock::new();
    ON.get_or_init(|| {
        std::sync::atomic::AtomicBool::new(close_on_leave_for(
            std::env::var("CORDIAL_CLOSE_ON_LEAVE").ok().as_deref(),
        ))
    })
}

pub fn set_close_on_leave(on: bool) {
    close_on_leave_cell().store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn current_close_on_leave() -> bool {
    close_on_leave()
}

fn close_on_leave_for(v: Option<&str>) -> bool {
    matches!(v, Some("1") | Some("true") | Some("yes"))
}

static PRESENCE: Mutex<crate::bloxstrap_rpc::Presence> =
    Mutex::new(crate::bloxstrap_rpc::Presence::new());

static STATE: Mutex<cordial_plugins::state::SessionState> =
    Mutex::new(cordial_plugins::state::SessionState {
        place_id: None,
        universe_id: None,
        job_id: None,
        server_address: None,
        user_id: None,
        joined_at: None,
    });

pub fn session_state() -> cordial_plugins::state::SessionState {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

const ROBLOX_BADGE_KEY: &str = "roblox";

static DEFAULTS: Mutex<Option<crate::roblox_api::GameDetails>> = Mutex::new(None);

fn resolve_game_in_background(universe_id: u64) {
    std::thread::spawn(move || {
        let details = crate::roblox_api::resolve_game(universe_id);
        if let Some(d) = &details {
            println!("[cordial] game: {} by {}", d.name, d.creator);
        }
        *DEFAULTS.lock().unwrap_or_else(|e| e.into_inner()) = details;

        crate::plugin_host::publish_core(
            cordial_plugins::core_events::GAME_PRESENCE,
            presence_payload(),
        );
    });
}

fn presence_payload() -> serde_json::Value {
    let mut payload = PRESENCE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .to_payload();
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(map) = payload.as_object_mut() else {
        return payload;
    };
    let Some(place) = state.place_id else {
        return payload;
    };

    map.insert("place_id".into(), serde_json::json!(place));
    if let Some(job) = &state.job_id {
        map.insert("job_id".into(), serde_json::json!(job));
    }
    if let Some(joined) = state.joined_at {
        map.entry("start")
            .or_insert_with(|| serde_json::json!(joined));
    }

    if let Some(universe) = state.universe_id {
        map.entry("large_image_key")
            .or_insert_with(|| serde_json::json!(crate::roblox_api::universe_key(universe)));
    }

    map.entry("small_image_key")
        .or_insert_with(|| serde_json::json!(ROBLOX_BADGE_KEY));
    map.entry("small_text")
        .or_insert_with(|| serde_json::json!("Roblox"));

    if let Some(details) = DEFAULTS.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        map.entry("details")
            .or_insert_with(|| serde_json::json!(details.name));
        map.entry("large_text")
            .or_insert_with(|| serde_json::json!(details.name));
        if !details.creator.is_empty() {
            map.entry("state")
                .or_insert_with(|| serde_json::json!(format!("by {}", details.creator)));
        }
    }
    payload
}

pub fn poll() {
    static WATCHER: Mutex<Option<Watcher>> = Mutex::new(None);
    let mut guard = WATCHER.lock().unwrap_or_else(|e| e.into_inner());
    let watcher = guard.get_or_insert_with(|| Watcher::new(logs_dir()));

    for event in watcher.poll() {
        match event {
            Event::SettingsRefreshed => crate::flag_reapply::note_engine_refresh(),
            Event::Joined {
                place_id,
                universe_id,
                user_id,
            } => {
                println!(
                    "[cordial] game: joined place {place_id} (universe {universe_id}) as {user_id}"
                );
                {
                    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());

                    if state.place_id != Some(place_id) {
                        state.job_id = None;
                    }
                    state.place_id = Some(place_id);
                    state.universe_id = Some(universe_id);
                    state.user_id = Some(user_id);

                    state.joined_at = Some(now_secs());
                }

                crate::control::game_joined(&session_state());
                crate::plugin_host::publish_core(
                    cordial_plugins::core_events::GAME_PRESENCE,
                    presence_payload(),
                );
                resolve_game_in_background(universe_id);
            }
            Event::Joining { job_id, place_id } => {
                println!("[cordial] game: joining server {job_id} of place {place_id}");
                let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());

                if state.place_id != Some(place_id) {
                    state.left();
                }
                state.place_id = Some(place_id);
                state.job_id = Some(job_id);
            }
            Event::Server { address, port } => {
                println!("[cordial] game: server {address}:{port}");
                STATE
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .server_address = Some(address);
            }
            Event::Left => {
                println!("[cordial] game: left");

                *PRESENCE.lock().unwrap_or_else(|e| e.into_inner()) =
                    crate::bloxstrap_rpc::Presence::new();

                *DEFAULTS.lock().unwrap_or_else(|e| e.into_inner()) = None;
                STATE.lock().unwrap_or_else(|e| e.into_inner()).left();
                crate::control::game_left();
                crate::plugin_host::publish_core(
                    cordial_plugins::core_events::GAME_PRESENCE,
                    serde_json::json!({}),
                );
                if close_on_leave() {
                    println!("[cordial] game: CORDIAL_CLOSE_ON_LEAVE is set; closing");
                    crate::android::looper::request_quit();
                }
            }
            Event::Rpc(line) => match crate::bloxstrap_rpc::parse_line(&line) {
                Ok(Some(command)) => {
                    let mut merged = PRESENCE.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(launch) = merged.apply(command) {
                        println!(
                            "[cordial] game: BloxstrapRPC launch data ({} bytes)",
                            launch.len()
                        );
                    } else {
                        let wanted: Vec<String> =
                            [merged.large_image.value(), merged.small_image.value()]
                                .into_iter()
                                .flatten()
                                .map(|image| image.asset_id.clone())
                                .collect();
                        drop(merged);
                        crate::plugin_host::publish_core(
                            cordial_plugins::core_events::GAME_PRESENCE,
                            presence_payload(),
                        );
                        if !wanted.is_empty() {
                            std::thread::spawn(move || {
                                for asset in &wanted {
                                    crate::roblox_api::resolve_asset(asset);
                                }
                                crate::plugin_host::publish_core(
                                    cordial_plugins::core_events::GAME_PRESENCE,
                                    presence_payload(),
                                );
                            });
                        }
                    }
                }
                Ok(None) => {}
                Err(e) => println!("[cordial] game: unusable BloxstrapRPC line: {e}"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const JOIN: &str = "2026-08-31T03:14:18.878Z,159.878708,bf08c6c0,6 [FLog::GameJoinLoadTime] \
         Report game_join_loadtime: sid:6baeb082-4060-42cf-85f4-e8282c7a8bfd, \
         clienttime:1788146058.128000021, join_time:1.2011154180000005454, referral_page:, \
         placeid:17625359962, userid:1826805362, universeid:6035872082, ";
    const UDMUX: &str = "2026-08-31T03:14:18.884Z,159.884491,bf08c6c0,7 [FLog::Network] \
         UDMUX Address = 128.116.51.33, Port = 50363 | RCC Server Address = 10.60.2.168, Port = 50363";
    const LEAVE: &str =
        "2026-08-31T03:14:53.310Z,194.310760,bd3bd6c0,6 [FLog::SingleSurfaceApp] leaveUGCGameInternal";

    #[test]
    fn a_join_yields_every_id_on_the_line() {
        assert_eq!(
            parse_line(JOIN),
            Some(Event::Joined {
                place_id: 17625359962,
                universe_id: 6035872082,
                user_id: 1826805362,
            })
        );
    }

    #[test]
    fn joining_yields_the_job_id() {
        let line = "2026-08-31T03:14:17.000Z,1,a,6 [FLog::Output] ! Joining game \
                    '3182c122-8e1c-4f50-b0ac-6fb67ba0082f' place 17625359962 at 10.60.2.168";
        assert_eq!(
            parse_line(line),
            Some(Event::Joining {
                job_id: "3182c122-8e1c-4f50-b0ac-6fb67ba0082f".into(),
                place_id: 17625359962,
            })
        );
    }

    #[test]
    fn a_job_id_that_is_not_a_uuid_is_refused() {
        for bad in [
            "short",
            "../../etc/passwd",
            "3182c122 8e1c 4f50 b0ac 6fb67ba0082f!!",
        ] {
            let line = format!("[FLog::Output] ! Joining game '{bad}' place 1 at 10.0.0.1");
            assert_eq!(parse_line(&line), None, "{bad}");
        }
    }

    #[test]
    fn the_server_is_the_udmux_address_and_not_the_rcc_one() {
        assert_eq!(
            parse_line(UDMUX),
            Some(Event::Server {
                address: "128.116.51.33".into(),
                port: 50363
            })
        );
    }

    #[test]
    fn leaving_is_recognised() {
        assert_eq!(parse_line(LEAVE), Some(Event::Left));
    }

    #[test]
    fn a_disconnect_is_not_a_leave() {
        for line in [
            "2026-08-31T03:11:44.510Z,5.510133,409d16c0,6 [DFLog::SignalRCoreError] ID: 1 \
             Disconnected - Websocket error: 401 Unauthorized",
            "2026-08-31T03:14:53.338Z,194.338837,bf08c6c0,6,Info [DFLog::NetworkClient] \
             Client:Disconnect",
            "2026-08-31T03:16:55.333Z,316.333099,5b43f6c0,7 [FLog::Network] Connection lost: \
             connectMode: Peer Disconnected, timeMS:316332, connectionTime 200359",
            "2026-08-31T03:16:55.333Z,316.333221,5b43f6c0,7 [FLog::Network] Disconnection \
             Notification. Reason: 267",
            "2026-08-31T03:14:54.395Z,195.395447,bf08c6c0,7 \
             [DFLog::MegaReplicatorLogDisconnectCleanUpLog] Destroying MegaReplicator.",
        ] {
            assert_eq!(parse_line(line), None, "{line}");
        }
    }

    #[test]
    fn an_uninteresting_line_is_uninteresting() {
        for line in ["", "   ", "not a log line at all", "[FLog::Output] hello"] {
            assert_eq!(parse_line(line), None, "{line:?}");
        }
    }

    #[test]
    fn an_rpc_line_is_passed_through_for_the_protocol_module() {
        let line =
            "2026-08-31T03:14:18.878Z,1,a,6 [FLog::Output] [BloxstrapRPC] {\"command\":\"x\"}";
        assert_eq!(parse_line(line), Some(Event::Rpc(line.to_owned())));
    }

    #[test]
    fn a_join_line_without_both_ids_is_not_a_join() {
        let no_universe =
            "[FLog::GameJoinLoadTime] Report game_join_loadtime: placeid:1, userid:2,";
        assert_eq!(parse_line(no_universe), None);
    }

    #[test]
    fn a_line_that_arrives_in_two_pieces_is_still_parsed() {
        let dir = std::env::temp_dir().join(format!("cordial-gamelog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("session.log");

        let (head, tail) = JOIN.split_at(60);
        std::fs::write(&log, head).unwrap();

        let mut w = Watcher::new(&dir);
        assert_eq!(w.poll(), Vec::new(), "half a line is not an event yet");

        std::fs::write(&log, format!("{head}{tail}\n")).unwrap();

        assert_eq!(
            w.poll(),
            vec![Event::Joined {
                place_id: 17625359962,
                universe_id: 6035872082,
                user_id: 1826805362,
            }],
            "the two halves must join up"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "needs a real engine log; set CORDIAL_GAME_LOG"]
    fn whole_log_from_a_real_session() {
        let Ok(path) = std::env::var("CORDIAL_GAME_LOG") else {
            panic!("set CORDIAL_GAME_LOG to a real *_Player_*.log");
        };
        let text = std::fs::read_to_string(&path).expect("read the log");
        let (mut joins, mut leaves, mut servers, mut rpc) = (0, 0, 0, 0);
        for line in text.lines() {
            match parse_line(line) {
                Some(Event::Joined {
                    place_id,
                    universe_id,
                    user_id,
                }) => {
                    joins += 1;
                    println!("join   place {place_id} universe {universe_id} user {user_id}");
                }
                Some(Event::Joining { job_id, place_id }) => {
                    println!("server {job_id} place {place_id}");
                }
                Some(Event::Server { address, port }) => {
                    servers += 1;
                    println!("server {address}:{port}");
                }
                Some(Event::Left) => {
                    leaves += 1;
                    println!("leave");
                }
                Some(Event::Rpc(_)) => rpc += 1,
                Some(Event::SettingsRefreshed) => println!("settings refresh finished"),
                None => {}
            }
        }
        println!(
            "{} lines: {joins} joins, {leaves} leaves, {servers} servers, {rpc} rpc",
            text.lines().count()
        );
        assert!(joins > 0, "no join found in {path}");
        assert!(leaves > 0, "no leave found in {path}");
    }

    #[test]
    fn closing_on_leave_is_opt_in() {
        assert!(!close_on_leave_for(None), "absent means no");
        assert!(!close_on_leave_for(Some("0")));
        assert!(!close_on_leave_for(Some("")));
        assert!(!close_on_leave_for(Some("off")));
        assert!(!close_on_leave_for(Some("no")));
        for on in ["1", "true", "yes"] {
            assert!(close_on_leave_for(Some(on)), "{on} should turn it on");
        }
    }

    #[test]
    fn a_games_bloxstrap_rpc_becomes_a_presence_payload() {
        let printed = [
            r#"2026-09-01T00:10:00.000Z,1,a,6 [FLog::Output] [BloxstrapRPC] {"command":"SetRichPresence","data":{"details":"Fighting the Boss","state":"Round 3 of 5"}}"#,
            r#"2026-09-01T00:10:05.000Z,1,a,6 [FLog::Output] [BloxstrapRPC] {"command":"SetRichPresence","data":{"timeStart":1788200000}}"#,
        ];
        let mut merged = crate::bloxstrap_rpc::Presence::new();
        for line in printed {
            let Some(Event::Rpc(raw)) = parse_line(line) else {
                panic!("the watcher did not recognise {line}");
            };
            let command = crate::bloxstrap_rpc::parse_line(&raw)
                .expect("parses")
                .expect("is a command");
            assert!(
                merged.apply(command).is_none(),
                "neither line is launch data"
            );
        }

        let payload = merged.to_payload();
        assert_eq!(payload["details"], "Fighting the Boss");
        assert_eq!(
            payload["state"], "Round 3 of 5",
            "the first line must survive the second"
        );
        assert_eq!(payload["start"], 1788200000);
        assert!(
            payload.get("end").is_none(),
            "a field the game never set is absent, not null"
        );
    }

    #[test]
    fn a_fresh_presence_carries_nothing() {
        let payload = crate::bloxstrap_rpc::Presence::new().to_payload();
        assert_eq!(payload, serde_json::json!({}));
    }

    #[test]
    fn a_refresh_is_an_event_and_a_failed_fetch_is_not() {
        let finished = "2026-08-24T02:40:30.525Z,120.525764,c616d6c0,6,Info \
             [FLog::DynamicFastVariableReloader] DynamicFastVariableReloader finished flag fetch. \
             Tombstone status: invalid";
        let failed = "2026-08-02T04:25:33.438Z,120.438156,348886c0,6,Warning \
             [FLog::DynamicFastVariableReloader] Could not fetch settings";
        let rollout = "2026-08-02T04:25:33.438Z,120.438156,348886c0,6,Info \
             [FLog::DynamicFastVariableReloader] Setting rollout time to local time";
        assert_eq!(parse_line(finished), Some(Event::SettingsRefreshed));
        let skipped = "2026-09-30T22:33:02.260Z,120,260689,61bfb6c0,6,Info \
             [FLog::DynamicFastVariableReloader] Skipping flag cache write: server channel differs \
             from current session channel, preserving prefetched cache";
        assert_eq!(
            parse_line(skipped),
            Some(Event::SettingsRefreshed),
            "another wording of the same refresh"
        );
        assert_eq!(parse_line(failed), None);
        assert_eq!(parse_line(rollout), None);
    }

    #[test]
    fn the_watcher_reports_a_refresh_when_the_line_lands() {
        let dir =
            std::env::temp_dir().join(format!("cordial-game-log-refresh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("player.log");
        let line = "2026-08-24T02:40:30.525Z,120.525764,c616d6c0,6,Info \
             [FLog::DynamicFastVariableReloader] DynamicFastVariableReloader finished flag fetch. \
             Tombstone status: invalid";
        std::fs::write(
            &log,
            "2026-08-24T02:40:30.489Z,120.4,c6,6 [FLog::Output] Settings Date header\n",
        )
        .unwrap();
        let mut w = Watcher::new(&dir);
        assert_eq!(w.poll(), Vec::new());

        let (head, tail) = line.split_at(40);
        std::fs::OpenOptions::new()
            .append(true)
            .open(&log)
            .unwrap()
            .write_all(head.as_bytes())
            .unwrap();
        assert_eq!(w.poll(), Vec::new());
        let mut f = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
        f.write_all(tail.as_bytes()).unwrap();
        f.write_all(b"\n").unwrap();
        assert_eq!(w.poll(), vec![Event::SettingsRefreshed]);
        assert_eq!(w.poll(), Vec::new(), "reported once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_to_watch_is_not_a_failure() {
        let mut w = Watcher::new("/nonexistent/cordial/logs");
        assert_eq!(w.poll(), Vec::new());
        assert_eq!(w.poll(), Vec::new());
    }
}
