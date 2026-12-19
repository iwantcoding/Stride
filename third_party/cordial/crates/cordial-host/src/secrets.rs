use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

mod file;
mod keyring;
mod migration;
#[cfg(test)]
mod snapshot_tests;
#[cfg(test)]
mod tests;

use file::{read_bounded, read_file, shred, write_private, BoundedRead};
use keyring::{ask, encode_keyring, read_keyring, Ask};
use migration::adopt_file;

const SERVICE: &str = "org.freedesktop.secrets";
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
const IFACE_SERVICE: &str = "org.freedesktop.Secret.Service";
const IFACE_COLLECTION: &str = "org.freedesktop.Secret.Collection";
const IFACE_ITEM: &str = "org.freedesktop.Secret.Item";

const SCHEMA: &str = "org.cordial.Session";

const CONTENT_TYPE: &str = "text/plain; charset=utf8";

const ENCODED_PREFIX: &str = "cordial-secret-hex-v1:";

const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

const CALL_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Cookies,
    Identity,
}

impl Kind {
    pub const fn name(self) -> &'static str {
        match self {
            Kind::Cookies => "cookies",
            Kind::Identity => "identity",
        }
    }

    fn label(self, dir: &Path) -> String {
        let profile = dir.file_name().map(|n| n.to_string_lossy().into_owned());
        match profile {
            Some(p) => format!("Cordial: Roblox {} for profile {p:?}", self.name()),
            None => format!("Cordial: Roblox {}", self.name()),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Store {
    Keyring,

    File,

    None,
}

impl Store {
    pub const fn setting_value(self) -> &'static str {
        match self {
            Store::Keyring | Store::None => "keyring",
            Store::File => "file",
        }
    }
}

#[derive(Clone, Copy)]
pub struct SnapshotRequest<'a> {
    pub store: Store,
    pub data_dir: &'a Path,
    pub kind: Kind,
    pub max_bytes: usize,
}

const SETTING: &str = "CORDIAL_SECRET_STORE";

pub fn configured(fallback_file: &Path) -> Store {
    let requested = std::env::var(SETTING).unwrap_or_default();
    let (store, line) = decide(&requested, fallback_file, usable);
    println!("{line}");
    store
}

fn decide(
    requested: &str,
    fallback_file: &Path,
    probe: impl FnOnce() -> Result<(), String>,
) -> (Store, String) {
    match requested {
        "file" => (
            Store::File,
            format!(
                "  [secrets] {SETTING}=file: the session is kept in plaintext at {}, by request",
                fallback_file.display()
            ),
        ),
        "keyring" | "auto" | "" => match probe() {
            Ok(()) => (
                Store::Keyring,
                "  [secrets] the session is kept in the desktop secret service \
                 (org.freedesktop.secrets); nothing is written to the profile"
                    .to_string(),
            ),
            Err(why) if requested == "keyring" => (
                Store::None,
                format!(
                    "  [secrets] {SETTING}=keyring, and {why}. This session will not be saved; \
                     you will sign in again next launch."
                ),
            ),
            Err(why) => (
                Store::File,
                format!(
                    "  [secrets] {why}, so the session falls back to a 0600 file at {}. \
                     Anything that can read your files can take the account. \
                     Set {SETTING}=keyring to refuse this and stay signed out instead.",
                    fallback_file.display()
                ),
            ),
        },
        other => (
            Store::File,
            format!(
                "  [secrets] {SETTING}={other:?} is not one of auto, keyring, file; \
                 treating it as file, which keeps the session in plaintext at {}",
                fallback_file.display()
            ),
        ),
    }
}

pub fn usable() -> Result<(), String> {
    ask(Ask::Usable, PROBE_TIMEOUT).map(|_| ())
}

pub fn load(store: Store, dir: &Path, kind: Kind) -> Option<String> {
    match store {
        Store::None => {
            let path = dir.join(kind.name());
            if path.exists() {
                println!(
                    "  [secrets] {} is present in plaintext at {} and is being ignored, \
                     because {SETTING}=keyring. Delete it if you no longer want it there.",
                    kind.name(),
                    path.display()
                );
            }
            None
        }
        Store::File => read_file(&dir.join(kind.name())),
        Store::Keyring => {
            if let Some(body) = adopt_file(dir, kind) {
                return Some(body);
            }
            match read_keyring(&attributes(dir, kind)) {
                Ok(body) => body,
                Err(why) => {
                    println!(
                        "  [secrets] {}: not read back ({why}); signed out",
                        kind.name()
                    );
                    None
                }
            }
        }
    }
}

pub fn snapshot(request: SnapshotRequest<'_>) -> Option<Vec<u8>> {
    snapshot_with(request, read_keyring)
}

fn snapshot_with(
    request: SnapshotRequest<'_>,
    keyring_read: impl FnOnce(&HashMap<String, String>) -> Result<Option<String>, String>,
) -> Option<Vec<u8>> {
    let file = || {
        read_bounded(
            &request.data_dir.join(request.kind.name()),
            request.max_bytes,
        )
    };
    match request.store {
        Store::None => None,
        Store::File => match file() {
            BoundedRead::Present(bytes) => Some(bytes),
            BoundedRead::Unavailable | BoundedRead::TooLarge => None,
        },
        Store::Keyring => match file() {
            BoundedRead::Present(bytes) => Some(bytes),
            BoundedRead::TooLarge => None,
            BoundedRead::Unavailable => {
                let body = keyring_read(&attributes(request.data_dir, request.kind)).ok()??;
                (body.len() <= request.max_bytes).then(|| body.into_bytes())
            }
        },
    }
}

pub fn save(store: Store, dir: &Path, kind: Kind, body: &str) -> std::io::Result<()> {
    match store {
        Store::None => Ok(()),
        Store::File => write_private(dir, kind.name(), body),
        Store::Keyring => match ask(
            Ask::Write {
                attrs: attributes(dir, kind),
                label: kind.label(dir),
                body: encode_keyring(body),
            },
            CALL_TIMEOUT,
        ) {
            Ok(_) => Ok(()),
            Err(why) => Err(std::io::Error::other(why)),
        },
    }
}

pub fn erase(store: Store, dir: &Path, kind: Kind) -> std::io::Result<()> {
    let file = dir.join(kind.name());
    if file.exists() {
        shred(&file)?;
    }
    if store == Store::Keyring {
        if let Err(why) = ask(Ask::Remove(attributes(dir, kind)), CALL_TIMEOUT) {
            return Err(std::io::Error::other(why));
        }
    }
    Ok(())
}

pub fn where_kept(store: Store, dir: &Path, kind: Kind) -> String {
    match store {
        Store::Keyring => "the desktop secret service".to_string(),
        Store::File => dir.join(kind.name()).display().to_string(),
        Store::None => "nowhere; this session is not being saved".to_string(),
    }
}

fn attributes(dir: &Path, kind: Kind) -> HashMap<String, String> {
    HashMap::from([
        ("xdg:schema".to_string(), SCHEMA.to_string()),
        ("application".to_string(), "cordial".to_string()),
        ("profile".to_string(), dir.display().to_string()),
        ("store".to_string(), kind.name().to_string()),
    ])
}
