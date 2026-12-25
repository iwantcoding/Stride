#pragma once

#include <cstdint>

namespace Stride::Client::Runtime {

inline constexpr std::uint64_t kScriptCapabilities = 0;
inline constexpr std::uint64_t kInternalInitCapabilities = ~std::uint64_t{0};

}
