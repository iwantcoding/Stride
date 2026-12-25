use std::cell::RefCell;
use std::ffi::CString;
use std::ffi::CStr;
use std::os::raw::{c_char, c_void};
use std::process::{Child, Command};
use std::ptr;
use std::sync::Mutex;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FLAG_GAME_ACTIVITY: u32 = 1;
pub const FLAG_APP_BRIDGE: u32 = 2;
pub const FLAG_HOST_LIBC: u32 = 4;

pub const RUNTIME_EVENT_NONE: u32 = 0;
pub const RUNTIME_EVENT_ENTIRE_GAME_SWITCHED: u32 = 1;
pub const RUNTIME_EVENT_PLACE_ID_SWITCHED: u32 = 2;

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

pub type RuntimeEventCallback =
    Option<extern "C" fn(event: *const RuntimeEvent, user_data: *mut c_void)>;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RuntimeEvent {
    pub struct_size: u32,
    pub type_: u32,
    pub previous_place_id: u64,
    pub place_id: u64,
    pub previous_universe_id: u64,
    pub universe_id: u64,
    pub timestamp_ms: u64,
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
    pub event_callback: RuntimeEventCallback,
    pub event_user_data: *mut c_void,
}

#[derive(Default)]
struct GameLogState {
    log_path: Option<PathBuf>,
    offset: u64,
    partial: String,
    place_id: Option<u64>,
    universe_id: Option<u64>,
}

pub struct RuntimeHandle {
    child: Mutex<Child>,
    data_dir: Option<PathBuf>,
    event_queue: Mutex<VecDeque<RuntimeEvent>>,
    event_callback: Mutex<(RuntimeEventCallback, *mut c_void)>,
    log_state: Mutex<GameLogState>,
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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn field_u64(line: &str, key: &str) -> Option<u64> {
    let rest = line.split_once(key)?.1;
    rest.chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

fn newest_log(dir: &Path) -> Option<PathBuf> {
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|extension| extension != "log") {
            continue;
        }
        let modified = entry.metadata().and_then(|metadata| metadata.modified()).ok()?;
        if newest.as_ref().is_none_or(|(time, _)| modified > *time) {
            newest = Some((modified, path));
        }
    }
    newest.map(|(_, path)| path)
}

