#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

namespace Stride::Bridge::Library {
namespace {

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

    Client::Runtime::GetField(
        libBase,
        L,
        Client::Runtime::kRegistryIndex,
        Execution::kRobloxEnvironmentRegistryKey);
    return 1;
}

}

void RegisterEnvironment(Execution::Environment& env)
{
    env.RegisterFunction("getgenv", &GetGenv);
    env.RegisterFunction("getrenv", &GetRenv);
}

}
