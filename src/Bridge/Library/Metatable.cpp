#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>

#include <cstdint>
#include <string_view>

namespace Stride::Bridge::Library {

namespace {

int GetRawMetatable(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (Client::Runtime::GetTop(L) < 1)
    {
        constexpr std::string_view message =
            "bad argument #1 to 'getrawmetatable' (value expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
    }

    if (Client::Runtime::GetMetaTable(libBase, L, 1) == 0)
    {
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }
    Client::Runtime::DisableUserdataDirectAccessForObject(L, 1);
    return 1;
}

int SetRawMetatable(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (Client::Runtime::GetTop(L) < 2)
    {
        constexpr std::string_view message =
            "bad argument #2 to 'setrawmetatable' (table or nil expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
    }

    std::int32_t metatableType = 0;
    if (!Client::Runtime::TryGetValueType(L, 2, metatableType) ||
        (metatableType != Client::Runtime::kTypeTable &&
         metatableType != Client::Runtime::kTypeNil))
    {
        constexpr std::string_view message =
            "bad argument #2 to 'setrawmetatable' (table or nil expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
    }

    Client::Runtime::PushValue(libBase, L, 2);
    Client::Runtime::SetMetaTable(libBase, L, 1);
    Client::Runtime::DisableUserdataDirectAccessForObject(L, 1);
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
        constexpr std::string_view message =
            "bad argument #1 to 'setreadonly' (table expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
    }

    bool enabled = false;
    if (!Client::Runtime::TryGetBoolean(L, 2, enabled))
    {
        constexpr std::string_view message =
            "bad argument #2 to 'setreadonly' (boolean expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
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
        constexpr std::string_view message =
            "bad argument #1 to 'isreadonly' (table expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
    }

    Client::Runtime::PushBoolean(L, readOnly);
    return 1;
}

}

void RegisterMetatable(Execution::Environment& env)
{
    env.RegisterFunction("getrawmetatable", &GetRawMetatable);
    env.RegisterFunction("setrawmetatable", &SetRawMetatable);
    env.RegisterFunction("setreadonly", &SetReadOnly);
    env.RegisterFunction("isreadonly", &IsReadOnly);
}

}
