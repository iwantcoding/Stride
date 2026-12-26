#pragma once

#include <Stride/Client/Functions.hpp>

#include <cstdint>
#include <mutex>
#include <string>
#include <vector>

namespace Stride::Bridge::Execution {

enum class FunctionAccess : std::uint8_t
{
    Script,
    Internal
};

inline constexpr char kExecutorEnvironmentRegistryKey[] =
    "__stride_executor_global_environment";
inline constexpr char kRobloxEnvironmentRegistryKey[] =
    "__stride_roblox_global_environment";

class Environment
{
public:
    void RegisterFunction(
        std::string name,
        Client::Functions::LuaCFunction fn,
        FunctionAccess access = FunctionAccess::Script);
    void RegisterFunction(
        std::string name,
        Client::Functions::LuaCFunction fn,
        Client::Functions::LuaContinuation continuation,
        FunctionAccess access = FunctionAccess::Script);
    bool ApplyToThread(
        std::uintptr_t libBase,
        void* thread,
        FunctionAccess access = FunctionAccess::Script) const;

private:
    struct Entry
    {
        std::string name;
        Client::Functions::LuaCFunction fn = nullptr;
        Client::Functions::LuaContinuation continuation = nullptr;
        FunctionAccess access = FunctionAccess::Script;
    };

    mutable std::mutex mutex_;
    std::vector<Entry> entries_;
};

}
