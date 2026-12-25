#pragma once

#include <Stride/Client/Functions.hpp>

#include <cstdint>
#include <mutex>
#include <string>
#include <vector>

namespace Stride::Bridge::Execution {

inline constexpr char kExecutorEnvironmentRegistryKey[] =
    "__stride_executor_global_environment";

class Environment
{
public:
    void RegisterFunction(std::string name, Client::Functions::LuaCFunction fn);
    bool ApplyToThread(std::uintptr_t libBase, void* thread) const;

private:
    struct Entry
    {
        std::string name;
        Client::Functions::LuaCFunction fn = nullptr;
    };

    mutable std::mutex mutex_;
    std::vector<Entry> entries_;
};

}
