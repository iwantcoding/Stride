#include <Stride/App/Launcher.hpp>

#include <Stride/Deployment/Deployment.hpp>
#include <Stride/Launch/Session/Session.hpp>
#include <Stride/Storage/Paths.hpp>

#include <Winux/Winux.h>

#include <iostream>

namespace Stride::App {

int RunLauncher()
{
    auto pathsResult = Storage::CreatePaths();
    if (pathsResult.Failed())
    {
        std::cerr << pathsResult.Message() << '\n';
        return 1;
    }

    Winux::Core::Threading::BackgroundExecutor executor;
    auto installedResult = Deployment::EnsureInstalled(pathsResult.Value(), executor);
    if (installedResult.Failed())
    {
        std::cerr << installedResult.Message() << '\n';
        return 1;
    }

    return Launch::Session::RunRoblox(pathsResult.Value(), installedResult.Value());
}

}
