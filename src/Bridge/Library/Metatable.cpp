#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <cstdint>
#include <string>
#include <string_view>

namespace Stride::Bridge::Library {

namespace {

constexpr std::uintptr_t kMinUserAddress = 0x10000;
constexpr std::uintptr_t kMaxUserAddress = 0x00007FFFFFFFFFFFULL;
constexpr std::uint32_t kMaxNamecallMethodLength = 4096;

int ThrowMetatableError(std::uintptr_t libBase, void* L, std::string_view message)
{
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return Client::Runtime::kThrowErrorSentinel;
}

int GetRawMetatable(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (Client::Runtime::GetTop(L) < 1)
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #1 to 'getrawmetatable' (value expected)");
    }

    if (!TryPushRawMetatable(libBase, L, 1))
    {
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }
    return 1;
}

int SetRawMetatable(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (Client::Runtime::GetTop(L) < 2)
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #2 to 'setrawmetatable' (table or nil expected)");
    }

    if (!TrySetRawMetatable(libBase, L, 1, 2))
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #2 to 'setrawmetatable' (table or nil expected)");
    }

    Client::Runtime::PushValue(libBase, L, 1);
    return 1;
}

int SetReadOnly(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::int32_t tableType = 0;
    if (!Client::Runtime::TryGetValueType(L, 1, tableType) ||
        tableType != Client::Runtime::kTypeTable)
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #1 to 'setreadonly' (table expected)");
    }

    bool enabled = false;
    if (!Client::Runtime::TryGetBoolean(L, 2, enabled))
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #2 to 'setreadonly' (boolean expected)");
    }

    Client::Runtime::SetReadOnly(libBase, L, 1, enabled);
    return 0;
}

int IsReadOnly(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    bool readOnly = false;
    if (!Client::Runtime::TryIsTableReadOnly(L, 1, readOnly))
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #1 to 'isreadonly' (table expected)");
    }

    Client::Runtime::PushBoolean(L, readOnly);
    return 1;
}

int HookMetamethod(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (Client::Runtime::GetTop(L) < 3)
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #1 to 'hookmetamethod' (expected 3 arguments)");
    }

    std::int32_t nameType = 0;
    if (!Client::Runtime::TryGetValueType(L, 2, nameType) ||
        nameType != Client::Offsets::TValue::String)
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #2 to 'hookmetamethod' (string expected)");
    }

    std::size_t nameLength = 0;
    const char* namePtr = Client::Runtime::ToLString(libBase, L, 2, &nameLength);
    if (namePtr == nullptr || nameLength == 0)
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #2 to 'hookmetamethod' (non-empty string expected)");
    }
    const std::string metamethodName(namePtr, nameLength);

    bool hookIsC = false;
    if (!Client::Runtime::TryGetClosureType(L, 3, hookIsC))
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #3 to 'hookmetamethod' (function expected)");
    }

    if (!TryPushRawMetatable(libBase, L, 1))
    {
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #1 to 'hookmetamethod' (object has no metatable)");
    }

    Client::Runtime::GetField(libBase, L, -1, metamethodName.c_str());
    Client::Runtime::Remove(L, -2);

    bool mmIsC = false;
    if (!Client::Runtime::TryGetClosureType(L, -1, mmIsC))
    {
        Client::Runtime::Pop(L, 1);
        return ThrowMetatableError(
            libBase,
            L,
            "bad argument #2 to 'hookmetamethod' (metamethod is not a function)");
    }

    std::string error;
    if (!TryHookClosure(libBase, L, -1, 3, "hookmetamethod", error))
    {
        Client::Runtime::Pop(L, 1);
        return ThrowMetatableError(libBase, L, error);
    }

    Client::Runtime::Remove(L, -2);
    return 1;
}

int GetNamecallMethod(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0 || L == nullptr)
    {
        return 0;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(L);
    if (state < kMinUserAddress ||
        state > kMaxUserAddress - Client::Offsets::LuaState::Namecall)
    {
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }

    const auto namecall = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Namecall);
    if (namecall < kMinUserAddress ||
        namecall > kMaxUserAddress - Client::Offsets::LuauString::Content)
    {
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }

    const auto gcType = *reinterpret_cast<const std::uint8_t*>(
        namecall + Client::Offsets::Closure::Tt);
    if (gcType != static_cast<std::uint8_t>(Client::Offsets::TValue::String))
    {
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }

    const auto length = *reinterpret_cast<const std::uint32_t*>(
        namecall + Client::Offsets::LuauString::Length);
    const auto content = namecall + Client::Offsets::LuauString::Content;
    if (length > kMaxNamecallMethodLength ||
        (length > 0 && length - 1 > kMaxUserAddress - content))
    {
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }

    Client::Runtime::PushLString(
        libBase,
        L,
        reinterpret_cast<const char*>(content),
        length);
    return 1;
}

}

bool TryPushRawMetatable(std::uintptr_t libBase, void* L, int objectIndex)
{
    if (libBase == 0 || L == nullptr)
    {
        return false;
    }

    const int top = Client::Runtime::GetTop(L);
    const int absObject = objectIndex > 0 ? objectIndex : top + objectIndex + 1;
    if (absObject <= 0 || absObject > top)
    {
        return false;
    }

    if (Client::Runtime::GetMetaTable(libBase, L, absObject) == 0)
    {
        return false;
    }

    Client::Runtime::DisableUserdataDirectAccessForObject(L, absObject);
    return true;
}

bool TrySetRawMetatable(std::uintptr_t libBase, void* L, int objectIndex, int metatableIndex)
{
    if (libBase == 0 || L == nullptr)
    {
        return false;
    }

    const int top = Client::Runtime::GetTop(L);
    const int absObject = objectIndex > 0 ? objectIndex : top + objectIndex + 1;
    const int absMetatable = metatableIndex > 0 ? metatableIndex : top + metatableIndex + 1;
    if (absObject <= 0 || absObject > top || absMetatable <= 0 || absMetatable > top)
    {
        return false;
    }

    std::int32_t metatableType = 0;
    if (!Client::Runtime::TryGetValueType(L, absMetatable, metatableType) ||
        (metatableType != Client::Runtime::kTypeTable &&
         metatableType != Client::Runtime::kTypeNil))
    {
        return false;
    }

    Client::Runtime::PushValue(libBase, L, absMetatable);
    Client::Runtime::SetMetaTable(libBase, L, absObject);
    Client::Runtime::DisableUserdataDirectAccessForObject(L, absObject);
    return true;
}

void RegisterMetatable(Execution::Environment& env)
{
    env.RegisterFunction("getrawmetatable", &GetRawMetatable);
    env.RegisterFunction("setrawmetatable", &SetRawMetatable);
    env.RegisterFunction("setreadonly", &SetReadOnly);
    env.RegisterFunction("isreadonly", &IsReadOnly);
    env.RegisterFunction("hookmetamethod", &HookMetamethod);
    env.RegisterFunction("getnamecallmethod", &GetNamecallMethod);
}

}
