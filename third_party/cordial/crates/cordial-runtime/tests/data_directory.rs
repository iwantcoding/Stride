use std::os::unix::fs::PermissionsExt;

#[test]
fn configured_data_root_is_created_private_and_used_for_engine_data() {
    let path = std::env::temp_dir().join(format!("cordial-runtime-data-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);

    cordial_runtime::data::set_root(path.clone()).unwrap();

    assert_eq!(cordial_runtime::data::root(), path);
    assert_eq!(cordial_runtime::data::engine_data(), path.join("data"));
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o700
    );

    std::fs::remove_dir_all(path).unwrap();
}
