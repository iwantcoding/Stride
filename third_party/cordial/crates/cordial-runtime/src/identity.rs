use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::secrets::{self, Kind, Store};

const KIND: Kind = Kind::Identity;

const SCHEMA: u64 = 1;

static CURRENT: Mutex<Option<Identity>> = Mutex::new(None);

#[derive(Clone, PartialEq)]
pub struct Identity {
    user_id: i64,
    username: String,
    display_name: String,
    membership_type: i64,
    is_under13: bool,
    has_subscription: bool,
    country_code: String,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Identity(id present, username {} bytes, display name {} bytes, membership {}, \
             under13 {}, subscription {})",
            self.username.len(),
            self.display_name.len(),
            self.membership_type,
            self.is_under13,
            self.has_subscription
        )
    }
}

impl Identity {
    pub fn user_id(&self) -> i64 {
        self.user_id
    }
    pub fn username(&self) -> &str {
        &self.username
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    pub fn membership_type(&self) -> i64 {
        self.membership_type
    }
    pub fn is_under13(&self) -> bool {
        self.is_under13
    }
    pub fn has_subscription(&self) -> bool {
        self.has_subscription
    }
    pub fn country_code(&self) -> &str {
        &self.country_code
    }
}

pub fn enabled() -> bool {
    std::env::var_os("CORDIAL_SKIP_IDENTITY").is_none()
}

pub fn path() -> PathBuf {
    crate::data::root().join(KIND.name())
}

pub fn where_kept() -> String {
    secrets::where_kept(secrets::active(), &crate::data::root(), KIND)
}

fn from_fields(v: &serde_json::Value) -> Option<Identity> {
    let user_id = v.get("userId")?.as_i64()?;
    let username = v.get("username")?.as_str()?.to_string();
    if user_id == 0 || username.is_empty() {
        return None;
    }
    Some(Identity {
        user_id,
        username,
        display_name: v
            .get("displayName")
            .and_then(|d| d.as_str())
            .unwrap_or_default()
            .to_string(),

        membership_type: v
            .get("membershipType")
            .and_then(|m| m.as_i64())
            .unwrap_or(0),
        is_under13: v
            .get("isUnder13")
            .and_then(|u| u.as_bool())
            .unwrap_or(false),
        has_subscription: v
            .get("hasRobloxSubscription")
            .and_then(|s| s.as_bool())
            .unwrap_or(false),
        country_code: v
            .get("countryCode")
            .and_then(|c| c.as_str())
            .unwrap_or_default()
            .to_string(),
    })
}

pub fn parse(data: &str) -> Option<Identity> {
    let v: serde_json::Value = serde_json::from_str(data).ok()?;
    from_fields(&v)
}

pub fn load(dir: &Path) -> Option<Identity> {
    load_from(secrets::active(), dir)
}

fn load_from(store: Store, dir: &Path) -> Option<Identity> {
    let text = secrets::load(store, dir, KIND)?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    if v.get("schema").and_then(|s| s.as_u64()) != Some(SCHEMA) {
        return None;
    }
    from_fields(&v)
}

pub fn save(dir: &Path, id: &Identity) -> std::io::Result<()> {
    save_to(secrets::active(), dir, id)
}

fn save_to(store: Store, dir: &Path, id: &Identity) -> std::io::Result<()> {
    let body = serde_json::json!({
        "schema": SCHEMA,





        "warning": "a live Roblox identity; treat it as personal data and keep it out of any bug report",
        "userId": id.user_id,
        "username": id.username,
        "displayName": id.display_name,
        "membershipType": id.membership_type,
        "isUnder13": id.is_under13,
        "hasRobloxSubscription": id.has_subscription,
        "countryCode": id.country_code,
    });
    secrets::save(store, dir, KIND, &format!("{body}\n"))
}

pub fn erase(dir: &Path) -> std::io::Result<()> {
    erase_from(secrets::active(), dir)
}

fn erase_from(store: Store, dir: &Path) -> std::io::Result<()> {
    secrets::erase(store, dir, KIND)
}

fn publish(id: &Identity) {
    cordial_linker_sys::game_activity::identity_publish(
        id.user_id,
        &id.username,
        &id.display_name,
        id.membership_type,
        id.is_under13,
        id.has_subscription,
    );
}

pub unsafe extern "C" fn observe_login(data: *const std::ffi::c_char) {
    if !data.is_null() {
        crate::deeplink::note_sign_in();
    }
    if data.is_null() || !enabled() {
        return;
    }

    let data = unsafe { std::ffi::CStr::from_ptr(data) };
    let Ok(data) = data.to_str() else { return };

    let Some(id) = parse(data) else {
        println!(
            "  [identity] a login notification of {} bytes did not carry a usable identity",
            data.len()
        );
        return;
    };

    {
        let Ok(mut current) = CURRENT.lock() else {
            return;
        };
        *current = Some(id.clone());
    }
    publish(&id);

    let dir = crate::data::root();
    match save(&dir, &id) {
        Ok(()) => println!(
            "  [identity] signed in; saved to {} (username {} bytes)",
            where_kept(),
            id.username().len()
        ),

        Err(e) => eprintln!("[identity] the identity was not saved: {e}"),
    }
}

pub extern "C" fn observe_logout() {
    if !enabled() {
        return;
    }
    let had = CURRENT
        .lock()
        .map(|mut c| c.take().is_some())
        .unwrap_or(false);
    cordial_linker_sys::game_activity::identity_clear();
    let dir = crate::data::root();
    match erase(&dir) {
        Ok(()) if had => println!("  [identity] signed out; the saved identity is gone"),
        Ok(()) => {}
        Err(e) => eprintln!("[identity] could not remove the saved identity: {e}"),
    }
}

pub fn restore() -> bool {
    if !enabled() {
        println!("  [identity] off (CORDIAL_SKIP_IDENTITY); the mirrors will report nobody");
        return false;
    }
    let dir = crate::data::root();
    let Some(id) = load(&dir) else { return false };
    publish(&id);
    println!(
        "  [identity] restored a signed-in user from {} (username {} bytes)",
        where_kept(),
        id.username().len()
    );
    if let Ok(mut current) = CURRENT.lock() {
        *current = Some(id);
    }
    true
}

pub unsafe fn push_user_id(set_native: *mut std::ffi::c_void) -> bool {
    let Some(id) = CURRENT.lock().ok().and_then(|c| c.clone()) else {
        return false;
    };

    match unsafe {
        cordial_linker_sys::game_activity::call_static_strings(
            set_native,
            "com/roblox/engine/jni/NativeSettingsInterface",
            &[&id.user_id.to_string()],
        )
    } {
        Ok(()) => true,
        Err(e) => {
            eprintln!("[identity] nativeSetUserId failed: {e}");
            false
        }
    }
}

pub fn listen() {
    cordial_linker_sys::game_activity::identity_set_sinks(observe_login, observe_logout);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const FILE: &str = KIND.name();

    fn save(dir: &Path, id: &Identity) -> std::io::Result<()> {
        save_to(Store::File, dir, id)
    }

    fn load(dir: &Path) -> Option<Identity> {
        load_from(Store::File, dir)
    }

    fn erase(dir: &Path) -> std::io::Result<()> {
        erase_from(Store::File, dir)
    }

    const SAMPLE: &str = r#"{"username":"testuser","membershipType":2,"isUnder13":false,
        "hasRobloxSubscription":true,"countryCode":"AU","userId":12345,"displayName":"Test User"}"#;

