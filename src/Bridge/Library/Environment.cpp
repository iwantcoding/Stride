#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <cstdint>

namespace Stride::Bridge::Library {
namespace {

constexpr char kRenvViewRegistryKey[] = "__stride_renv_view";
constexpr std::uintptr_t kMinUserAddress = 0x10000;

void SetGlobalScriptStateField(
    std::uintptr_t libBase,
    void* thread,
    const char* key,
    std::uintptr_t globalStateOffset)
{
    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto extraSpace = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Userdata);
    if (extraSpace >= kMinUserAddress)
    {
        const auto sharedState = *reinterpret_cast<const std::uintptr_t*>(
            extraSpace + Client::Offsets::RobloxExtraSpace::SharedState);
        if (sharedState >= kMinUserAddress)
        {
            const auto scriptGlobalState = *reinterpret_cast<const std::uintptr_t*>(
                sharedState + Client::Offsets::ExtraSpaceSharedState::GlobalScriptState);
            if (scriptGlobalState >= kMinUserAddress)
            {
                const auto pushWeakRef =
                    Client::Functions::Resolve<Client::Functions::PushWeakObjectRefFn>(
                        libBase,
                        Client::Functions::Luau::PushWeakObjectRef);
                pushWeakRef(
                    reinterpret_cast<void*>(scriptGlobalState + globalStateOffset),
                    thread);
                std::int32_t pushedType = 0;
                if (Client::Runtime::TryGetValueType(thread, -1, pushedType) &&
                    pushedType != Client::Runtime::kTypeNil)
                {
                    Client::Runtime::SetField(libBase, thread, -2, key);
                    return;
                }
                Client::Runtime::Pop(thread, 1);
            }
        }
    }

    Client::Runtime::CreateTable(libBase, thread, 0, 0);
    Client::Runtime::SetField(libBase, thread, -2, key);
}

int GetGenv(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0)
    {
        Diagnostics::Error("getgenv: No base available");
        return 0;
    }

    const int valueType = Client::Runtime::GetField(
        libBase,
        L,
        Client::Runtime::kRegistryIndex,
        Execution::kExecutorEnvironmentRegistryKey);
    if (valueType != Client::Runtime::kTypeNil)
    {
        return 1;
    }

    Client::Runtime::Pop(L, 1);
    Client::Runtime::CreateTable(libBase, L, 0, 0);
    Client::Runtime::PushValue(libBase, L, -1);
    Client::Runtime::SetField(
        libBase,
        L,
        Client::Runtime::kRegistryIndex,
        Execution::kExecutorEnvironmentRegistryKey);
    return 1;
}

int GetRenv(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0)
    {
        Diagnostics::Error("getrenv: No base available");
        return 0;
    }

    const int viewType = Client::Runtime::GetField(
        libBase,
        L,
        Client::Runtime::kRegistryIndex,
        kRenvViewRegistryKey);
    if (viewType != Client::Runtime::kTypeNil)
    {
        return 1;
    }

    Client::Runtime::Pop(L, 1);
    Client::Runtime::CreateTable(libBase, L, 0, 2);
    SetGlobalScriptStateField(libBase, L, "_G", Client::Offsets::GlobalScriptState::GlobalTable);
    SetGlobalScriptStateField(libBase, L, "shared", Client::Offsets::GlobalScriptState::SharedTable);

    Client::Runtime::CreateTable(libBase, L, 0, 1);
    Client::Runtime::GetField(
        libBase,
        L,
        Client::Runtime::kRegistryIndex,
        Execution::kRobloxEnvironmentRegistryKey);
    Client::Runtime::SetField(libBase, L, -2, "__index");
    Client::Runtime::SetMetaTable(libBase, L, -2);

    Client::Runtime::PushValue(libBase, L, -1);
    Client::Runtime::SetField(
        libBase,
        L,
        Client::Runtime::kRegistryIndex,
        kRenvViewRegistryKey);
    return 1;
}

}

void RegisterEnvironment(Execution::Environment& env)
{
    env.RegisterFunction("getgenv", &GetGenv);
    env.RegisterFunction("getrenv", &GetRenv);
}

}
