#pragma once

#include <cstddef>
#include <cstdint>

namespace Stride::Preload {

struct PreloadApi
{
    std::uint32_t structSize;
    std::uintptr_t libBase;
    std::uintptr_t codeBase;
    std::size_t codeSize;
    void* (*resolveSymbol)(const char* name);
};

int Initialize(const PreloadApi& api);

}
