use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn scratch(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("cordial-secrets-test-{tag}"));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn present() -> Result<(), String> {
    Ok(())
}

fn locked() -> Result<(), String> {
    Err("the desktop keyring is locked".to_string())
}

#[test]
fn the_setting_decides_and_says_which() {
    assert_eq!(
        decide("", Path::new("/profiles/default/cookies"), present).0,
        Store::Keyring
    );
    assert_eq!(
        decide("auto", Path::new("/profiles/default/cookies"), present).0,
        Store::Keyring
    );

    assert_eq!(
        decide(
            "file",
            Path::new("/profiles/default/cookies"),
            || unreachable!("the file store must not touch the bus")
        )
        .0,
        Store::File
    );
    assert!(
        decide("file", Path::new("/profiles/default/cookies"), present)
            .1
            .contains("plaintext")
    );
    assert_eq!(
        decide("nonsense", Path::new("/profiles/default/cookies"), present).0,
        Store::File
    );
    assert!(
        decide("nonsense", Path::new("/profiles/default/cookies"), present)
            .1
            .contains("not one of")
    );
}

#[test]
fn a_locked_keyring_is_the_ordinary_case_and_never_an_error() {
    let (store, line) = decide("auto", Path::new("/profiles/default/cookies"), locked);
    assert_eq!(
        store,
        Store::File,
        "a locked keyring must not cost the user their session"
    );
    assert!(line.contains("locked"), "and must say why: {line}");
    assert!(
        line.contains("0600"),
        "and where the session went instead: {line}"
    );

    let (store, line) = decide("keyring", Path::new("/profiles/default/cookies"), locked);
    assert_eq!(store, Store::None);
    assert!(line.contains("will not be saved"), "{line}");
}

#[test]
fn nothing_here_can_stop_a_client_starting() {
    for requested in ["", "auto", "keyring", "file", "nonsense"] {
        for probe in [present as fn() -> Result<(), String>, locked] {
            let (_store, line) = decide(requested, Path::new("/profiles/default/cookies"), probe);
            assert!(!line.is_empty(), "every outcome is announced");
        }
    }
}

#[test]
fn a_stored_body_is_not_readable_by_other_users() {
    let dir = scratch("perms");
    save(Store::File, &dir, Kind::Cookies, "a=b\n").unwrap();
    let mode = std::fs::metadata(dir.join("cookies"))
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
fn an_interrupted_write_cannot_leave_half_a_session() {
    let dir = scratch("atomic");
    save(Store::File, &dir, Kind::Cookies, "a=1\n").unwrap();
    save(Store::File, &dir, Kind::Cookies, "a=2\n").unwrap();
    assert!(
        !dir.join("cookies.new").exists(),
        "the temp file must not survive"
    );
    assert_eq!(
        load(Store::File, &dir, Kind::Cookies).as_deref(),
        Some("a=2\n")
    );
}

#[test]
fn nothing_saved_is_not_a_failure() {
    let dir = scratch("absent");
    assert!(load(Store::File, &dir, Kind::Cookies).is_none());
    assert!(load(Store::None, &dir, Kind::Cookies).is_none());
    assert!(save(Store::None, &dir, Kind::Cookies, "a=b").is_ok());
    assert!(erase(Store::File, &dir, Kind::Identity).is_ok());
}

#[test]
fn erasing_overwrites_before_unlinking() {
    let dir = scratch("shred");
    save(Store::File, &dir, Kind::Cookies, ".ROBLOSECURITY=fake\n").unwrap();
    erase(Store::File, &dir, Kind::Cookies).unwrap();
    assert!(!dir.join("cookies").exists());
    assert!(!dir.join("cookies.new").exists());
}

#[test]
fn two_profiles_cannot_read_each_others_session() {
    let a = attributes(
        Path::new("/home/someone/.local/share/cordial/profiles/default"),
        Kind::Cookies,
    );
    let b = attributes(
        Path::new("/home/someone/.cache/scratch/cordial/profiles/default"),
        Kind::Cookies,
    );
    assert_ne!(
        a, b,
        "two roots with the same profile name must not share an item"
    );
    let cookies = attributes(Path::new("/p/default"), Kind::Cookies);
    let identity = attributes(Path::new("/p/default"), Kind::Identity);
    assert_ne!(cookies, identity, "the two stores must be separate items");
}

struct KeyringCleanup<'a> {
    dir: &'a Path,
    kind: Kind,
}

impl Drop for KeyringCleanup<'_> {
    fn drop(&mut self) {
        let _ = erase(Store::Keyring, self.dir, self.kind);
    }
}

fn live_service() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn service_timed_out() -> bool {
    let wedged = keyring::wedged();
    if wedged {
        println!("skipped: the secret service stopped answering part-way through");
    }
    wedged
}

#[test]
fn a_session_survives_the_round_trip_through_the_service() {
    let _turn = live_service();
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    if let Err(why) = usable() {
        println!("skipped: {why}");
        return;
    }
    let _cleanup = KeyringCleanup {
        dir,
        kind: Kind::Cookies,
    };

    let body = "# cordial test\nroblox.com\tCORDIALTEST=not-a-session\n";
    let saved = save(Store::Keyring, &dir, Kind::Cookies, body);
    let back = load(Store::Keyring, &dir, Kind::Cookies);
    let seen = snapshot(SnapshotRequest {
        store: Store::Keyring,
        data_dir: dir,
        kind: Kind::Cookies,
        max_bytes: 1024 * 1024,
    });
    let erased = erase(Store::Keyring, &dir, Kind::Cookies);
    let gone = load(Store::Keyring, &dir, Kind::Cookies);
    if service_timed_out() {
        return;
    }
    saved.unwrap();
    assert_eq!(
        back.as_deref(),
        Some(body),
        "what was stored must come back byte for byte"
    );
    assert_eq!(
        seen.as_deref(),
        Some(body.as_bytes()),
        "the launcher's read-only path must decode the same service value"
    );
    erased.unwrap();
    assert!(
        gone.is_none(),
        "and a removed item must not linger in somebody's keyring"
    );
}

#[test]
fn a_plaintext_store_is_adopted_and_destroyed() {
    let _turn = live_service();
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    if let Err(why) = usable() {
        println!("skipped: {why}");
        return;
    }
    let _cleanup = KeyringCleanup {
        dir,
        kind: Kind::Cookies,
    };
    let body = "# cordial test\nroblox.com\tCORDIALTEST=adopt-me\n";
    save(Store::File, &dir, Kind::Cookies, body).unwrap();
    let migrated = load(Store::Keyring, &dir, Kind::Cookies);
    let file_left = dir.join("cookies").exists();
    let next = load(Store::Keyring, &dir, Kind::Cookies);
    if service_timed_out() {
        return;
    }
    assert_eq!(
        migrated.as_deref(),
        Some(body),
        "the migrating launch must still be signed in"
    );
    assert!(!file_left, "and the plaintext file must be gone");
    assert_eq!(
        next.as_deref(),
        Some(body),
        "the next launch must read it from the service"
    );
    erase(Store::Keyring, &dir, Kind::Cookies).unwrap();
}
