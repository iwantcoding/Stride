#include <Stride/App/Core/Launcher.hpp>

#include <Stride/App/Core/Application.hpp>
#include <Stride/Deployment/Deployment.hpp>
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
    return RunApplication(pathsResult.Value(), executor);
}

}
