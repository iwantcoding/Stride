#include <Stride/Bridge/Bootstrap/Startup.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <thread>

namespace Stride::Bridge::Bootstrap {

int Start(const StartupApi& api)
{
    Diagnostics::SetShowTerminal(true);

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