    fn scratch(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("cordial-identity-test-{tag}"));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn the_notification_the_engine_sends_yields_an_identity() {
        let id = parse(SAMPLE).expect("a real DID_LOG_IN payload must parse");
        assert_eq!(id.user_id(), 12345);
        assert_eq!(id.username(), "testuser");
        assert_eq!(id.display_name(), "Test User");
        assert_eq!(id.membership_type(), 2);
        assert!(!id.is_under13());
        assert!(id.has_subscription());
        assert_eq!(id.country_code(), "AU");
    }

    #[test]
    fn nobody_signed_in_is_not_an_identity() {
        assert!(parse(r#"{"userId":0,"username":""}"#).is_none());
        assert!(parse(r#"{"userId":0,"username":"someone"}"#).is_none());
        assert!(parse(r#"{"userId":12345,"username":""}"#).is_none());
        assert!(parse("not json at all").is_none());
        assert!(parse("{}").is_none());
    }

    #[test]
    fn an_identity_survives_the_round_trip() {
        let dir = scratch("roundtrip");
        let id = parse(SAMPLE).unwrap();
        save(&dir, &id).unwrap();
        let read = load(&dir).expect("a saved identity must come back");
        assert_eq!(read, id);
    }

    #[test]
    fn a_saved_identity_is_not_readable_by_other_users() {
        let dir = scratch("perms");
        save(&dir, &parse(SAMPLE).unwrap()).unwrap();
        let mode = std::fs::metadata(dir.join(FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o177,
            0,
            "an identity must not be readable by anyone else"
        );
    }

    #[test]
    fn no_identity_saved_reads_as_signed_out_rather_than_as_a_failure() {
        let dir = scratch("absent");
        assert!(load(&dir).is_none());
        std::fs::write(dir.join(FILE), "not a store at all").unwrap();
        assert!(load(&dir).is_none());

        std::fs::write(dir.join(FILE), r#"{"schema":99,"userId":1,"username":"x"}"#).unwrap();
        assert!(load(&dir).is_none());
    }

    #[test]
    fn a_logout_leaves_nothing_behind() {
        let dir = scratch("erase");
        save(&dir, &parse(SAMPLE).unwrap()).unwrap();
        erase(&dir).unwrap();
        assert!(load(&dir).is_none());
        assert!(!dir.join(FILE).exists());

        assert!(erase(&dir).is_ok());
    }

    #[test]
    fn an_interrupted_write_cannot_leave_half_an_identity() {
        let dir = scratch("atomic");
        save(&dir, &parse(SAMPLE).unwrap()).unwrap();
        assert!(
            !dir.join(format!("{FILE}.new")).exists(),
            "the temp file must not survive"
        );
    }

    #[test]
    fn an_identity_does_not_print_its_owner() {
        let id = parse(SAMPLE).unwrap();
        let shown = format!("{id:?}");
        assert!(
            !shown.contains("testuser"),
            "Debug must not reveal a username: {shown}"
        );
        assert!(!shown.contains("Test User"), "nor a display name: {shown}");
        assert!(!shown.contains("12345"), "nor a user id: {shown}");
        assert!(
            shown.contains("8 bytes"),
            "but it must still be useful: {shown}"
        );
    }
}
