#![allow(unsafe_code)]

use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

use cordial_linker_sys as linker;
use cordial_runtime::{stubs, symtab};

use gtk4::prelude::*;

struct Options {
    lib_dir: String,
    library: String,
    apk: Option<String>,
    data_dir: Option<std::path::PathBuf>,
    read_asset: Option<String>,
    check_overlays: bool,
    client_settings: Option<String>,
    flag_overrides: Option<String>,
    gl_probe: bool,
    window_seconds: Option<u64>,
    game_activity: bool,
    app_bridge: bool,
    join_url: Option<cordial_runtime::deeplink::JoinUrl>,
    run_seconds: u64,
    host_libc: bool,
    jni_onload: bool,
    dump_classes: Option<String>,
    verbose: bool,
    guest_arm64: bool,
    preload: Option<String>,
}

const USAGE: &str = "\
usage: cordial-load --lib-dir <dir> [options]

  --lib-dir <dir>   directory holding the APK's lib/<abi>/ objects
  --library <name>  object to load (default: libroblox.so)
  --apk <path>      APK to serve assets from; without it AAssetManager_open fails
  --read-asset <p>  read one asset through the AAsset API and report its size
  --check-overlays  report which overlay files match nothing in this build, then exit
  --client-settings <f>  newline-free list of flag names to pre-cache.
                    NOT the ClientSettings document — the engine loads values itself
  --flag-overrides <f>  JSON passed to nativePreloadFlagOverrides. DIAGNOSTIC
                    ONLY: that native does nothing observable despite its name,
                    tested with several document shapes. To actually set a flag,
                    use ~/.config/cordial/flags.json (see CONTRIBUTING.md)
  --gl-probe        bring up GLES2 through the symbol table and read a pixel back
  --window <secs>   GL PROBE ONLY: open a window and draw a gradient for <secs>.
                    This is Cordial's own test pattern, not Roblox rendering.
  --data-dir <path> directory for this runtime's Roblox and Cordial data
  --headless        run inside a nested `cage` compositor, so no window appears
                    on this session and nothing takes focus. For agents and CI.
                    Re-execs, because the compositor has to be the parent. Fails
                    rather than falling back to a visible window if cage is
                    missing. Pair with CORDIAL_DEV_CONTROL=1 or nothing can see
                    the client at all
  --host-libc       also resolve libc from the host (ABI-unsafe; diagnostic only)
  --jni-onload      stand up a JavaVM and call JNI_OnLoad
  --game-activity   implies --jni-onload; bring Roblox up and hand it a surface
  --app-bridge      implies --game-activity, for a build with no GameActivity
                    (the Quest build exports no initializeNativeCode). Runs the
                    same bring-up with Cordial delivering the settings itself,
                    as ActivityNativeMain's Java does, and the surface through
                    the app bridge alone
  --join-url <url>  a roblox-player:// or roblox:// link from a browser click,
                    handed to the engine during bring-up. Rejected unless it is
                    one of those two schemes, printable ASCII, and under 2 kB.
                    A roblox-player: link in the desktop launcher's format is
                    rewritten into the roblox:// form this engine matches; its
                    one-time gameinfo ticket is dropped and never printed
  --run <secs>      how long to let Roblox run after handover (default 15).
                    0 means no timer: run until the window is closed or the
                    process is sent SIGTERM/SIGINT. Closing the window ends the
                    process either way — the timer is a backstop for headless
                    and scripted runs, not the way a session is meant to end
  --dump-classes <f>  implies --jni-onload; write the Java classes Roblox asked
                    for to <f> — the observed Phase 2 backlog
  --guest-arm64     link an arm64 libroblox.so (the Quest build) for the
                    dynarmic translator instead of loading an x86-64 one.
                    Runs its constructors under the translator, and with
                    --jni-onload its JNI_OnLoad (docs/vr/dynarmic-design.md,
                    M3), or with --app-bridge the whole bring-up (M4).
                    CORDIAL_GUEST_OMIT=<a,b> leaves those imports
                    unanswered
  -v, --verbose     list every symbol and how it resolved

env:
  MCPELAUNCHER_LINKER_VERBOSITY=<n>  bionic linker tracing (try 1 or 2)
  CORDIAL_STUB_ABORT=1               abort on the first unimplemented call
  CORDIAL_STUB_QUIET=1               do not report stub hits as they happen
  CORDIAL_TRACE=1                    log libc calls (WARNING: wraps variadic
                                     functions with fixed-arity ones, which is
                                     not ABI-safe — it changes behaviour)
  CORDIAL_ANDROID_TRACE=1            log Android API calls (safe; no variadics)
  CORDIAL_TIME_CTORS=1               time the constructors apart from linking
                                     (needs patches/0003)
  CORDIAL_GUEST_MONITOR=global       --guest-arm64: dynarmic's exact exclusive
                                     monitor instead of inline CAS (the default)
  CORDIAL_GUEST_PROFILE=1            --guest-arm64: report host-side time of
                                     guest-to-host calls
  CORDIAL_GUEST_CODE_CACHE_MIB=<n>   --guest-arm64: each Jit's code cache
  CORDIAL_GUEST_TLS_KEYS=host        --guest-arm64: pthread keys as host glibc
                                     keys behind stubs (a control; the default
                                     is bionic's key map read by guest code)
  CORDIAL_GUEST_UNSAFE_FP=nan,recip,fma
                                     --guest-arm64: dynarmic's inexact FP
                                     optimisations (off; measured no gain)
  CORDIAL_GUEST_THREADS=0            --guest-arm64: pthread_create fails with
                                     EAGAIN (a control)
  CORDIAL_GUEST_TRACE_THREADS=1      --guest-arm64: a line per guest thread
  CORDIAL_GUEST_TRACE_SVC=1          --guest-arm64 --jni-onload: every stub
                                     call from JNI_OnLoad on
  CORDIAL_MONITOR=<n>                open the window on the nth monitor (0 is
                                     the first), instead of the primary one
  CORDIAL_WINDOW_POS=<x>,<y>         explicit window position; wins over
                                     CORDIAL_MONITOR
  CORDIAL_FULLSCREEN=1               cover the chosen monitor and ask the
                                     window manager for fullscreen
  CORDIAL_COMPOSITOR_BYPASS=1        X11: set _NET_WM_BYPASS_COMPOSITOR
                                     while fullscreen (off by default)
  CORDIAL_RESOLUTION=<w>x<h>         render resolution (default 1280x720);
                                     CORDIAL_FULLSCREEN overrides it
  CORDIAL_DPI_SCALE=<f>              UI density Roblox lays out against.
                                     1.0 is a low-density phone; try 1.5-2
  CORDIAL_PLATFORM_NAME=<name>       what Cordial answers when the engine asks
                                     which platform it is on. Defaults to the
                                     device profile's: Windows for pc-windows-11,
                                     Android for android-tablet and roblox-app;
                                     =Linux is the previous client. See
                                     docs/analysis/platform-identity.md
  CORDIAL_WHEEL_SCALE=<f>            scroll wheel detents per notch (default 1);
                                     negative inverts the direction
  CORDIAL_TRACE_WHEEL=1              log every wheel event and the arguments
                                     nativePassMouseWheel received
  CORDIAL_NO_POINTER_LOCK=1          never capture the pointer, whatever the
                                     engine or the mouse asks for. The control
                                     for the capture path; it still polls and
                                     traces the engine's own request, so a
                                     control run says what it would have done
  CORDIAL_NO_DRAG_LOCK=1             capture only when the engine asks, not
                                     while a right/middle button is held
  CORDIAL_NO_CLOSE_EXIT=1            closing the window does not end the
                                     process — the old behaviour, kept as the
                                     control for the close path. SIGTERM and
                                     --run are unaffected
  CORDIAL_SIGNIN_PROBE=1             ask the engine whether login is Lua-rendered
  CORDIAL_DEEPLINK_PROBE=1           with --join-url, print the linking
                                     protocol's own message and field names,
                                     read out of the running engine
  CORDIAL_DEEPLINK_NO_TRANSLATE=1    hand a roblox-player:// desktop link to the
                                     engine as it arrived, instead of rewriting
                                     it into the roblox:// form the engine's own
                                     pattern matches. The control for the
                                     translation; the engine does not act on the
                                     untranslated link, which is the point
  CORDIAL_NO_VULKAN=1                make the host look like it has no Vulkan
                                     loader, forcing the GLES2/EGL fallback
                                     path Roblox uses when dlopen(libvulkan)
                                     fails
  CORDIAL_PRESENT_MODE=<m>           swapchain present mode: auto (the default;
                                     MAILBOX when the driver advertises it --
                                     responsive, and it costs power; 'fifo'
                                     saves the power and feels floatier),
                                     off (forward the engine's own choice, which
                                     is IMMEDIATE on 2.738 and was FIFO on the
                                     builds measured in August — the log line
                                     names it; this is the control for a frame
                                     rate measurement), or one of mailbox,
                                     immediate, uncapped, fifo, fifo-relaxed.
                                     'uncapped' means MAILBOX if the driver has
                                     it and IMMEDIATE otherwise. FIFO is the
                                     only mode the spec guarantees, so anything
                                     the driver does not advertise falls back to
                                     what the engine asked for. A plugin can ask
                                     for one through the CordialPresentMode flag
                                     key; this variable overrules it
  CORDIAL_GAMEMODE=0                 do not ask Feral GameMode to raise the CPU
                                     governor and priority for this process.
                                     On by default; a machine without gamemoded
                                     says so once and carries on
  CORDIAL_COUNT_GL=1                 count eglCreateWindowSurface/MakeCurrent/
                                     SwapBuffers/glClear/Draw*/CompileShader
                                     calls and report them after --run
  CORDIAL_SWAP_TIMES=1               with CORDIAL_COUNT_GL=1, also print how
                                     long each real eglSwapBuffers call blocked
  CORDIAL_MASK_MOBILE_TEXTURE_FORMATS=1
                                     report ETC2 and ASTC as unsupported to
                                     vkGetPhysicalDeviceFormatProperties
                                     regardless of what the real driver says.
                                     A test-only substitute for hardware this
                                     project lacks — see docs/adr/ADR-042-
                                     texture-format-query-observability.md. Off
                                     by default; never changes what a shipped
                                     client tells the engine
  CORDIAL_NO_ETC_EMULATION=1         on a GPU without native ETC2 (NVIDIA), stop
                                     reporting ETC2/EAC and decoding it on the
                                     CPU; the engine then sees ETC1 0 ETC2 0.
                                     The control for docs/adr/ADR-049-etc2-is-
                                     emulated-where-the-driver-lacks-it.md
  CORDIAL_FORCE_ETC_EMULATION=1      decode ETC2/EAC on the CPU even where the
                                     driver has it natively, to compare native
                                     against decoded output on a machine without
                                     NVIDIA hardware. CORDIAL_NO_ETC_EMULATION
                                     wins if both are set. Same ADR
  CORDIAL_FORCE_GPU_VENDOR=0x10de[@550.163.01]
                                     behave as though the GPU were NVIDIA's (or
                                     as another vendor id) for the code that is
                                     gated on it, optionally with that driver
                                     version. Changes what Cordial decides and
                                     nothing the engine sees. A test-only
                                     substitute for hardware this project lacks;
                                     see docs/adr/ADR-046-nvidia-is-gated-on-
                                     the-vendor-id.md. Off by default
  CORDIAL_TEST_FAIL_PRESENT_MODES=N  on an NVIDIA-gated device, make the first N
                                     present-mode queries fail with
                                     VK_ERROR_UNKNOWN so the retry can be watched
                                     recovering. Test-only
";

fn parse() -> Result<Options, String> {
    let mut opt = Options {
        lib_dir: String::new(),
        library: "libroblox.so".into(),
        apk: None,
        data_dir: None,
        read_asset: None,
        check_overlays: false,
        client_settings: None,
        flag_overrides: None,
        gl_probe: false,
        window_seconds: None,
        game_activity: false,
        app_bridge: false,
        join_url: None,
        run_seconds: 15,
        host_libc: false,
        jni_onload: false,
        dump_classes: None,
        verbose: false,
        guest_arm64: false,
        preload: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lib-dir" => opt.lib_dir = args.next().ok_or("--lib-dir needs a value")?,
            "--library" => opt.library = args.next().ok_or("--library needs a value")?,
            "--apk" => opt.apk = Some(args.next().ok_or("--apk needs a path")?),
            "--data-dir" => {
                opt.data_dir = Some(std::path::PathBuf::from(
                    args.next().ok_or("--data-dir needs a path")?,
                ));
            }
            "--read-asset" => {
                opt.read_asset = Some(args.next().ok_or("--read-asset needs a name")?)
            }
            "--check-overlays" => opt.check_overlays = true,
            "--flag-overrides" => {
                let p = args.next().ok_or("--flag-overrides needs a path")?;
                opt.flag_overrides =
                    Some(std::fs::read_to_string(&p).map_err(|e| format!("{p}: {e}"))?);
            }
            "--client-settings" => {
                opt.client_settings = Some(args.next().ok_or("--client-settings needs a path")?)
            }
            "--gl-probe" => opt.gl_probe = true,
            "--window" => {
                let v = args.next().ok_or("--window needs a duration in seconds")?;
                opt.window_seconds = Some(v.parse().map_err(|_| "--window wants a number")?);
            }

            "--headless" => {
                return Err(
                    "--headless should have been consumed before argument parsing; this \
                     is a bug in the re-exec, not in your command line"
                        .into(),
                )
            }
            "--host-libc" => opt.host_libc = true,
            "--jni-onload" => opt.jni_onload = true,
            "--run" => {
                let v = args.next().ok_or("--run needs a duration in seconds")?;
                opt.run_seconds = v.parse().map_err(|_| "--run wants a number")?;
            }
            "--game-activity" => {
                opt.jni_onload = true;
                opt.game_activity = true;
            }
            "--app-bridge" => {
                opt.jni_onload = true;
                opt.game_activity = true;
                opt.app_bridge = true;
            }

            "--join-url" => {
                let raw = args.next().ok_or("--join-url needs a URL")?;
                opt.join_url = Some(cordial_runtime::deeplink::validate(&raw)?);

                cordial_runtime::android::looper::note_join_requested();
            }
            "--dump-classes" => {
                opt.jni_onload = true;
                opt.dump_classes = Some(args.next().ok_or("--dump-classes needs a path")?);
            }
            "--preload" => opt.preload = Some(args.next().ok_or("--preload needs a path")?),
            "--guest-arm64" => opt.guest_arm64 = true,
            "-v" | "--verbose" => opt.verbose = true,
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("unrecognised argument: {other}")),
        }
    }
    if opt.lib_dir.is_empty() {
        return Err("--lib-dir is required".into());
    }
    if opt.guest_arm64 {
        if !cfg!(feature = "vr") {
            return Err(
                "--guest-arm64: this build has no VR support; built without the `vr` feature"
                    .into(),
            );
        }

        cordial_runtime::data::set_build(cordial_runtime::data::Build::Quest);

        if std::env::var_os("CORDIAL_VR_DEVICE").is_none() {
            std::env::set_var("CORDIAL_VR_DEVICE", "1");
        }

        if std::env::var_os(cordial_runtime::flags::DEVICE_PROFILE_ENV).is_none() {
            std::env::set_var(cordial_runtime::flags::DEVICE_PROFILE_ENV, "meta-quest");
        }
        if !cfg!(target_arch = "x86_64") {
            return Err(
                "--guest-arm64 needs the x86-64 build: dynarmic has no arm64 host backend".into(),
            );
        }

        if opt.gl_probe || opt.window_seconds.is_some() || (opt.game_activity && !opt.app_bridge) {
            return Err(
                "--guest-arm64 runs the constructors and JNI_OnLoad, or with --app-bridge the \
                        bring-up after them; GameActivity and the GL probes are not translated"
                    .into(),
            );
        }
    }
    let data_dir = opt
        .data_dir
        .clone()
        .or_else(|| std::env::var_os("CORDIAL_DATA_DIR").map(Into::into))
        .unwrap_or_else(cordial_runtime::data::root);
    cordial_runtime::data::set_root(data_dir)?;
    Ok(opt)
}

fn assets_root() -> std::path::PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join(match cordial_runtime::data::build() {
            cordial_runtime::data::Build::Phone => "cordial/assets",
            cordial_runtime::data::Build::Quest => "cordial/assets-arm64-v8a",
        })
}

fn asset_folder(apk: &Option<String>) -> String {
    let Some(apk) = apk else { return String::new() };
    let base = assets_root();
    match cordial_runtime::android::asset::extract_to(&base) {
        Ok(dir) => {
            cordial_runtime::android::asset::set_asset_root(&dir);
            dir.join("content").to_string_lossy().into_owned()
        }
        Err(e) => {
            println!("  asset extraction failed ({e}); using the APK path");
            apk.clone()
        }
    }
}

fn enter_run_dir(opt: &mut Options) {
    for p in [&mut opt.lib_dir] {
        if let Ok(abs) = std::fs::canonicalize(&*p) {
            *p = abs.to_string_lossy().into_owned();
        }
    }
    if let Some(apk) = opt.apk.as_mut() {
        if let Ok(abs) = std::fs::canonicalize(&*apk) {
            *apk = abs.to_string_lossy().into_owned();
        }
    }

    cordial_runtime::devctl::start();

    cordial_runtime::recording::arm_from_env();

    cordial_runtime::control::start();

    let root = cordial_runtime::data::engine_root().join("run");
    if let Err(e) = std::fs::create_dir_all(root.join("exe")) {
        println!("  could not create {}: {e}", root.display());
        return;
    }

    let ca = assets_root().join("ssl/cacert.pem");
    let link_ca = |dest: std::path::PathBuf| {
        if !ca.exists() {
            return;
        }
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::read_link(&dest).ok().as_deref() != Some(ca.as_path()) {
            let _ = std::fs::remove_file(&dest);
            let _ = std::os::unix::fs::symlink(&ca, &dest);
        }
    };
    link_ca(root.join("exe/cacert.pem"));

    let files_root = cordial_runtime::data::engine_data();
    link_ca(files_root.join("files/exe/cacert.pem"));

    if let Err(e) = std::env::set_current_dir(&root) {
        println!("  could not enter {}: {e}", root.display());
    }
}

