#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Runtime/Capabilities.hpp>

#include <cstdint>

namespace Stride::Bridge::Library {

namespace {

int GetThreadIdentity(void* L)
{
    Client::Runtime::PushNumber(L, static_cast<double>(Client::Runtime::GetThreadIdentity(L)));
    return 1;
}

int SetThreadIdentity(void* L)
{
    double identity = 0.0;
    if (Client::Runtime::TryGetNumber(L, 1, identity))
    {
        const auto id = static_cast<std::int32_t>(identity);
        const std::uint64_t capabilities = id >= 8
            ? Client::Runtime::kInternalInitCapabilities
            : (id >= 3 ? Client::Runtime::kScriptCapabilities : 0ULL);
        Client::Runtime::SetThreadCapabilities(L, id, capabilities, GetLibBase());
    }
    return 0;
}

int SetThreadCapabilities(void* L)
{
    const bool ok = Client::Runtime::SetThreadCapabilities(
        L,
        8,
        Client::Runtime::kInternalInitCapabilities,
        GetLibBase());
    Client::Runtime::PushBoolean(L, ok);
    return 1;
}

}

void RegisterReflection(Execution::Environment& env)
{
    env.RegisterFunction("getthreadidentity", &GetThreadIdentity);
    env.RegisterFunction("setthreadidentity", &SetThreadIdentity);
    env.RegisterFunction(
        "setthreadcapabilities",
        &SetThreadCapabilities,
        Execution::FunctionAccess::Internal);
}

}
