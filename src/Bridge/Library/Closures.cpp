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
#include <unordered_map>
#include <vector>

namespace Stride::Bridge::Library {

namespace {

constexpr char kHookOriginalsRegistryKey[] = "__stride_hook_originals";
constexpr char kHookPinsRegistryKey[] = "__stride_hook_pins";
constexpr std::uintptr_t kMinUserAddress = 0x10000;
constexpr std::uintptr_t kMaxUserAddress = 0x00007FFFFFFFFFFFULL;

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

int WrappedClosure(void* L);

int ReturnFailure(std::uintptr_t libBase, void* L, const std::string& message)
{
    Client::Runtime::PushNil(libBase, L);
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return 2;
}

std::string DisplayName(const std::string& chunkName)
{
    return "[string \"" + chunkName + "\"]";
}

int IsCClosure(void* L)
{
    bool isCClosure = false;
    const bool isClosure = Client::Runtime::TryGetClosureType(L, 1, isCClosure);
    Client::Runtime::PushBoolean(L, isClosure && isCClosure);
    return 1;
}

int IsLClosure(void* L)
{
    bool isCClosure = false;
    const bool isClosure = Client::Runtime::TryGetClosureType(L, 1, isCClosure);
    Client::Runtime::PushBoolean(L, isClosure && !isCClosure);
    return 1;
}

int IsExecutorClosure(void* L)
{
    bool isExecutorClosure = false;
    const bool isClosure =
        Client::Runtime::TryIsExecutorClosure(
            GetLibBase(),
            L,
            1,
            isExecutorClosure);
    Client::Runtime::PushBoolean(L, isClosure && isExecutorClosure);
    return 1;
}

int WrappedClosure(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    return Client::Runtime::CallClosureYieldable(
        libBase,
        L,
        Client::Runtime::GetTop(L),
        "__stride_original");
}

int WrappedClosureContinuation(void* L, int)
{
    return Client::Runtime::GetTop(L);
}

int NewCClosure(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    bool isCClosure = false;
    if (!Client::Runtime::TryGetClosureType(L, 1, isCClosure) || isCClosure)
    {
        return ReturnFailure(libBase, L, "bad argument #1 to 'newcclosure' (function expected)");
    }

    Client::Runtime::CreateTable(libBase, L, 0, 0);
    Client::Runtime::PushBoolean(L, true);
    Client::Runtime::SetField(libBase, L, -2, "__stride_newcclosure");
    Client::Runtime::PushValue(libBase, L, 1);
    Client::Runtime::SetField(libBase, L, -2, "__stride_original");

    Client::Runtime::PushCClosure(
        libBase,
        L,
        &WrappedClosure,
        "newcclosure",
        &WrappedClosureContinuation);
    Client::Runtime::SetClosureEnvironment(L, -1, 2);
    Client::Runtime::Remove(L, 2);
    Client::Runtime::Replace(libBase, L, 1);
    return 1;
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
    }
    else
    {
        Client::Runtime::PushValue(libBase, L, absValueIndex);
    }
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

    // Pin mainClosure alongside targetClosure so GC retains innerProto and k[0].
    Client::Runtime::CreateTable(libBase, L, 2, 0);
    Client::Runtime::PushValue(libBase, L, -2);
    Client::Runtime::RawSetI(libBase, L, -2, 1);
    Client::Runtime::PushValue(libBase, L, 2);
    Client::Runtime::RawSetI(libBase, L, -2, 2);
    SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, targetClosure, -1);

    Client::Runtime::Pop(L, 3);
    outInnerProto = innerProto;
    return true;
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
    bool targetIsC = false;
    bool hookIsC = false;
    if (!Client::Runtime::TryGetClosureType(L, 1, targetIsC))
    {
        return ThrowLuauError(libBase, L, "bad argument #1 to 'hookfunction' (function expected)");
    }
    if (!Client::Runtime::TryGetClosureType(L, 2, hookIsC))
    {
        return ThrowLuauError(libBase, L, "bad argument #2 to 'hookfunction' (function expected)");
    }

    const std::uintptr_t targetClosure = GetStackClosureAddress(L, 1);
    const std::uintptr_t hookClosure = GetStackClosureAddress(L, 2);
    if (targetClosure < kMinUserAddress || hookClosure < kMinUserAddress)
    {
        return ThrowLuauError(libBase, L, "hookfunction: invalid closure pointer");
    }

    if (!Client::Runtime::TryCloneClosure(libBase, L, 1))
    {
        return ThrowLuauError(libBase, L, "hookfunction: failed to clone target closure");
    }
    const int oldCloneIndex = Client::Runtime::GetTop(L);

    bool isFirstHook = false;
    OriginalClosureSnapshot firstSnapshot{};
    {
        std::lock_guard lock(gHookStateMutex);
        if (gHookSnapshots.find(targetClosure) == gHookSnapshots.end())
        {
            firstSnapshot = CaptureClosureSnapshot(targetClosure, targetIsC);
            gHookSnapshots.emplace(targetClosure, std::move(firstSnapshot));
            isFirstHook = true;
        }
    }
    if (isFirstHook)
    {
        SetRegistryHookEntry(libBase, L, kHookOriginalsRegistryKey, targetClosure, oldCloneIndex);
    }

    const auto targetNUpvalues = *reinterpret_cast<const std::uint8_t*>(
        targetClosure + Client::Offsets::Closure::NUpvalues);
    const auto hookNUpvalues = *reinterpret_cast<const std::uint8_t*>(
        hookClosure + Client::Offsets::Closure::NUpvalues);

