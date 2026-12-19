# Runtime library

`cordial-runtime` builds a shared C ABI library and a separate `cordial-run`
process. The C ABI starts and manages that process; the runtime owns the native
game window, so a frontend such as Stride does not need to embed GTK or share
its window.

Build both artifacts from the Cordial repository:

```sh
cargo build --release -p cordial-runtime --lib --bin cordial-run
```

The public header is
[`crates/cordial-runtime/include/cordial_runtime.h`](../crates/cordial-runtime/include/cordial_runtime.h).
Pass absolute paths for `runner_path` and `lib_dir`. `apk_path`, `data_dir`,
`library`, and `join_url` may be null or empty. When `data_dir` is omitted, the
runtime uses `CORDIAL_DATA_DIR`, then the standard XDG data directory, then the
user's home data directory.

Include `CORDIAL_RUNTIME_GAME_ACTIVITY` in `config.flags` to start Roblox with
GameActivity. Include `CORDIAL_RUNTIME_APP_BRIDGE` for APK builds that do not
export GameActivity; this also enables GameActivity startup. In either mode, the managed runner
continues pumping until its window closes.

`cordial_runtime_poll` returns `0` while the process runs, `1` when it exits,
and `-1` on an API error. The exit code is written through `out_exit_code`;
`-1` means the process ended without a conventional exit code. `stop` ends a
running process. `release` stops it if necessary and frees the handle.

On an API error, `cordial_runtime_last_error` returns a UTF-8 message valid
until the next API call on the same thread.
