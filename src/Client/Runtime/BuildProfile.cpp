#include <Stride/Client/Runtime/BuildProfile.hpp>

#include <Stride/Client/Offsets.hpp>

namespace Stride::Client::Runtime {

BuildProfile CreateBuildProfile(std::uintptr_t libBase)
{
    BuildProfile profile{};
    profile.libBase = libBase;

    const auto* decodeTable = reinterpret_cast<const std::uint8_t*>(libBase + Offsets::Opcode::DecodeTable);
    const auto* stdTable = reinterpret_cast<const std::uint8_t*>(libBase + Offsets::Opcode::StdTable);

    std::array<std::uint8_t, 256> vmToRaw{};
    std::array<std::uint8_t, 256> stdToVm{};
    for (std::size_t i = 0; i < 256; ++i)
    {
        vmToRaw[decodeTable[i]] = static_cast<std::uint8_t>(i);
        stdToVm[stdTable[i]] = static_cast<std::uint8_t>(i);
    }

    for (std::size_t i = 0; i < 256; ++i)
    {
        const auto rawOp = vmToRaw[stdToVm[i]];
        profile.stdToRawOpcodes[i] = rawOp;
        profile.rawToStdOpcodes[rawOp] = static_cast<std::uint8_t>(i);
    }

    profile.class1Footer = {
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x70, 0x18, 0x17, 0x74, 0x32, 0xC4, 0x6A, 0x01
    };

    return profile;
}

int GetLuauOpLength(std::uint8_t stdOp)
{
    if (stdOp >= 7U && (stdOp - 7U) <= 0x3BU)
    {
        if (((0x829400003F02323ULL >> (stdOp - 7U)) & 1ULL) != 0ULL)
        {
            return 2;
        }
    }
    if (stdOp >= 74U && (stdOp - 74U) <= 0x14U)
    {
        if (((0x001B7E7BU >> (stdOp - 74U)) & 1U) != 0U)
        {
            return 2;
        }
    }
    return 1;
}

}