fn scan_game_events(handle: &RuntimeHandle) -> Vec<RuntimeEvent> {
    let Some(data_dir) = handle.data_dir.as_ref() else {
        return Vec::new();
    };
    let mut state = match handle.log_state.lock() {
        Ok(state) => state,
        Err(poisoned) => poisoned.into_inner(),
    };
    let log_dir = data_dir.join("files/appData/logs");
    let log_path = match newest_log(&log_dir) {
        Some(path) => path,
        None => return Vec::new(),
    };
    if state.log_path.as_ref() != Some(&log_path) {
        state.log_path = Some(log_path.clone());
        state.offset = 0;
        state.partial.clear();
    }

    let file = match std::fs::File::open(&log_path) {
        Ok(file) => file,
        Err(_) => return Vec::new(),
    };
    let len = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
    if len < state.offset {
        state.offset = 0;
        state.partial.clear();
    }
    let mut reader = BufReader::new(file);
    if reader.seek(SeekFrom::Start(state.offset)).is_err() {
        return Vec::new();
    }

    let mut events = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(read) => {
                state.offset += read as u64;
                if line.ends_with('\n') {
                    let whole = std::mem::take(&mut state.partial) + line.trim_end();
                    if !whole.contains("[FLog::GameJoinLoadTime]")
                        || !whole.contains("game_join_loadtime")
                    {
                        continue;
                    }
                    let Some(place_id) = field_u64(&whole, "placeid:") else {
                        continue;
                    };
                    let Some(universe_id) = field_u64(&whole, "universeid:") else {
                        continue;
                    };

                    let event_type = if let Some(previous_universe) = state.universe_id {
                        if previous_universe != universe_id {
                            Some((RUNTIME_EVENT_ENTIRE_GAME_SWITCHED, state.place_id))
                        } else if let Some(previous_place) = state.place_id {
                            (previous_place != place_id).then_some((
                                RUNTIME_EVENT_PLACE_ID_SWITCHED,
                                Some(previous_place),
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    if let Some((type_, previous_place)) = event_type {
                        events.push(RuntimeEvent {
                            struct_size: std::mem::size_of::<RuntimeEvent>() as u32,
                            type_,
                            previous_place_id: previous_place.unwrap_or(place_id),
                            place_id,
                            previous_universe_id: state.universe_id.unwrap_or(universe_id),
                            universe_id,
                            timestamp_ms: now_ms(),
                        });
                    }
                    state.place_id = Some(place_id);
                    state.universe_id = Some(universe_id);
                } else {
                    state.partial.push_str(&line);
                }
            }
            Err(_) => break,
        }
    }
    events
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

fn enqueue_and_dispatch(handle: &RuntimeHandle) {
    let events = scan_game_events(handle);
    if events.is_empty() {
        return;
    }
    let (callback, user_data) = match handle.event_callback.lock() {
        Ok(callback) => *callback,
        Err(poisoned) => *poisoned.into_inner(),
    };
    if let Some(callback) = callback {
        for event in events {
            callback(&event, user_data);
        }
    } else if let Ok(mut queue) = handle.event_queue.lock() {
        queue.extend(events);
    }
}

#[no_mangle]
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

    let config_ref = unsafe { &*config };
    let data_dir = unsafe {
        read_string(config_ref.data_dir, "data_dir", false)
            .ok()
            .flatten()
            .map(PathBuf::from)
    };
    let callback = config_ref.event_callback;
    let callback_data = config_ref.event_user_data;
    let result = args_for(config_ref).and_then(|mut command| {
        command
            .spawn()
            .map(|child| {
                Box::into_raw(Box::new(RuntimeHandle {
                    child: Mutex::new(child),
                    data_dir,
                    event_queue: Mutex::new(VecDeque::new()),
                    event_callback: Mutex::new((callback, callback_data)),
                    log_state: Mutex::new(GameLogState::default()),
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
            enqueue_and_dispatch(unsafe { &*handle });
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
pub unsafe extern "C" fn SetEventCallback(
    handle: *mut RuntimeHandle,
    callback: RuntimeEventCallback,
    user_data: *mut c_void,
) -> i32 {
    if handle.is_null() {
        set_error("handle is null");
        return -1;
    }
    let handle = unsafe { &*handle };
    match handle.event_callback.lock() {
        Ok(mut slot) => {
            *slot = (callback, user_data);
            clear_error();
            0
        }
        Err(_) => {
            set_error("event callback lock is poisoned");
            -1
        }
    }
}

#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn PollEvent(
    handle: *mut RuntimeHandle,
    out_event: *mut RuntimeEvent,
) -> i32 {
    if handle.is_null() || out_event.is_null() {
        set_error("handle and out_event are required");
        return -1;
    }
    let handle = unsafe { &*handle };
    enqueue_and_dispatch(handle);
    match handle.event_queue.lock() {
        Ok(mut queue) => match queue.pop_front() {
            Some(event) => {
                unsafe {
                    *out_event = event;
                }
                clear_error();
                1
            }
            None => {
                unsafe {
                    *out_event = RuntimeEvent::default();
                    (*out_event).struct_size =
                        std::mem::size_of::<RuntimeEvent>() as u32;
                    (*out_event).type_ = RUNTIME_EVENT_NONE;
                }
                clear_error();
                0
            }
        },
        Err(_) => {
            set_error("event queue lock is poisoned");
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
            preload_path: ptr::null(),
            event_callback: None,
            event_user_data: ptr::null_mut(),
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
