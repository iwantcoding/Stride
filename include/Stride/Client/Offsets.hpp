#pragma once

#include <cstdint>
#include <string_view>

namespace Stride::Client::Offsets {

inline constexpr std::string_view BinaryHash = "606787840e852fcaf8d5707cb1c882246d66036a776ed616841c75f75233343d";
inline constexpr std::string_view EngineVersion = "2.750.0.2046";

namespace Children {
inline constexpr std::uintptr_t End = 0x8;
}

namespace ClassDescriptor {
inline constexpr std::uintptr_t Name = 0x8;
}

namespace Closure {
inline constexpr std::uintptr_t Tt = 0x1;
inline constexpr std::uintptr_t IsC = 0x3;
inline constexpr std::uint8_t GcType = 7;
}

namespace DataModel {
inline constexpr std::uintptr_t Singleton = 0x77698C8;
inline constexpr std::uintptr_t Instance = 0x1F0;
inline constexpr std::uintptr_t PlaceId = 0x380;
inline constexpr std::uintptr_t GameLoaded = 0x618;
}

namespace Instance {
inline constexpr std::uintptr_t ClassDescriptor = 0x18;
inline constexpr std::uintptr_t Children = 0x70;
}

namespace LuaState {
inline constexpr std::uintptr_t Base = 0x20;
inline constexpr std::uintptr_t Top = 0x38;
inline constexpr std::uintptr_t Userdata = 0x60;
}

namespace TValue {
inline constexpr std::uintptr_t Type = 0xC;
inline constexpr std::int32_t Function = 7;
}

namespace LuauClosure {
inline constexpr std::uintptr_t Prototype = 0x18;
}

namespace LuauPrototype {
inline constexpr std::uintptr_t ChildPrototypes = 0x90;
inline constexpr std::uintptr_t SizeChildPrototypes = 0x9C;
inline constexpr std::uintptr_t Userdata = 0x28;
}

namespace RobloxExtraSpace {
inline constexpr std::uintptr_t Capabilities = 0x40;
inline constexpr std::uintptr_t Identity = 0x78;
}

namespace ScriptContext {
inline constexpr std::uintptr_t GlobalState = 0x470;
inline constexpr std::uintptr_t VmStride = 0x320;
inline constexpr std::uintptr_t RequireBypass = 0xB60;
inline constexpr std::uintptr_t ResumeFacet = 0xA08;
}

namespace LiveThreadRef {
inline constexpr std::uintptr_t Thread = 0x28;
inline constexpr std::uintptr_t Size = 0x30;
}

namespace ScriptResumeResult {
inline constexpr std::uintptr_t Status = 0x00;
inline constexpr std::uintptr_t Size = 0x18;
}

namespace Opcode {
inline constexpr std::uintptr_t DecodeTable = 0x7A6228;
inline constexpr std::uintptr_t StdTable = 0x7A6328;
}

namespace Scheduler {
inline constexpr std::uintptr_t WaitingHybridScriptsJobStepSlot = 0x7045918;
}

namespace Codegen {
[[nodiscard]] inline std::uintptr_t DecryptSelfAdd(std::uintptr_t addr) noexcept
{
    const auto low = *reinterpret_cast<const std::uint32_t*>(addr);
    const auto high = *reinterpret_cast<const std::uint32_t*>(addr + sizeof(std::uint32_t));
    const auto key = static_cast<std::uint32_t>(addr);
    return (static_cast<std::uintptr_t>(high - key) << 32) |
           static_cast<std::uintptr_t>(low - key);
}
}

}
