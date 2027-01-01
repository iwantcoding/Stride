#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Bridge/Compilation/Compiler.hpp>
#include <Stride/Bridge/Compilation/Encoder.hpp>
#include <Stride/Bridge/LuauExecution.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/BuildProfile.hpp>
#include <Stride/Client/Runtime/Capabilities.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Runtime/Structs.hpp>

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <mutex>
#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>

namespace Stride::Bridge::Library {

namespace {

constexpr char kHookOriginalsRegistryKey[] = "__stride_hook_originals";
constexpr char kHookPinsRegistryKey[] = "__stride_hook_pins";
constexpr std::uintptr_t kMinUserAddress = 0x10000;

struct OriginalClosureSnapshot
{
    bool isCClosure = false;
    std::uintptr_t env = 0;
    std::uint8_t stackSize = 0;
    std::uint8_t nUpvalues = 0;
    std::uintptr_t proto = 0;
    std::uintptr_t debugName = 0;
    std::uintptr_t continuation = 0;
    std::uintptr_t function = 0;
    std::vector<Client::Runtime::Luau::TValue> upvalues;
};

std::mutex gHookStateMutex;
std::unordered_map<std::uintptr_t, OriginalClosureSnapshot> gHookSnapshots;
std::unordered_map<std::uintptr_t, std::uintptr_t> gHookedCTargets;

[[nodiscard]] bool WouldCreateHookCycleLocked(
    std::uintptr_t targetClosure,
    std::uintptr_t hookClosure) noexcept
{
    std::uintptr_t current = hookClosure;
    for (int depth = 0; depth < 64 && current >= kMinUserAddress; ++depth)
    {
        if (current == targetClosure)
        {
            return true;
        }
        const auto it = gHookedCTargets.find(current);
        if (it == gHookedCTargets.end())
        {
            return false;
        }
        current = it->second;
    }
    return true;
}

int ThrowLuauError(std::uintptr_t libBase, void* L, std::string_view message)
{
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return Client::Runtime::kThrowErrorSentinel;
}

std::uintptr_t GetStackClosureAddress(void* L, int idx)
{
    const int top = Client::Runtime::GetTop(L);
    const int absoluteIndex = idx > 0 ? idx : top + idx + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        return 0;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(L);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Base);
    if (base < kMinUserAddress)
    {
        return 0;
    }

    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) *
        sizeof(Client::Runtime::Luau::TValue);
    return *reinterpret_cast<const std::uintptr_t*>(slot);
}

void FormatClosureKey(std::uintptr_t closure, char (&buffer)[32])
{
    std::snprintf(buffer, sizeof(buffer), "%p", reinterpret_cast<void*>(closure));
}

void SetRegistryHookEntry(
    std::uintptr_t libBase,
    void* L,
    const char* tableKey,
    std::uintptr_t targetClosure,
    int valueIndex)
{
    const int absValueIndex = valueIndex > 0
        ? valueIndex
        : Client::Runtime::GetTop(L) + valueIndex + 1;

    if (Client::Runtime::GetField(
            libBase,
            L,
            Client::Runtime::kRegistryIndex,
            tableKey) == Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(L, 1);
        Client::Runtime::CreateTable(libBase, L, 0, 0);
        Client::Runtime::PushValue(libBase, L, -1);
        Client::Runtime::SetField(
            libBase,
            L,
            Client::Runtime::kRegistryIndex,
            tableKey);
    }

    char key[32]{};
    FormatClosureKey(targetClosure, key);
    if (absValueIndex <= 0)
    {
        Client::Runtime::PushNil(libBase, L);
        Client::Runtime::SetField(libBase, L, -2, key);
        Client::Runtime::Pop(L, 1);
        return;
    }

    if (std::strcmp(tableKey, kHookPinsRegistryKey) == 0)
    {
        if (Client::Runtime::GetField(libBase, L, -1, key) != Client::Offsets::TValue::Table)
        {
            Client::Runtime::Pop(L, 1);
            Client::Runtime::CreateTable(libBase, L, 2, 0);
            Client::Runtime::PushValue(libBase, L, -1);
            Client::Runtime::SetField(libBase, L, -3, key);
        }

        // Keep prior pins alive until restorefunction so an active trampoline cannot be GC'd mid-call.
        int count = 0;
        Client::Runtime::PushNil(libBase, L);
        while (Client::Runtime::Next(libBase, L, -2) != 0)
        {
            ++count;
            Client::Runtime::Pop(L, 1);
        }
        Client::Runtime::PushValue(libBase, L, absValueIndex);
        Client::Runtime::RawSetI(libBase, L, -2, count + 1);
        Client::Runtime::Pop(L, 2);
        return;
    }

    Client::Runtime::PushValue(libBase, L, absValueIndex);
    Client::Runtime::SetField(libBase, L, -2, key);
    Client::Runtime::Pop(L, 1);
}

