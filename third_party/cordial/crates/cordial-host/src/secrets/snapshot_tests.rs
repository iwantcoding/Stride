use super::*;

#[test]
fn keyring_snapshot_prefers_plaintext_without_migrating_it() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    std::fs::write(dir.join("identity"), b"plaintext identity").unwrap();
    let request = SnapshotRequest {
        store: Store::Keyring,
        data_dir: &dir,
        kind: Kind::Identity,
        max_bytes: 16 * 1024,
    };

    let bytes = snapshot_with(request, |_| {
        panic!("a readable plaintext value has runtime precedence")
    });

    assert_eq!(bytes.as_deref(), Some(b"plaintext identity".as_slice()));
    assert!(dir.join("identity").is_file());
}

#[test]
fn keyring_snapshot_reads_service_when_plaintext_is_absent() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    let request = SnapshotRequest {
        store: Store::Keyring,
        data_dir: &dir,
        kind: Kind::Identity,
        max_bytes: 16 * 1024,
    };

    let bytes = snapshot_with(request, |_| Ok(Some("keyring identity".to_string())));

    assert_eq!(bytes.as_deref(), Some(b"keyring identity".as_slice()));
}

#[test]
fn unavailable_keyring_and_none_store_fail_closed() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    std::fs::write(dir.join("identity"), b"ignored identity").unwrap();
    let none = SnapshotRequest {
        store: Store::None,
        data_dir: &dir,
        kind: Kind::Identity,
        max_bytes: 16 * 1024,
    };

    let ignored = snapshot_with(none, |_| panic!("Store::None must not touch the keyring"));

    assert!(ignored.is_none());

    std::fs::remove_file(dir.join("identity")).unwrap();
    let keyring = SnapshotRequest {
        store: Store::Keyring,
        data_dir: &dir,
        kind: Kind::Identity,
        max_bytes: 16 * 1024,
    };

    assert!(snapshot_with(keyring, |_| Err("locked".to_string())).is_none());
}

#[test]
fn snapshots_refuse_values_over_the_requested_bound() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    std::fs::write(dir.join("cookies"), b"12345").unwrap();
    let file = SnapshotRequest {
        store: Store::File,
        data_dir: &dir,
        kind: Kind::Cookies,
        max_bytes: 4,
    };

    assert!(snapshot_with(file, |_| unreachable!()).is_none());
    std::fs::remove_file(dir.join("cookies")).unwrap();
    let keyring = SnapshotRequest {
        store: Store::Keyring,
        ..file
    };
    assert!(snapshot_with(keyring, |_| Ok(Some("12345".to_string()))).is_none());
}
