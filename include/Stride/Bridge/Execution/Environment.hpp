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
    using ThreadInitializer = void (*)(
        std::uintptr_t libBase,
        void* thread,
        int executorEnvIndex,
        bool executorEnvironmentCreated);

    static void PushFunction(
        std::uintptr_t libBase,
        void* thread,
        const char* debugName,
        Client::Functions::LuaCFunction fn,
        Client::Functions::LuaContinuation continuation = nullptr);

    void RegisterFunction(
        std::string name,
        Client::Functions::LuaCFunction fn,
        FunctionAccess access = FunctionAccess::Script,
        bool isExecutorClosure = true);
    void RegisterFunction(
        std::string name,
        Client::Functions::LuaCFunction fn,
        Client::Functions::LuaContinuation continuation,
        FunctionAccess access = FunctionAccess::Script,
        bool isExecutorClosure = true);
    void RegisterInitializer(ThreadInitializer initializer);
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
        bool isExecutorClosure = true;
    };

    mutable std::mutex mutex_;
    std::vector<Entry> entries_;
    std::vector<ThreadInitializer> initializers_;
};

}
