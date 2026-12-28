#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <cstdint>

namespace Stride::Bridge::Library {
namespace {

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
}

}
