#include <Stride/Bridge/Bootstrap/Startup.hpp>

extern "C" int cordial_preload_init(const Stride::Bridge::Bootstrap::StartupApi* api) // NOLINT(readability-identifier-naming)
{
    if (api == nullptr || api->structSize < sizeof(Stride::Bridge::Bootstrap::StartupApi) ||
        api->resolveSymbol == nullptr)
    {
        return -1;
    }

    return Stride::Bridge::Bootstrap::Start(*api);
}