OriginalClosureSnapshot CaptureClosureSnapshot(std::uintptr_t closure, bool isCClosure)
{
    OriginalClosureSnapshot snapshot{};
    snapshot.isCClosure = isCClosure;
    snapshot.env = *reinterpret_cast<const std::uintptr_t*>(
        closure + Client::Offsets::Closure::Env);
    snapshot.stackSize = *reinterpret_cast<const std::uint8_t*>(
        closure + Client::Offsets::Closure::StackSize);
    snapshot.nUpvalues = *reinterpret_cast<const std::uint8_t*>(
        closure + Client::Offsets::Closure::NUpvalues);

    const std::uintptr_t upvaluesOffset = isCClosure
        ? Client::Offsets::CClosure::Upvalues
        : Client::Offsets::LuauClosure::Uprefs;

    if (isCClosure)
    {
        snapshot.debugName = *reinterpret_cast<const std::uintptr_t*>(
            closure + Client::Offsets::CClosure::DebugName);
        snapshot.continuation = *reinterpret_cast<const std::uintptr_t*>(
            closure + Client::Offsets::CClosure::Continuation);
        snapshot.function = *reinterpret_cast<const std::uintptr_t*>(
            closure + Client::Offsets::CClosure::F);
    }
    else
    {
        snapshot.proto = *reinterpret_cast<const std::uintptr_t*>(
            closure + Client::Offsets::LuauClosure::Prototype);
    }

    if (snapshot.nUpvalues > 0)
    {
        snapshot.upvalues.resize(snapshot.nUpvalues);
        std::memcpy(
            snapshot.upvalues.data(),
            reinterpret_cast<const void*>(closure + upvaluesOffset),
            static_cast<std::size_t>(snapshot.nUpvalues) * sizeof(Client::Runtime::Luau::TValue));
    }
    return snapshot;
}

void RestoreClosureSnapshot(std::uintptr_t closure, const OriginalClosureSnapshot& snapshot)
{
    *reinterpret_cast<std::uintptr_t*>(closure + Client::Offsets::Closure::Env) = snapshot.env;
    *reinterpret_cast<std::uint8_t*>(closure + Client::Offsets::Closure::StackSize) = snapshot.stackSize;
    *reinterpret_cast<std::uint8_t*>(closure + Client::Offsets::Closure::NUpvalues) = snapshot.nUpvalues;

    const std::uintptr_t upvaluesOffset = snapshot.isCClosure
        ? Client::Offsets::CClosure::Upvalues
        : Client::Offsets::LuauClosure::Uprefs;

    if (snapshot.isCClosure)
    {
        *reinterpret_cast<std::uintptr_t*>(closure + Client::Offsets::CClosure::DebugName) =
            snapshot.debugName;
        *reinterpret_cast<std::uintptr_t*>(closure + Client::Offsets::CClosure::Continuation) =
            snapshot.continuation;
        *reinterpret_cast<std::uintptr_t*>(closure + Client::Offsets::CClosure::F) =
            snapshot.function;
    }
    else
    {
        *reinterpret_cast<std::uintptr_t*>(closure + Client::Offsets::LuauClosure::Prototype) =
            snapshot.proto;
    }

    if (!snapshot.upvalues.empty())
    {
        std::memcpy(
            reinterpret_cast<void*>(closure + upvaluesOffset),
            snapshot.upvalues.data(),
            snapshot.upvalues.size() * sizeof(Client::Runtime::Luau::TValue));
    }
}

