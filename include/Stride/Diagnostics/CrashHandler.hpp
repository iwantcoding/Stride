#pragma once

#include <cstddef>
#include <cstdint>

namespace Stride::Diagnostics {

void InstallCrashHandler(
    std::uintptr_t libBase,
    std::uintptr_t codeBase,
    std::size_t codeSize);

}
