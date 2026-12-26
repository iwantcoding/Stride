#pragma once

#include <array>
#include <cstdint>

namespace Stride::Client::Runtime {

struct BuildProfile
{
    std::uintptr_t libBase = 0;
    std::array<std::uint8_t, 256> stdToRawOpcodes{};
    std::array<std::uint8_t, 256> rawToStdOpcodes{};
    std::array<std::uint8_t, 24> class1Footer{};
};

BuildProfile CreateBuildProfile(std::uintptr_t libBase);
int GetLuauOpLength(std::uint8_t stdOp);

}
