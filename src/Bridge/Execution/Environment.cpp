#include <Stride/Bridge/Execution/Environment.hpp>

#include <Stride/Bridge/Hooks/HookManager.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <atomic>
#include <cstdint>
#include <utility>

namespace Stride::Bridge::Execution {

namespace {

constexpr std::uintptr_t kMinUserAddress = 0x10000;
constexpr std::uintptr_t kMaxUserAddress = 0x00007FFFFFFFFFFFULL;

std::atomic<std::uintptr_t> gLuaErrorAddress{0};

Client::Functions::LuaCFunction GetTrampolineTarget(void* thread)
{
    if (thread == nullptr)
    {
        return nullptr;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    if (state < kMinUserAddress ||
        state > kMaxUserAddress - Client::Offsets::LuaState::Ci)
    {
        return nullptr;
    }

    const auto callInfo = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Ci);
    if (callInfo < kMinUserAddress ||
        callInfo > kMaxUserAddress - Client::Offsets::CallInfo::Func)
    {
        return nullptr;
    }

    const auto functionSlot = *reinterpret_cast<const std::uintptr_t*>(
        callInfo + Client::Offsets::CallInfo::Func);
    if (functionSlot < kMinUserAddress ||
        functionSlot > kMaxUserAddress - sizeof(std::uintptr_t))
    {
        return nullptr;
    }

    const auto closure = *reinterpret_cast<const std::uintptr_t*>(functionSlot);
    if (closure < kMinUserAddress ||
        closure > kMaxUserAddress - Client::Offsets::CClosure::Upvalues - sizeof(std::uintptr_t))
    {
        return nullptr;
    }

    const auto target = *reinterpret_cast<const std::uintptr_t*>(
        closure + Client::Offsets::CClosure::Upvalues);
    if (target < kMinUserAddress)
    {
        return nullptr;
    }

    return reinterpret_cast<Client::Functions::LuaCFunction>(target);
}

void EnsureEnvironmentGlobal(
    std::uintptr_t libBase,
    void* thread,
    const char* key,
    std::uintptr_t globalStateOffset)
{
    if (Client::Runtime::GetField(libBase, thread, -1, key) != Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(thread, 1);
        return;
    }
    Client::Runtime::Pop(thread, 1);

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto extraSpace = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Userdata);
    if (extraSpace >= kMinUserAddress)
    {
        const auto sharedState = *reinterpret_cast<const std::uintptr_t*>(
            extraSpace + Client::Offsets::RobloxExtraSpace::SharedState);
        if (sharedState >= kMinUserAddress)
        {
            const auto scriptGlobalState = *reinterpret_cast<const std::uintptr_t*>(
                sharedState + Client::Offsets::ExtraSpaceSharedState::GlobalScriptState);
            if (scriptGlobalState >= kMinUserAddress)
            {
                const auto pushWeakRef =
                    Client::Functions::Resolve<Client::Functions::PushWeakObjectRefFn>(
                        libBase,
                        Client::Functions::Luau::PushWeakObjectRef);
                pushWeakRef(
                    reinterpret_cast<void*>(scriptGlobalState + globalStateOffset),
                    thread);
                std::int32_t pushedType = 0;
                if (Client::Runtime::TryGetValueType(thread, -1, pushedType) &&
                    pushedType != Client::Runtime::kTypeNil)
                {
                    Client::Runtime::SetField(libBase, thread, -2, key);
                    return;
                }
                Client::Runtime::Pop(thread, 1);
            }
        }
    }

    Client::Runtime::CreateTable(libBase, thread, 0, 0);
    Client::Runtime::SetField(libBase, thread, -2, key);
}

}

extern "C" int StrideInvokeRegisteredCFunction(void* thread)
{
    const auto target = GetTrampolineTarget(thread);
    if (target == nullptr)
    {
        return 0;
    }
    return target(thread);
}

extern "C" std::uintptr_t StrideGetLuaErrorAddress()
{
    return gLuaErrorAddress.load(std::memory_order_acquire);
}

extern "C" int StrideRegisteredCFunctionStub(void* thread);

// luau is a dummy, lua_error throws a C++ exception so we need to this 
#if defined(__x86_64__)
asm(
    ".text\n"
    ".globl StrideRegisteredCFunctionStub\n"
    ".type StrideRegisteredCFunctionStub, @function\n"
    "StrideRegisteredCFunctionStub:\n"
    "    push %rdi\n"
    "    call StrideInvokeRegisteredCFunction@PLT\n"
    "    cmp $-2, %eax\n"
    "    je .L_stride_throw_lua_error\n"
    "    pop %rdi\n"
    "    ret\n"
    ".L_stride_throw_lua_error:\n"
    "    call StrideGetLuaErrorAddress@PLT\n"
    "    pop %rdi\n"
    "    jmp *%rax\n"
    ".size StrideRegisteredCFunctionStub, .-StrideRegisteredCFunctionStub\n"
);
#else
#error "StrideRegisteredCFunctionStub requires x86_64"
#endif

void Environment::PushFunction(
    std::uintptr_t libBase,
    void* thread,
    const char* debugName,
    Client::Functions::LuaCFunction fn,
    Client::Functions::LuaContinuation continuation)
{
    Client::Runtime::PushLightUserdata(thread, reinterpret_cast<void*>(fn));
    Client::Runtime::PushCClosure(
        libBase,
        thread,
        &StrideRegisteredCFunctionStub,
        debugName,
        continuation,
        1);
}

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

void Environment::RegisterInitializer(ThreadInitializer initializer)
{
    if (initializer == nullptr)
    {
        return;
    }

    std::lock_guard<std::mutex> lock(mutex_);
    for (const auto existing : initializers_)
    {
        if (existing == initializer)
        {
            return;
        }
    }
    initializers_.push_back(initializer);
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

    gLuaErrorAddress.store(libBase + Client::Functions::Luau::lua_error, std::memory_order_release);

    const int robloxEnvironmentType = Client::Runtime::GetField(
        libBase,
        thread,
        Client::Runtime::kRegistryIndex,
        kRobloxEnvironmentRegistryKey);
    if (robloxEnvironmentType == Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(thread, 1);
        Client::Runtime::PushValue(libBase, thread, Client::Runtime::kGlobalsIndex);
        EnsureEnvironmentGlobal(libBase, thread, "_G", Client::Offsets::GlobalScriptState::GlobalTable);
        EnsureEnvironmentGlobal(libBase, thread, "shared", Client::Offsets::GlobalScriptState::SharedTable);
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
        EnsureEnvironmentGlobal(libBase, thread, "_G", Client::Offsets::GlobalScriptState::GlobalTable);
        EnsureEnvironmentGlobal(libBase, thread, "shared", Client::Offsets::GlobalScriptState::SharedTable);
        Client::Runtime::Pop(thread, 1);
    }

    std::vector<Entry> snapshot;
    std::vector<ThreadInitializer> initSnapshot;
    {
        std::lock_guard<std::mutex> lock(mutex_);
        snapshot = entries_;
        initSnapshot = initializers_;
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

        Client::Runtime::PushLightUserdata(thread, reinterpret_cast<void*>(entry.fn));
        Client::Runtime::PushCClosure(
            libBase,
            thread,
            &StrideRegisteredCFunctionStub,
            entry.name.c_str(),
            entry.continuation,
            1);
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

    for (const auto initializer : initSnapshot)
    {
        const int executorEnvIndex = executorEnvironmentCreated
            ? Client::Runtime::GetTop(thread)
            : 0;
        initializer(libBase, thread, executorEnvIndex, executorEnvironmentCreated);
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
