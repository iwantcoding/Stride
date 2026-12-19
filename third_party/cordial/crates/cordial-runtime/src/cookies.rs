use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::secrets::{self, Kind, Store};

pub use cordial_linker_sys::game_activity::Jar;

const KIND: Kind = Kind::Cookies;

const HEADER: &str = "# cordial cookie store v1 -- a live Roblox session. Treat it as a password.";

const SEED_HOSTS: [&str; 4] = [
    "roblox.com",
    ".roblox.com",
    "apis.roblox.com",
    "auth.roblox.com",
];

const SETTINGS: &str = "com/roblox/engine/jni/NativeSettingsInterface";

static PULL: AtomicUsize = AtomicUsize::new(0);

static PUSH: AtomicUsize = AtomicUsize::new(0);

static OBSERVED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

static DIRTY: AtomicBool = AtomicBool::new(false);

pub fn enabled() -> bool {
    std::env::var_os("CORDIAL_SKIP_COOKIES").is_none()
}

pub fn path() -> PathBuf {
    crate::data::root().join(KIND.name())
}

pub fn where_kept() -> String {
    secrets::where_kept(secrets::active(), &crate::data::root(), KIND)
}

pub unsafe extern "C" fn observe_host(host: *const std::ffi::c_char) {
    if host.is_null() {
        return;
    }

    let host = unsafe { std::ffi::CStr::from_ptr(host) };
    let Ok(host) = host.to_str() else { return };
    if host.is_empty() {
        return;
    }
    if let Ok(mut set) = OBSERVED.lock() {
        set.insert(host.to_string());
    }
    DIRTY.store(true, Ordering::Release);
}

pub unsafe fn set_pull(native: *mut std::ffi::c_void) {
    PULL.store(native as usize, Ordering::Release);
}

pub unsafe fn set_push(native: *mut std::ffi::c_void) {
    PUSH.store(native as usize, Ordering::Release);
}

fn to_settable(jar: &Jar) -> String {
    let mut pairs: Vec<String> = Vec::new();
    for record in jar.expose().split("; ") {
        let fields: Vec<&str> = record.split('\t').collect();
        if fields.len() < 7 {
            continue;
        }
        let name = fields[fields.len() - 2];
        let value = fields[fields.len() - 1];
        if name.is_empty() {
            continue;
        }
        pairs.push(format!("{name}={value}"));
    }
    pairs.join("; ")
}

fn escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len() + 8);
    for c in v.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),

            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

pub fn load(dir: &Path) -> Vec<(String, Jar)> {
    load_from(secrets::active(), dir)
}

fn load_from(store: Store, dir: &Path) -> Vec<(String, Jar)> {
    let Some(text) = secrets::load(store, dir, KIND) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut stale = 0;
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let Some((host, jar)) = line.split_once('\t') else {
            continue;
        };
        let jar = unescape(jar);

        if jar.contains('\t') || !jar.contains('=') {
            stale += 1;
            continue;
        }
        out.push((host.to_string(), Jar::from_stored(jar)));
    }
    if stale > 0 {
        println!(
            "  [cookies] discarded {stale} record(s) in an old on-disk format; \
             they would have been accepted by the engine and silently ignored. \
             Signing in again will write the store in the current format."
        );
    }
    out
}

pub fn save(dir: &Path, records: &[(String, Jar)]) -> std::io::Result<()> {
    save_to(secrets::active(), dir, records)
}

fn save_to(store: Store, dir: &Path, records: &[(String, Jar)]) -> std::io::Result<()> {
    let mut body = String::new();
    writeln!(body, "{HEADER}").expect("writing to a String cannot fail");
    for (host, jar) in records {
        if host.contains(['\t', '\n']) {
            continue;
        }
        writeln!(body, "{host}\t{}", escape(jar.expose()))
            .expect("writing to a String cannot fail");
    }
    secrets::save(store, dir, KIND, &body)
}

const FLUSH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);

pub fn flush_if_dirty() {
    if DIRTY.swap(false, Ordering::AcqRel) {
        flush("changed");
        return;
    }

    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let due = {
        let Ok(mut last) = LAST.lock() else { return };
        let now = std::time::Instant::now();
        match *last {
            Some(t) if now.duration_since(t) < FLUSH_INTERVAL => false,
            _ => {
                *last = Some(now);
                true
            }
        }
    };
    if due {
        flush("periodic");
    }
}

