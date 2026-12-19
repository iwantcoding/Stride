use std::sync::OnceLock;

pub use cordial_host::secrets::{
    erase, load, save, snapshot, usable, where_kept, Kind, SnapshotRequest, Store,
};

pub fn active() -> Store {
    static ACTIVE: OnceLock<Store> = OnceLock::new();
    *ACTIVE.get_or_init(|| cordial_host::secrets::configured(&crate::data::root().join("cookies")))
}
