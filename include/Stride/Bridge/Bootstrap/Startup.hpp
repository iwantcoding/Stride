#pragma once

#include <StrideRuntime.h>

#include <cstddef>
#include <cstdint>

namespace Stride::Bridge::Bootstrap {

struct StartupApi
{
    std::uint32_t structSize;
    std::uintptr_t libBase;
    std::uintptr_t codeBase;
    std::size_t codeSize;
    void* (*resolveSymbol)(const char* name);
    void (*registerVulkanOverlay)(const Stride::Runtime::CordialVulkanOverlayCallbacks* callbacks);
};

struct StartupData
{
    std::uintptr_t libBase = 0;
    std::uintptr_t codeBase = 0;
    std::size_t codeSize = 0;
    void* (*resolveSymbol)(const char* name) = nullptr;
};

int Start(const StartupApi& api);
void RunStartupWorker(StartupData data);

}