int HookedCClosureContinuation(void* L, int)
{
    return Client::Runtime::GetTop(L);
}

bool BuildLuauHookTrampoline(
    std::uintptr_t libBase,
    void* L,
    std::uintptr_t targetClosure,
    std::uintptr_t hookClosure,
    int hookIndex,
    std::uintptr_t& outInnerProto)
{
    static const std::vector<char> encodedBytecode = [libBase]() {
        ExecutionRequest request;
        request.chunkName = "hook_trampoline";
        request.source = "return function(...) local f = 'STRIDE_HOOK'; return f(...) end";
        request.options.minBytecodeSize = 0;
        request.options.optimizationLevel = 1;
        auto compiled = Compilation::CompileSource(request);
        if (!compiled.success)
        {
            return std::vector<char>{};
        }
        const auto profile = Client::Runtime::CreateBuildProfile(libBase);
        if (!Compilation::EncodeForClient(compiled.bytecode, profile))
        {
            return std::vector<char>{};
        }
        return compiled.bytecode;
    }();

    if (encodedBytecode.empty())
    {
        return false;
    }

    Client::Runtime::PushValue(libBase, L, Client::Runtime::kGlobalsIndex);
    const int envIndex = Client::Runtime::GetTop(L);
    const int loadStatus = Client::Runtime::LoadBytecode(
        libBase,
        L,
        "hook_trampoline",
        encodedBytecode.data(),
        encodedBytecode.size(),
        envIndex);
    if (loadStatus != 0)
    {
        Client::Runtime::Pop(L, 2);
        return false;
    }

    const std::uintptr_t mainClosure = GetStackClosureAddress(L, -1);
    if (mainClosure < kMinUserAddress)
    {
        Client::Runtime::Pop(L, 2);
        return false;
    }

    const auto mainProto = *reinterpret_cast<const std::uintptr_t*>(
        mainClosure + Client::Offsets::LuauClosure::Prototype);
    const auto childCount = *reinterpret_cast<const std::int32_t*>(
        mainProto + Client::Offsets::LuauPrototype::SizeChildPrototypes);
    const auto children = *reinterpret_cast<const std::uintptr_t*>(
        mainProto + Client::Offsets::LuauPrototype::ChildPrototypes);
    if (childCount < 1 || children < kMinUserAddress)
    {
        Client::Runtime::Pop(L, 2);
        return false;
    }

    const auto innerProto = *reinterpret_cast<const std::uintptr_t*>(children);
    const auto constants = *reinterpret_cast<const std::uintptr_t*>(
        innerProto + Client::Offsets::LuauPrototype::Constants);
    if (innerProto < kMinUserAddress || constants < kMinUserAddress)
    {
        Client::Runtime::Pop(L, 2);
        return false;
    }

    auto* const k0 = reinterpret_cast<Client::Runtime::Luau::TValue*>(constants);
    k0->value = hookClosure;
    k0->extra = 0;
    k0->tt = Client::Offsets::TValue::Function;

    *reinterpret_cast<const std::uint64_t**>(
        innerProto + Client::Offsets::LuauPrototype::Userdata) =
        &Client::Runtime::kInternalInitCapabilities;

    Client::Runtime::CreateTable(libBase, L, 2, 0);
    Client::Runtime::PushValue(libBase, L, -2);
    Client::Runtime::RawSetI(libBase, L, -2, 1);
    Client::Runtime::PushValue(libBase, L, hookIndex);
    Client::Runtime::RawSetI(libBase, L, -2, 2);
    SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, targetClosure, -1);

    Client::Runtime::Pop(L, 3);
    outInnerProto = innerProto;
    return true;
}

