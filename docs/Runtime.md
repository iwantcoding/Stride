# StrideRuntime.h

- Stride owns the launch flow. It fetches the release manifest (falling back to
  the bundled `release.json`), downloads and safely extracts the APK package,
  extracts `lib/x86_64/libroblox.so` with Winux ZIP utilities, and launches
  `cordial-run` through Cordial's runtime API.
- Installed versions and Roblox data are kept separately under the user's
  application-data directory. Package downloads are cached under the user's
  cache directory. Updates are staged before activation, and an existing usable
  install remains available if an update fails.
- Winux 1.5.0 provides filesystem, HTTP, and ZIP operations. Package SHA-256
  verification is not currently performed.
- Build on Linux with `cmake --preset linux-debug` followed by
  `cmake --build --preset linux-debug`, or use the corresponding
  `linux-release` presets.