    if (!targetIsC && !hookIsC && hookNUpvalues <= targetNUpvalues)
    {
        std::lock_guard lock(gHookStateMutex);
        gHookedCTargets.erase(targetClosure);
        const OriginalClosureSnapshot hookSnapshot = CaptureClosureSnapshot(hookClosure, false);
        RestoreClosureSnapshot(targetClosure, hookSnapshot);
        SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, targetClosure, 2);
    }
    else if (!targetIsC)
    {
        std::uintptr_t innerProto = 0;
        if (!BuildLuauHookTrampoline(libBase, L, targetClosure, hookClosure, innerProto))
        {
            return ThrowLuauError(libBase, L, "hookfunction: failed to build Luau trampoline");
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
    else if (hookIsC && hookNUpvalues <= targetNUpvalues)
    {
        std::lock_guard lock(gHookStateMutex);
        gHookedCTargets.erase(targetClosure);
        const OriginalClosureSnapshot hookSnapshot = CaptureClosureSnapshot(hookClosure, true);
        RestoreClosureSnapshot(targetClosure, hookSnapshot);
        SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, targetClosure, 2);
    }
    else
    {
        {
            std::lock_guard lock(gHookStateMutex);
            gHookedCTargets[targetClosure] = hookClosure;
        }
        SetRegistryHookEntry(libBase, L, kHookPinsRegistryKey, targetClosure, 2);
        *reinterpret_cast<std::uintptr_t*>(
            targetClosure + Client::Offsets::CClosure::Continuation) =
            reinterpret_cast<std::uintptr_t>(&HookedCClosureContinuation);
        *reinterpret_cast<std::uintptr_t*>(
            targetClosure + Client::Offsets::CClosure::F) =
            reinterpret_cast<std::uintptr_t>(&StrideHookedCClosureStub);
        *reinterpret_cast<std::uint8_t*>(
            targetClosure + Client::Offsets::Closure::NUpvalues) = 0;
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

int CloneFunction(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (!Client::Runtime::TryCloneClosure(libBase, L, 1))
    {
        constexpr std::string_view message =
            "bad argument #1 to 'clonefunction' (function expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
    }
    return 1;
}

}

int LoadString(void* L)
{
    const std::uintptr_t libBase = GetLibBase();

    std::size_t sourceLength = 0;
    const char* sourceText = Client::Runtime::ToLString(libBase, L, 1, &sourceLength);
    if (sourceText == nullptr)
    {
        return ReturnFailure(libBase, L, "bad argument #1 to 'loadstring' (string expected)");
    }
    const std::string source(sourceText, sourceLength);

    std::string chunkName = source.substr(0, source.find('\n'));
    std::size_t nameLength = 0;
    const char* nameText = Client::Runtime::ToLString(libBase, L, 2, &nameLength);
    if (nameText != nullptr)
    {
        chunkName.assign(nameText, nameLength);
    }

    ExecutionRequest request;
    request.chunkName = chunkName;
    request.source = source;
    request.options.minBytecodeSize = 0;
    auto compiled = Compilation::CompileSource(request);
    if (!compiled.success)
    {
        return ReturnFailure(libBase, L, DisplayName(chunkName) + ":" + compiled.error);
    }

    const auto profile = Client::Runtime::CreateBuildProfile(libBase);
    if (!Compilation::EncodeForClient(compiled.bytecode, profile))
    {
        return ReturnFailure(libBase, L, "loadstring: failed to encode bytecode for client VM");
    }

    const int environmentIndex = Client::Runtime::GetTop(L) + 1;
    if (!Client::Runtime::PushCallerEnvironment(L))
    {
        return ReturnFailure(libBase, L, "loadstring: could not read the calling closure environment");
    }

    const int loadStatus = Client::Runtime::LoadBytecode(
        libBase,
        L,
        chunkName.c_str(),
        compiled.bytecode.data(),
        compiled.bytecode.size(),
        environmentIndex);
    if (loadStatus != 0)
    {
        std::size_t messageLength = 0;
        const char* messageText = Client::Runtime::ToLString(libBase, L, -1, &messageLength);
        std::string message = messageText != nullptr
            ? std::string(messageText, messageLength)
            : std::string("loadstring: unknown load error");
        Client::Runtime::Pop(L, 1);
        return ReturnFailure(libBase, L, message);
    }

    const std::uint64_t* callerCapabilities = nullptr;
    if (!Client::Runtime::TryGetCallerCapabilities(L, callerCapabilities) ||
        !Client::Runtime::SetTopClosureCapabilities(L, -1, callerCapabilities))
    {
        Client::Runtime::Pop(L, 1);
        return ReturnFailure(libBase, L, "loadstring: could not inherit caller capabilities");
    }

    return 1;
}

void RegisterClosures(Execution::Environment& env)
{
    env.RegisterFunction("loadstring", &LoadString);
    env.RegisterFunction("clonefunction", &CloneFunction);
    env.RegisterFunction("hookfunction", &HookFunction);
    env.RegisterFunction("restorefunction", &RestoreFunction);
    env.RegisterFunction("newcclosure", &NewCClosure);
    env.RegisterFunction("iscclosure", &IsCClosure);
    env.RegisterFunction("islclosure", &IsLClosure);
    env.RegisterFunction("isexecutorclosure", &IsExecutorClosure);
}

}
