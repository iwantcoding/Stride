#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <cstdint>
#include <string_view>

namespace Stride::Bridge::Library {
namespace {

int ThrowInstanceError(std::uintptr_t libBase, void* L, std::string_view message)
{
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return Client::Runtime::kThrowErrorSentinel;
}

int CloneRef(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0)
    {
        return 0;
    }

    Client::Runtime::InstanceUserdataRef ref{};
    if (Client::Runtime::GetTop(L) < 1 ||
        !Client::Runtime::TryGetInstanceUserdata(libBase, L, 1, ref))
    {
        return ThrowInstanceError(
            libBase,
            L,
            "bad argument #1 to 'cloneref' (Instance expected)");
    }

    // allocate a fresh Instance userdata with the same metatable but outside InstanceBridge's registry cache
    void* raw = Client::Runtime::NewUserdataTaggedWithMetatable(
        libBase,
        L,
        Client::Offsets::LuauUserdata::SharedInstanceSize,
        ref.tag);
    if (raw == nullptr)
    {
        return 0;
    }

    auto* payload = static_cast<std::uintptr_t*>(raw);
    payload[0] = ref.instance;
    payload[1] = ref.controlBlock;
    if (ref.controlBlock != 0)
    {
        auto* strongCount = reinterpret_cast<std::int64_t*>(
            ref.controlBlock + Client::Offsets::LuauUserdata::SharedPtrStrongRefCount);
        __atomic_fetch_add(strongCount, 1, __ATOMIC_ACQ_REL);
    }

    return 1;
}

int CompareInstances(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0)
    {
        return 0;
    }

    Client::Runtime::InstanceUserdataRef first{};
    if (Client::Runtime::GetTop(L) < 1 ||
        !Client::Runtime::TryGetInstanceUserdata(libBase, L, 1, first))
    {
        return ThrowInstanceError(
            libBase,
            L,
            "bad argument #1 to 'compareinstances' (Instance expected)");
    }

    Client::Runtime::InstanceUserdataRef second{};
    if (Client::Runtime::GetTop(L) < 2 ||
        !Client::Runtime::TryGetInstanceUserdata(libBase, L, 2, second))
    {
        return ThrowInstanceError(
            libBase,
            L,
            "bad argument #2 to 'compareinstances' (Instance expected)");
    }

    Client::Runtime::PushBoolean(L, first.instance == second.instance);
    return 1;
}

int GetHui(void* L)
{
    const std::uintptr_t libBase = GetLibBase();

    const int envType = Client::Runtime::GetField(
        libBase,
        L,
        Client::Runtime::kRegistryIndex,
        Execution::kRobloxEnvironmentRegistryKey);
    if (envType != Client::Runtime::kTypeTable)
    {
        Client::Runtime::Pop(L, 1);
        return 0;
    }

    const int gameType = Client::Runtime::GetField(libBase, L, -1, "game");
    Client::Runtime::Remove(L, -2);
    if (gameType == Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(L, 1);
        return 0;
    }

    const int fnType = Client::Runtime::GetField(libBase, L, -1, "GetService");
    if (fnType != Client::Offsets::TValue::Function)
    {
        Client::Runtime::Pop(L, 2);
        return 0;
    }

    Client::Runtime::PushValue(libBase, L, -2);
    Client::Runtime::PushLString(libBase, L, "CoreGui", 7);
    Client::Runtime::Call(libBase, L, 2, 1);
    Client::Runtime::Remove(L, -2);
    return 1;
}

}

void RegisterInstances(Execution::Environment& env)
{
    env.RegisterFunction("gethui", &GetHui);
    env.RegisterFunction("cloneref", &CloneRef);
    env.RegisterFunction("compareinstances", &CompareInstances);
}

}
