#include <Stride/Bridge/Bootstrap/Startup.hpp>

#include <thread>

namespace Stride::Bridge::Bootstrap {

int Start(const StartupApi& api)
{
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
