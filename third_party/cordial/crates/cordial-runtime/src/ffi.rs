use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::process::{Child, Command};
use std::ptr;
use std::sync::Mutex;

pub const FLAG_GAME_ACTIVITY: u32 = 1;
pub const FLAG_APP_BRIDGE: u32 = 2;
pub const FLAG_HOST_LIBC: u32 = 4;

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

#[repr(C)]
pub struct LaunchConfig {
    pub struct_size: u32,
    pub flags: u32,
    pub runner_path: *const c_char,
    pub lib_dir: *const c_char,
    pub library: *const c_char,
    pub apk_path: *const c_char,
    pub data_dir: *const c_char,
    pub join_url: *const c_char,
    pub preload_path: *const c_char,
}

pub struct RuntimeHandle {
    child: Mutex<Child>,
}

fn set_error(error: impl Into<String>) {
    let value = error.into().replace('\0', "\\0");
    LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = CString::new(value).ok();
    });
}

fn clear_error() {
    LAST_ERROR.with(|slot| *slot.borrow_mut() = None);
}

unsafe fn read_string(
    value: *const c_char,
    name: &str,
    required: bool,
) -> Result<Option<String>, String> {
    if value.is_null() {
        return if required {
            Err(format!("{name} is required"))
        } else {
            Ok(None)
        };
    }

    let value = unsafe { CStr::from_ptr(value) }
        .to_str()
        .map_err(|_| format!("{name} must be valid UTF-8"))?;
    if value.is_empty() {
        return if required {
            Err(format!("{name} is required"))
        } else {
            Ok(None)
        };
    }
    Ok(Some(value.to_owned()))
}

fn args_for(config: &LaunchConfig) -> Result<Command, String> {
    if config.struct_size < std::mem::size_of::<LaunchConfig>() as u32 {
        return Err("launch config struct_size is too small".into());
    }
    if config.flags & !(FLAG_GAME_ACTIVITY | FLAG_APP_BRIDGE | FLAG_HOST_LIBC) != 0 {
        return Err("launch config contains unknown flags".into());
    }

    let (runner, lib_dir, library, apk, data_dir, join_url, preload_path) = unsafe {
        (
            read_string(config.runner_path, "runner_path", true)?.unwrap(),
            read_string(config.lib_dir, "lib_dir", true)?.unwrap(),
            read_string(config.library, "library", false)?,
            read_string(config.apk_path, "apk_path", false)?,
            read_string(config.data_dir, "data_dir", false)?,
            read_string(config.join_url, "join_url", false)?,
            read_string(config.preload_path, "preload_path", false)?,
        )
    };

    let mut command = Command::new(runner);
    command.arg("--lib-dir").arg(lib_dir);
    if let Some(library) = library {
        command.arg("--library").arg(library);
    }
    if let Some(apk) = apk {
        command.arg("--apk").arg(apk);
    }
    if let Some(data_dir) = data_dir {
        command.arg("--data-dir").arg(data_dir);
    }
    if let Some(join_url) = join_url {
        command.arg("--join-url").arg(join_url);
    }
    if let Some(preload_path) = preload_path {
        command.arg("--preload").arg(preload_path);
    }
    if config.flags & FLAG_GAME_ACTIVITY != 0 || config.flags & FLAG_APP_BRIDGE != 0 {
        command.arg("--game-activity");
        command.arg("--run").arg("0");
    }
    if config.flags & FLAG_APP_BRIDGE != 0 {
        command.arg("--app-bridge");
    }
    if config.flags & FLAG_HOST_LIBC != 0 {
        command.arg("--host-libc");
    }
    Ok(command)
}

#[no_mangle]
#[allow(non_snake_case)]
#[allow(non_snake_case)]
pub unsafe extern "C" fn Start(
    config: *const LaunchConfig,
    out_handle: *mut *mut RuntimeHandle,
) -> i32 {
    if out_handle.is_null() {
        set_error("out_handle is null");
        return -1;
    }
    unsafe {
        *out_handle = ptr::null_mut();
    }
    if config.is_null() {
        set_error("config is null");
        return -1;
    }

    let result = args_for(unsafe { &*config }).and_then(|mut command| {
        command
            .spawn()
            .map(|child| {
                Box::into_raw(Box::new(RuntimeHandle {
                    child: Mutex::new(child),
                }))
            })
            .map_err(|error| format!("could not start runtime runner: {error}"))
    });
    match result {
        Ok(handle) => {
            unsafe {
                *out_handle = handle;
            }
            clear_error();
            0
        }
        Err(error) => {
            set_error(error);
            -1
        }
    }
}

