#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>

#include <string_view>

namespace Stride::Bridge::Library {

namespace {

constexpr std::string_view kExecutorName = "Stride";
constexpr std::string_view kExecutorVersion = "0.1.0";

int IdentifyExecutor(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    Client::Runtime::PushLString(libBase, L, kExecutorName.data(), kExecutorName.size());
    Client::Runtime::PushLString(libBase, L, kExecutorVersion.data(), kExecutorVersion.size());
    return 2;
}

}

void RegisterMiscellaneous(Execution::Environment& env)
{
    env.RegisterFunction("identifyexecutor", &IdentifyExecutor);
}

}