struct BootstrapPlan {
    settings_native: usize,
    post_native: usize,
    flags_native: usize,

    preload_native: usize,

    cached_native: usize,
    cache_file: String,
    settings: String,

    settings_source: String,
    flag_names: String,

    library: String,
}

static BOOTSTRAP: std::sync::OnceLock<BootstrapPlan> = std::sync::OnceLock::new();
static BOOTSTRAP_RAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static SETTINGS_DELIVERED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn wait_for_settings_delivery(bootstrap_installed: bool) {
    if !bootstrap_installed {
        return;
    }
    let start = std::time::Instant::now();
    let timeout = std::time::Duration::from_secs(5);
    while !SETTINGS_DELIVERED.load(std::sync::atomic::Ordering::SeqCst) {
        if start.elapsed() > timeout {
            println!(
                "  bootstrapTheApp: still no client settings after {timeout:?}; \
                 continuing without having waited for them"
            );
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[repr(C)]
struct CordialPreloadApi {
    struct_size: u32,
    lib_base: usize,
    code_base: usize,
    code_size: usize,
    resolve_symbol: unsafe extern "C" fn(*const std::ffi::c_char) -> *mut std::ffi::c_void,
    register_vulkan_overlay:
        unsafe extern "C" fn(*const cordial_runtime::android::vulkan::OverlayCallbacks),
}

struct SyncLibrary(linker::Library);
// SAFETY: `Library::symbol` delegates to `cordial_linker_dlsym`, which is
// synchronized inside the bionic linker's global mutex.
unsafe impl Sync for SyncLibrary {}

static PRELOAD_LIB: std::sync::OnceLock<SyncLibrary> = std::sync::OnceLock::new();

unsafe extern "C" fn preload_resolve_symbol(
    name: *const std::ffi::c_char,
) -> *mut std::ffi::c_void {
    if name.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(name) = unsafe { std::ffi::CStr::from_ptr(name) }.to_str() else {
        return std::ptr::null_mut();
    };
    let Some(lib) = PRELOAD_LIB.get() else {
        return std::ptr::null_mut();
    };
    lib.0.symbol(name).unwrap_or(std::ptr::null_mut())
}

fn preload_shared_object(path: &str, lib: linker::Library) -> Result<(), String> {
    let c_path = std::ffi::CString::new(path).map_err(|_| "path contains NUL byte")?;
    let _ = PRELOAD_LIB.set(SyncLibrary(lib));

    // SAFETY: `c_path` is a valid NUL-terminated string. We intentionally keep
    // the handle open for the process lifetime so any hooks/callbacks stay mapped.
    let handle = unsafe { libc::dlopen(c_path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if handle.is_null() {
        let err = unsafe { libc::dlerror() };
        let msg = if err.is_null() {
            "unknown dlopen error".to_string()
        } else {
            unsafe { std::ffi::CStr::from_ptr(err) }
                .to_string_lossy()
                .into_owned()
        };
        return Err(msg);
    }

    let (code_base, code_size) = lib.code_region();
    let api = CordialPreloadApi {
        struct_size: std::mem::size_of::<CordialPreloadApi>() as u32,
        lib_base: lib.base(),
        code_base,
        code_size,
        resolve_symbol: preload_resolve_symbol,
        register_vulkan_overlay: cordial_runtime::android::vulkan::register_overlay,
    };

    let init_sym = c"cordial_preload_init";
    let init_ptr = unsafe { libc::dlsym(handle, init_sym.as_ptr()) };
    if !init_ptr.is_null() {
        let init_fn: unsafe extern "C" fn(*const CordialPreloadApi) -> std::ffi::c_int =
            unsafe { std::mem::transmute(init_ptr) };
        let rc = unsafe { init_fn(&api) };
        if rc != 0 {
            return Err(format!("cordial_preload_init returned {rc}"));
        }
        println!("  preload: {path} initialized");
    } else {
        println!("  preload: {path} loaded (no cordial_preload_init)");
    }

    Ok(())
}

fn call_globals(lib: &linker::Library, when: &str) {
    if std::env::var_os("CORDIAL_NO_GLOBAL_INIT").is_some() {
        println!("  globals NOT called ({when}, CORDIAL_NO_GLOBAL_INIT)");
        return;
    }
    for name in [
        "Java_com_roblox_engine_jni_NativeGLInterface_nativeGameGlobalInit",
        "Java_com_roblox_engine_jni_NativeGLInterface_nativeUpdateAdapterInit",
    ] {
        let short = name.rsplit('_').next().unwrap_or(name);
        match lib.symbol(name) {
            None => println!("  {name} not exported"),

            Some(f) => match unsafe { linker::game_activity::appbridge_call_bare(f) } {
                Ok(()) => println!("  {short} ok ({when})"),
                Err(e) => println!("  {short} failed ({when}): {e}"),
            },
        }
    }
}

extern "C" fn run_bootstrap() {
    let Some(plan) = BOOTSTRAP.get() else {
        eprintln!("  bootstrapTheApp: nothing planned");
        return;
    };

    if BOOTSTRAP_RAN.swap(true, std::sync::atomic::Ordering::SeqCst) {
        println!("  bootstrapTheApp: already delivered");
        return;
    }
    println!("  bootstrapTheApp: delivering settings and flags");

    if plan.preload_native != 0 {
        if let Ok(shape) = std::env::var("CORDIAL_PRELOAD") {
            let body = match shape.as_str() {
                "empty" => "{}".to_string(),
                "flat" => plan
                    .settings
                    .find("\"applicationSettings\"")
                    .and_then(|_| plan.settings.find('{').map(|_| ()))
                    .map(|()| {
                        let open = plan.settings.find(':').map(|i| i + 1).unwrap_or(0);
                        let inner = plan.settings[open..].trim();
                        inner.trim_end_matches('}').trim_end().to_string()
                    })
                    .unwrap_or_else(|| plan.settings.clone()),
                _ => plan.settings.clone(),
            };

            match unsafe {
                linker::game_activity::preload_flag_overrides(
                    plan.preload_native as *mut std::ffi::c_void,
                    &body,
                )
            } {
                Ok(()) => println!(
                    "    nativePreloadFlagOverrides ok ({shape}, {} bytes)",
                    body.len()
                ),
                Err(e) => println!("    nativePreloadFlagOverrides failed: {e}"),
            }
        }
    }

    if plan.cached_native != 0 && std::env::var_os("CORDIAL_CACHED_SETTINGS").is_some() {
        match std::fs::read(&plan.cache_file) {
            Err(e) => println!("    cached settings: no {} ({e})", plan.cache_file),
            Ok(bytes) => {
                let when = std::fs::metadata(&plan.cache_file)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis() as i64);

                let args = std::env::var("CORDIAL_CACHED_ARGS").unwrap_or_default();
                let mut it = args.split(',');
                let (a1, a2, a3) = (
                    it.next().unwrap_or(""),
                    it.next().unwrap_or(""),
                    it.next().unwrap_or(""),
                );
                let flag = std::env::var("CORDIAL_CACHED_FLAG").map_or(true, |v| v != "0");
                let when = std::env::var("CORDIAL_CACHED_WHEN")
                    .ok()
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(when);

                match unsafe { linker::game_activity::init_client_settings_cached_compressed(
                    plan.cached_native as *mut std::ffi::c_void,
                    &bytes,
                    a1,
                    a2,
                    a3,
                    when,
                    flag,
                ) } {
                    Ok(code) => println!(
                        "    nativeInitClientSettingsCachedCompressed ({} bytes, [{a1}|{a2}|{a3}], when {when}, flag {flag}) -> {code}",
                        bytes.len()
                    ),
                    Err(e) => println!("    cached settings failed: {e}"),
                }
            }
        }
    }

    println!(
        "  client settings: {} bytes ({})",
        plan.settings.len(),
        plan.settings_source
    );

    if plan.settings_native == 0 {
        println!(
            "  nativeInitClientSettings is NOT EXPORTED by this libroblox.so, so its \
             flags cannot be delivered and the engine will abort with \"Can't initialize \
             the TaskScheduler before flags have been loaded\". This is a Roblox build \
             Cordial does not know how to start."
        );

        println!(
            "  please report this line, the engine version above, and the output of:\n\
             \x20   readelf --dyn-syms -W {} | grep -i initclientsettings",
            plan.library
        );

        SETTINGS_DELIVERED.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    if plan.settings_native != 0 {
        match unsafe {
            linker::game_activity::init_client_settings(
                plan.settings_native as *mut std::ffi::c_void,
                &plan.settings,
                "",
                "",
            )
        } {
            Ok(code) => println!("    nativeInitClientSettings -> {code}"),
            Err(e) => println!("    nativeInitClientSettings failed: {e}"),
        }

        SETTINGS_DELIVERED.store(true, std::sync::atomic::Ordering::SeqCst);

        if let Some(ms) = std::env::var("CORDIAL_EXPERIMENT_RESETTLE_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        {
            let native = plan.settings_native as usize;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(ms));

                let settings = cordial_runtime::client_settings::load(None).unwrap_or_default();
                println!(
                    "  [experiment] re-calling nativeInitClientSettings after {ms} ms \
                     ({} bytes)",
                    settings.len()
                );

                match unsafe {
                    linker::game_activity::init_client_settings(
                        native as *mut std::ffi::c_void,
                        &settings,
                        "",
                        "",
                    )
                } {
                    Ok(code) => {
                        println!("  [experiment] second nativeInitClientSettings -> {code}")
                    }
                    Err(e) => {
                        println!("  [experiment] second nativeInitClientSettings failed: {e}")
                    }
                }
            });
        }

        {
            let native = plan.settings_native;
            cordial_runtime::flag_reapply::start(cordial_runtime::flag_reapply::Hooks {
                call: Box::new(move |settings| unsafe {
                    linker::game_activity::init_client_settings(
                        native as *mut std::ffi::c_void,
                        settings,
                        "",
                        "",
                    )
                }),
                document: Box::new(cordial_runtime::client_settings::reapply_document),
            });
        }
    }

    if plan.post_native != 0 && std::env::var_os("CORDIAL_EARLY_POST").is_some() {
        match unsafe {
            linker::game_activity::post_client_settings_loaded(
                plan.post_native as *mut std::ffi::c_void,
            )
        } {
            Ok(()) => println!("    postClientSettingsLoadedInitialization3 ok"),
            Err(e) => println!("    postClientSettingsLoadedInitialization3 failed: {e}"),
        }
    }
    if plan.flags_native == 0 {
        println!("  nativeInitializeNativeFlags is not exported by this build; no flag names sent");
    }
    if plan.flags_native != 0 {
        match unsafe {
            linker::game_activity::init_flags(
                plan.flags_native as *mut std::ffi::c_void,
                &plan.flag_names,
            )
        } {
            Ok(()) => println!("    flags initialised"),
            Err(e) => println!("    flag init failed: {e}"),
        }
    }
}

fn requested_resolution() -> (u32, u32) {
    let Ok(v) = std::env::var("CORDIAL_RESOLUTION") else {
        return (1280, 720);
    };
    let mut parts = v.split(['x', 'X']).map(str::trim);
    if let (Some(Ok(w)), Some(Ok(h))) = (
        parts.next().map(str::parse::<u32>),
        parts.next().map(str::parse::<u32>),
    ) {
        if w >= 320 && h >= 240 && w <= 7680 && h <= 4320 {
            return (w, h);
        }
    }
    println!("  CORDIAL_RESOLUTION={v:?} is not <w>x<h> within reason; using 1280x720");
    (1280, 720)
}

fn refresh_outputs() -> Vec<cordial_runtime::refresh::Output> {
    let Some(display) = gtk4::gdk::Display::default() else {
        return Vec::new();
    };

    let current_monitor = cordial_runtime::android::wayland::current()
        .and_then(|w| w.window().surface())
        .and_then(|s| display.monitor_at_surface(&s));

    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|i| monitors.item(i))
        .filter_map(|obj| obj.downcast::<gtk4::gdk::Monitor>().ok())
        .map(|m| cordial_runtime::refresh::Output {
            hz: cordial_runtime::refresh::hz_from_millihertz(m.refresh_rate()),

            current: current_monitor.as_ref() == Some(&m),
        })
        .collect()
}

fn wire_refresh_rate(lib: linker::Library) {
    let supported_native =
        lib.symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativePassSupportedRefreshRates");
    let current_native = lib
        .symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativePassCurrentDisplayRefreshRate");
    println!(
        "  refresh: nativePassSupportedRefreshRates {}",
        if supported_native.is_some() {
            "resolved"
        } else {
            "NOT exported"
        }
    );
    println!(
        "  refresh: nativePassCurrentDisplayRefreshRate {}",
        if current_native.is_some() {
            "resolved"
        } else {
            "NOT exported"
        }
    );
    let (Some(supported_native), Some(current_native)) = (supported_native, current_native) else {
        return;
    };

    let previous_current: Rc<Cell<Option<f32>>> = Rc::new(Cell::new(None));
    let announce = {
        let previous_current = previous_current.clone();
        move || {
            let outputs = refresh_outputs();
            let supported = cordial_runtime::refresh::supported_from(&outputs);
            if supported.is_empty() {
                println!("  refresh: no plausible output to report yet");
            } else {
                match unsafe {
                    linker::game_activity::pass_supported_refresh_rates(
                        supported_native,
                        &supported,
                    )
                } {
                    Ok(()) => println!("  refresh: nativePassSupportedRefreshRates {supported:?}"),
                    Err(e) => println!("  refresh: nativePassSupportedRefreshRates failed: {e}"),
                }
            }

            let current = cordial_runtime::refresh::current_for(&outputs);
            if cordial_runtime::refresh::worth_announcing(previous_current.get(), current) {
                if let Some(hz) = current {
                    cordial_runtime::refresh::note_announced(hz);
                    cordial_runtime::flag_reapply::request_apply();

                    match unsafe {
                        linker::game_activity::pass_current_refresh_rate(current_native, hz)
                    } {
                        Ok(()) => println!("  refresh: nativePassCurrentDisplayRefreshRate {hz}"),
                        Err(e) => {
                            println!("  refresh: nativePassCurrentDisplayRefreshRate failed: {e}")
                        }
                    }
                }
            }
            previous_current.set(current);
        }
    };

    announce();

    if let Some(display) = gtk4::gdk::Display::default() {
        display
            .monitors()
            .connect_items_changed(move |_, _, _, _| announce());
    }
}

fn wire_battery_reporting(lib: linker::Library) {
    let state_changed_native =
        lib.symbol("Java_com_roblox_engine_jni_NativeGLInterface_reportBatteryStateChanged");
    let status_native =
        lib.symbol("Java_com_roblox_engine_jni_NativeGLInterface_reportBatteryStatus");
    println!(
        "  battery: reportBatteryStateChanged {}",
        if state_changed_native.is_some() {
            "resolved"
        } else {
            "NOT exported"
        }
    );
    println!(
        "  battery: reportBatteryStatus {}",
        if status_native.is_some() {
            "resolved"
        } else {
            "NOT exported"
        }
    );
    let (Some(state_changed_native), Some(status_native)) = (state_changed_native, status_native)
    else {
        return;
    };

    let power_supply_dir = std::path::PathBuf::from("/sys/class/power_supply");
    let last: Rc<Cell<Option<cordial_runtime::battery::Reading>>> = Rc::new(Cell::new(None));

    let report = move || {
        let reading = cordial_runtime::battery::scan(&power_supply_dir);
        let previous = last.take();
        let changed = previous.as_ref() != Some(&reading);
        if changed {
            match cordial_runtime::battery::state_changed_args(&reading) {
                Some((status, plugged)) => {
                    match unsafe {
                        linker::game_activity::report_battery_state_changed(
                            state_changed_native,
                            status,
                            plugged,
                        )
                    } {
                        Ok(()) => {
                            println!("  battery: reportBatteryStateChanged({status}, {plugged})")
                        }
                        Err(e) => println!("  battery: reportBatteryStateChanged failed: {e}"),
                    }
                }

                None => {
                    println!("  battery: no present battery; reportBatteryStateChanged skipped")
                }
            }

            let b = reading.battery.as_ref();
            let fields = linker::game_activity::BatteryStatusFields {
                present: b.map(|b| b.present),
                percentage: b.and_then(|b| b.percentage).map(|p| p as i32),
                status: b.map(|b| b.status),
                health: b.and_then(|b| b.health),
                voltage_mv: b.and_then(|b| b.voltage_mv),
                current_now_ua: b.and_then(|b| b.current_now_ua),
                current_avg_ua: b.and_then(|b| b.current_avg_ua),
                charge_counter_uah: b.and_then(|b| b.charge_counter_uah),
                power_now_uw: b.and_then(|b| b.power_now_uw),
                technology: b.and_then(|b| b.technology.clone()),

                temperature_c: b
                    .and_then(|b| b.temperature_tenths_c)
                    .map(|t| t as f32 / 10.0),
                plugged: reading.plugged,
            };

            match unsafe { linker::game_activity::report_battery_status(status_native, &fields) } {
                Ok(()) => println!("  battery: reportBatteryStatus {fields:?}"),
                Err(e) => println!("  battery: reportBatteryStatus failed: {e}"),
            }
        }
        last.set(Some(reading));
    };

    report();

    gtk4::glib::timeout_add_local(std::time::Duration::from_secs(15), move || {
        report();
        gtk4::glib::ControlFlow::Continue
    });
}

#[cfg(feature = "webview")]
fn install_webview_presenter() {
    cordial_runtime::webview::set_presenter(|request| {
        gtk4::glib::MainContext::default().invoke(move || {
            let Some(window) = cordial_runtime::android::wayland::current() else {
                println!(
                    "[webview] presenter ran with no Wayland host window open; nothing to attach \
                     the web window to"
                );
                return;
            };




            let cookie =
                cordial_runtime::webview::roblox_session_cookie(&cordial_runtime::data::root());
            let shell_request = cordial_runtime::webview::to_shell_request(&request, cookie);
            match cordial_host::webview::open(window.window(), &shell_request) {
                Some(dialog) => {
                    println!("[webview] presented an openWindow request");




























                    use libadwaita::prelude::AdwDialogExt;
                    window.webview_dialog_opened();








                    let host = window;
                    dialog.connect_closed(move |_| {
                        host.webview_dialog_closed();
                        cordial_runtime::webview::report_window_closed();
                    });
                }
                None => println!(
                    "[webview] openWindow request was refused by policy before it could be presented"
                ),
            }
        });
    });

    cordial_host::webview::set_bridge_sink(cordial_runtime::webview::forward_bridge_message);

    cordial_runtime::webview::set_close_handler(|| {
        gtk4::glib::MainContext::default().invoke(|| {
            cordial_host::webview::close_current();
        });
    });
    println!("  webview: presenter installed; an openWindow request will now be attached to the host window");

    if cordial_runtime::android::wayland::current().is_none() {
        println!(
            "  webview: WARNING -- there is no Wayland host window, so nothing can be attached \
             to and every openWindow (Join, sign-in, Robux) will be dropped. This run is on the \
             X11 backend -- either CORDIAL_X11 is set, there is no WAYLAND_DISPLAY to use, or this is \
             inside gamescope, whose Wayland server cannot host the engine's surface. \
             Web views need the Wayland backend."
        );
    }
}

#[cfg(not(feature = "webview"))]
fn install_webview_presenter() {
    println!(
        "  webview: built without the `webview` feature (needs webkitgtk6.0-devel); \
         openWindow will open in your browser instead of an in-app window -- see \
         `just build toolbox` for the embedded one"
    );
    cordial_runtime::webview::set_presenter(|request| {
        match cordial_plugins::urlopen::open(&request.url) {
            Ok(()) => println!("  webview: openWindow handed to the browser"),
            Err(e) => println!("  webview: openWindow could not be opened: {e}"),
        }
    });

    cordial_runtime::webview::set_close_handler(|| {
        println!(
            "  webview: closeWindow arrived, but this build has no in-app window to close -- \
             openWindow already went to your browser"
        );
    });
}

fn engine_version(lib_dir: &str) -> Option<String> {
    cordial_runtime::engine::installed_version(std::path::Path::new(lib_dir))
}

extern "C" {
    fn cordial_local_storage_set_platform_impl(
        f: *mut std::ffi::c_void,
        err: *mut std::os::raw::c_char,
        err_len: usize,
    ) -> std::os::raw::c_int;
    fn cordial_update_screen_orientation(
        f: *mut std::ffi::c_void,
        width: std::os::raw::c_int,
        height: std::os::raw::c_int,
        err: *mut std::os::raw::c_char,
        err_len: usize,
    ) -> std::os::raw::c_int;
}

fn take_c_err(err: Vec<u8>) -> String {
    let end = err.iter().position(|&b| b == 0).unwrap_or(err.len());
    String::from_utf8_lossy(&err[..end]).into_owned()
}

fn local_storage_set_platform_impl(f: *mut std::ffi::c_void) -> Result<(), String> {
    let mut err = vec![0u8; 512];

    let rc = unsafe {
        cordial_local_storage_set_platform_impl(
            f,
            err.as_mut_ptr() as *mut std::os::raw::c_char,
            err.len(),
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(take_c_err(err))
    }
}

fn update_screen_orientation(
    f: *mut std::ffi::c_void,
    width: i32,
    height: i32,
) -> Result<(), String> {
    let mut err = vec![0u8; 512];

    let rc = unsafe {
        cordial_update_screen_orientation(
            f,
            width,
            height,
            err.as_mut_ptr() as *mut std::os::raw::c_char,
            err.len(),
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(take_c_err(err))
    }
}

fn free_bytes(path: &std::path::Path) -> Option<u64> {
    let mut probe = path.to_path_buf();
    while !probe.exists() {
        probe = probe.parent()?.to_path_buf();
    }
    let out = std::process::Command::new("df")
        .args(["-Pk", "--output=avail"])
        .arg(&probe)
        .output()
        .ok()?;
    String::from_utf8(out.stdout)
        .ok()?
        .lines()
        .nth(1)?
        .trim()
        .parse::<u64>()
        .ok()
        .map(|kb| kb * 1024)
}

fn report_disk(where_: &std::path::Path, when: DiskMoment) {
    let Some(free) = free_bytes(where_) else {
        return;
    };
    if let Some(line) = disk_warning(free, when, where_) {
        println!("{line}");
    }
}

fn disk_warning(free: u64, when: DiskMoment, where_: &std::path::Path) -> Option<String> {
    const LOW: u64 = 2 * 1024 * 1024 * 1024;
    const CRITICAL: u64 = 512 * 1024 * 1024;
    let mb = free / 1_048_576;
    let at = where_.display();
    match when {
        DiskMoment::BeforeLaunch if free < CRITICAL => Some(format!(
            "\n  *** {mb} MB free on {at}. Roblox writes its storage, logs and asset cache \
             here, and at this little space it will probably fail in a way that does not \
             mention the disk. ***\n"
        )),
        DiskMoment::BeforeLaunch if free < LOW => Some(format!(
            "  warning: {mb} MB free on {at}; Roblox writes its storage and asset cache here"
        )),
        DiskMoment::AfterExit if free < CRITICAL => Some(format!(
            "\n  *** the client stopped with only {mb} MB free on {at}. A failed write is the \
             most likely cause: the engine does not report a full disk, it fails somewhere \
             unrelated to it. ***"
        )),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DiskMoment {
    BeforeLaunch,
    AfterExit,
}

fn main() -> ExitCode {
    cordial_runtime::post_gate::note_start();

    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == "--vulkan-probe")
    {
        return ExitCode::from(cordial_host::vulkan_probe::run_probe_mode());
    }

    cordial_host::host_window::adopt_user_locale_for_gtk();

    if !cordial_runtime::headless::is_child() {
        if cordial_runtime::headless::nested_argv(&std::env::args_os().collect::<Vec<_>>())
            .is_some()
        {
            match cordial_runtime::headless::exec_nested() {
                Ok(never) => match never {},
                Err(msg) => {
                    eprintln!("error: {msg}");
                    return ExitCode::from(2);
                }
            }
        }
    }

    let mut opt = match parse() {
        Ok(o) => o,
        Err(msg) => {
            if !msg.is_empty() {
                eprintln!("error: {msg}\n");
            }
            eprint!("{USAGE}");

            eprintln!("{}", cordial_host::version::NOTICE);
            return ExitCode::from(2);
        }
    };

    cordial_runtime::graphics::report();

    cordial_host::gtk_renderer::begin();

    cordial_runtime::android::system::install();

    if let Some(apk) = &opt.apk {
        match cordial_runtime::android::asset::set_apk(std::path::Path::new(apk)) {
            Ok(()) => println!("assets: {apk}"),
            Err(e) => {
                eprintln!("bad --apk: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    if opt.apk.is_some() {
        let _ = asset_folder(&opt.apk);

        let n = cordial_runtime::plugin_host::register_static_overlays();
        if n > 0 {
            println!("  {n} plugin asset overlay(s) registered");
        }
        if cordial_runtime::android::asset::start_watcher() {
            println!("  overlay: watching for changes (CORDIAL_OVERLAY_WATCH)");
        }
    }

    enter_run_dir(&mut opt);

    if opt.check_overlays {
        let index = cordial_runtime::android::asset::index();
        println!(
            "overlay: {} file(s) across every registered layer",
            index.len()
        );

        let label = cordial_runtime::android::asset::client_version()
            .unwrap_or_else(|| opt.apk.clone().unwrap_or_else(|| "this build".into()));
        match cordial_runtime::android::asset::apk_asset_names() {
            Ok(apk) => {
                let lines = cordial_runtime::android::asset::stale_report(&apk, &label);
                if lines.is_empty() {
                    println!("overlay: every overlay file matches something in this build");
                }
                for line in lines {
                    println!("overlay: {line}");
                }
                for orphan in cordial_runtime::android::asset::stale(&apk) {
                    println!("    stale  {} ({})", orphan.name, orphan.source.describe());
                }
            }
            Err(e) => {
                eprintln!("overlay: cannot read the APK's asset list ({e})");
                return ExitCode::FAILURE;
            }
        }
        for line in cordial_runtime::android::asset::shadow_report() {
            println!("overlay: {line}");
        }
        return ExitCode::SUCCESS;
    }

    if let Some(name) = &opt.read_asset {
        match cordial_runtime::android::asset::probe(name) {
            Ok(len) => println!("asset {name}: {len} bytes"),
            Err(e) => {
                eprintln!("asset {name}: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    cordial_runtime::android::set_trace(std::env::var_os("CORDIAL_ANDROID_TRACE").is_some());

    cordial_runtime::identity::listen();
    cordial_runtime::identity::restore();

    cordial_runtime::android::accessibility::start();

    cordial_runtime::gamemode::register();

    cordial_runtime::bionic::announce_audio_backend();

    #[cfg(all(feature = "vr", target_arch = "x86_64"))]
    let guest_lib = if opt.guest_arm64 {
        match guest_arm64_link(&opt) {
            Ok(lib) => Some(lib),
            Err(code) => return code,
        }
    } else {
        None
    };
    #[cfg(not(all(feature = "vr", target_arch = "x86_64")))]
    let guest_lib: Option<linker::Library> = None;

    let (lib, defer_ctors, android_libpath, time_ctors, elapsed) = 'link: {
        if let Some(lib) = guest_lib {
            break 'link (lib, false, false, false, std::time::Duration::ZERO);
        }

        let (imports, unreadable) =
            cordial_runtime::elf::undefined_symbols_in_dir(std::path::Path::new(&opt.lib_dir));
        for (path, why) in &unreadable {
            println!("  warning: could not read imports from {path}: {why}");
        }
        println!(
            "engine imports: {} symbols across {}",
            imports.len(),
            opt.lib_dir
        );

        let mut table = symtab::build(opt.host_libc, &imports);

        let siblings =
            cordial_runtime::elf::defined_symbols_in_dir(std::path::Path::new(&opt.lib_dir));
        let before = table.unprovidable.len();
        table.unprovidable.retain(|u| !siblings.contains(&u.symbol));
        let answered_by_siblings = before - table.unprovidable.len();
        if answered_by_siblings > 0 {
            println!(
                "  {answered_by_siblings} more imports are exported by other libraries in {}, \
             which the linker searches",
                opt.lib_dir
            );
        }
        let totals = table.totals();

        println!(
            "symbol table: {} cordial, {} host, {} stub, {} total across {} libraries",
            totals.cordial,
            totals.host,
            totals.stub,
            totals.cordial + totals.host + totals.stub,
            table.libraries.len()
        );
        for (lib, s) in &table.stats {
            println!(
                "  {lib:<20} cordial={:<4} host={:<5} stub={}",
                s.cordial, s.host, s.stub
            );
        }
        for missing in &table.missing_host_libs {
            println!("  warning: host {missing} unavailable; its symbols are stubbed");
        }

        for (symbol, library) in &table.beyond_stub_table {
            let by_cordial = table.libraries.get(library).is_some_and(|entries| {
                entries
                    .iter()
                    .any(|e| e.symbol == symbol.as_str() && e.source == symtab::Source::Cordial)
            });
            let whence = if by_cordial {
                "implemented by Cordial"
            } else {
                "resolved from the host"
            };
            println!(
                "  note: {symbol} is not in docs/analysis/undefined-symbols.tsv; \
             {whence} under {library}"
            );
        }
        if !table.unprovidable.is_empty() {
            let strong = table
                .unprovidable
                .iter()
                .filter(|u| u.binding == cordial_runtime::elf::Binding::Strong)
                .count();
            let n = table.unprovidable.len();
            println!(
                "  {n} {} the engine imports cannot be answered by Cordial, the host, or a stub:",
                if n == 1 { "symbol" } else { "symbols" }
            );
            for u in &table.unprovidable {
                let weak = if u.binding == cordial_runtime::elf::Binding::Weak {
                    " (weak, so resolved to zero)"
                } else {
                    ""
                };
                println!("    {}{weak} -- {}", u.symbol, u.why);
            }
            match strong {
                0 => println!("  all of them are weak, so the load proceeds without them"),
                1 => println!(
                    "  the load will fail on it. This is a Roblox build needing something \
                 Cordial does not have; see .github/ISSUE_TEMPLATE/roblox_update.yml"
                ),
                n => println!(
                    "  the load will fail on the first of the {n} that are not weak. This is a \
                 Roblox build needing something Cordial does not have; \
                 see .github/ISSUE_TEMPLATE/roblox_update.yml"
                ),
            }
        }

        if opt.verbose {
            for (lib, entries) in &table.libraries {
                for e in entries {
                    println!("  {lib:<20} {:<44} {}", e.symbol, e.source.label());
                }
            }
        }

        if let Some(secs) = opt.window_seconds {
            match cordial_runtime::android::gl::probe_window(&table, secs) {
                Ok(r) => {
                    println!("\nGL probe rendered into a real window (this is a test pattern, not Roblox):");
                    println!("  renderer  {}", r.renderer);
                    println!("  version   {}", r.version);
                    println!("  readback  {:02x?}", r.pixel);
                }
                Err(e) => {
                    eprintln!("\nwindow render failed: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }

        if opt.gl_probe {
            match cordial_runtime::android::gl::probe(&table) {
                Ok(r) => {
                    println!("\nGLES2 context is live:");
                    println!("  vendor    {}", r.vendor);
                    println!("  renderer  {}", r.renderer);
                    println!("  version   {}", r.version);
                    println!("  readback  {:02x?} — drew and read it back", r.pixel);
                }
                Err(e) => {
                    eprintln!("\nGL probe failed: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }

        println!("\ninitialising bionic linker...");
        linker::init();

        for (name, entries) in &table.libraries {
            let symbols: Vec<(String, *mut std::ffi::c_void)> = entries
                .iter()
                .map(|e| (e.symbol.to_string(), e.address))
                .collect();
            if let Err(e) = linker::register(name, &symbols) {
                eprintln!("failed to register {name}: {e}");
                return ExitCode::FAILURE;
            }
        }
        println!("registered {} virtual libraries", table.libraries.len());

        if let Err(e) = linker::set_library_path(&opt.lib_dir) {
            eprintln!("bad --lib-dir: {e}");
            return ExitCode::FAILURE;
        }
        println!("search path: {}", opt.lib_dir);

        println!("\nloading {} ...", opt.library);

        let defer_ctors = std::env::var_os("CORDIAL_DEFER_CTORS").is_some();

        let android_libpath = std::env::var_os("CORDIAL_ANDROID_LIBPATH").is_some();

        let time_ctors =
            std::env::var_os("CORDIAL_TIME_CTORS").is_some() && !defer_ctors && !android_libpath;
        if time_ctors && !linker::defer_available() {
            eprintln!("CORDIAL_TIME_CTORS needs patches/0003, which this loader was built without");
            return ExitCode::FAILURE;
        }
        if defer_ctors || android_libpath || time_ctors {
            linker::defer_next_ctors(true);
        }

        let start = Instant::now();
        let result = linker::dlopen(&opt.library, linker::RTLD_NOW);
        let elapsed = start.elapsed();

        let lib = match result {
            Ok(lib) => lib,
            Err(e) => {
                eprintln!("\nLOAD FAILED after {:.0?}: {e}", elapsed);
                stubs::report();
                return ExitCode::FAILURE;
            }
        };
        (lib, defer_ctors, android_libpath, time_ctors, elapsed)
    };

    let (code_base, code_size) = lib.code_region();
    println!("\nLOADED in {:.0?}", elapsed);
    let ctors_started = Instant::now();
    if time_ctors {
        linker::run_deferred_ctors(lib);
        println!("TIMING constructors: {:.3?}", ctors_started.elapsed());
    }

    println!("  base       {:#x}", lib.base());
    println!(
        "  code       {code_base:#x} + {code_size} bytes ({:.1} MB)",
        code_size as f64 / (1024.0 * 1024.0)
    );

    if android_libpath {
        let synthetic = std::env::var("CORDIAL_ANDROID_LIBPATH_VALUE").unwrap_or_else(|_| {
            "/data/app/~~cordialAAAAAAAAAAAAAA==/com.roblox.client-cordialBBBBBBBBBBBB==\
             /lib/x86_64/libroblox.so"
                .to_string()
        });
        linker::set_realpath(lib, &synthetic);
        println!("\ncordial-android-libpath: soinfo realpath overridden to {synthetic}");
        if !defer_ctors {
            println!("cordial-android-libpath: running the deferred constructors now");
            linker::run_deferred_ctors(lib);
            println!("cordial-android-libpath: constructors returned without crashing");
        }
    }

    if defer_ctors {
        println!(
            "\ncordial-agent-defer: constructors deferred for {}",
            opt.library
        );
        let Some(vm) = linker::jni::create_vm() else {
            eprintln!("cordial-agent-defer: could not create a JavaVM to call the setters with");
            return ExitCode::FAILURE;
        };
        println!("cordial-agent-defer: JavaVM at {vm:p} (Cordial's own jnivm; libroblox.so's constructors have not run)");

        let root = cordial_runtime::data::engine_data().display().to_string();
        let files = format!("{root}/files");
        let cache = format!("{root}/cache");
        let external = format!("{root}/external");
        for d in [&files, &cache, &external] {
            if let Err(e) = std::fs::create_dir_all(d) {
                println!("  could not create {d}: {e}");
            }
        }

        for base in [root.as_str(), "."] {
            for rel in [
                "files",
                "cache",
                "shared_prefs",
                "rbx-storage",
                "appData",
                "appData/LocalStorage",
                "appData/rbx-storage",
                "appData/ClientSettings",
                "files/appData",
                "files/appData/LocalStorage",
                "files/appData/OTAPatchBackups",
                "files/appData/rbx-storage",
                "cache/ContentProvider_2",
                "cache/rbx-storage",
                "cache/sounds",
                "sdcard/Android/data/com.roblox.client",
                "sdcard/Android/data/com.roblox.client/files",
                "sdcard/Android/data/com.roblox.client/cache",
            ] {
                let _ = std::fs::create_dir_all(format!("{base}/{rel}"));
            }
        }

        const SETTINGS: &str = "com/roblox/engine/jni/NativeSettingsInterface";
        let dirs: &[(&str, Vec<&str>)] = &[
            (
                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetFilesDirectory",
                vec![files.as_str()],
            ),
            (
                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetCacheDirectory",
                vec![cache.as_str()],
            ),
            (
                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetExternalDirectory",
                vec![external.as_str()],
            ),
            (
                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetBaseDataDirectories",
                vec![files.as_str(), cache.as_str()],
            ),
        ];
        for (name, args) in dirs {
            match lib.symbol(name) {
                None => println!("  {name} not exported (pre-ctors)"),

                Some(f) => {
                    match unsafe { linker::game_activity::call_static_strings(f, SETTINGS, args) } {
                        Ok(()) => println!(
                            "  {} ok (pre-ctors)",
                            name.rsplit('_').next().unwrap_or(name)
                        ),
                        Err(e) => println!("  {name} failed (pre-ctors): {e}"),
                    }
                }
            }
        }

        if std::env::var_os("CORDIAL_DEFER_PAST_SETTINGS").is_some() {
            const FLAG_NAMES: &str = include_str!("../native-flag-names.txt");
            let settings_json =
                cordial_runtime::client_settings::load(opt.client_settings.as_deref())
                    .unwrap_or_default();
            println!(
                "cordial-agent-defer: fetched {} bytes of client settings (pre-ctors)",
                settings_json.len()
            );
            if let Some(f) =
                lib.symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativeInitClientSettings")
            {
                match unsafe {
                    linker::game_activity::init_client_settings(f, &settings_json, "", "")
                } {
                    Ok(code) => println!("  nativeInitClientSettings -> {code} (pre-ctors)"),
                    Err(e) => println!("  nativeInitClientSettings failed (pre-ctors): {e}"),
                }
            } else {
                println!("  nativeInitClientSettings not exported (pre-ctors)");
            }
            if let Some(f) = lib
                .symbol("Java_com_roblox_client_flags_FlagJniInterface_nativeInitializeNativeFlags")
            {
                match unsafe { linker::game_activity::init_flags(f, FLAG_NAMES) } {
                    Ok(()) => println!("  flags initialised (pre-ctors)"),
                    Err(e) => println!("  flag init failed (pre-ctors): {e}"),
                }
            } else {
                println!("  nativeInitializeNativeFlags not exported (pre-ctors)");
            }
        }

        println!("cordial-agent-defer: running the deferred constructors now");
        linker::run_deferred_ctors(lib);
        println!("cordial-agent-defer: constructors returned without crashing");
    }

    match lib.symbol("JNI_OnLoad") {
        Some(p) => println!("  JNI_OnLoad {p:p}"),
        None => println!("  JNI_OnLoad not found"),
    }

    if let Some(preload_path) = opt
        .preload
        .clone()
        .or_else(|| std::env::var("CORDIAL_PRELOAD").ok())
        .filter(|s| !s.is_empty())
    {
        if let Err(e) = preload_shared_object(&preload_path, lib) {
            eprintln!("preload failed ({preload_path}): {e}");
            return ExitCode::FAILURE;
        }
    }

    if opt.jni_onload {
        if let Some(p) = lib.symbol("JNI_OnLoad") {
            let vm = match linker::jni::create_vm() {
                Some(vm) => vm,
                None if defer_ctors => std::ptr::null_mut(),
                None => {
                    eprintln!("could not create a JavaVM");
                    return ExitCode::FAILURE;
                }
            };
            println!("\nJavaVM at {vm:p}; calling JNI_OnLoad");

            let onload_started = Instant::now();

            match unsafe { linker::jni::call_on_load(p) } {
                Ok(rc) => {
                    println!(
                        "JNI_OnLoad returned {rc:#x} = JNI {}.{}",
                        rc >> 16,
                        rc & 0xffff
                    );
                    if time_ctors {
                        println!(
                            "TIMING first constructor to JNI_OnLoad returning: {:.3?} (JNI_OnLoad {:.3?})",
                            ctors_started.elapsed(),
                            onload_started.elapsed()
                        );
                    }
                }
                Err(e) => {
                    println!("JNI_OnLoad failed: {e}");
                    println!(
                        "\n  Roblox expects the Android bring-up sequence, not a bare \
                         JNI_OnLoad:\n  a JavaVM, then \
                         GameActivity.initializeNativeCode called from Java with a real \
                         Activity. See docs/framework-api-inventory.md §3.3."
                    );
                }
            }

            if opt.game_activity {
                let skip_agdk = std::env::var_os("CORDIAL_SKIP_AGDK").is_some();
                let native = if skip_agdk {
                    println!("\nskipping AGDK; driving the app bridge alone");
                    None
                } else {
                    lib.symbol("Java_com_google_androidgamesdk_GameActivity_initializeNativeCode")
                };
                if skip_agdk {
                    let (rw, rh) = requested_resolution();
                    match cordial_runtime::android::open_window(
                        rw,
                        rh,
                        &cordial_host::host_window::title(),
                    ) {
                        Err(e) => {
                            println!("  no window: {e}");
                            WINDOW_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                        Ok(w) => {
                            let (width, height, _) = w.geometry();
                            cordial_runtime::android::config::set_screen(width, height);
                            let apk_path = asset_folder(&opt.apk);

                            for (name, run) in [
                                ("nativeGameGlobalInit", 0),
                                ("nativeUpdateAdapterInit", 0),
                                ("nativeAppBridgeV2InitWithParams", 1),
                                ("nativeAppBridgeStartLuaAppDM", 0),
                                ("nativeAppBridgeV2StartAppWithParams", 2),
                            ] {
                                let sym =
                                    format!("Java_com_roblox_engine_jni_NativeGLInterface_{name}");
                                let Some(f) = lib.symbol(&sym) else {
                                    println!("  {name} not exported");
                                    continue;
                                };
                                let r = match run {
                                    1 => unsafe {
                                        linker::game_activity::appbridge_init(
                                            f, &apk_path, width, height,
                                        )
                                    },

                                    2 => unsafe {
                                        linker::game_activity::appbridge_start_app(
                                            f, &apk_path, width, height,
                                        )
                                    },

                                    _ => unsafe { linker::game_activity::appbridge_call_bare(f) },
                                };
                                match r {
                                    Ok(()) => println!("  {name} ok"),
                                    Err(e) => println!("  {name} failed: {e}"),
                                }
                            }
                            println!("  pumping for {}s", opt.run_seconds);

                            cordial_runtime::android::looper::pump(
                                std::time::Duration::from_secs(opt.run_seconds),
                                None,
                            );
                        }
                    }
                }

                match (native, opt.app_bridge) {
                    (None, false) if !skip_agdk => {
                        eprintln!("  initializeNativeCode is not exported")
                    }
                    (None, false) => {}
                    (f, _) => {
                        let root = cordial_runtime::data::engine_data().display().to_string();
                        let files = format!("{root}/files");

                        let data_root = std::path::PathBuf::from(&files);
                        let cache = format!("{root}/cache");
                        for d in [&files, &cache] {
                            if let Err(e) = std::fs::create_dir_all(d) {
                                println!("  could not create {d}: {e}");
                            }
                        }

                        if !cordial_runtime::android::looper::prepare_for_current_thread() {
                            eprintln!("  could not prepare a looper for this thread");
                            return ExitCode::FAILURE;
                        }

                        if let Some(f) = lib
                            .symbol(
                                "Java_com_roblox_engine_jni_NativeGLInterface_nativeInitClientSettings",
                            )






















                            .filter(|_| {
                                (std::env::var_os("CORDIAL_NO_BOOTSTRAP").is_some()
                                    || std::env::var_os("CORDIAL_EARLY_SETTINGS").is_some())
                                    && std::env::var_os("CORDIAL_LATE_SETTINGS").is_none()
                            })
                        {
                            let settings = cordial_runtime::client_settings::load(
                                opt.client_settings.as_deref(),
                            )
                            .unwrap_or_default();

                            match unsafe { linker::game_activity::init_client_settings(
                                f, &settings, "", "",
                            ) } {
                                Ok(code) => {
                                    println!("  early client settings ({} bytes) -> {code}", settings.len())
                                }
                                Err(e) => println!("  early client settings failed: {e}"),
                            }











                            if let Some(ms) = std::env::var("CORDIAL_SETTLE_MS")
                                .ok()
                                .and_then(|v| v.parse::<u64>().ok())
                            {
                                println!("  settling for {ms} ms before initializeNativeCode");
                                std::thread::sleep(std::time::Duration::from_millis(ms));
                            }
                        }

                        let which = std::env::var("CORDIAL_EARLY_DIRS")
                            .unwrap_or_else(|_| "files,cache".to_string());
                        if which != "off" && which != "0" {
                            let want = |k: &str| {
                                which == "1"
                                    || which == "all"
                                    || which.split(',').any(|p| p.trim() == k)
                            };
                            const SETTINGS: &str = "com/roblox/engine/jni/NativeSettingsInterface";
                            let external = format!("{root}/external");
                            if let Err(e) = std::fs::create_dir_all(&external) {
                                println!("  could not create {external}: {e}");
                            }
                            let early: &[(&str, Vec<&str>)] = &[
                                ("nativeSetFilesDirectory", vec![files.as_str()]),
                                ("nativeSetCacheDirectory", vec![cache.as_str()]),
                                ("nativeSetExternalDirectory", vec![external.as_str()]),
                                (
                                    "nativeSetBaseDataDirectories",
                                    vec![files.as_str(), cache.as_str()],
                                ),
                            ];
                            for (name, args) in early {
                                let key = name
                                    .strip_prefix("nativeSet")
                                    .unwrap_or(name)
                                    .split("Director")
                                    .next()
                                    .unwrap_or(name)
                                    .to_ascii_lowercase();
                                let key = key.strip_suffix("data").unwrap_or(&key);
                                if !want(key) {
                                    continue;
                                }

                                if key == "files"
                                    && !std::path::Path::new(&format!("{files}/exe/cacert.pem"))
                                        .exists()
                                {
                                    println!(
                                        "  nativeSetFilesDirectory NOT set early: no {files}/exe/cacert.pem, and early would break HTTPS"
                                    );
                                    continue;
                                }
                                let sym = format!(
                                    "Java_com_roblox_engine_jni_NativeSettingsInterface_{name}"
                                );
                                match lib.symbol(&sym) {
                                    None => println!("  {name} not exported (early)"),

                                    Some(f) => match unsafe {
                                        linker::game_activity::call_static_strings(
                                            f, SETTINGS, args,
                                        )
                                    } {
                                        Ok(()) => println!("  {name} ok (early)"),
                                        Err(e) => println!("  {name} failed (early): {e}"),
                                    },
                                }
                            }
                        }

                        let late = std::env::var_os("CORDIAL_LATE_SETTINGS").is_some();

                        let bootstrap_installed =
                            std::env::var_os("CORDIAL_NO_BOOTSTRAP").is_none() && !late;
                        if bootstrap_installed {
                            const FLAG_NAMES: &str = include_str!("../native-flag-names.txt");

                            let (settings_body, settings_source) =
                                cordial_runtime::client_settings::load_reporting(
                                    opt.client_settings.as_deref(),
                                );
                            let plan = BootstrapPlan {
                                settings_native: lib
                                    .symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativeInitClientSettings")
                                    .map_or(0, |p| p as usize),
                                post_native: lib
                                    .symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativePostClientSettingsLoadedInitialization3")
                                    .map_or(0, |p| p as usize),
                                flags_native: lib
                                    .symbol("Java_com_roblox_client_flags_FlagJniInterface_nativeInitializeNativeFlags")
                                    .map_or(0, |p| p as usize),
                                preload_native: lib
                                    .symbol("Java_com_roblox_client_startup_MainGameActivity_nativePreloadFlagOverrides")
                                    .map_or(0, |p| p as usize),
                                cached_native: lib
                                    .symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativeInitClientSettingsCachedCompressed")
                                    .map_or(0, |p| p as usize),
                                library: cordial_runtime::engine::library_in(
                                    std::path::Path::new(&opt.lib_dir),
                                )
                                .display()
                                .to_string(),
                                cache_file: format!("{cache}/cache/flag_cache.dat"),
                                settings: settings_body.unwrap_or_default(),
                                settings_source: settings_source.to_string(),
                                flag_names: FLAG_NAMES.to_string(),
                            };
                            let _ = BOOTSTRAP.set(plan);
                            linker::game_activity::set_bootstrap(Some(run_bootstrap));
                            println!("  bootstrapTheApp installed");
                        } else {
                            println!("  bootstrapTheApp NOT installed (CORDIAL_NO_BOOTSTRAP)");
                        }

                        let dark = cordial_host::prefers_dark();
                        println!("  uiMode: night={}", if dark { "yes" } else { "no" });
                        linker::game_activity::set_ui_mode_night(if dark { 1 } else { 0 });

                        let initialized = match f {
                            Some(f) if !opt.app_bridge => {
                                println!("\ncalling GameActivity.initializeNativeCode");

                                unsafe {
                                    linker::game_activity::initialize(f, &files, &files, &files)
                                }
                            }
                            _ => {
                                println!("\napp bridge: no GameActivity; delivering settings from this thread");
                                if bootstrap_installed {
                                    run_bootstrap();
                                }
                                Ok(0)
                            }
                        };
                        match initialized {
                            Ok(handle) => {
                                println!("  native handle {handle:#x}");

                                let (rw, rh) = requested_resolution();
                                match cordial_runtime::android::open_window(
                                    rw,
                                    rh,
                                    &cordial_host::host_window::title(),
                                ) {
                                    Err(e) => {
                                        println!("  no window: {e}");
                                        WINDOW_FAILED
                                            .store(true, std::sync::atomic::Ordering::Relaxed);
                                    }
                                    Ok(w) => {
                                        let (width, height, format) = w.geometry();
                                        cordial_runtime::android::config::set_screen(width, height);
                                        println!("  window {width}x{height}");

                                        wait_for_settings_delivery(bootstrap_installed);

                                        linker::game_activity::set_display_size(
                                            width as i32,
                                            height as i32,
                                        );

                                        let (mm_w, mm_h) =
                                            cordial_runtime::android::display_physical_mm()
                                                .unwrap_or((0, 0));
                                        linker::game_activity::set_display_physical_mm(mm_w, mm_h);

                                        const SETTINGS: &str =
                                            "com/roblox/engine/jni/NativeSettingsInterface";
                                        let external = format!("{root}/external");
                                        let _ = std::fs::create_dir_all(&external);

                                        cordial_runtime::android::system::set_files_dir(
                                            std::path::Path::new(files.as_str()),
                                        );

                                        for base in [root.as_str(), "."] {
                                            for rel in [
                                                "files",
                                                "cache",
                                                "shared_prefs",
                                                "rbx-storage",
                                                "appData",
                                                "appData/LocalStorage",
                                                "appData/rbx-storage",
                                                "appData/ClientSettings",
                                                "files/appData",
                                                "files/appData/LocalStorage",
                                                "files/appData/OTAPatchBackups",
                                                "files/appData/rbx-storage",
                                                "cache/ContentProvider_2",
                                                "cache/rbx-storage",
                                                "cache/sounds",
                                                "sdcard/Android/data/com.roblox.client",
                                                "sdcard/Android/data/com.roblox.client/files",
                                                "sdcard/Android/data/com.roblox.client/cache",
                                            ] {
                                                let _ = std::fs::create_dir_all(format!(
                                                    "{base}/{rel}"
                                                ));
                                            }
                                        }
                                        let dirs: &[(&str, Vec<&str>)] = &[
                                            (
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetFilesDirectory",
                                                vec![files.as_str()],
                                            ),
                                            (
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetCacheDirectory",
                                                vec![cache.as_str()],
                                            ),
                                            (
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetExternalDirectory",
                                                vec![external.as_str()],
                                            ),
                                            (
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetBaseDataDirectories",
                                                vec![files.as_str(), cache.as_str()],
                                            ),
                                        ];
                                        let assets_now = asset_folder(&opt.apk);
                                        let engine_ver =
                                            engine_version(&opt.lib_dir).unwrap_or_default();

                                        if !engine_ver.is_empty() {
                                            std::env::set_var(
                                                "CORDIAL_ENGINE_VERSION",
                                                &engine_ver,
                                            );
                                        }
                                        if engine_ver.is_empty() {
                                            println!("  engine version not readable from libroblox.so; not setting one");
                                        } else {
                                            println!("  engine version {engine_ver} (read from the binary)");
                                        }

                                        let prefs =
                                            format!("{files}/appData/GlobalBasicSettings_13.xml");
                                        let dirs2: &[(&str, &str, Vec<&str>)] = &[
                                            (































                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetDefaultAppPolicyFile",
                                                SETTINGS,
                                                vec![
                                                    "content/guac/defaultConfigs/GuacDefaultPolicy-GlobalDist.json",
                                                ],
                                            ),
                                            (
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetPreferencesFile",
                                                SETTINGS,
                                                vec![prefs.as_str()],
                                            ),
                                            (
                                                "Java_com_roblox_client_startup_MainGameActivity_nativeSetAssetPath",
                                                "com/roblox/client/startup/MainGameActivity",
                                                vec![assets_now.as_str()],
                                            ),
                                            (
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetRobloxVersion",
                                                SETTINGS,



                                                vec![engine_ver.as_str()],
                                            ),
                                            (
























































                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeOverrideChannelPlatformName",
                                                SETTINGS,
                                                vec!["GoogleAndroidApp"],
                                            ),
                                            (
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetRobloxChannel",
                                                SETTINGS,








                                                vec![std::env::var("CORDIAL_CHANNEL").unwrap_or_else(|_| "production".into()).leak()],

















                                            ),
                                        ];
                                        if let Some(f) = lib.symbol(
                                            "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetDeviceInfo",
                                        ) {

                                            match unsafe { linker::game_activity::set_device_info(
                                                f, width, height,
                                            ) } {
                                                Ok(()) => println!("  device info set"),
                                                Err(e) => println!("  nativeSetDeviceInfo failed: {e}"),
                                            }
                                        }

                                        wire_refresh_rate(lib);

                                        wire_battery_reporting(lib);

                                        if let Some(f) = lib.symbol(
                                            "Java_com_roblox_client_LocalStorageManager_initStorageManagerNativeV3",
                                        ) {

                                            match unsafe { linker::game_activity::init_storage_manager(
                                                f, &files, &cache,
                                            ) } {
                                                Ok(()) => println!("  storage manager initialised"),
                                                Err(e) => println!("  initStorageManagerNativeV3 failed: {e}"),
                                            }
                                        } else {
                                            println!("  initStorageManagerNativeV3 not exported");
                                        }

                                        for (name, cls, args) in dirs2 {
                                            match lib.symbol(name) {
                                                None => println!("  {name} not exported"),

                                                Some(f) => match unsafe {
                                                    linker::game_activity::call_static_strings(
                                                        f, cls, args,
                                                    )
                                                } {
                                                    Ok(()) => println!(
                                                        "  {} ok",
                                                        name.rsplit('_').next().unwrap_or(name)
                                                    ),
                                                    Err(e) => println!("  {name} failed: {e}"),
                                                },
                                            }
                                        }

                                        for (name, args) in dirs {
                                            match lib.symbol(name) {
                                                None => println!("  {name} not exported"),

                                                Some(f) => match unsafe {
                                                    linker::game_activity::call_static_strings(
                                                        f, SETTINGS, args,
                                                    )
                                                } {
                                                    Ok(()) => println!(
                                                        "  {} ok",
                                                        name.rsplit('_').next().unwrap_or(name)
                                                    ),
                                                    Err(e) => println!("  {name} failed: {e}"),
                                                },
                                            }
                                        }

                                        match cordial_runtime::webview::user_agent() {
                                            None => println!(
                                                "  webview: could not read the User-Agent back from \
                                                 native/init_params.cpp; not calling setWebviewUserAgent"
                                            ),
                                            Some(ua) => match lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeGLInterface_setWebviewUserAgent",
                                            ) {
                                                None => println!(
                                                    "  webview: setWebviewUserAgent not exported by this build"
                                                ),

                                                Some(f) => match unsafe { linker::game_activity::call_static_strings(
                                                    f,
                                                    "com/roblox/engine/jni/NativeGLInterface",
                                                    &[ua.as_str()],
                                                ) } {
                                                    Ok(()) => println!("  webview: setWebviewUserAgent ok"),
                                                    Err(e) => println!(
                                                        "  webview: setWebviewUserAgent failed: {e}"
                                                    ),
                                                },
                                            },
                                        }

                                        if cordial_runtime::cookies::enabled() {
                                            match lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetMultipleCookies",
                                            ) {
                                                None => println!(
                                                    "  [cookies] nativeSetMultipleCookies not exported; a saved session cannot be restored"
                                                ),




                                                Some(f) => unsafe {
                                                    cordial_runtime::cookies::set_push(f)
                                                },
                                            }
                                            match lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeGetCookiesForDomain",
                                            ) {
                                                None => println!(
                                                    "  [cookies] nativeGetCookiesForDomain not exported; a session cannot be saved"
                                                ),

                                                Some(f) => unsafe {
                                                    cordial_runtime::cookies::set_pull(f)
                                                },
                                            }

                                            match lib.symbol(
                                                "Java_com_roblox_universalapp_cookie_JNICookieProtocol_updateOnSetCookieHandler",
                                            ) {
                                                None => println!(
                                                    "  [cookies] updateOnSetCookieHandler not exported; cookie changes will not be noticed"
                                                ),

                                                Some(f) => match unsafe { linker::game_activity::cookies_register_handler(
                                                    f,
                                                    cordial_runtime::cookies::observe_host,
                                                ) } {
                                                    Ok(()) => println!("  [cookies] OnSetCookieHandler registered"),
                                                    Err(e) => println!("  [cookies] updateOnSetCookieHandler failed: {e}"),
                                                },
                                            }
                                        } else {
                                            println!("  [cookies] persistence off (CORDIAL_SKIP_COOKIES)");
                                        }

                                        let files = files.clone();
                                        let cache = cache.clone();
                                        let steps: Vec<(&str, Box<dyn Fn(*mut std::ffi::c_void) -> Result<(), String>>)> = vec![
                                            (
                                                "Java_com_roblox_client_JNIAAssetManagerSetup_initNative",
                                                Box::new(|f| {

                                                    unsafe { linker::game_activity::asset_manager_init(f) }
                                                }),
                                            ),
                                            (
                                                "Java_com_roblox_client_LocalStorageManager_initStorageManagerNativeV3",
                                                Box::new(move |f| {

                                                    unsafe { linker::game_activity::storage_init(f, &files, &cache) }
                                                }),
                                            ),
                                        ];
                                        for (name, run) in steps {
                                            match lib.symbol(name) {
                                                None => println!("  {name} not exported"),
                                                Some(f) => match run(f) {
                                                    Ok(()) => println!(
                                                        "  {} ok",
                                                        name.rsplit('_').next().unwrap_or(name)
                                                    ),
                                                    Err(e) => println!("  {name} failed: {e}"),
                                                },
                                            }
                                        }

                                        match lib.symbol(
                                            "Java_com_roblox_protocols_localstorageplatforminterface_generated_ILocalStorageHandlerCore_setPlatformImpl",
                                        ) {
                                            None => println!("  setPlatformImpl not exported"),
                                            Some(f) => match local_storage_set_platform_impl(f) {
                                                Ok(()) => println!("  setPlatformImpl ok"),
                                                Err(e) => {
                                                    println!("  setPlatformImpl failed: {e}")
                                                }
                                            },
                                        }

                                        if let Some(p) = lib.symbol(
                                            "Java_com_roblox_client_startup_MainGameActivity_nativeAppBridgeSetInitParams",
                                        ) {








                                            match unsafe { linker::game_activity::set_init_params(
                                                p,
                                                &asset_folder(&opt.apk),
                                                width,
                                                height,
                                            ) } {
                                                Ok(()) => println!("  init params set"),
                                                Err(e) => println!("  init params failed: {e}"),
                                            }
                                        }

                                        if let Some(f) = lib.symbol(
                                            "Java_com_roblox_engine_jni_NativeInputInterface_nativeUpdateScreenOrientation",
                                        ) {
                                            match update_screen_orientation(f, width, height) {
                                                Ok(()) => println!("  screen orientation set"),
                                                Err(e) => println!(
                                                    "  nativeUpdateScreenOrientation failed: {e}"
                                                ),
                                            }
                                        } else {
                                            println!("  nativeUpdateScreenOrientation not exported");
                                        }

                                        let already = BOOTSTRAP_RAN
                                            .load(std::sync::atomic::Ordering::SeqCst)
                                            || std::env::var_os("CORDIAL_LATE_SETTINGS").is_some();
                                        if already {
                                            println!("  settings and flags already delivered by bootstrapTheApp");
                                        }
                                        if let Some(f) = lib
                                            .symbol(
                                                "Java_com_roblox_engine_jni_NativeGLInterface_nativeInitClientSettings",
                                            )
                                            .filter(|_| !already)
                                        {





                                            let settings =
                                                cordial_runtime::client_settings::load(
                                                    opt.client_settings.as_deref(),
                                                )
                                                .unwrap_or_default();
                                            println!(
                                                "  client settings: {} bytes",
                                                settings.len()
                                            );











                                            let pos = std::env::var("CORDIAL_CS_POS")
                                                .ok()
                                                .and_then(|v| v.parse::<u8>().ok())
                                                .unwrap_or(0);
                                            let (a, b, c) = match pos {
                                                1 => ("", settings.as_str(), ""),
                                                2 => ("", "", settings.as_str()),




                                                _ => (settings.as_str(), "", ""),
                                            };

                                            match unsafe { linker::game_activity::init_client_settings(
                                                f, a, b, c,
                                            ) } {
                                                Ok(code) => println!(
                                                    "  nativeInitClientSettings -> {code}"
                                                ),
                                                Err(e) => println!(
                                                    "  nativeInitClientSettings failed: {e}"
                                                ),
                                            }
                                        }

                                        if let Some(f) = lib
                                                .symbol(
                                                    "Java_com_roblox_engine_jni_NativeGLInterface_nativePostClientSettingsLoadedInitialization3",
                                                )
                                                .filter(|_| !already)
                                            {

                                                match unsafe { linker::game_activity::post_client_settings_loaded(f) } {
                                                    Ok(()) => println!(
                                                        "  postClientSettingsLoadedInitialization3 ok"
                                                    ),
                                                    Err(e) => println!(
                                                        "  postClientSettingsLoadedInitialization3 failed: {e}"
                                                    ),
                                                }
                                            }

                                        let globals_early =
                                            std::env::var_os("CORDIAL_GLOBAL_INIT_EARLY").is_some();
                                        if globals_early {
                                            call_globals(&lib, "early");
                                        }

                                        if let (Some(probe), Some(f)) = (
                                            std::env::var("CORDIAL_FLOG_PROBE").ok(),
                                            lib.symbol(
                                                "Java_com_roblox_client_flags_FlagJniInterface_nativeGetFInt",
                                            ),
                                        ) {
                                            const ABSENT: i32 = -424242;
                                            for name in probe.split(',').filter(|n| !n.is_empty()) {
                                                let full = if name.starts_with("FLog")
                                                    || name.starts_with("DFLog")
                                                    || name.starts_with("FInt")
                                                    || name.starts_with("DFInt")
                                                {
                                                    name.to_string()
                                                } else {
                                                    format!("FLog{name}")
                                                };

                                                match unsafe { linker::game_activity::get_fint(
                                                    f, &full, ABSENT,
                                                ) } {
                                                    Ok(v) if v == ABSENT => {
                                                        println!("  flog probe: {full} = <not a registered flag>")
                                                    }
                                                    Ok(v) => println!("  flog probe: {full} = {v}"),
                                                    Err(e) => {
                                                        println!("  flog probe: {full} failed: {e}")
                                                    }
                                                }
                                            }
                                        }

                                        if let Some(f) = lib
                                            .symbol(
                                                "Java_com_roblox_client_flags_FlagJniInterface_nativeInitializeNativeFlags",
                                            )
                                            .filter(|_| !already)
                                        {















                                            const FLAG_NAMES: &str = include_str!(
                                                "../native-flag-names.txt"
                                            );
                                            let settings = opt
                                                .client_settings
                                                .as_deref()
                                                .and_then(|p| std::fs::read_to_string(p).ok())
                                                .unwrap_or_else(|| FLAG_NAMES.to_string());
                                            println!(
                                                "  flag names: {}",
                                                settings.lines().filter(|l| !l.trim().is_empty()).count()
                                            );

                                            match unsafe { linker::game_activity::init_flags(f, &settings) } {
                                                Ok(()) => println!("  flags initialised"),
                                                Err(e) => println!("  flag init failed: {e}"),
                                            }
                                        }

                                        if let Some(json) = opt.flag_overrides.as_deref() {
                                            if let Some(f) = lib.symbol(
                                                "Java_com_roblox_client_startup_MainGameActivity_nativePreloadFlagOverrides",
                                            ) {

                                                match unsafe { linker::game_activity::preload_flag_overrides(
                                                    f, json,
                                                ) } {
                                                    Ok(()) => println!(
                                                        "  flag overrides preloaded ({} bytes)",
                                                        json.len()
                                                    ),
                                                    Err(e) => println!(
                                                        "  nativePreloadFlagOverrides failed: {e}"
                                                    ),
                                                }
                                            } else {
                                                println!(
                                                    "  nativePreloadFlagOverrides not exported"
                                                );
                                            }
                                        }

                                        if let Some(f) = lib.symbol(
                                            "Java_com_roblox_engine_jni_NativeGLInterface_readLocalFlags",
                                        ) {

                                            match unsafe { linker::game_activity::read_local_flags(f) } {
                                                Ok(()) => println!("  local flags read"),
                                                Err(e) => println!("  readLocalFlags failed: {e}"),
                                            }
                                        }

                                        {
                                            let v =
                                                cordial_runtime::webview::read_vocabulary(|name| {
                                                    lib.symbol(name)
                                                });
                                            cordial_runtime::webview::report(&v);
                                        }

                                        {
                                            let n = cordial_runtime::webview::find_bus_natives(
                                                |name| lib.symbol(name),
                                            );
                                            cordial_runtime::webview::report_bus_natives(&n);
                                        }

                                        if let Some(f) = lib.symbol(
                                            "Java_com_roblox_client_startup_MainGameActivity_nativeRetryInit",
                                        ) {

                                            match unsafe { linker::game_activity::call_bare(f) } {
                                                Ok(()) => println!("  retryInit ok"),
                                                Err(e) => println!("  retryInit failed: {e}"),
                                            }
                                        }

                                        {
                                            let mv = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeInputInterface_nativePassMouseMove",
                                            ).unwrap_or(std::ptr::null_mut());
                                            let bt = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeInputInterface_nativePassMouseButton",
                                            ).unwrap_or(std::ptr::null_mut());
                                            let wh = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeInputInterface_nativePassMouseWheel",
                                            ).unwrap_or(std::ptr::null_mut());
                                            let ke = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeGLInterface_nativePassKeyEvent",
                                            ).unwrap_or(std::ptr::null_mut());
                                            let tx = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeGLInterface_nativePassText",
                                            ).unwrap_or(std::ptr::null_mut());
                                            let sy = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeGLInterface_syncTextboxTextAndCursorPosition2",
                                            ).unwrap_or(std::ptr::null_mut());
                                            let uk = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeGLInterface_updateKeyboardSize",
                                            ).unwrap_or(std::ptr::null_mut());
                                            cordial_runtime::android::input::set_input_natives(
                                                mv, bt, wh, ke, tx, sy, uk,
                                            );
                                            if mv.is_null() || bt.is_null() {
                                                println!("  input: NativeInputInterface not fully exported; UI input will not work");
                                            }

                                            println!(
                                                "  input: nativePassMouseWheel {}",
                                                if wh.is_null() {
                                                    "NOT exported; the scroll wheel will do nothing"
                                                } else {
                                                    "resolved"
                                                }
                                            );

                                            {
                                                let sym = |n: &str| {
                                                    lib.symbol(n).unwrap_or(std::ptr::null_mut())
                                                };
                                                let missing = cordial_runtime::android::input::set_gamepad_natives(
                                                    sym("Java_com_roblox_engine_jni_NativeInputInterface_nativeGamepadConnectEventWithGamepadType"),
                                                    sym("Java_com_roblox_engine_jni_NativeInputInterface_nativeGamepadDisconnectEvent"),
                                                    sym("Java_com_roblox_engine_jni_NativeInputInterface_nativeGamepadButtonEvent"),
                                                    sym("Java_com_roblox_engine_jni_NativeInputInterface_nativeGamepadAxisEvent"),
                                                    sym("Java_com_roblox_engine_jni_NativeInputInterface_nativeSetGamepadSupportedKeyWithGamepadType"),
                                                    sym("Java_com_roblox_engine_jni_NativeInputInterface_nativeSetGamepadSupportedMotionWithGamepadType"),
                                                );
                                                if missing.is_empty() {
                                                    println!("  input: gamepad natives resolved (all six)");
                                                } else {
                                                    println!(
                                                        "  input: gamepad disabled; not exported: {}",
                                                        missing.join(", ")
                                                    );
                                                }
                                            }

                                            let ml = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeInputInterface_nativeGetMainWindowIsMouseLockedCenter",
                                            ).unwrap_or(std::ptr::null_mut());
                                            cordial_runtime::android::input::set_mouse_lock_native(
                                                ml,
                                            );

                                            let pi = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeInputInterface_nativePassInput",
                                            ).unwrap_or(std::ptr::null_mut());
                                            cordial_runtime::android::input::set_pass_input_native(
                                                pi,
                                            );
                                            println!(
                                                "  input: nativePassInput {}",
                                                if pi.is_null() {
                                                    "NOT exported; touch reaches AGDK only"
                                                } else {
                                                    "resolved"
                                                }
                                            );

                                            let gt = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeGLInterface_nativeGetTextBoxInfo",
                                            ).unwrap_or(std::ptr::null_mut());
                                            cordial_runtime::android::input::set_textbox_info_native(gt);
                                            println!(
                                                "  input: nativeGetTextBoxInfo {}",
                                                if gt.is_null() {
                                                    "NOT exported; a box focused with no geometry falls back to a placed bar"
                                                } else {
                                                    "resolved"
                                                }
                                            );

                                            let rp = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeGLInterface_nativeReturnPressedFromOnScreenKeyboard",
                                            ).unwrap_or(std::ptr::null_mut());
                                            cordial_runtime::android::input::set_return_pressed_native(rp);
                                            println!(
                                                "  input: nativeReturnPressedFromOnScreenKeyboard {}",
                                                if rp.is_null() {
                                                    "NOT exported; Enter on a single-line box reaches the engine as a raw key"
                                                } else {
                                                    "resolved"
                                                }
                                            );
                                            println!(
                                                "  input: nativeGetMainWindowIsMouseLockedCenter {}",
                                                if ml.is_null() {
                                                    "NOT exported; pointer capture falls back to the mouse button alone"
                                                } else {
                                                    "resolved"
                                                }
                                            );
                                        }

                                        if std::env::var_os("CORDIAL_SIGNIN_PROBE").is_some() {
                                            match lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeIsLuaLoginEnabled",
                                            ) {
                                                None => println!(
                                                    "  [sign-in] nativeIsLuaLoginEnabled not exported"
                                                ),

                                                Some(f) => match unsafe { linker::game_activity::call_static_bare_bool(
                                                    f, SETTINGS,
                                                ) } {
                                                    Ok(v) => println!(
                                                        "  [sign-in] nativeIsLuaLoginEnabled() -> {v}"
                                                    ),
                                                    Err(e) => println!(
                                                        "  [sign-in] nativeIsLuaLoginEnabled() failed: {e}"
                                                    ),
                                                },
                                            }
                                        }

                                        {
                                            const PREFIX: &str =
                                                "Java_com_roblox_universalapp_activitylifecyclecallbacks_JNIActivityLifecycleCallbacks_";
                                            let activity = "com.roblox.client.ActivityNativeMain";
                                            let mut fired = 0;
                                            for stage in [
                                                "nativeOnPreCreated",
                                                "nativeOnCreated",
                                                "nativeOnPostCreated",
                                                "nativeOnPreStarted",
                                                "nativeOnStarted",
                                                "nativeOnPostStarted",
                                                "nativeOnPreResumed",
                                                "nativeOnResumed",
                                                "nativeOnPostResumed",
                                            ] {
                                                if let Some(f) =
                                                    lib.symbol(&format!("{PREFIX}{stage}"))
                                                {
                                                    match unsafe {
                                                        linker::game_activity::activity_lifecycle(
                                                            f, activity,
                                                        )
                                                    } {
                                                        Ok(()) => fired += 1,
                                                        Err(e) => {
                                                            println!("  {stage} failed: {e}")
                                                        }
                                                    }
                                                }
                                            }
                                            println!("  activity lifecycle: {fired}/9 fired");
                                        }

                                        if !globals_early {
                                            call_globals(&lib, "late");
                                        }

                                        if let Some(ms) =
                                            std::env::var("CORDIAL_POST_BEFORE_BRIDGE")
                                                .ok()
                                                .and_then(|v| v.parse::<u64>().ok())
                                        {
                                            match lib.symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativePostClientSettingsLoadedInitialization3") {
                                                None => println!("  pre-bridge post: not exported"),

                                                Some(f) => match unsafe { linker::game_activity::post_client_settings_loaded(f) } {
                                                    Ok(()) => println!("  pre-bridge post: postClientSettingsLoadedInitialization3 ok"),
                                                    Err(e) => println!("  pre-bridge post failed: {e}"),
                                                },
                                            }
                                            if ms > 0 {
                                                println!("  pre-bridge post: holding the bridge for {ms} ms");
                                                std::thread::sleep(
                                                    std::time::Duration::from_millis(ms),
                                                );
                                            }
                                        }

                                        let apk_path = asset_folder(&opt.apk);
                                        if let Some(f) = lib.symbol(
                                            "Java_com_roblox_engine_jni_NativeGLInterface_nativeAppBridgeV2InitWithParams",
                                        ) {

                                            match unsafe { linker::game_activity::appbridge_init(
                                                f, &apk_path, width, height,
                                            ) } {
                                                Ok(()) => println!("  app bridge initialised"),
                                                Err(e) => println!("  app bridge init failed: {e}"),
                                            }
                                        }

                                        if std::env::var_os("CORDIAL_LATE_SETTINGS").is_some() {
                                            println!(
                                                "  late settings: delivering after the app bridge"
                                            );
                                            run_bootstrap();
                                        }

                                        if cordial_runtime::cookies::enabled() {
                                            match lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetMultipleCookies",
                                            ) {
                                                None => {}
                                                Some(f) => {

                                                    let n = unsafe { cordial_runtime::cookies::restore(f) };
                                                    println!(
                                                        "  [cookies] restored {n} domain(s) from {}",
                                                        cordial_runtime::cookies::where_kept()
                                                    );









                                                    if std::env::var_os("CORDIAL_COOKIE_PROBE").is_some() {
                                                        if let Some(g) = lib.symbol(
                                                            "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeGetCookiesForDomain",
                                                        ) {

                                                            unsafe {
                                                                cordial_runtime::cookies::probe(f, g, "restore");
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        if cordial_runtime::identity::enabled() {
                                            match lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeSettingsInterface_nativeSetUserId",
                                            ) {
                                                None => println!(
                                                    "  [identity] nativeSetUserId not exported; the engine will not know who is signed in"
                                                ),
                                                Some(f) => {

                                                    if unsafe { cordial_runtime::identity::push_user_id(f) } {
                                                        println!("  [identity] the engine has been told which user is signed in");
                                                    }
                                                }
                                            }
                                        }

                                        if let Some(url) = &opt.join_url {
                                            let outcome =
                                                cordial_runtime::deeplink::deliver(lib, url);
                                            println!("[deeplink] outcome: {outcome:?}");
                                        }

                                        if let Ok(ms) = std::env::var("CORDIAL_BRIDGE_DELAY_MS") {
                                            if let Ok(ms) = ms.parse::<u64>() {
                                                println!("  holding the bridge back {ms}ms before StartLuaAppDM");
                                                std::thread::sleep(
                                                    std::time::Duration::from_millis(ms),
                                                );
                                            }
                                        }
                                        if std::env::var_os("CORDIAL_SKIP_LUA_DM").is_none() {
                                            if let Some(f) = lib.symbol(
                                            "Java_com_roblox_engine_jni_NativeGLInterface_nativeAppBridgeStartLuaAppDM",
                                        ) {

                                            match unsafe { linker::game_activity::appbridge_call_bare(f) } {
                                                Ok(()) => println!("  Lua app DataModel started"),
                                                Err(e) => println!("  StartLuaAppDM failed: {e}"),
                                            }
















                                            let addr = f as usize;
                                            println!("  startup recovery armed");
                                            let _ = cordial_runtime::android::looper::STARTUP_RECOVERY
                                                .set(Box::new(move || {

                                                    unsafe { linker::game_activity::appbridge_call_bare(
                                                        addr as *mut std::ffi::c_void,
                                                    ) }
                                                }));
                                        }
                                        }

                                        if let Some(f) = lib.symbol(
                                            "Java_com_roblox_engine_jni_NativeGLInterface_setTaskSchedulerBackgroundMode",
                                        ) {

                                            match unsafe { linker::game_activity::call_static_bool_string(
                                                f,
                                                "com/roblox/engine/jni/NativeGLInterface",
                                                false,
                                                "ASMA.start",
                                            ) } {
                                                Ok(()) => println!("  task scheduler foregrounded"),
                                                Err(e) => {
                                                    println!("  setTaskSchedulerBackgroundMode failed: {e}")
                                                }
                                            }
                                        }

                                        if let Some(f) = lib.symbol(
                                            "Java_com_roblox_engine_jni_NativeGLInterface_nativeAppBridgeV2StartAppWithParams",
                                        ) {

                                            match unsafe { linker::game_activity::appbridge_start_app(
                                                f, &apk_path, width, height,
                                            ) } {
                                                Ok(()) => println!("  app started with surface"),
                                                Err(e) => println!("  StartApp failed: {e}"),
                                            }
                                        }

                                        if opt.app_bridge
                                            && std::env::var_os("CORDIAL_NO_MAQUETTES_INIT")
                                                .is_none()
                                        {
                                            if let Some(f) = lib.symbol(
                                                "Java_com_roblox_engine_jni_NativeGLInterface_initMaquettesSDK",
                                            ) {
                                                let addr = f as usize;
                                                let spawned = std::thread::Builder::new()
                                                    .name("maquettes-sdk".into())
                                                    .spawn(move || {
                                                        match unsafe { linker::game_activity::call_static_activity(
                                                            addr as *mut std::ffi::c_void,
                                                            "com/roblox/engine/jni/NativeGLInterface",
                                                        ) } {
                                                            Ok(()) => println!("  initMaquettesSDK returned"),
                                                            Err(e) => println!("  initMaquettesSDK failed: {e}"),
                                                        }
                                                    });
                                                if let Err(e) = spawned {
                                                    println!("  initMaquettesSDK: no thread: {e}");
                                                }
                                            }
                                        }

                                        if std::env::var_os("CORDIAL_SKIP_UPDATE_SURFACE").is_none()
                                        {
                                            for (native, game) in [
                                                ("Java_com_roblox_engine_jni_NativeGLInterface_nativeAppBridgeV2UpdateSurfaceAppWithPlatformParams", false),
                                                ("Java_com_roblox_engine_jni_NativeGLInterface_nativeAppBridgeV2UpdateSurfaceGameWithPlatformParams", true),
                                            ] {
                                                let which = if game { "game" } else { "app" };
                                                match lib.symbol(native) {

                                                    Some(f) => match unsafe { linker::game_activity::appbridge_update_surface(
                                                        f, &apk_path, width, height, game,
                                                    ) } {
                                                        Ok(()) => println!("  surface+platform params delivered ({which})"),
                                                        Err(e) => println!("  UpdateSurface {which} failed: {e}"),
                                                    },



                                                    None => {
                                                        println!("  UpdateSurface {which}: the engine does not export it");
                                                        cordial_runtime::unimplemented::placeholder(
                                                            &format!("nativeAppBridgeV2UpdateSurface{which}WithPlatformParams"),
                                                            "not exported by this build; not called",
                                                        );
                                                    }
                                                }
                                            }
                                        }

                                        cordial_runtime::android::surface_params::register(
                                            lib.symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativeAppBridgeV2UpdateSurfaceAppWithPlatformParams")
                                                .unwrap_or(std::ptr::null_mut()),
                                            lib.symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativeAppBridgeV2UpdateSurfaceGameWithPlatformParams")
                                                .unwrap_or(std::ptr::null_mut()),
                                            &apk_path,
                                            width,
                                            height,
                                        );

                                        report_disk(&data_root, DiskMoment::BeforeLaunch);

                                        let started = if opt.app_bridge {
                                            println!("  app bridge: no AGDK lifecycle; surface delivered through the bridge only");
                                            Ok(())
                                        } else {
                                            linker::game_activity::start(
                                                handle, width, height, format,
                                            )
                                        };
                                        match started {
                                            Ok(()) => {
                                                println!("  surface handed to the engine");

                                                let late_post =
                                                    std::env::var("CORDIAL_LATE_POST_MS")
                                                        .ok()
                                                        .map_or(Some(250), |v| {
                                                            if v == "off" {
                                                                None
                                                            } else {
                                                                v.parse::<u64>().ok()
                                                            }
                                                        });

                                                let post_gate =
                                                    match std::env::var("CORDIAL_POST_GATE") {
                                                        Ok(v) => switch_on(Some(&v)),
                                                        Err(_) => {
                                                            cordial_runtime::post_gate::DEFAULT_ON
                                                        }
                                                    };

                                                let own_thread = post_async() || post_gate;
                                                if let (true, Some(ms)) = (own_thread, late_post) {
                                                    let post_f = lib
                                                        .symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativePostClientSettingsLoadedInitialization3")
                                                        .map(|p| p as usize);
                                                    let retry_f = lib
                                                        .symbol("Java_com_roblox_client_startup_MainGameActivity_nativeRetryInit")
                                                        .map(|p| p as usize);
                                                    let extra =
                                                        std::env::var("CORDIAL_POST_AFTER_HOME_MS")
                                                            .ok()
                                                            .and_then(|v| v.parse::<u64>().ok());
                                                    let retry_on =
                                                        std::env::var("CORDIAL_LATE_RETRY")
                                                            .map_or(true, |v| v != "off");
                                                    println!(
                                                        "  late post: on its own thread, after {ms} ms{}{}",
                                                        extra.map_or(String::new(), |e| format!(" and Home + {e} ms")),
                                                        if post_gate { ", then the engine's first render step" } else { "" }
                                                    );
                                                    let logs_dir =
                                                        cordial_runtime::data::engine_data()
                                                            .join("files/appData/logs");
                                                    let _ = std::thread::Builder::new().name("cordial-late-post".into()).spawn(move || {
                                                        std::thread::sleep(std::time::Duration::from_millis(ms));
                                                        if let Some(extra) = extra {
                                                            if linker::game_activity::flags_failed() == 0 {
                                                                println!("  post not held: the engine loaded its flags itself");
                                                            } else {
                                                                let t0 = std::time::Instant::now();
                                                                while linker::game_activity::home_ready() == 0
                                                                    && t0.elapsed() < std::time::Duration::from_secs(3)
                                                                {
                                                                    std::thread::sleep(std::time::Duration::from_micros(500));
                                                                }
                                                                let seen = linker::game_activity::home_ready() != 0;
                                                                println!(
                                                                    "  post held for Home: {} after {} ms, then {extra} ms",
                                                                    if seen { "announced" } else { "NOT announced" },
                                                                    t0.elapsed().as_millis()
                                                                );
                                                                std::thread::sleep(std::time::Duration::from_millis(extra));
                                                            }
                                                        }



                                                        if post_gate {
                                                            if linker::game_activity::flags_failed() == 0 {
                                                                println!("  post gate: not needed, the engine loaded its flags itself");
                                                            } else {
                                                                cordial_runtime::post_gate::hold(&logs_dir);
                                                            }
                                                        }
                                                        match post_f {
                                                            None => println!("  late post: not exported"),

                                                            Some(f) => match unsafe { linker::game_activity::post_client_settings_loaded(f as *mut std::ffi::c_void) } {
                                                                Ok(()) => println!("  late post: postClientSettingsLoadedInitialization3 ok (after {ms} ms, own thread)"),
                                                                Err(e) => println!("  late post failed: {e}"),
                                                            },
                                                        }
                                                        if retry_on {
                                                            match retry_f {
                                                                None => println!("  late retry: not exported"),

                                                                Some(f) => match unsafe { linker::game_activity::appbridge_call_bare(f as *mut std::ffi::c_void) } {
                                                                    Ok(()) => println!("  late retry: nativeRetryInit ok"),
                                                                    Err(e) => println!("  late retry failed: {e}"),
                                                                },
                                                            }
                                                        }
                                                    });
                                                }
                                                if let Some(ms) = late_post.filter(|_| !own_thread)
                                                {
                                                    std::thread::sleep(
                                                        std::time::Duration::from_millis(ms),
                                                    );

                                                    if let Some(extra) =
                                                        std::env::var("CORDIAL_POST_AFTER_HOME_MS")
                                                            .ok()
                                                            .and_then(|v| v.parse::<u64>().ok())
                                                    {
                                                        if linker::game_activity::flags_failed()
                                                            == 0
                                                        {
                                                            println!("  post not held: the engine loaded its flags itself");
                                                        } else {
                                                            let t0 = std::time::Instant::now();
                                                            while linker::game_activity::home_ready(
                                                            ) == 0
                                                                && t0.elapsed()
                                                                    < std::time::Duration::from_secs(
                                                                        3,
                                                                    )
                                                            {
                                                                std::thread::sleep(std::time::Duration::from_millis(2));
                                                            }
                                                            let seen =
                                                                linker::game_activity::home_ready()
                                                                    != 0;
                                                            println!(
                                                            "  post held for Home: {} after {} ms, then {extra} ms",
                                                            if seen { "announced" } else { "NOT announced" },
                                                            t0.elapsed().as_millis()
                                                        );
                                                            std::thread::sleep(
                                                                std::time::Duration::from_millis(
                                                                    extra,
                                                                ),
                                                            );
                                                        }
                                                    }

                                                    if std::env::var_os("CORDIAL_LATE_SETTINGS_TOO")
                                                        .is_some()
                                                    {
                                                        if let Some(sf) = lib.symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativeInitClientSettings") {
                                                            let doc = cordial_runtime::client_settings::load(
                                                                opt.client_settings.as_deref(),
                                                            )
                                                            .unwrap_or_default();

                                                            match unsafe { linker::game_activity::init_client_settings(sf, &doc, "", "") } {
                                                                Ok(code) => println!("  late settings ({} bytes) -> {code}", doc.len()),
                                                                Err(e) => println!("  late settings failed: {e}"),
                                                            }
                                                        }
                                                    }
                                                    match lib.symbol("Java_com_roblox_engine_jni_NativeGLInterface_nativePostClientSettingsLoadedInitialization3") {
                                                        None => println!("  late post: not exported"),

                                                        Some(f) => match unsafe { linker::game_activity::post_client_settings_loaded(f) } {
                                                            Ok(()) => println!("  late post: postClientSettingsLoadedInitialization3 ok (after {ms} ms)"),
                                                            Err(e) => println!("  late post failed: {e}"),
                                                        },
                                                    }

                                                    if std::env::var("CORDIAL_LATE_RETRY")
                                                        .map_or(true, |v| v != "off")
                                                    {
                                                        match lib.symbol("Java_com_roblox_client_startup_MainGameActivity_nativeRetryInit") {
                                                            None => println!("  late retry: not exported"),

                                                            Some(f) => match unsafe { linker::game_activity::appbridge_call_bare(f) } {
                                                                Ok(()) => println!("  late retry: nativeRetryInit ok"),
                                                                Err(e) => println!("  late retry failed: {e}"),
                                                            },
                                                        }
                                                    }
                                                }

                                                if !opt.app_bridge {
                                                    match linker::game_activity::set_input_connection(handle) {
                                                    Ok(Some(())) => println!("  InputConnection registered with the engine"),
                                                    Ok(None) => println!("  setInputConnectionNative not registered yet; IME state will not reach Cordial"),
                                                    Err(e) => println!("  setInputConnectionNative failed: {e}"),
                                                }
                                                }
                                                let secs = opt.run_seconds;
                                                if secs == 0 {
                                                    println!(
                                                        "  pumping the looper until the window is closed (no --run timer)"
                                                    );
                                                } else {
                                                    println!("  pumping the looper for {secs}s");
                                                }

                                                let n = cordial_runtime::plugin_host::start_all();
                                                if n > 0 {
                                                    println!("  {n} plugin(s) running");
                                                }

                                                cordial_runtime::plugin_host::start_reconciler();

                                                cordial_runtime::plugin_host::publish_core(
                                                    cordial_plugins::core_events::CLIENT_LAUNCH,
                                                    serde_json::json!({}),
                                                );

                                                if engine_ver.is_empty() {
                                                    println!(
                                                        "  plugins: engine version not readable, so cordial/engine.version is not published"
                                                    );
                                                } else {
                                                    cordial_runtime::plugin_host::publish_core(
                                                        cordial_plugins::core_events::ENGINE_VERSION,
                                                        serde_json::json!({ "version": engine_ver }),
                                                    );
                                                }

                                                cordial_runtime::webview::arm(|name| {
                                                    lib.symbol(name)
                                                });

                                                cordial_runtime::deeplink::arm_live(lib);

                                                cordial_runtime::linking::arm(|name| {
                                                    lib.symbol(name)
                                                });

                                                cordial_runtime::permissions::arm(|name| {
                                                    lib.symbol(name)
                                                });

                                                if opt.app_bridge {
                                                    cordial_runtime::game_launch::arm(
                                                        |name| lib.symbol(name),
                                                        &apk_path,
                                                        width,
                                                        height,
                                                    );
                                                }
                                                install_webview_presenter();

                                                cordial_runtime::webview::install_app_bridge_sink();

                                                if let Ok(url) =
                                                    std::env::var("CORDIAL_WEBVIEW_TEST")
                                                {
                                                    println!(
                                                        "  webview: CORDIAL_WEBVIEW_TEST set; synthesising an \
                                                         openWindow request for {url}"
                                                    );
                                                    cordial_runtime::webview::dev_trigger_open_window(url);
                                                }

                                                if let Ok(kind) =
                                                    std::env::var("CORDIAL_WEBVIEW_TEST_CAPTCHA")
                                                {
                                                    println!("  webview: CORDIAL_WEBVIEW_TEST_CAPTCHA set; sending OPEN_CAPTCHA_VIEW");
                                                    cordial_runtime::webview::dev_trigger_captcha(
                                                        &kind,
                                                    );
                                                }

                                                cordial_runtime::android::looper::pump(
                                                    std::time::Duration::from_secs(secs),
                                                    (!opt.app_bridge).then_some(handle),
                                                );

                                                report_disk(&data_root, DiskMoment::AfterExit);
                                                if std::env::var_os("CORDIAL_COUNT_GL").is_some() {
                                                    println!("\n  threads:");
                                                    if let Ok(dir) =
                                                        std::fs::read_dir("/proc/self/task")
                                                    {
                                                        for e in dir.flatten() {
                                                            let p = e.path();
                                                            let name = std::fs::read_to_string(
                                                                p.join("comm"),
                                                            )
                                                            .unwrap_or_default()
                                                            .trim()
                                                            .to_string();
                                                            let wchan = std::fs::read_to_string(
                                                                p.join("wchan"),
                                                            )
                                                            .unwrap_or_default()
                                                            .trim()
                                                            .to_string();
                                                            let state = std::fs::read_to_string(
                                                                p.join("stat"),
                                                            )
                                                            .ok()
                                                            .and_then(|s| {
                                                                s.rsplit(')')
                                                                    .next()
                                                                    .and_then(|r| {
                                                                        r.split_whitespace().next()
                                                                    })
                                                                    .map(str::to_string)
                                                            })
                                                            .unwrap_or_default();
                                                            println!("    {name:<18} state={state:<2} wchan={wchan}");
                                                        }
                                                    }
                                                    println!(
                                                        "  looper polls: {}",
                                                        cordial_runtime::android::looper::POLLS
                                                            .load(
                                                            std::sync::atomic::Ordering::Relaxed
                                                        )
                                                    );
                                                    println!("\n  graphics calls Roblox made:");
                                                    for (name, n) in
                                                        cordial_runtime::android::glcount::report()
                                                    {
                                                        println!("    {name:<24} {n}");
                                                    }

                                                    let trace =
                                                        cordial_runtime::android::asset::trace_path(
                                                        );
                                                    match cordial_runtime::android::asset::write_trace(&trace) {
                                                        Ok(n) => println!(
                                                            "\n  {n} distinct assets requested -> {}",
                                                            trace.display()
                                                        ),
                                                        Err(e) => println!(
                                                            "  asset trace not written ({}): {e}",
                                                            trace.display()
                                                        ),
                                                    }
                                                    for line in
                                                        cordial_runtime::android::asset::shadow_report()
                                                    {
                                                        println!("    overlay: {line}");
                                                    }
                                                }
                                            }
                                            Err(e) => println!("  lifecycle failed: {e}"),
                                        }
                                    }
                                }
                            }
                            Err(e) => println!("  failed: {e}"),
                        }
                    }
                }
            }

            if let Some(path) = &opt.dump_classes {
                match linker::jni::dump_classes(path) {
                    Ok(()) => println!("  Java classes Roblox reached for -> {path}"),
                    Err(e) => eprintln!("  class dump failed: {e}"),
                }
            }
        }
    }

    cordial_runtime::storage::report(&cordial_runtime::data::engine_data().join("files"));

    stubs::report();

    cordial_runtime::unimplemented::report();

    cordial_runtime::plugin_host::publish_core(
        cordial_plugins::core_events::CLIENT_SHUTDOWN,
        serde_json::Value::Null,
    );

    for id in cordial_runtime::plugin_host::flush_core_events(std::time::Duration::from_millis(500))
    {
        println!("  plugin {id}: still had queued core events when the 500 ms shutdown budget ran out; exiting without it");
    }

    for u in cordial_runtime::plugin_host::undelivered_core_events() {
        let why = if u.plugin_gone {
            "it had stopped reading"
        } else {
            "its queue was full"
        };
        println!(
            "  plugin {}: {} core event(s) never delivered, {why}",
            u.id, u.events
        );
    }

    cordial_runtime::gamemode::unregister();

    cordial_runtime::recording::finish_at_exit();

    let status = if WINDOW_FAILED.load(std::sync::atomic::Ordering::Relaxed) {
        5
    } else {
        0
    };
    unsafe { libc_exit(status) }
}

static WINDOW_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" {
    #[link_name = "_exit"]
    fn libc_exit(status: std::ffi::c_int) -> !;
}

mod local_storage_secrets {
    use std::collections::HashMap;
    use std::ffi::CStr;
    use std::io::Write as _;
    use std::os::raw::{c_char, c_int, c_longlong};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::path::PathBuf;
    use std::time::Duration;

    use cordial_runtime::secrets::{self, Store};
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    const SERVICE: &str = "org.freedesktop.secrets";
    const SERVICE_PATH: &str = "/org/freedesktop/secrets";
    const IFACE_SERVICE: &str = "org.freedesktop.Secret.Service";
    const IFACE_ITEM: &str = "org.freedesktop.Secret.Item";

    const SCHEMA: &str = "org.cordial.LocalStorageSecureValue";
    const CONTENT_TYPE: &str = "text/plain; charset=utf8";
    const CALL_TIMEOUT: Duration = Duration::from_secs(3);
    const FILE_NAME: &str = "local-storage-secrets.json";

    fn data_dir() -> PathBuf {
        cordial_runtime::data::root()
    }

    fn attrs(user_id: i64, key: Option<&str>) -> HashMap<String, String> {
        let mut m = HashMap::from([
            ("xdg:schema".to_string(), SCHEMA.to_string()),
            ("application".to_string(), "cordial".to_string()),
            ("data_dir".to_string(), data_dir().display().to_string()),
            ("user".to_string(), user_id.to_string()),
        ]);
        if let Some(k) = key {
            m.insert("key".to_string(), k.to_string());
        }
        m
    }

    fn with_timeout<T: Send + 'static>(
        f: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Result<T, String>>(1);
        if std::thread::Builder::new()
            .name("cordial-ls-secret".to_string())
            .spawn(move || {
                let _ = tx.send(f());
            })
            .is_err()
        {
            return Err("could not start a worker thread".to_string());
        }
        rx.recv_timeout(CALL_TIMEOUT).unwrap_or_else(|_| {
            Err(format!(
                "the secret service did not answer within {} seconds",
                CALL_TIMEOUT.as_secs()
            ))
        })
    }

    fn session() -> Result<(Connection, Proxy<'static>, OwnedObjectPath, OwnedObjectPath), String> {
        let conn = Connection::session().map_err(|_| "there is no session bus".to_string())?;
        let service = Proxy::new_owned(conn.clone(), SERVICE, SERVICE_PATH, IFACE_SERVICE)
            .map_err(|e| format!("the secret service could not be addressed ({e})"))?;
        let (_output, open_session): (OwnedValue, OwnedObjectPath) = service
            .call("OpenSession", &("plain", Value::from("")))
            .map_err(|_| "there is no secret service on the session bus".to_string())?;
        let collection: OwnedObjectPath = service
            .call("ReadAlias", &("default",))
            .map_err(|e| format!("the secret service has no default collection ({e})"))?;
        if collection.as_str() == "/" {
            return Err("the secret service has no default collection".to_string());
        }
        Ok((conn, service, open_session, collection))
    }

    fn proxy(
        conn: &Connection,
        path: &OwnedObjectPath,
        iface: &'static str,
    ) -> Result<Proxy<'static>, String> {
        Proxy::new_owned(conn.clone(), SERVICE, path.clone().into_inner(), iface)
            .map_err(|e| format!("{path} could not be addressed ({e})"))
    }

    fn keyring_read(request_attrs: HashMap<String, String>) -> Result<Option<String>, String> {
        with_timeout(move || {
            let (conn, service, item_session, _collection) = session()?;
            let (unlocked, _locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = service
                .call("SearchItems", &(request_attrs,))
                .map_err(|e| format!("the keyring could not be searched ({e})"))?;
            let Some(item) = unlocked.into_iter().next() else {
                return Ok(None);
            };
            let (_session, _parameters, value, _content): (
                OwnedObjectPath,
                Vec<u8>,
                Vec<u8>,
                String,
            ) = proxy(&conn, &item, IFACE_ITEM)?
                .call("GetSecret", &(&item_session,))
                .map_err(|e| format!("the stored value could not be read ({e})"))?;
            String::from_utf8(value)
                .map(Some)
                .map_err(|_| "the stored value is not text".to_string())
        })
    }

    fn keyring_write(
        request_attrs: HashMap<String, String>,
        label: String,
        body: String,
    ) -> Result<(), String> {
        with_timeout(move || {
            let (conn, _service, item_session, collection) = session()?;
            let mut properties: HashMap<&str, Value<'_>> = HashMap::new();
            properties.insert(
                "org.freedesktop.Secret.Item.Label",
                Value::from(label.as_str()),
            );
            properties.insert(
                "org.freedesktop.Secret.Item.Attributes",
                Value::from(request_attrs),
            );
            let secret = (
                item_session,
                Vec::<u8>::new(),
                body.into_bytes(),
                CONTENT_TYPE,
            );
            let (_item, prompt): (OwnedObjectPath, OwnedObjectPath) =
                proxy(&conn, &collection, "org.freedesktop.Secret.Collection")?
                    .call("CreateItem", &(properties, secret, true))
                    .map_err(|e| format!("the value could not be stored ({e})"))?;
            if prompt.as_str() != "/" {
                return Err("storing the value would have needed a prompt".to_string());
            }
            Ok(())
        })
    }

    fn keyring_remove(request_attrs: HashMap<String, String>) -> Result<(), String> {
        with_timeout(move || {
            let (conn, service, _item_session, _collection) = session()?;
            let (unlocked, _locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = service
                .call("SearchItems", &(request_attrs,))
                .map_err(|e| format!("the keyring could not be searched ({e})"))?;
            for item in unlocked {
                let _prompt: OwnedObjectPath = proxy(&conn, &item, IFACE_ITEM)?
                    .call("Delete", &())
                    .map_err(|e| format!("a stored value could not be removed ({e})"))?;
            }
            Ok(())
        })
    }

    type FileMap = HashMap<String, HashMap<String, String>>;

    fn file_path() -> PathBuf {
        data_dir().join(FILE_NAME)
    }

    fn file_load() -> FileMap {
        std::fs::read_to_string(file_path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn file_save(map: &FileMap) -> std::io::Result<()> {
        let final_path = file_path();
        let tmp = data_dir().join(format!("{FILE_NAME}.new"));
        let body = serde_json::to_string(map).map_err(std::io::Error::other)?;

        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        f.write_all(body.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, &final_path)
    }

    fn get(user_id: i64, key: &str) -> Option<String> {
        match secrets::active() {
            Store::None => None,
            Store::File => file_load()
                .get(&user_id.to_string())
                .and_then(|m| m.get(key))
                .cloned(),
            Store::Keyring => match keyring_read(attrs(user_id, Some(key))) {
                Ok(v) => v,
                Err(why) => {
                    println!("  [local-storage] {key}: not read back ({why})");
                    None
                }
            },
        }
    }

    fn set(user_id: i64, key: &str, value: &str) -> bool {
        match secrets::active() {
            Store::None => true,
            Store::File => {
                let mut map = file_load();
                map.entry(user_id.to_string())
                    .or_default()
                    .insert(key.to_string(), value.to_string());
                match file_save(&map) {
                    Ok(()) => true,
                    Err(e) => {
                        println!("  [local-storage] {key}: not saved ({e})");
                        false
                    }
                }
            }
            Store::Keyring => {
                let label = format!(
                    "Cordial: Roblox local storage ({key}) in {:?}",
                    data_dir().display()
                );
                match keyring_write(attrs(user_id, Some(key)), label, value.to_string()) {
                    Ok(()) => true,
                    Err(why) => {
                        println!("  [local-storage] {key}: not saved ({why})");
                        false
                    }
                }
            }
        }
    }

    fn delete(user_id: i64, key: &str) -> bool {
        match secrets::active() {
            Store::None => true,
            Store::File => {
                let mut map = file_load();
                if let Some(m) = map.get_mut(&user_id.to_string()) {
                    m.remove(key);
                }
                match file_save(&map) {
                    Ok(()) => true,
                    Err(e) => {
                        println!("  [local-storage] {key}: not removed ({e})");
                        false
                    }
                }
            }
            Store::Keyring => match keyring_remove(attrs(user_id, Some(key))) {
                Ok(()) => true,
                Err(why) => {
                    println!("  [local-storage] {key}: not removed ({why})");
                    false
                }
            },
        }
    }

    fn delete_user(user_id: i64) -> bool {
        match secrets::active() {
            Store::None => true,
            Store::File => {
                let mut map = file_load();
                map.remove(&user_id.to_string());
                match file_save(&map) {
                    Ok(()) => true,
                    Err(e) => {
                        println!("  [local-storage] account values: not removed ({e})");
                        false
                    }
                }
            }

            Store::Keyring => match keyring_remove(attrs(user_id, None)) {
                Ok(()) => true,
                Err(why) => {
                    println!("  [local-storage] account values: not removed ({why})");
                    false
                }
            },
        }
    }

    unsafe fn borrow_str<'a>(p: *const c_char) -> Option<&'a str> {
        if p.is_null() {
            return None;
        }

        unsafe { CStr::from_ptr(p) }.to_str().ok()
    }

    #[no_mangle]
    pub extern "C" fn cordial_local_storage_get(
        user_id: c_longlong,
        key: *const c_char,
        out: *mut c_char,
        out_cap: usize,
        found: *mut c_int,
        out_len: *mut usize,
    ) -> c_int {
        let Some(key) = (unsafe { borrow_str(key) }) else {
            return -1;
        };
        if out.is_null() || found.is_null() || out_len.is_null() {
            return -1;
        }
        let value = get(user_id as i64, key);

        unsafe {
            match value {
                None => {
                    *found = 0;
                    *out_len = 0;
                }
                Some(v) => {
                    let bytes = v.as_bytes();

                    if bytes.len() >= out_cap {
                        println!(
                            "  [local-storage] {key}: {} bytes does not fit the platform \
                             buffer; treated as absent rather than truncated",
                            bytes.len()
                        );
                        *found = 0;
                        *out_len = bytes.len();
                    } else {
                        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out as *mut u8, bytes.len());
                        *out.add(bytes.len()) = 0;
                        *found = 1;
                        *out_len = bytes.len();
                    }
                }
            }
        }
        0
    }

    #[no_mangle]
    pub extern "C" fn cordial_local_storage_set(
        user_id: c_longlong,
        key: *const c_char,
        value: *const c_char,
        value_len: usize,
    ) -> c_int {
        let Some(key) = (unsafe { borrow_str(key) }) else {
            return -1;
        };
        if value.is_null() {
            return -1;
        }

        let bytes = unsafe { std::slice::from_raw_parts(value as *const u8, value_len) };
        let Ok(value) = std::str::from_utf8(bytes) else {
            println!("  [local-storage] {key}: value is not UTF-8; refused rather than stored");
            return -1;
        };
        if set(user_id as i64, key, value) {
            0
        } else {
            -1
        }
    }

    #[no_mangle]
    pub extern "C" fn cordial_local_storage_delete(
        user_id: c_longlong,
        key: *const c_char,
    ) -> c_int {
        let Some(key) = (unsafe { borrow_str(key) }) else {
            return -1;
        };
        if delete(user_id as i64, key) {
            0
        } else {
            -1
        }
    }

    #[no_mangle]
    pub extern "C" fn cordial_local_storage_delete_user(user_id: c_longlong) -> c_int {
        if delete_user(user_id as i64) {
            0
        } else {
            -1
        }
    }
}

#[cfg(test)]
mod disk_tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_healthy_disk_is_silent() {
        let p = Path::new("/tmp");
        assert!(disk_warning(50 * 1024 * 1024 * 1024, DiskMoment::BeforeLaunch, p).is_none());
        assert!(disk_warning(50 * 1024 * 1024 * 1024, DiskMoment::AfterExit, p).is_none());
    }

    #[test]
    fn low_warns_only_before_a_launch() {
        let p = Path::new("/tmp");
        let low = 1024 * 1024 * 1024;
        assert!(disk_warning(low, DiskMoment::BeforeLaunch, p).is_some());
        assert!(disk_warning(low, DiskMoment::AfterExit, p).is_none());
    }

    #[test]
    fn a_nearly_full_disk_is_named_at_both_moments() {
        let p = Path::new("/home/someone/.local/share/cordial/runtime/files");
        let critical = 100 * 1024 * 1024;

        let before = disk_warning(critical, DiskMoment::BeforeLaunch, p).expect("a warning");
        assert!(before.contains("100 MB free"), "{before}");
        assert!(before.contains("asset cache"), "{before}");

        let after = disk_warning(critical, DiskMoment::AfterExit, p).expect("a warning");
        assert!(after.contains("the client stopped"), "{after}");
        assert!(after.contains("does not report a full disk"), "{after}");

        assert!(after.contains("cordial/runtime/files"), "{after}");
    }
}

#[cfg(all(feature = "vr", target_arch = "x86_64"))]
fn guest_arm64_link(opt: &Options) -> Result<linker::Library, ExitCode> {
    use cordial_runtime::guest_link::{self, Answer};
    use std::collections::BTreeSet;

    let path = std::path::Path::new(&opt.lib_dir).join(&opt.library);
    let read = (|| -> std::io::Result<_> {
        Ok((
            cordial_runtime::elf::undefined_symbols(&path)?,
            cordial_runtime::elf::undefined_data_symbols(&path)?,
            cordial_runtime::elf::needed_libraries(&path)?,
        ))
    })();
    let (imports, data, needed) = match read {
        Ok(r) => r,
        Err(e) => {
            eprintln!("guest: cannot read {}: {e}", path.display());
            return Err(ExitCode::FAILURE);
        }
    };
    println!(
        "guest arm64: {} imports by {} ({} data), DT_NEEDED {}",
        imports.len(),
        opt.library,
        data.len(),
        needed.join(" ")
    );

    let native = symtab::build(opt.host_libc, &imports);

    let monitor = match std::env::var("CORDIAL_GUEST_MONITOR").as_deref() {
        Ok("global") => cordial_guest::MonitorMode::Global,
        _ => cordial_guest::MonitorMode::Ignore,
    };

    let code_cache = std::env::var("CORDIAL_GUEST_CODE_CACHE_MIB")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .map_or(cordial_guest::Options::default().code_cache, |m| m << 20);

    let unsafe_fp = std::env::var("CORDIAL_GUEST_UNSAFE_FP")
        .unwrap_or_default()
        .split(',')
        .map(|f| match f {
            "nan" => cordial_guest::UNSAFE_FP_INACCURATE_NAN,
            "recip" => cordial_guest::UNSAFE_FP_REDUCED_ERROR,
            "fma" => cordial_guest::UNSAFE_FP_UNFUSE_FMA,
            _ => 0,
        })
        .fold(0, |a, b| a | b);
    if unsafe_fp != 0 {
        println!("guest unsafe FP optimisations: {unsafe_fp:#x}");
    }
    let rt = cordial_guest::Runtime::new(cordial_guest::Options {
        stack_guard: cordial_runtime::bionic::stack_chk_guard(),
        code_cache,
        unsafe_fp,
        monitor,
        profile: std::env::var_os("CORDIAL_GUEST_PROFILE").is_some(),
        ..cordial_guest::Options::default()
    });

    rt.set_syscall_handler(cordial_runtime::guest_sys::raw_syscall());
    println!("guest monitor: {monitor:?}");
    let omit: BTreeSet<String> = std::env::var("CORDIAL_GUEST_OMIT")
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let table = guest_link::build(&rt, &native, &imports, &data, &needed, &omit);

    let (page, page_end) = rt.stub_page();
    println!("guest stub page: {page:#x}..{page_end:#x}");
    println!("guest symbol table, by answer:");
    for a in [
        Answer::Cordial,
        Answer::Host,
        Answer::Thunk,
        Answer::OpenXr,
        Answer::Stop,
        Answer::Data,
        Answer::WeakNull,
        Answer::Unanswered,
    ] {
        println!("  {:<12} {}", a.label(), table.count(a));
    }
    println!("guest virtual libraries:");
    for (lib, syms) in &table.libraries {
        let rows: Vec<_> = table.rows.iter().filter(|r| &r.library == lib).collect();
        let stops = rows.iter().filter(|r| r.answer == Answer::Stop).count();
        println!(
            "  {lib:<26} {:>4} symbols, {stops} stop when called",
            syms.len()
        );
    }
    for r in &table.rows {
        let loud = matches!(
            r.answer,
            Answer::Unanswered | Answer::WeakNull | Answer::Data
        );
        if opt.verbose || loud {
            let addr = table
                .libraries
                .get(&r.library)
                .and_then(|syms| syms.iter().find(|(n, _)| n == &r.symbol))
                .map_or(String::from("-"), |(_, a)| format!("{:p}", *a));
            println!(
                "  {:<44} {:<12} {:<24} {:<16} {}",
                r.symbol,
                r.answer.label(),
                r.library,
                addr,
                r.note
            );
        }
    }

    println!("\ninitialising bionic linker for arm64 guests...");
    linker::init();
    if let Err(e) = linker::set_guest_machine(linker::EM_AARCH64) {
        eprintln!("guest: {e}");
        return Err(ExitCode::FAILURE);
    }
    for (name, syms) in &table.libraries {
        if let Err(e) = linker::register_guest(name, linker::EM_AARCH64, syms) {
            eprintln!("failed to register guest {name}: {e}");
            return Err(ExitCode::FAILURE);
        }
    }
    println!(
        "registered {} guest virtual libraries",
        table.libraries.len()
    );
    if let Err(e) = linker::set_library_path(&opt.lib_dir) {
        eprintln!("bad --lib-dir: {e}");
        return Err(ExitCode::FAILURE);
    }

    println!("\nlinking {} ...", opt.library);
    let start = Instant::now();
    let lib = match linker::dlopen(&opt.library, linker::RTLD_NOW) {
        Ok(lib) => lib,
        Err(e) => {
            eprintln!("\nGUEST LINK FAILED after {:.0?}: {e}", start.elapsed());
            return Err(ExitCode::FAILURE);
        }
    };
    println!("\nLINKED in {:.0?}", start.elapsed());
    let (code_base, code_size) = lib.code_region();
    println!("  base       {:#x}", lib.base());
    println!("  code       {code_base:#x} + {code_size} bytes, mapped without PROT_EXEC");
    let Some(ctors) = linker::guest_ctors(lib) else {
        eprintln!("guest: the loader cannot say what the constructors are (patches/0006 absent)");
        return Err(ExitCode::FAILURE);
    };
    println!(
        "  machine    {} ; DT_INIT {}, DT_INIT_ARRAY {} entries at {:p}",
        ctors.machine,
        if ctors.init_func.is_null() {
            "absent"
        } else {
            "present"
        },
        ctors.init_array_count,
        ctors.init_array
    );
    let code = guest_arm64_run(opt, &rt, lib, &ctors);
    if code.is_none() && opt.app_bridge {
        let apk = std::path::PathBuf::from(opt.apk.clone().unwrap_or_default());
        match cordial_runtime::guest_jni::install_symbol_filter(&rt, lib, &apk) {
            Ok(n) => println!("guest: {n} native method names declared in the APK's dex; host entries made on lookup"),
            Err(e) => {
                eprintln!("guest: cannot read the natives' descriptors: {e}");
                return Err(ExitCode::FAILURE);
            }
        }
        guest_stats_reporter(rt.clone());
    }

    std::mem::forget(rt);
    match code {
        None if opt.app_bridge => Ok(lib),
        None => Err(ExitCode::SUCCESS),
        Some(c) => Err(c),
    }
}

#[cfg(all(feature = "vr", target_arch = "x86_64"))]
fn guest_stats_reporter(rt: std::sync::Arc<cordial_guest::Runtime>) {
    use std::sync::atomic::Ordering::Relaxed;

    fn task_cpu(tid: i32) -> Option<(u64, String)> {
        let s = std::fs::read_to_string(format!("/proc/self/task/{tid}/stat")).ok()?;
        let (l, r) = (s.find('(')?, s.rfind(')')?);
        let f: Vec<&str> = s[r + 2..].split(' ').collect();
        Some((
            f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?,
            s[l + 1..r].to_string(),
        ))
    }
    let _ = std::thread::Builder::new().name("guest-stats".into()).spawn(move || {
        let t0 = Instant::now();
        let mut last = (Instant::now(), 0u64);
        let mut ticks: std::collections::HashMap<i32, u64> = std::collections::HashMap::new();
        let mut counts: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
        let mut last_ns = 0u64;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(10));
            let s = rt.stats();
            let calls = rt.svc_calls();
            let window = last.0.elapsed().as_secs_f64();
            let rate = (calls - last.1) as f64 / window;
            last = (Instant::now(), calls);


            let mut cpu: Vec<(f64, i32, String)> = Vec::new();
            let mut total = 0.0;
            for t in cordial_guest::guest_threads() {
                if let Some((now, name)) = task_cpu(t.tid) {
                    let was = ticks.insert(t.tid, now).unwrap_or(now);
                    let pct = (now - was) as f64 / window;
                    total += pct;
                    cpu.push((pct, t.tid, name));
                }
            }
            cpu.sort_by(|a, b| b.0.total_cmp(&a.0));
            let top: Vec<String> = cpu.iter().take(8).map(|(p, t, n)| format!("{n}/{t}={p:.1}%")).collect();
            println!(
                "[guest] t={:.0}s jits={} guest-threads={} code-cache-resident={} KiB translated-insns={} \
                 svc-calls={} ({:.0}/s) host-entries={} emulated={} icache-ops={}",
                t0.elapsed().as_secs_f64(),
                s.jits_created.load(Relaxed),
                cordial_guest::guest_threads().len(),
                code_cache_resident_kib(),
                cordial_guest::translated_instructions(),
                calls,
                rate,
                cordial_guest::host_entry_count(),
                s.emulated.load(Relaxed),
                s.icache_ops.load(Relaxed),
            );
            println!("[guest] cpu over {window:.1}s: guest threads {total:.1}% of a core; busiest {}", top.join(" "));



            let mut first: Vec<String> = Vec::new();
            let mut per: Vec<(String, f64)> = rt.call_counts().into_iter().map(|(n, k)| {
                let was = counts.insert(n.clone(), k);
                if was.is_none() {
                    first.push(n.clone());
                }
                (n, (k - was.unwrap_or(0)) as f64 / window)
            }).collect();



            first.sort();
            println!("[guest] first called in this window ({}): {}", first.len(), first.join(" "));
            if (t0.elapsed().as_secs() / 10) % 6 == 0 {
                cordial_runtime::guest_libc::report();
            }
            per.sort_by(|a, b| b.1.total_cmp(&a.1));
            let top: Vec<String> = per.iter().take(8).map(|(n, r)| format!("{n}={r:.0}/s")).collect();
            println!("[guest] most called: {}", top.join(" "));
            if rt.options().profile {
                let ns = s.svc_nanos.load(Relaxed);
                println!("[guest] host side of stub calls: {:.1}% of a core in the window",
                         (ns - last_ns) as f64 / 1e9 / window * 100.0);
                last_ns = ns;
            }
        }
    });
}

#[cfg(all(feature = "vr", target_arch = "x86_64"))]
fn guest_arm64_run(
    opt: &Options,
    rt: &std::sync::Arc<cordial_guest::Runtime>,
    lib: linker::Library,
    ctors: &linker::GuestCtors,
) -> Option<ExitCode> {
    use cordial_runtime::guest_jni;

    let base = lib.base() as u64;
    let report = |what: &str, f: &cordial_guest::Fault| {
        eprintln!("\nGUEST STOPPED in {what}: {f:?}");
        for c in cordial_guest::last_fault_context() {
            let off = |a: u64| {
                if a >= base
                    && a < base + lib.code_region().1 as u64 + (lib.code_region().0 as u64 - base)
                {
                    format!("{a:#x} (libroblox+{:#x})", a - base)
                } else if let Some(n) = rt.stub_name(a & !15) {
                    format!("{a:#x} (stub {n})")
                } else {
                    format!("{a:#x}")
                }
            };
            eprintln!("  pc {}  lr {}  sp {:#x}", off(c.pc), off(c.lr), c.sp);
            for (i, r) in c.frames.iter().enumerate() {
                eprintln!("    #{i} {}", off(*r));
            }
        }
        cordial_runtime::guest_libc::report();
    };

    let mut list: Vec<u64> = Vec::new();
    if !ctors.init_func.is_null() {
        list.push(ctors.init_func as u64);
    }
    for i in 0..ctors.init_array_count {
        list.push(unsafe { *ctors.init_array.add(i) } as u64);
    }
    let skipped = list.iter().filter(|&&f| f == 0 || f == u64::MAX).count();
    println!(
        "\nrunning {} guest constructors ({skipped} null or -1, skipped as bionic does)...",
        list.len() - skipped
    );
    let t0 = Instant::now();
    for (i, &f) in list.iter().enumerate() {
        if f == 0 || f == u64::MAX {
            continue;
        }
        if let Err(e) = cordial_guest::guest_call(rt, f, &[0, 0, 0], &[]) {
            report(
                &format!(
                    "constructor {i} of {} at libroblox+{:#x}",
                    list.len(),
                    f - base
                ),
                &e,
            );
            return Some(ExitCode::FAILURE);
        }
    }
    let t_ctors = t0.elapsed();
    println!(
        "CONSTRUCTORS DONE: {} run in {:.3?}",
        list.len() - skipped,
        t_ctors
    );

    if opt.app_bridge {
        return None;
    }
    if opt.jni_onload {
        let Some(onload) = lib.symbol("JNI_OnLoad") else {
            eprintln!("JNI_OnLoad not found");
            return Some(ExitCode::FAILURE);
        };
        let Some(host_vm) = linker::jni::create_vm() else {
            eprintln!("could not create a JavaVM");
            return Some(ExitCode::FAILURE);
        };
        let vm = match guest_jni::guest_vm(rt, host_vm as u64) {
            Ok(vm) => vm,
            Err(e) => {
                eprintln!("guest JNI: {e}");
                return Some(ExitCode::FAILURE);
            }
        };
        println!(
            "\nguest JavaVM at {vm:#x}; calling JNI_OnLoad at libroblox+{:#x}",
            onload as u64 - base
        );
        let t1 = Instant::now();

        if std::env::var_os("CORDIAL_GUEST_TRACE_SVC").is_some() {
            cordial_guest::set_trace(true);
        }
        let r = cordial_guest::guest_call(rt, onload as u64, &[vm, 0], &[]);
        let t_onload = t1.elapsed();
        match r {
            Ok(r) => {
                let rc = r.x0 as u32;
                println!(
                    "JNI_OnLoad returned {rc:#x} = JNI {}.{}",
                    rc >> 16,
                    rc & 0xffff
                );
            }
            Err(e) => {
                report("JNI_OnLoad", &e);
                return Some(ExitCode::FAILURE);
            }
        }
        println!(
            "guest natives registered: {}",
            guest_jni::registered_natives()
        );
        println!(
            "TIMING first constructor to JNI_OnLoad returning: {:.3?} (constructors {:.3?}, JNI_OnLoad {:.3?})",
            t0.elapsed(), t_ctors, t_onload
        );
        if let Some(path) = &opt.dump_classes {
            match linker::jni::dump_classes(path) {
                Ok(()) => println!("  Java classes Roblox reached for -> {path}"),
                Err(e) => eprintln!("  class dump failed: {e}"),
            }
        }
    }

    let s = rt.stats();
    println!(
        "guest: {} Jits created ({} on this thread), {} guest instructions translated, {} guest-to-host \
         calls, {} host entries, anonymous executable memory resident {} KiB (code caches of {} MiB \
         reserved per Jit)",
        s.jits_created.load(std::sync::atomic::Ordering::Relaxed),
        cordial_guest::thread_jit_count(),
        cordial_guest::translated_instructions(),
        rt.svc_calls(),
        cordial_guest::host_entry_count(),
        code_cache_resident_kib(),
        rt.options().code_cache >> 20
    );
    if rt.options().profile {
        println!(
            "guest profile: {:.3?} on the host side of stub calls, exclusive of guest code they ran",
            std::time::Duration::from_nanos(s.svc_nanos.load(std::sync::atomic::Ordering::Relaxed))
        );
    }
    let counts = rt.call_counts();
    let jni: Vec<String> = counts
        .iter()
        .filter(|(n, _)| n.starts_with("JNIEnv::") || n.starts_with("JavaVM::"))
        .map(|(n, k)| format!("{n}={k}"))
        .collect();
    let top: Vec<String> = counts
        .iter()
        .take(12)
        .map(|(n, k)| format!("{n}={k}"))
        .collect();
    println!(
        "guest stubs called: {} distinct; most called: {}",
        counts.len(),
        top.join(" ")
    );
    if opt.verbose {
        let all: Vec<String> = counts.iter().map(|(n, k)| format!("{n}={k}")).collect();
        println!("guest stubs called, all: {}", all.join(" "));
    }
    println!(
        "guest JNI calls: {}",
        if jni.is_empty() {
            "none".into()
        } else {
            jni.join(" ")
        }
    );
    cordial_runtime::guest_libc::report();
    None
}

#[cfg(all(feature = "vr", target_arch = "x86_64"))]
fn code_cache_resident_kib() -> u64 {
    let Ok(smaps) = std::fs::read_to_string("/proc/self/smaps") else {
        return 0;
    };
    let mut total = 0;
    let mut in_cache = false;
    for line in smaps.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let Some(first) = f.first() else { continue };
        if let Some((a, b)) = first.split_once('-') {
            if u64::from_str_radix(a, 16).is_ok() && u64::from_str_radix(b, 16).is_ok() {
                in_cache = f.get(1).is_some_and(|p| p.contains('x')) && f.len() == 5;
                continue;
            }
        }
        if in_cache && *first == "Rss:" {
            total += f.get(1).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        }
    }
    total
}

fn post_async() -> bool {
    switch_on(std::env::var("CORDIAL_POST_ASYNC").ok().as_deref())
}

fn switch_on(value: Option<&str>) -> bool {
    !matches!(
        value.map(str::trim),
        None | Some("") | Some("0") | Some("off") | Some("false") | Some("no")
    )
}

#[cfg(test)]
mod post_async_tests {
    #[test]
    fn zero_and_off_mean_off() {
        for v in [
            None,
            Some(""),
            Some("0"),
            Some("off"),
            Some("false"),
            Some("no"),
        ] {
            assert!(!super::switch_on(v), "{v:?} must be off");
        }
        for v in [Some("1"), Some("on"), Some("yes")] {
            assert!(super::switch_on(v), "{v:?} must be on");
        }
    }
}
