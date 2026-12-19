# Cordial Runtime

Cordial Runtime hosts the official Roblox Android client in a native Linux
window. The launcher and its UI are not part of this project.

The shared library exposes a C ABI for starting, polling, stopping, and
releasing a managed runtime process. Stride or another host application can
provide its own interface and pass the Roblox APK, data directory, and
optional join target.

See [Runtime library](runtime-library.md) for the ABI and build instructions,
and [Framework API inventory](framework-api-inventory.md) for the framework
surface used by the runtime.