int HookedCClosureMissingError(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0 || L == nullptr)
    {
        return 0;
    }

    constexpr std::string_view message = "hookfunction: missing hooked C closure target";
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    const auto luaError = Client::Functions::Resolve<void (*)(void*)>(
        libBase,
        Client::Functions::Luau::lua_error);
    luaError(L);
    return 0;
}

}

extern "C" std::uintptr_t StridePrepareHookedCClosureCall(void* L, int* outNargs)
{
    const std::uintptr_t libBase = GetLibBase();
    const auto state = reinterpret_cast<std::uintptr_t>(L);
    const auto callInfo = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Ci);
    const auto funcSlot = *reinterpret_cast<const std::uintptr_t*>(
        callInfo + Client::Offsets::CallInfo::Func);
    const auto targetClosure = *reinterpret_cast<const std::uintptr_t*>(funcSlot);

    std::uintptr_t hookClosure = 0;
    {
        std::lock_guard lock(gHookStateMutex);
        const auto it = gHookedCTargets.find(targetClosure);
        if (it != gHookedCTargets.end())
        {
            hookClosure = it->second;
        }
    }

    if (hookClosure < kMinUserAddress)
    {
        *outNargs = 0;
        return reinterpret_cast<std::uintptr_t>(&HookedCClosureMissingError);
    }

    const int nargs = Client::Runtime::GetTop(L);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Base);
    auto* const topAddr = reinterpret_cast<std::uintptr_t*>(
        state + Client::Offsets::LuaState::Top);
    if (nargs > 0)
    {
        std::memmove(
            reinterpret_cast<void*>(base + sizeof(Client::Runtime::Luau::TValue)),
            reinterpret_cast<const void*>(base),
            static_cast<std::size_t>(nargs) * sizeof(Client::Runtime::Luau::TValue));
    }
    auto* const slot0 = reinterpret_cast<Client::Runtime::Luau::TValue*>(base);
    slot0->value = hookClosure;
    slot0->extra = 0;
    slot0->tt = Client::Offsets::TValue::Function;
    *topAddr += sizeof(Client::Runtime::Luau::TValue);

    *outNargs = nargs;
    return libBase + Client::Functions::Luau::lua_callyieldable;
}

extern "C" int StrideHookedCClosureStub(void* L);

#if defined(__x86_64__)
asm(
    ".text\n"
    ".globl StrideHookedCClosureStub\n"
    ".type StrideHookedCClosureStub, @function\n"
    "StrideHookedCClosureStub:\n"
    "    sub $24, %rsp\n"
    "    mov %rdi, (%rsp)\n"
    "    lea 8(%rsp), %rsi\n"
    "    call StridePrepareHookedCClosureCall@PLT\n"
    "    mov (%rsp), %rdi\n"
    "    mov 8(%rsp), %esi\n"
    "    mov $-1, %edx\n"
    "    add $24, %rsp\n"
    "    jmp *%rax\n"
    ".size StrideHookedCClosureStub, .-StrideHookedCClosureStub\n"
);
#else
#error "StrideHookedCClosureStub requires x86_64"
#endif

