#include <Stride/Bridge/Library/Debug.hpp>

#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Runtime/Structs.hpp>

#include <cstdint>

namespace Stride::Bridge::Library::DebugDetail {

int DebugGetConstant(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t proto = 0;
    std::string error;
    if (!TryResolveLuauPrototype(L, 1, "debug.getconstant", proto, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    int index = 0;
    if (!TryParsePositiveInt32(L, 2, index))
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.getconstant' (invalid constant index)");
    }

    const auto sizeK = *reinterpret_cast<const std::int32_t*>(
        proto + Client::Offsets::LuauPrototype::SizeConstants);
    const auto constants = *reinterpret_cast<const std::uintptr_t*>(
        proto + Client::Offsets::LuauPrototype::Constants);
    if (sizeK <= 0 || !IsUserPointer(constants) || index > sizeK)
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.getconstant' (constant index out of range)");
    }

    const auto* const tv = reinterpret_cast<const Client::Runtime::Luau::TValue*>(
        constants + static_cast<std::uintptr_t>(index - 1) * sizeof(Client::Runtime::Luau::TValue));
    return Client::Runtime::PushTValue(libBase, L, *tv) ? 1 : 0;
}

int DebugGetConstants(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t proto = 0;
    std::string error;
    if (!TryResolveLuauPrototype(L, 1, "debug.getconstants", proto, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    const auto sizeK = *reinterpret_cast<const std::int32_t*>(
        proto + Client::Offsets::LuauPrototype::SizeConstants);
    const auto constants = *reinterpret_cast<const std::uintptr_t*>(
        proto + Client::Offsets::LuauPrototype::Constants);
    if (sizeK < 0)
    {
        return ThrowDebugError(libBase, L, "debug.getconstants: invalid constant count");
    }

    Client::Runtime::CreateTable(libBase, L, sizeK, 0);
    if (sizeK > 0 && IsUserPointer(constants))
    {
        for (int i = 0; i < sizeK; ++i)
        {
            const auto* const tv = reinterpret_cast<const Client::Runtime::Luau::TValue*>(
                constants + static_cast<std::uintptr_t>(i) * sizeof(Client::Runtime::Luau::TValue));
            Client::Runtime::PushTValue(libBase, L, *tv);
            Client::Runtime::RawSetI(libBase, L, -2, i + 1);
        }
    }

    return 1;
}

int DebugSetConstant(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t proto = 0;
    std::string error;
    if (!TryResolveLuauPrototype(L, 1, "debug.setconstant", proto, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    int index = 0;
    if (!TryParsePositiveInt32(L, 2, index))
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.setconstant' (invalid constant index)");
    }

    Client::Runtime::Luau::TValue newValue{};
    if (!Client::Runtime::TryReadTValue(L, 3, newValue))
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #3 to 'debug.setconstant' (value expected)");
    }

    const auto sizeK = *reinterpret_cast<const std::int32_t*>(
        proto + Client::Offsets::LuauPrototype::SizeConstants);
    const auto constants = *reinterpret_cast<const std::uintptr_t*>(
        proto + Client::Offsets::LuauPrototype::Constants);
    if (sizeK <= 0 || !IsUserPointer(constants) || index > sizeK)
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.setconstant' (constant index out of range)");
    }

    auto* const tv = reinterpret_cast<Client::Runtime::Luau::TValue*>(
        constants + static_cast<std::uintptr_t>(index - 1) * sizeof(Client::Runtime::Luau::TValue));
    *tv = newValue;
    return 0;
}

}
