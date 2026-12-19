# Cordial runtime

Cordial loads Roblox's Android client libraries into a native Linux runtime.
This checkout provides the runtime library and runner, not a desktop launcher.
The runtime creates and owns the game's native window; a frontend can be
implemented independently.

## C ABI

The shared library exposes a C ABI for starting, polling, stopping, and
releasing a managed `cordial-run` process. The process boundary keeps GTK and
the game window separate from a frontend's UI framework.

Build both artifacts from this repository:

```sh
cargo build --release -p cordial-runtime --lib --bin cordial-run
```

The C header and API details are in
[`crates/cordial-runtime/include/cordial_runtime.h`](crates/cordial-runtime/include/cordial_runtime.h)
and [`docs/runtime-library.md`](docs/runtime-library.md).

The launch configuration takes a runner path and a directory containing the
APK's native libraries. An APK, data directory, library name, and join URL are
optional. Roblox's APK must be supplied by the user; it is not included.

## Runtime

The runtime provides the Android compatibility layer, native library loader,
input handling, display integration, and game-window hosting. Linux builds use
GTK and libadwaita for the host window. The runtime can use Wayland or X11
display integration where available.

## License

GPL-3.0-or-later. See [`LICENSE`](LICENSE) and
[`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md).
