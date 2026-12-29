#include <Stride/Bridge/Library/Debug.hpp>

#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Runtime/Structs.hpp>

#include <cstdint>

namespace Stride::Bridge::Library::DebugDetail {

namespace {

bool TryGetFrameStackBounds(
    std::uintptr_t callInfo,
    std::uintptr_t& outBase,
    int& outSlotCount) noexcept
{
    const auto frameBase = *reinterpret_cast<const std::uintptr_t*>(
        callInfo + Client::Offsets::CallInfo::Base);
    const auto frameTop = *reinterpret_cast<const std::uintptr_t*>(
        callInfo + Client::Offsets::CallInfo::Top);
    if (!IsUserPointer(frameBase) || !IsUserPointer(frameTop) || frameTop < frameBase)
    {
        return false;
    }

    const std::uintptr_t byteSpan = frameTop - frameBase;
    outBase = frameBase;
    outSlotCount = static_cast<int>(byteSpan / sizeof(Client::Runtime::Luau::TValue));
    return true;
}

}

int DebugGetStack(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t targetCi = 0;
    int level = 0;
    std::string error;
    if (!TryResolveCallInfoFrame(L, 1, "debug.getstack", targetCi, level, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    std::uintptr_t frameBase = 0;
    int slotCount = 0;
    if (!TryGetFrameStackBounds(targetCi, frameBase, slotCount))
    {
        return ThrowDebugError(libBase, L, "debug.getstack: invalid frame stack bounds");
    }

    if (Client::Runtime::GetTop(L) >= 2)
    {
        std::int32_t arg2Type = 0;
        if (Client::Runtime::TryGetValueType(L, 2, arg2Type) &&
            arg2Type != Client::Runtime::kTypeNil)
        {
            int index = 0;
            if (!TryParsePositiveInt32(L, 2, index) || index > slotCount)
            {
                return ThrowDebugError(
                    libBase,
                    L,
                    "bad argument #2 to 'debug.getstack' (stack index out of range)");
            }

            const auto* const tv = reinterpret_cast<const Client::Runtime::Luau::TValue*>(
                frameBase + static_cast<std::uintptr_t>(index - 1) * sizeof(Client::Runtime::Luau::TValue));
            return Client::Runtime::PushTValue(libBase, L, *tv) ? 1 : 0;
        }
    }

    Client::Runtime::CreateTable(libBase, L, slotCount, 0);
    for (int i = 0; i < slotCount; ++i)
    {
        const auto* const tv = reinterpret_cast<const Client::Runtime::Luau::TValue*>(
            frameBase + static_cast<std::uintptr_t>(i) * sizeof(Client::Runtime::Luau::TValue));
        Client::Runtime::PushTValue(libBase, L, *tv);
        Client::Runtime::RawSetI(libBase, L, -2, i + 1);
    }

    return 1;
}

int DebugSetStack(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t targetCi = 0;
    int level = 0;
    std::string error;
    if (!TryResolveCallInfoFrame(L, 1, "debug.setstack", targetCi, level, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    int index = 0;
    if (!TryParsePositiveInt32(L, 2, index))
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.setstack' (invalid stack index)");
    }

    Client::Runtime::Luau::TValue newValue{};
    if (!Client::Runtime::TryReadTValue(L, 3, newValue))
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #3 to 'debug.setstack' (value expected)");
    }

    std::uintptr_t frameBase = 0;
    int slotCount = 0;
    if (!TryGetFrameStackBounds(targetCi, frameBase, slotCount) || index > slotCount)
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.setstack' (stack index out of range)");
    }

    auto* const tv = reinterpret_cast<Client::Runtime::Luau::TValue*>(
        frameBase + static_cast<std::uintptr_t>(index - 1) * sizeof(Client::Runtime::Luau::TValue));
    *tv = newValue;
    return 0;
}

}
