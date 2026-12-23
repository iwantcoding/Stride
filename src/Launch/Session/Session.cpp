#include <Stride/Launch/Session/Session.hpp>

#include <StrideRuntime.h>

#include <chrono>
#include <iostream>
#include <string>
#include <thread>

namespace Stride::Launch::Session {

int RunRoblox(
    const Storage::Paths& paths,
    const Deployment::InstalledVersion& installedVersion)
{
    auto& environment = Winux::Get<Winux::Environment>();
    for (const auto* variable : {L"LD_PRELOAD", L"LD_LIBRARY_PATH", L"LD_AUDIT"})
    {
        const auto unsetResult = environment.UnsetEnv(variable);
        if (unsetResult.Failed())
        {
            std::cerr << "Could not clear runtime loader environment before launch: "
                      << unsetResult.Message() << '\n';
            return 1;
        }
    }

    const auto libraryDirectory = installedVersion.directory / "lib";
    const auto baseApk = installedVersion.directory / "apk" / "base.apk";
    auto runnerPath = paths.runnerPath.string();
    auto preloadPath = paths.preloadPath.string();
    auto libraryDirectoryString = libraryDirectory.string();
    auto apkPath = baseApk.string();
    auto dataDirectory = paths.dataDirectory.string();

    Stride::Runtime::LaunchConfig config{};
    config.structSize = sizeof(config);
    config.flags = Stride::Runtime::GameActivity | Stride::Runtime::HostLibc;
    config.runnerPath = runnerPath.c_str();
    config.libDir = libraryDirectoryString.c_str();
    config.apkPath = apkPath.c_str();
    config.dataDir = dataDirectory.c_str();
    config.preloadPath = preloadPath.c_str();

    Stride::Runtime::Handle* handle = nullptr;
    if (Stride::Runtime::Start(&config, &handle) != 0)
    {
        const auto* error = Stride::Runtime::LastError();
        std::cerr << "Could not start Roblox runtime: "
                  << (error ? error : "unknown runtime error") << '\n';
        return 1;
    }

    int32_t exitCode = 0;
    int32_t state = 0;
    while ((state = Stride::Runtime::Poll(handle, &exitCode)) == 0)
    {
        std::this_thread::sleep_for(std::chrono::milliseconds{200});
    }

    if (state < 0)
    {
        const auto* error = Stride::Runtime::LastError();
        std::cerr << "Could not monitor Roblox runtime: "
                  << (error ? error : "unknown runtime error") << '\n';
        exitCode = 1;
    }

    if (Stride::Runtime::Release(handle) != 0)
    {
        const auto* error = Stride::Runtime::LastError();
        std::cerr << "Could not release Roblox runtime: "
                  << (error ? error : "unknown runtime error") << '\n';
        return 1;
    }
    return exitCode;
}

}
