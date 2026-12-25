#include <Stride/Bridge/Bootstrap/Startup.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <Winux/Winux.h>

extern "C" int cordial_preload_init(const Stride::Bridge::Bootstrap::StartupApi* api) // NOLINT(readability-identifier-naming)
{
    if (api == nullptr || api->structSize < sizeof(Stride::Bridge::Bootstrap::StartupApi) ||
        api->resolveSymbol == nullptr)
    {
        return -1;
    }

    Stride::Diagnostics::SetShowTerminal(true);

    const auto initialized = Winux::Platform::Initialize();
    if (initialized.Failed())
    {
        Stride::Diagnostics::Error("bridge: could not initialize Winux platform: ", initialized.Message());
        return -1;
    }

    return Stride::Bridge::Bootstrap::Start(*api);
}