pub fn flush(reason: &str) {
    if !enabled() {
        return;
    }
    let native = PULL.load(Ordering::Acquire);
    if native == 0 {
        return;
    }

    let push = PUSH.load(Ordering::Acquire);
    if push != 0 && std::env::var_os("CORDIAL_COOKIE_PROBE").is_some() {
        unsafe {
            probe(
                push as *mut std::ffi::c_void,
                native as *mut std::ffi::c_void,
                reason,
            );
        }
    }

    let mut hosts: BTreeSet<String> = SEED_HOSTS.iter().map(|h| h.to_string()).collect();
    let observed = if let Ok(set) = OBSERVED.lock() {
        hosts.extend(set.iter().cloned());
        set.len()
    } else {
        0
    };

    let mut records: Vec<(String, Jar)> = Vec::new();
    for host in hosts {
        match unsafe {
            cordial_linker_sys::game_activity::cookies_for_domain(
                native as *mut std::ffi::c_void,
                SETTINGS,
                &host,
            )
        } {
            Ok(jar) if !jar.is_empty() => {
                let settable = to_settable(&jar);
                if !settable.is_empty() {
                    records.push((host, Jar::from_stored(settable)));
                }
            }
            Ok(_) => {}

            Err(e) => eprintln!("[cookies] {host}: {e}"),
        }
    }
    if records.is_empty() {
        if reason != "periodic" {
            println!(
                "  [cookies] {reason}: the engine's jar is empty for all \
                 {} host(s) tried ({observed} observed); nothing saved",
                SEED_HOSTS.len() + observed
            );
        }
        return;
    }

    let dir = crate::data::root();
    match save(&dir, &records) {
        Ok(()) => {
            let bytes: usize = records.iter().map(|(_, j)| j.len()).sum();
            println!(
                "  [cookies] {reason}: saved {} domain(s), {bytes} bytes to {}",
                records.len(),
                where_kept()
            );
        }

        Err(e) => eprintln!("[cookies] the session was not saved: {e}"),
    }
}

fn shape(jar: &Jar) -> String {
    let v = jar.expose();
    let count = |c: char| v.matches(c).count();
    let widths: Vec<usize> = v.split('\t').map(|f| f.len()).collect();
    format!(
        "{} newline(s), {} tab(s), {} semicolon(s), {} equals; {} field(s) widths {:?}",
        count('\n'),
        count('\t'),
        count(';'),
        count('='),
        widths.len(),
        widths
    )
}

pub unsafe fn probe(
    set_native: *mut std::ffi::c_void,
    get_native: *mut std::ffi::c_void,
    when: &str,
) {
    const MARKER: &str = "CORDIALPROBE=1";
    println!("  [cookies] probe at {when}: set the marker, then read it back");
    for domain in [
        "roblox.com",
        ".roblox.com",
        "www.roblox.com",
        "https://roblox.com",
        "https://www.roblox.com/",
    ] {
        let set = unsafe {
            cordial_linker_sys::game_activity::call_static_strings(
                set_native,
                SETTINGS,
                &[domain, MARKER],
            )
        };

        let got = unsafe {
            cordial_linker_sys::game_activity::cookies_for_domain(get_native, SETTINGS, domain)
        };
        match (set, got) {
            (Ok(()), Ok(jar)) => println!(
                "    {domain:<26} set ok, read back {} bytes, {}",
                jar.len(),
                shape(&jar)
            ),
            (Ok(()), Err(e)) => println!("    {domain:<26} set ok, read failed: {e}"),
            (Err(e), _) => println!("    {domain:<26} set failed: {e}"),
        }
    }
}

