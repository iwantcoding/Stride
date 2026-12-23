#include <Stride/Preload/PreloadApi.hpp>

#include <iostream>

namespace Stride::Preload {

int Initialize(const PreloadApi& api)
{
    void* const jniOnLoad = api.resolveSymbol("JNI_OnLoad");
    std::clog << "[StridePreload] initialized (libBase=0x" << std::hex << api.libBase
              << ", code=0x" << api.codeBase << "+0x" << api.codeSize
              << ", JNI_OnLoad=" << jniOnLoad << std::dec << ")\n";
    return 0;
}

}

extern "C" int cordial_preload_init(const Stride::Preload::PreloadApi* api) // NOLINT(readability-identifier-naming)
{
    if (api == nullptr || api->structSize < sizeof(Stride::Preload::PreloadApi) ||
        api->resolveSymbol == nullptr)
    {
        return -1;
    }

    return Stride::Preload::Initialize(*api);
}
