#pragma once

#include <Stride/Client/Functions.hpp>

#include <cstdint>
#include <mutex>
#include <string>
#include <vector>

namespace Stride::Bridge::Execution {

class Environment
{
public:
    void RegisterFunction(std::string name, Client::Functions::LuaCFunction fn);
    void ApplyToThread(std::uintptr_t libBase, void* thread) const;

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
