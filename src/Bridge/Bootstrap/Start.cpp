#include <Stride/Bridge/Bootstrap/Startup.hpp>

#include <Stride/Bridge/Drawing/VulkanOverlay.hpp>
#include <Stride/Diagnostics/CrashHandler.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <thread>

namespace Stride::Bridge::Bootstrap {

int Start(const StartupApi& api)
{
    Diagnostics::SetShowTerminal(true);
    Diagnostics::InstallCrashHandler(api.libBase, api.codeBase, api.codeSize);

    if (api.registerVulkanOverlay != nullptr)
    {
        Drawing::VulkanOverlay::Register(api.registerVulkanOverlay);
    }

    StartupData data{
        .libBase = api.libBase,
        .codeBase = api.codeBase,
        .codeSize = api.codeSize,
        .resolveSymbol = api.resolveSymbol,
    };

    std::thread(RunStartupWorker, data).detach();
    return 0;
}

}