pub unsafe fn restore(set_native: *mut std::ffi::c_void) -> usize {
    if !enabled() {
        return 0;
    }
    let dir = crate::data::root();
    let records = load(&dir);

    if let Ok(mut set) = OBSERVED.lock() {
        for (host, _) in &records {
            set.insert(host.clone());
        }
    }

    let mut restored = 0;
    for (host, jar) in &records {
        match unsafe {
            cordial_linker_sys::game_activity::call_static_strings(
                set_native,
                SETTINGS,
                &[host.as_str(), jar.expose()],
            )
        } {
            Ok(()) => restored += 1,
            Err(e) => eprintln!("[cookies] {host}: nativeSetMultipleCookies failed: {e}"),
        }
    }

    let pull = PULL.load(Ordering::Acquire);
    if restored > 0 && pull != 0 {
        for (host, jar) in &records {
            let wanted = jar.expose().split("; ").filter(|p| !p.is_empty()).count();

            match unsafe {
                cordial_linker_sys::game_activity::cookies_for_domain(
                    pull as *mut std::ffi::c_void,
                    SETTINGS,
                    host,
                )
            } {
                Ok(back) => {
                    let got = to_settable(&back)
                        .split("; ")
                        .filter(|p| !p.is_empty())
                        .count();
                    if got >= wanted {
                        println!("  [cookies] {host}: engine holds {got} cookie(s) after restore");
                    } else {
                        println!(
                            "  [cookies] {host}: wrote {wanted} cookie(s) but the engine holds \
                             {got}; the session did not take"
                        );
                    }
                }
                Err(e) => println!("  [cookies] {host}: could not read back: {e}"),
            }
        }
    }
    restored
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const FILE: &str = KIND.name();

    fn scratch(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("cordial-cookie-test-{tag}"));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn save(dir: &Path, records: &[(String, Jar)]) -> std::io::Result<()> {
        save_to(Store::File, dir, records)
    }

    fn load(dir: &Path) -> Vec<(String, Jar)> {
        load_from(Store::File, dir)
    }

    #[test]
    fn a_saved_session_is_not_readable_by_other_users() {
        let dir = scratch("perms");
        save(
            &dir,
            &[("roblox.com".into(), Jar::from_stored("a=b".into()))],
        )
        .unwrap();
        let mode = std::fs::metadata(dir.join(FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o177,
            0,
            "a session must not be readable by anyone else"
        );
    }

    #[test]
    fn a_session_survives_the_round_trip() {
        let dir = scratch("roundtrip");
        let written = vec![
            (
                "roblox.com".to_string(),
                Jar::from_stored(".ROBLOSECURITY=xxx; path=/".into()),
            ),
            (
                ".roblox.com".to_string(),
                Jar::from_stored("GuestData=UserID=-1".into()),
            ),
        ];
        save(&dir, &written).unwrap();
        let read = load(&dir);
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].0, "roblox.com");
        assert_eq!(read[0].1.expose(), ".ROBLOSECURITY=xxx; path=/");
        assert_eq!(read[1].1.expose(), "GuestData=UserID=-1");
    }

    #[test]
    fn no_session_saved_reads_as_signed_out_rather_than_as_a_failure() {
        let dir = scratch("absent");
        assert!(load(&dir).is_empty());
        std::fs::write(dir.join(FILE), "not a store at all\n\n#\n").unwrap();
        assert!(load(&dir).is_empty());
    }

    #[test]
    fn an_interrupted_write_cannot_leave_a_half_token() {
        let dir = scratch("atomic");
        save(
            &dir,
            &[("roblox.com".into(), Jar::from_stored("a=1".into()))],
        )
        .unwrap();
        save(
            &dir,
            &[("roblox.com".into(), Jar::from_stored("a=2".into()))],
        )
        .unwrap();
        assert!(
            !dir.join(format!("{FILE}.new")).exists(),
            "the temp file must not survive"
        );
        assert_eq!(
            load(&dir)[0].1.expose(),
            "a=2",
            "the second save must win whole"
        );
    }

    #[test]
    fn one_record_per_line_whatever_the_jar_contains() {
        let dir = scratch("layout");
        let jar = ".ROBLOSECURITY=a-value-with-a-\\-backslash; other=1";
        save(&dir, &[("roblox.com".into(), Jar::from_stored(jar.into()))]).unwrap();

        let raw = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(
            raw.lines().count(),
            2,
            "header plus exactly one record: {raw:?}"
        );

        let read = load(&dir);
        assert_eq!(read.len(), 1);
        assert_eq!(
            read[0].1.expose(),
            jar,
            "and it must come back byte for byte"
        );
    }

    #[test]
    fn escaping_round_trips_every_separator_it_has_to() {
        for original in [
            "a\tb",
            "a\nb",
            "a\\b",
            "a\\tb",
            "trailing\\",
            ".roblox.com\tTRUE\t/\tTRUE\t0\tname\tvalue",
        ] {
            assert_eq!(unescape(&escape(original)), original, "on {original:?}");
        }
    }

    #[test]
    fn a_store_in_the_pre_conversion_format_is_discarded_not_replayed() {
        let dir = scratch("stale-format");
        let netscape = "#HttpOnly_.roblox.com\tTRUE\t/\tFALSE\t0\t.ROBLOSECURITY\tvalue";
        save(
            &dir,
            &[
                ("roblox.com".into(), Jar::from_stored(netscape.into())),
                (
                    "apis.roblox.com".into(),
                    Jar::from_stored("a=1; b=2".into()),
                ),
            ],
        )
        .unwrap();
        let read = load(&dir);
        assert_eq!(
            read.len(),
            1,
            "the Netscape-form record must not be replayed"
        );
        assert_eq!(
            read[0].0, "apis.roblox.com",
            "and the settable one must survive"
        );
    }

    #[test]
    fn a_host_that_would_split_a_record_is_refused() {
        let dir = scratch("bad-host");
        save(
            &dir,
            &[
                ("roblox.com".into(), Jar::from_stored("good=1".into())),
                ("evil\tcom".into(), Jar::from_stored("a=1".into())),
            ],
        )
        .unwrap();
        let read = load(&dir);
        assert_eq!(read.len(), 1, "only the well-formed record survives");
        assert_eq!(read[0].0, "roblox.com");
    }

    #[test]
    fn a_jar_does_not_print_its_contents() {
        let jar = Jar::from_stored(".ROBLOSECURITY=super-secret-value".into());
        let shown = format!("{jar:?}");
        assert!(!shown.contains("secret"), "Debug must not reveal a session");
        assert!(
            shown.contains("33 bytes"),
            "but it must still be useful: {shown}"
        );
    }
}