#[no_mangle]
#[allow(non_snake_case)]
#[allow(non_snake_case)]
pub unsafe extern "C" fn Poll(
    handle: *mut RuntimeHandle,
    out_exit_code: *mut i32,
) -> i32 {
    if handle.is_null() || out_exit_code.is_null() {
        set_error("handle and out_exit_code are required");
        return -1;
    }
    let mut process = match unsafe { &*handle }.child.lock() {
        Ok(process) => process,
        Err(_) => {
            set_error("runtime process lock is poisoned");
            return -1;
        }
    };
    match process.try_wait() {
        Ok(None) => {
            clear_error();
            0
        }
        Ok(Some(status)) => {
            unsafe {
                *out_exit_code = status.code().unwrap_or(-1);
            }
            clear_error();
            1
        }
        Err(error) => {
            set_error(format!("could not query runtime process: {error}"));
            -1
        }
    }
}

#[no_mangle]
#[allow(non_snake_case)]
#[allow(non_snake_case)]
pub unsafe extern "C" fn Stop(handle: *mut RuntimeHandle) -> i32 {
    if handle.is_null() {
        set_error("handle is null");
        return -1;
    }
    let mut process = match unsafe { &*handle }.child.lock() {
        Ok(process) => process,
        Err(_) => {
            set_error("runtime process lock is poisoned");
            return -1;
        }
    };
    let result = match process.try_wait() {
        Ok(Some(_)) => 0,
        Ok(None) => match process.kill() {
            Ok(()) => process.wait().map(|_| 0).unwrap_or_else(|error| {
                set_error(format!("could not wait for runtime process: {error}"));
                -1
            }),
            Err(error) => {
                set_error(format!("could not stop runtime process: {error}"));
                -1
            }
        },
        Err(error) => {
            set_error(format!("could not query runtime process: {error}"));
            -1
        }
    };
    if result == 0 {
        clear_error();
    }
    result
}

#[no_mangle]
#[allow(non_snake_case)]
#[allow(non_snake_case)]
pub unsafe extern "C" fn Release(handle: *mut RuntimeHandle) -> i32 {
    if handle.is_null() {
        set_error("handle is null");
        return -1;
    }
    if unsafe { Stop(handle) } != 0 {
        return -1;
    }
    drop(unsafe { Box::from_raw(handle) });
    0
}

#[no_mangle]
#[allow(non_snake_case)]
#[allow(non_snake_case)]
pub extern "C" fn LastError() -> *const c_char {
    LAST_ERROR.with(|slot| {
        slot.borrow()
            .as_ref()
            .map_or(ptr::null(), |error| error.as_ptr())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn app_bridge_config_starts_a_managed_runner_with_game_arguments() {
        let directory =
            std::env::temp_dir().join(format!("cordial-runtime-ffi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let args_path = directory.join("args");
        let runner_path = directory.join("runner");
        std::fs::write(
            &runner_path,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n",
                args_path.display()
            ),
        )
        .unwrap();
        let mut permissions = std::fs::metadata(&runner_path).unwrap().permissions();
        permissions.set_mode(0o700);
        std::fs::set_permissions(&runner_path, permissions).unwrap();

        let runner = CString::new(runner_path.to_string_lossy().as_bytes()).unwrap();
        let lib_dir = CString::new("/runtime/lib").unwrap();
        let data_dir = CString::new("/runtime/data").unwrap();
        let config = LaunchConfig {
            struct_size: std::mem::size_of::<LaunchConfig>() as u32,
            flags: FLAG_APP_BRIDGE | FLAG_HOST_LIBC,
            runner_path: runner.as_ptr(),
            lib_dir: lib_dir.as_ptr(),
            library: ptr::null(),
            apk_path: ptr::null(),
            data_dir: data_dir.as_ptr(),
            join_url: ptr::null(),
        };
        let mut handle = ptr::null_mut();

        assert_eq!(unsafe { Start(&config, &mut handle) }, 0);
        assert!(!handle.is_null());

        let mut exit_code = i32::MIN;
        let result = loop {
            let result = unsafe { Poll(handle, &mut exit_code) };
            if result != 0 {
                break result;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert_eq!(result, 1);
        assert_eq!(exit_code, 0);
        assert_eq!(unsafe { Release(handle) }, 0);

        let args = std::fs::read_to_string(args_path).unwrap();
        assert_eq!(
            args.lines().collect::<Vec<_>>(),
            [
                "--lib-dir",
                "/runtime/lib",
                "--data-dir",
                "/runtime/data",
                "--game-activity",
                "--run",
                "0",
                "--app-bridge",
                "--host-libc",
            ]
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}
