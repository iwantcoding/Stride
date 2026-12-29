#include <Stride/Bridge/Library/Debug.hpp>

#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Runtime/Structs.hpp>

#include <cstdint>

namespace Stride::Bridge::Library::DebugDetail {

namespace {

Client::Runtime::Luau::TValue* ResolveUpvalueSlot(
    std::uintptr_t closure,
    bool isC,
    int index) noexcept
{
    if (isC)
    {
        return reinterpret_cast<Client::Runtime::Luau::TValue*>(
            closure + Client::Offsets::CClosure::Upvalues +
            static_cast<std::uintptr_t>(index - 1) * sizeof(Client::Runtime::Luau::TValue));
    }

    auto* slot = reinterpret_cast<Client::Runtime::Luau::TValue*>(
        closure + Client::Offsets::LuauClosure::Uprefs +
        static_cast<std::uintptr_t>(index - 1) * sizeof(Client::Runtime::Luau::TValue));
    if (slot->tt == Client::Offsets::TValue::Upval)
    {
        const auto upval = static_cast<std::uintptr_t>(slot->value);
        if (!IsUserPointer(upval))
        {
            return nullptr;
        }
        const auto ptr = *reinterpret_cast<const std::uintptr_t*>(
            upval + Client::Offsets::UpVal::V);
        if (!IsUserPointer(ptr))
        {
            return nullptr;
        }
        return reinterpret_cast<Client::Runtime::Luau::TValue*>(ptr);
    }

    return slot;
}

}

int DebugGetUpvalue(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t closure = 0;
    bool isC = false;
    std::string error;
    if (!TryResolveClosure(L, 1, "debug.getupvalue", closure, isC, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    int index = 0;
    if (!TryParsePositiveInt32(L, 2, index))
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.getupvalue' (invalid upvalue index)");
    }

    const auto nUpvalues = static_cast<int>(*reinterpret_cast<const std::uint8_t*>(
        closure + Client::Offsets::Closure::NUpvalues));
    if (index > nUpvalues)
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.getupvalue' (upvalue index out of range)");
    }

    const auto* const slot = ResolveUpvalueSlot(closure, isC, index);
    if (slot == nullptr)
    {
        return ThrowDebugError(libBase, L, "debug.getupvalue: invalid upvalue");
    }

    return Client::Runtime::PushTValue(libBase, L, *slot) ? 1 : 0;
}

int DebugGetUpvalues(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t closure = 0;
    bool isC = false;
    std::string error;
    if (!TryResolveClosure(L, 1, "debug.getupvalues", closure, isC, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    const auto nUpvalues = static_cast<int>(*reinterpret_cast<const std::uint8_t*>(
        closure + Client::Offsets::Closure::NUpvalues));
    Client::Runtime::CreateTable(libBase, L, nUpvalues, 0);

    for (int i = 1; i <= nUpvalues; ++i)
    {
        const auto* const slot = ResolveUpvalueSlot(closure, isC, i);
        if (slot != nullptr)
        {
            Client::Runtime::PushTValue(libBase, L, *slot);
        }
        else
        {
            Client::Runtime::PushNil(libBase, L);
        }
        Client::Runtime::RawSetI(libBase, L, -2, i);
    }

    return 1;
}

int DebugSetUpvalue(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t closure = 0;
    bool isC = false;
    std::string error;
    if (!TryResolveClosure(L, 1, "debug.setupvalue", closure, isC, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    int index = 0;
    if (!TryParsePositiveInt32(L, 2, index))
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.setupvalue' (invalid upvalue index)");
    }

    Client::Runtime::Luau::TValue newValue{};
    if (!Client::Runtime::TryReadTValue(L, 3, newValue))
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #3 to 'debug.setupvalue' (value expected)");
    }

    const auto nUpvalues = static_cast<int>(*reinterpret_cast<const std::uint8_t*>(
        closure + Client::Offsets::Closure::NUpvalues));
    if (index > nUpvalues)
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.setupvalue' (upvalue index out of range)");
    }

    auto* const slot = ResolveUpvalueSlot(closure, isC, index);
    if (slot == nullptr)
    {
        return ThrowDebugError(libBase, L, "debug.setupvalue: invalid upvalue");
    }

    *slot = newValue;
    return 0;
}

}
