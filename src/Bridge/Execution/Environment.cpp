#include <Stride/Bridge/Execution/Environment.hpp>

#include <Stride/Bridge/Hooks/HookManager.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <utility>

namespace Stride::Bridge::Execution {

void Environment::RegisterFunction(
    std::string name,
    Client::Functions::LuaCFunction fn,
    FunctionAccess access)
{
    RegisterFunction(std::move(name), fn, nullptr, access);
}

void Environment::RegisterFunction(
    std::string name,
    Client::Functions::LuaCFunction fn,
    Client::Functions::LuaContinuation continuation,
    FunctionAccess access)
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
            entry.continuation = continuation;
            entry.access = access;
            return;
        }
    }
    entries_.push_back(Entry{
        .name = std::move(name),
        .fn = fn,
        .continuation = continuation,
        .access = access});
}

bool Environment::ApplyToThread(
    std::uintptr_t libBase,
    void* thread,
    FunctionAccess access) const
{
    if (libBase == 0 || thread == nullptr)
    {
        return false;
    }

    const int robloxEnvironmentType = Client::Runtime::GetField(
        libBase,
        thread,
        Client::Runtime::kRegistryIndex,
        kRobloxEnvironmentRegistryKey);
    if (robloxEnvironmentType == Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(thread, 1);
        Client::Runtime::PushValue(libBase, thread, Client::Runtime::kGlobalsIndex);
        Client::Runtime::PushValue(libBase, thread, -1);
        Client::Runtime::SetField(
            libBase,
            thread,
            Client::Runtime::kRegistryIndex,
            kRobloxEnvironmentRegistryKey);
        Client::Runtime::Pop(thread, 1);
    }
    else
    {
        Client::Runtime::Pop(thread, 1);
    }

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

        Client::Runtime::CreateTable(libBase, thread, 0, 1);
        Client::Runtime::GetField(
            libBase,
            thread,
            Client::Runtime::kRegistryIndex,
            kRobloxEnvironmentRegistryKey);
        Client::Runtime::SetField(libBase, thread, -2, "__index");
        Client::Runtime::SetMetaTable(libBase, thread, -2);
    }

    Client::Runtime::CreateTable(libBase, thread, 0, 0);
    Client::Runtime::CreateTable(libBase, thread, 0, 1);
    Client::Runtime::PushValue(libBase, thread, -3);
    Client::Runtime::SetField(libBase, thread, -2, "__index");
    Client::Runtime::SetMetaTable(libBase, thread, -2);

    Client::Runtime::PushValue(libBase, thread, -1);
    Client::Runtime::SetField(libBase, thread, -2, "_G");
    Client::Runtime::Replace(libBase, thread, Client::Runtime::kGlobalsIndex);

    for (const auto& entry : snapshot)
    {
        if (entry.access == FunctionAccess::Internal && access != FunctionAccess::Internal)
        {
            continue;
        }

        if (entry.continuation != nullptr)
        {
            Client::Runtime::PushCClosure(
                libBase,
                thread,
                entry.fn,
                entry.name.c_str(),
                entry.continuation);
        }
        else
        {
            Client::Runtime::PushCFunction(libBase, thread, entry.fn, entry.name.c_str());
        }
        Client::Runtime::PushValue(libBase, thread, -1);
        Client::Runtime::SetField(
            libBase,
            thread,
            Client::Runtime::kGlobalsIndex,
            entry.name.c_str());

        if (executorEnvironmentCreated && entry.access == FunctionAccess::Script)
        {
            Client::Runtime::PushValue(libBase, thread, -1);
            Client::Runtime::SetField(libBase, thread, -3, entry.name.c_str());
        }
        Client::Runtime::Pop(thread, 1);
    }

    Client::Runtime::Pop(thread, 1);
    if (!Hooks::InstallRequestedHooks(libBase, thread))
    {
        Diagnostics::Error("bridge: failed to install requested namecall hooks");
        return false;
    }

    return true;
}

}