namespace {

int HookFunction(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string error;
    if (!TryHookClosure(libBase, L, 1, 2, "hookfunction", error))
    {
        return ThrowLuauError(libBase, L, error);
    }

    return 1;
}

int RestoreFunction(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    bool isCClosure = false;
    if (!Client::Runtime::TryGetClosureType(L, 1, isCClosure))
    {
        return ThrowLuauError(libBase, L, "bad argument #1 to 'restorefunction' (function expected)");
    }

    const std::uintptr_t targetClosure = GetStackClosureAddress(L, 1);
    OriginalClosureSnapshot snapshot{};
    {
        std::lock_guard lock(gHookStateMutex);
        const auto found = gHookSnapshots.find(targetClosure);
        if (found == gHookSnapshots.end())
        {
            return ThrowLuauError(libBase, L, "restorefunction: function is not hooked");
        }
        snapshot = std::move(found->second);
        gHookSnapshots.erase(found);
        gHookedCTargets.erase(targetClosure);
    }

    RestoreClosureSnapshot(targetClosure, snapshot);
    SetRegistryHookEntry(libBase, L, kHookOriginalsRegistryKey, targetClosure, 0);
    SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, targetClosure, 0);
    return 0;
}

}

void RegisterHookFunction(Execution::Environment& env)
{
    env.RegisterFunction("hookfunction", &HookFunction);
    env.RegisterFunction("restorefunction", &RestoreFunction);
}

