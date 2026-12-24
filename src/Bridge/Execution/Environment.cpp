#include <Stride/Bridge/Execution/Environment.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>

#include <utility>

namespace Stride::Bridge::Execution {

namespace {

constexpr const char* kEnvRegistryKey = "__stride_env";

}

void Environment::RegisterFunction(std::string name, Client::Functions::LuaCFunction fn)
{
    if (name.empty() || fn == nullptr)
    {
        return;
    }

    std::lock_guard<std::mutex> lock(mutex_);
    for (auto& entry : entries_)
    {
        if (entry.name == name)
        {
            entry.fn = fn;
            return;
        }
    }
    entries_.push_back(Entry{.name = std::move(name), .fn = fn});
}

void Environment::ApplyToThread(std::uintptr_t libBase, void* thread) const
{
    if (libBase == 0 || thread == nullptr)
    {
        return;
    }

    Client::Runtime::SetThreadIdentity(thread, 4);
    
    const int type = Client::Runtime::GetField(libBase, thread, Client::Runtime::kRegistryIndex, kEnvRegistryKey);
    if (type == Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(thread, 1);

        Client::Runtime::CreateTable(libBase, thread, 0, 0);
        Client::Runtime::CreateTable(libBase, thread, 0, 1);
        Client::Runtime::PushValue(libBase, thread, Client::Runtime::kGlobalsIndex);
        Client::Runtime::SetField(libBase, thread, -2, "__index");
        Client::Runtime::SetMetaTable(libBase, thread, -2);

        Client::Runtime::PushValue(libBase, thread, -1);
        Client::Runtime::SetField(libBase, thread, Client::Runtime::kRegistryIndex, kEnvRegistryKey);
    }

    Client::Runtime::Replace(libBase, thread, Client::Runtime::kGlobalsIndex);

    std::vector<Entry> snapshot;
    {
        std::lock_guard<std::mutex> lock(mutex_);
        snapshot = entries_;
    }

    for (const auto& entry : snapshot)
    {
        Client::Runtime::PushCFunction(libBase, thread, entry.fn, entry.name.c_str());
        Client::Runtime::SetField(libBase, thread, Client::Runtime::kGlobalsIndex, entry.name.c_str());
    }
}

}
