use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Build {
    Phone,
    Quest,
}

static ROOT: OnceLock<PathBuf> = OnceLock::new();
static BUILD: OnceLock<Build> = OnceLock::new();

pub fn set_root(path: PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let metadata = std::fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut permissions = metadata.permissions();
    permissions.set_mode(0o700);
    std::fs::set_permissions(&path, permissions).map_err(|e| format!("{}: {e}", path.display()))?;

    match ROOT.set(path.clone()) {
        Ok(()) => Ok(()),
        Err(_) if ROOT.get() == Some(&path) => Ok(()),
        Err(_) => Err(format!(
            "runtime data directory is already set to {}",
            ROOT.get().unwrap().display()
        )),
    }
}

pub fn root() -> PathBuf {
    ROOT.get().cloned().unwrap_or_else(|| {
        std::env::var_os("CORDIAL_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("XDG_DATA_HOME")
                    .map(PathBuf::from)
                    .map(|path| path.join("cordial/runtime"))
            })
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|path| path.join(".local/share/cordial/runtime"))
            })
            .unwrap_or_else(|| std::env::temp_dir().join("cordial/runtime"))
    })
}

pub fn set_build(build: Build) {
    let _ = BUILD.set(build);
}

pub fn build() -> Build {
    BUILD.get().copied().unwrap_or(Build::Phone)
}

pub fn engine_root() -> PathBuf {
    match build() {
        Build::Phone => root(),
        Build::Quest => root().join("quest"),
    }
}

pub fn engine_data() -> PathBuf {
    std::env::var_os("CORDIAL_FILES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| engine_root().join("data"))
}
