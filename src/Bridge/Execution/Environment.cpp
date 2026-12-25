#include <Stride/Bridge/Execution/Environment.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>

#include <utility>

namespace Stride::Bridge::Execution {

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

bool Environment::ApplyToThread(std::uintptr_t libBase, void* thread) const
{
    if (libBase == 0 || thread == nullptr)
    {
        return false;
    }

    const bool capabilitiesSet =
        Client::Runtime::SetThreadCapabilities(thread, 8, ~std::uint64_t{0});

    Client::Runtime::CreateTable(libBase, thread, 0, 0);
    Client::Runtime::CreateTable(libBase, thread, 0, 1);
    Client::Runtime::PushValue(libBase, thread, Client::Runtime::kGlobalsIndex);
    Client::Runtime::SetField(libBase, thread, -2, "__index");
    Client::Runtime::SetMetaTable(libBase, thread, -2);

    Client::Runtime::Replace(libBase, thread, Client::Runtime::kGlobalsIndex);

    std::vector<Entry> snapshot;
    {
        std::lock_guard<std::mutex> lock(mutex_);
        snapshot = entries_;
    }

    const bool executorEnvironmentCreated =
        Client::Runtime::GetField(
            libBase,
            thread,
            Client::Runtime::kRegistryIndex,
            kExecutorEnvironmentRegistryKey) == Client::Runtime::kTypeNil;
    if (executorEnvironmentCreated)
    {
        Client::Runtime::Pop(thread, 1);
        Client::Runtime::CreateTable(libBase, thread, 0, 0);
        Client::Runtime::PushValue(libBase, thread, -1);
        Client::Runtime::SetField(
            libBase,
            thread,
            Client::Runtime::kRegistryIndex,
            kExecutorEnvironmentRegistryKey);
    }

    for (const auto& entry : snapshot)
    {
        Client::Runtime::PushCFunction(libBase, thread, entry.fn, entry.name.c_str());
        Client::Runtime::PushValue(libBase, thread, -1);
        Client::Runtime::SetField(
            libBase,
            thread,
            Client::Runtime::kGlobalsIndex,
            entry.name.c_str());

        if (executorEnvironmentCreated)
        {
            Client::Runtime::PushValue(libBase, thread, -1);
            Client::Runtime::SetField(libBase, thread, -3, entry.name.c_str());
        }
        Client::Runtime::Pop(thread, 1);
    }

    Client::Runtime::Pop(thread, 1);
    return capabilitiesSet;
}

}