bool TryHookClosure(
    std::uintptr_t libBase,
    void* L,
    int targetIndex,
    int hookIndex,
    std::string_view callerName,
    std::string& outError)
{
    if (L == nullptr || libBase == 0)
    {
        outError = std::string(callerName) + ": invalid state";
        return false;
    }

    const int top = Client::Runtime::GetTop(L);
    const int absTarget = targetIndex > 0 ? targetIndex : top + targetIndex + 1;
    const int absHook = hookIndex > 0 ? hookIndex : top + hookIndex + 1;

    bool targetIsC = false;
    bool hookIsC = false;
    if (!Client::Runtime::TryGetClosureType(L, absTarget, targetIsC))
    {
        outError = "bad argument #1 to '" + std::string(callerName) + "' (function expected)";
        return false;
    }
    if (!Client::Runtime::TryGetClosureType(L, absHook, hookIsC))
    {
        outError = "bad argument #2 to '" + std::string(callerName) + "' (function expected)";
        return false;
    }

    const std::uintptr_t targetClosure = GetStackClosureAddress(L, absTarget);
    const std::uintptr_t hookClosure = GetStackClosureAddress(L, absHook);
    if (targetClosure < kMinUserAddress || hookClosure < kMinUserAddress)
    {
        outError = std::string(callerName) + ": invalid closure pointer";
        return false;
    }

    if (targetClosure == hookClosure)
    {
        return Client::Runtime::TryCloneClosure(libBase, L, absTarget);
    }

    if (!Client::Runtime::TryCloneClosure(libBase, L, absTarget))
    {
        outError = std::string(callerName) + ": failed to clone target closure";
        return false;
    }
    const int oldCloneIndex = Client::Runtime::GetTop(L);
    const std::uintptr_t oldCloneClosure = GetStackClosureAddress(L, oldCloneIndex);
    PropagateClonedClosureHook(libBase, L, targetClosure, oldCloneClosure);

    bool isFirstHook = false;
    std::uint8_t targetCapacity = 0;
    {
        std::lock_guard lock(gHookStateMutex);
        auto existing = gHookSnapshots.find(targetClosure);
        if (existing == gHookSnapshots.end())
        {
            OriginalClosureSnapshot firstSnapshot = CaptureClosureSnapshot(targetClosure, targetIsC);
            targetCapacity = firstSnapshot.nUpvalues;
            gHookSnapshots.emplace(targetClosure, std::move(firstSnapshot));
            isFirstHook = true;
        }
        else
        {
            targetCapacity = existing->second.nUpvalues;
        }
    }
    if (isFirstHook)
    {
        SetRegistryHookEntry(libBase, L, kHookOriginalsRegistryKey, targetClosure, oldCloneIndex);
    }

    const auto hookNUpvalues = *reinterpret_cast<const std::uint8_t*>(
        hookClosure + Client::Offsets::Closure::NUpvalues);

    if (!targetIsC && !hookIsC && hookNUpvalues <= targetCapacity)
    {
        std::lock_guard lock(gHookStateMutex);
        gHookedCTargets.erase(targetClosure);
        const OriginalClosureSnapshot hookSnapshot = CaptureClosureSnapshot(hookClosure, false);
        RestoreClosureSnapshot(targetClosure, hookSnapshot);
        SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, targetClosure, absHook);
    }
    else if (!targetIsC)
    {
        std::uintptr_t innerProto = 0;
        if (!BuildLuauHookTrampoline(libBase, L, targetClosure, hookClosure, absHook, innerProto))
        {
            Client::Runtime::Pop(L, 1);
            outError = std::string(callerName) + ": failed to build Luau trampoline";
            return false;
        }
        std::lock_guard lock(gHookStateMutex);
        gHookedCTargets.erase(targetClosure);
        *reinterpret_cast<std::uintptr_t*>(
            targetClosure + Client::Offsets::LuauClosure::Prototype) = innerProto;
        *reinterpret_cast<std::uint8_t*>(
            targetClosure + Client::Offsets::Closure::StackSize) =
            *reinterpret_cast<const std::uint8_t*>(
                innerProto + Client::Offsets::LuauPrototype::MaxStackSize);
        *reinterpret_cast<std::uint8_t*>(
            targetClosure + Client::Offsets::Closure::NUpvalues) = 0;
    }
    else if (hookIsC && hookNUpvalues <= targetCapacity)
    {
        {
            std::lock_guard lock(gHookStateMutex);
            gHookedCTargets.erase(targetClosure);
        }
        const OriginalClosureSnapshot hookSnapshot = CaptureClosureSnapshot(hookClosure, true);
        RestoreClosureSnapshot(targetClosure, hookSnapshot);
        SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, targetClosure, absHook);
        PropagateClonedClosureHook(libBase, L, hookClosure, targetClosure);
    }
    else
    {
        {
            std::lock_guard lock(gHookStateMutex);
            if (WouldCreateHookCycleLocked(targetClosure, hookClosure))
            {
                Client::Runtime::Pop(L, 1);
                outError = std::string(callerName) + ": recursive C hook cycle detected";
                return false;
            }
            gHookedCTargets[targetClosure] = hookClosure;
        }
        SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, targetClosure, absHook);
        *reinterpret_cast<std::uintptr_t*>(
            targetClosure + Client::Offsets::CClosure::Continuation) =
            reinterpret_cast<std::uintptr_t>(&HookedCClosureContinuation);
        *reinterpret_cast<std::uintptr_t*>(
            targetClosure + Client::Offsets::CClosure::F) =
            reinterpret_cast<std::uintptr_t>(&StrideHookedCClosureStub);
        *reinterpret_cast<std::uint8_t*>(
            targetClosure + Client::Offsets::Closure::NUpvalues) = 0;
    }

    return true;
}

void PropagateClonedClosureHook(
    std::uintptr_t libBase,
    void* L,
    std::uintptr_t sourceClosure,
    std::uintptr_t clonedClosure)
{
    if (libBase == 0 ||
        L == nullptr ||
        sourceClosure < kMinUserAddress ||
        clonedClosure < kMinUserAddress)
    {
        return;
    }

    std::uintptr_t hookedTarget = 0;
    {
        std::lock_guard lock(gHookStateMutex);
        const auto it = gHookedCTargets.find(sourceClosure);
        if (it == gHookedCTargets.end())
        {
            return;
        }
        hookedTarget = it->second;
        if (hookedTarget < kMinUserAddress ||
            WouldCreateHookCycleLocked(clonedClosure, hookedTarget))
        {
            return;
        }
        gHookedCTargets[clonedClosure] = hookedTarget;
    }

    // Pin the forwarded hook closure under the clone so unhooking the original cannot GC it.
    Client::Runtime::PushGcObject(L, hookedTarget, Client::Offsets::TValue::Function);
    SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, clonedClosure, -1);
    Client::Runtime::Pop(L, 1);
}

}
