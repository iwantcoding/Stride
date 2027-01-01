#include <Stride/Bridge/Hooks/HookManager.hpp>

#include <Stride/Bridge/Execution/Environment.hpp>
#include <Stride/Bridge/Library/Scriptable.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Runtime/Structs.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <algorithm>
#include <atomic>
#include <cstdint>
#include <cstring>
#include <mutex>
#include <optional>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

namespace Stride::Bridge::Hooks {
namespace {

constexpr char kOriginalNamecallRegistryKey[] = "__stride_original_namecall";
constexpr char kOriginalIndexRegistryKey[] = "__stride_original_index";
constexpr char kOriginalNewIndexRegistryKey[] = "__stride_original_newindex";
constexpr std::uintptr_t kMinUserAddress = 0x10000;
constexpr std::uintptr_t kMaxUserAddress = 0x00007FFFFFFFFFFFULL;

struct RegisteredNamecallHook
{
    std::string method;
    Client::Functions::LuaCFunction handler = nullptr;
    Client::Functions::LuaContinuation continuation = nullptr;
};

struct ContinuationFrame
{
    Client::Functions::LuaContinuation continuation = nullptr;
    int argumentBase = 0;
};

std::mutex gRequestsMutex;
std::vector<RegisteredNamecallHook> gRequests;
std::mutex gContinuationsMutex;
std::unordered_map<void*, std::vector<ContinuationFrame>> gContinuations;
std::mutex gInstallMutex;
std::atomic<std::uintptr_t> gLibBase{0};
std::atomic<std::uintptr_t> gOriginalNamecallClosure{0};
std::atomic<std::uintptr_t> gOriginalNamecallFunction{0};
std::atomic<std::uintptr_t> gOriginalIndexClosure{0};
std::atomic<std::uintptr_t> gOriginalIndexFunction{0};
std::atomic<std::uintptr_t> gOriginalNewIndexClosure{0};
std::atomic<std::uintptr_t> gOriginalNewIndexFunction{0};

struct PendingHookedCall
{
    Client::Functions::LuaCFunction handler = nullptr;
    ContinuationFrame frame{};
};

thread_local PendingHookedCall gPendingHookedCall{};
thread_local RegisteredNamecallHook gPendingIndexCall{};

class StackTopRestore
{
public:
    explicit StackTopRestore(void* thread)
        : thread_(thread)
        , top_(Client::Runtime::GetTop(thread))
    {
    }

    ~StackTopRestore()
    {
        const int currentTop = Client::Runtime::GetTop(thread_);
        if (currentTop > top_)
        {
            Client::Runtime::Pop(thread_, currentTop - top_);
        }
    }

private:
    void* thread_;
    int top_;
};

bool TryGetStackValuePointer(void* thread, int index, std::uintptr_t& value)
{
    if (thread == nullptr)
    {
        return false;
    }

    const int top = Client::Runtime::GetTop(thread);
    const int absoluteIndex = index > 0 ? index : top + index + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Base);
    const auto slot = base +
        static_cast<std::uintptr_t>(absoluteIndex - 1) * sizeof(Client::Runtime::Luau::TValue);
    value = *reinterpret_cast<const std::uintptr_t*>(slot);
    return true;
}

bool TryGetCClosure(
    void* thread,
    int index,
    std::uintptr_t& closure,
    Client::Functions::LuaCFunction& function)
{
    std::int32_t type = 0;
    bool isCClosure = false;
    if (!Client::Runtime::TryGetValueType(thread, index, type) ||
        type != Client::Offsets::TValue::Function ||
        !TryGetStackValuePointer(thread, index, closure) ||
        closure < kMinUserAddress ||
        closure > kMaxUserAddress - Client::Offsets::CClosure::F ||
        !Client::Runtime::TryGetClosureType(thread, index, isCClosure) ||
        !isCClosure)
    {
        return false;
    }

    const auto address = *reinterpret_cast<const std::uintptr_t*>(
        closure + Client::Offsets::CClosure::F);
    if (address < kMinUserAddress)
    {
        return false;
    }

    function = reinterpret_cast<Client::Functions::LuaCFunction>(address);
    return true;
}

std::optional<std::string_view> ReadNamecallMethod(void* thread)
{
    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    if (state < kMinUserAddress ||
        state > kMaxUserAddress - Client::Offsets::LuaState::Namecall)
    {
        return std::nullopt;
    }

    const auto namecall = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Namecall);
    if (namecall < kMinUserAddress ||
        namecall > kMaxUserAddress - Client::Offsets::LuauString::Content)
    {
        return std::nullopt;
    }

    const auto length = *reinterpret_cast<const std::uint32_t*>(
        namecall + Client::Offsets::LuauString::Length);
    const auto content = namecall + Client::Offsets::LuauString::Content;
    if (length > 64 ||
        (length > 0 && length - 1 > kMaxUserAddress - content))
    {
        return std::nullopt;
    }

    return std::string_view(reinterpret_cast<const char*>(content), length);
}

bool MatchesMethod(std::string_view actual, std::string_view expected)
{
    std::size_t expectedIndex = 0;
    for (const char character : actual)
    {
        if (character == '\0' || character == '\1')
        {
            continue;
        }
        if (expectedIndex >= expected.size() ||
            character != expected[expectedIndex])
        {
            return false;
        }
        ++expectedIndex;
    }
    return expectedIndex == expected.size();
}

std::optional<RegisteredNamecallHook> FindRequest(
    std::optional<std::string_view> method)
{
    if (!method.has_value())
    {
        return std::nullopt;
    }

    std::lock_guard lock(gRequestsMutex);
    for (const auto& request : gRequests)
    {
        if (MatchesMethod(*method, request.method))
        {
            return request;
        }
    }
    return std::nullopt;
}

bool IsDataModelSelf(std::uintptr_t libBase, void* thread)
{
    StackTopRestore restore(thread);

    if (Client::Runtime::GetField(
            libBase,
            thread,
            Client::Runtime::kRegistryIndex,
            Execution::kRobloxEnvironmentRegistryKey) != Client::Runtime::kTypeTable)
    {
        return false;
    }

    const int environmentIndex = Client::Runtime::GetTop(thread);
    const int gameType = Client::Runtime::GetField(
        libBase,
        thread,
        environmentIndex,
        "game");
    if (gameType != Client::Runtime::kTypeUserdata &&
        gameType != Client::Runtime::kTypeObject)
    {
        return false;
    }

    std::int32_t selfType = 0;
    std::uintptr_t expectedGame = 0;
    std::uintptr_t actualSelf = 0;
    if (!Client::Runtime::TryGetValueType(thread, 1, selfType) ||
        selfType != gameType ||
        !TryGetStackValuePointer(thread, -1, expectedGame) ||
        !TryGetStackValuePointer(thread, 1, actualSelf))
    {
        return false;
    }

    if (expectedGame == actualSelf)
    {
        return true;
    }

    if (expectedGame < kMinUserAddress ||
        expectedGame > kMaxUserAddress - Client::Offsets::LuauUserdata::Data - sizeof(std::uintptr_t) ||
        actualSelf < kMinUserAddress ||
        actualSelf > kMaxUserAddress - Client::Offsets::LuauUserdata::Data - sizeof(std::uintptr_t))
    {
        return false;
    }

    const auto expectedInstance = *reinterpret_cast<const std::uintptr_t*>(
        expectedGame + Client::Offsets::LuauUserdata::Data);
    const auto actualInstance = *reinterpret_cast<const std::uintptr_t*>(
        actualSelf + Client::Offsets::LuauUserdata::Data);
    return expectedInstance >= kMinUserAddress && expectedInstance == actualInstance;
}

void PushContinuationFrame(void* thread, ContinuationFrame frame)
{
    std::lock_guard lock(gContinuationsMutex);
    gContinuations[thread].push_back(frame);
}

std::optional<ContinuationFrame> PopContinuationFrame(void* thread)
{
    std::lock_guard lock(gContinuationsMutex);
    const auto found = gContinuations.find(thread);
    if (found == gContinuations.end() || found->second.empty())
    {
        return std::nullopt;
    }

    const auto frame = found->second.back();
    found->second.pop_back();
    if (found->second.empty())
    {
        gContinuations.erase(found);
    }
    return frame;
}

void DiscardContinuationFrame(void* thread, ContinuationFrame frame)
{
    std::lock_guard lock(gContinuationsMutex);
    const auto found = gContinuations.find(thread);
    if (found == gContinuations.end() ||
        found->second.empty() ||
        found->second.back().continuation != frame.continuation ||
        found->second.back().argumentBase != frame.argumentBase)
    {
        return;
    }

    found->second.pop_back();
    if (found->second.empty())
    {
        gContinuations.erase(found);
    }
}

int NamecallContinuation(void* thread, int status)
{
    const auto frame = PopContinuationFrame(thread);
    if (!frame.has_value())
    {
        return Client::Runtime::GetTop(thread);
    }
    if (frame->continuation != nullptr)
    {
        return frame->continuation(thread, status);
    }

    const int top = Client::Runtime::GetTop(thread);
    return std::max(top - frame->argumentBase, 0);
}

int ReturnFailure(std::uintptr_t libBase, void* thread, std::string_view message)
{
    Client::Runtime::PushNil(libBase, thread);
    Client::Runtime::PushLString(libBase, thread, message.data(), message.size());
    return 2;
}

int CallOriginalNamecallError(void* thread)
{
    const std::uintptr_t libBase = gLibBase.load(std::memory_order_acquire);
    if (libBase == 0)
    {
        return 0;
    }
    return ReturnFailure(libBase, thread, "namecall: saved native __namecall closure is unavailable");
}

int CallOriginalIndexError(void* thread)
{
    const std::uintptr_t libBase = gLibBase.load(std::memory_order_acquire);
    if (libBase == 0)
    {
        return 0;
    }
    return ReturnFailure(libBase, thread, "index: saved native __index closure is unavailable");
}

int CallOriginalNewIndexError(void* thread)
{
    const std::uintptr_t libBase = gLibBase.load(std::memory_order_acquire);
    if (libBase == 0)
    {
        return 0;
    }
    return ReturnFailure(libBase, thread, "newindex: saved native __newindex closure is unavailable");
}

int DispatchHookedNamecall(void* thread)
{
    const PendingHookedCall call = gPendingHookedCall;
    gPendingHookedCall = {};
    if (call.handler == nullptr)
    {
        return 0;
    }

    const int resultCount = call.handler(thread);
    if (resultCount >= 0)
    {
        DiscardContinuationFrame(thread, call.frame);
    }
    return resultCount;
}

int DispatchHookedIndex(void* thread)
{
    const std::uintptr_t libBase = gLibBase.load(std::memory_order_acquire);
    const RegisteredNamecallHook hook = std::move(gPendingIndexCall);
    gPendingIndexCall = {};
    if (libBase == 0 || hook.handler == nullptr)
    {
        return 0;
    }

    Client::Runtime::PushCClosure(
        libBase,
        thread,
        hook.handler,
        hook.method.c_str(),
        hook.continuation);
    return 1;
}

std::optional<std::string_view> ReadIndexKey(std::uintptr_t libBase, void* thread)
{
    std::int32_t keyType = 0;
    if (!Client::Runtime::TryGetValueType(thread, 2, keyType) ||
        keyType != Client::Runtime::kTypeString)
    {
        return std::nullopt;
    }

    std::size_t keyLength = 0;
    const char* key = Client::Runtime::ToLString(libBase, thread, 2, &keyLength);
    if (key == nullptr || keyLength == 0 || keyLength > 64)
    {
        return std::nullopt;
    }

    return std::string_view(key, keyLength);
}

void RestoreOriginalCallInfoClosure(void* thread, std::uintptr_t originalClosure)
{
    if (thread == nullptr || originalClosure < kMinUserAddress)
    {
        return;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    if (state < kMinUserAddress ||
        state > kMaxUserAddress - Client::Offsets::LuaState::Ci)
    {
        return;
    }

    const auto callInfo = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Ci);
    if (callInfo < kMinUserAddress ||
        callInfo > kMaxUserAddress - Client::Offsets::CallInfo::Func)
    {
        return;
    }

    const auto functionSlot = *reinterpret_cast<const std::uintptr_t*>(
        callInfo + Client::Offsets::CallInfo::Func);
    if (functionSlot < kMinUserAddress ||
        functionSlot > kMaxUserAddress - sizeof(std::uintptr_t))
    {
        return;
    }

    *reinterpret_cast<std::uintptr_t*>(functionSlot) = originalClosure;
}

int CallOriginalWithScriptableOverride(void* thread, std::uintptr_t originalClosure)
{
    const std::uintptr_t libBase = gLibBase.load(std::memory_order_acquire);
    Client::Runtime::InstanceUserdataRef ref{};
    const std::uintptr_t selfInstance =
        Client::Runtime::TryGetInstanceUserdata(libBase, thread, 1, ref) ? ref.instance : 0;
    const auto key = ReadIndexKey(libBase, thread);

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const int nargs = Client::Runtime::GetTop(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Base);
    const auto stack = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Stack);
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
    slot0->value = originalClosure;
    slot0->extra = 0;
    slot0->tt = Client::Offsets::TValue::Function;
    *topAddr += sizeof(Client::Runtime::Luau::TValue);

    struct LuauCallS {
        std::uintptr_t func;
        int nresults;
    };
    LuauCallS callArgs{
        .func = base,
        .nresults = -1,
    };

    int status = 0;
    {
        const Library::ScopedScriptableOverride overrideGuard(
            selfInstance,
            key.has_value() ? *key : std::string_view{});
        // Run inside Luau's protected call so Roblox C++ exceptions never unwind through libstdc++ frames
        const auto fCall = Client::Functions::Resolve<Client::Functions::LuaFCallFn>(
            libBase,
            Client::Functions::Luau::f_call);
        status = Client::Functions::Resolve<Client::Functions::LuaDPcallFn>(
            libBase,
            Client::Functions::Luau::luaD_pcall)(
            thread,
            fCall,
            &callArgs,
            static_cast<std::ptrdiff_t>(base - stack),
            0);
    }

    const auto ci = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Ci);
    auto* const ciTopAddr = reinterpret_cast<std::uintptr_t*>(
        ci + Client::Offsets::CallInfo::Top);
    if (*ciTopAddr < *topAddr)
    {
        *ciTopAddr = *topAddr;
    }

    if (status != 0)
    {
        return Client::Runtime::kThrowErrorSentinel;
    }
    return Client::Runtime::GetTop(thread);
}

[[nodiscard]] bool ShouldApplyScriptableOverride(std::uintptr_t libBase, void* thread)
{
    if (libBase == 0)
    {
        return false;
    }
    Client::Runtime::InstanceUserdataRef ref{};
    const auto key = ReadIndexKey(libBase, thread);
    return key.has_value() &&
        Client::Runtime::TryGetInstanceUserdata(libBase, thread, 1, ref) &&
        Library::HasInstanceScriptableOverride(ref.instance, *key);
}

}

extern "C" int StrideCallOriginalIndexWithOverride(void* thread)
{
    return CallOriginalWithScriptableOverride(
        thread,
        gOriginalIndexClosure.load(std::memory_order_acquire));
}

extern "C" int StrideCallOriginalNewIndexWithOverride(void* thread)
{
    return CallOriginalWithScriptableOverride(
        thread,
        gOriginalNewIndexClosure.load(std::memory_order_acquire));
}

extern "C" std::uintptr_t StrideGetHookLuaErrorAddress()
{
    const std::uintptr_t libBase = gLibBase.load(std::memory_order_acquire);
    return libBase + Client::Functions::Luau::lua_error;
}

extern "C" int StrideCallOriginalIndexWithOverrideStub(void* thread);
extern "C" int StrideCallOriginalNewIndexWithOverrideStub(void* thread);

#if defined(__x86_64__)
asm(
    ".text\n"
    ".globl StrideCallOriginalIndexWithOverrideStub\n"
    ".type StrideCallOriginalIndexWithOverrideStub, @function\n"
    "StrideCallOriginalIndexWithOverrideStub:\n"
    "    push %rdi\n"
    "    call StrideCallOriginalIndexWithOverride@PLT\n"
    "    cmp $-2, %eax\n"
    "    je .L_stride_hook_throw_error\n"
    "    pop %rdi\n"
    "    ret\n"
    ".size StrideCallOriginalIndexWithOverrideStub, .-StrideCallOriginalIndexWithOverrideStub\n"
    ".globl StrideCallOriginalNewIndexWithOverrideStub\n"
    ".type StrideCallOriginalNewIndexWithOverrideStub, @function\n"
    "StrideCallOriginalNewIndexWithOverrideStub:\n"
    "    push %rdi\n"
    "    call StrideCallOriginalNewIndexWithOverride@PLT\n"
    "    cmp $-2, %eax\n"
    "    je .L_stride_hook_throw_error\n"
    "    pop %rdi\n"
    "    ret\n"
    ".L_stride_hook_throw_error:\n"
    "    call StrideGetHookLuaErrorAddress@PLT\n"
    "    pop %rdi\n"
    "    jmp *%rax\n"
    ".size StrideCallOriginalNewIndexWithOverrideStub, .-StrideCallOriginalNewIndexWithOverrideStub\n"
);
#else
#error "StrideCallOriginalIndexWithOverrideStub requires x86_64"
#endif

namespace {

}

extern "C" std::uintptr_t StrideResolveNamecallTarget(void* thread)
{
    const std::uintptr_t libBase = gLibBase.load(std::memory_order_acquire);
    if (libBase != 0 &&
        Client::Runtime::IsExecutorThread(
            libBase,
            thread,
            Execution::kExecutorEnvironmentRegistryKey))
    {
        const auto request = FindRequest(ReadNamecallMethod(thread));
        if (request.has_value())
        {
            if (IsDataModelSelf(libBase, thread))
            {
                const ContinuationFrame frame{
                    .continuation = request->continuation,
                    .argumentBase = Client::Runtime::GetTop(thread)};
                PushContinuationFrame(thread, frame);
                gPendingHookedCall = PendingHookedCall{
                    .handler = request->handler,
                    .frame = frame};
                return reinterpret_cast<std::uintptr_t>(&DispatchHookedNamecall);
            }
            Diagnostics::Debug(
                "bridge: namecall hook skipped for method=",
                request->method,
                " (IsDataModelSelf=false)");
        }
    }

    const auto originalFunction = gOriginalNamecallFunction.load(std::memory_order_acquire);
    if (originalFunction < kMinUserAddress)
    {
        return reinterpret_cast<std::uintptr_t>(&CallOriginalNamecallError);
    }

    const auto originalClosure = gOriginalNamecallClosure.load(std::memory_order_acquire);
    RestoreOriginalCallInfoClosure(thread, originalClosure);
    return originalFunction;
}

extern "C" std::uintptr_t StrideResolveIndexTarget(void* thread)
{
    const std::uintptr_t libBase = gLibBase.load(std::memory_order_acquire);
    if (libBase != 0 &&
        Client::Runtime::IsExecutorThread(
            libBase,
            thread,
            Execution::kExecutorEnvironmentRegistryKey))
    {
        const auto request = FindRequest(ReadIndexKey(libBase, thread));
        if (request.has_value())
        {
            if (IsDataModelSelf(libBase, thread))
            {
                gPendingIndexCall = *request;
                return reinterpret_cast<std::uintptr_t>(&DispatchHookedIndex);
            }
            Diagnostics::Debug(
                "bridge: index hook skipped for method=",
                request->method,
                " (IsDataModelSelf=false)");
        }
    }

    const auto originalFunction = gOriginalIndexFunction.load(std::memory_order_acquire);
    if (originalFunction < kMinUserAddress)
    {
        return reinterpret_cast<std::uintptr_t>(&CallOriginalIndexError);
    }

    const auto originalClosure = gOriginalIndexClosure.load(std::memory_order_acquire);
    RestoreOriginalCallInfoClosure(thread, originalClosure);
    if (ShouldApplyScriptableOverride(libBase, thread))
    {
        return reinterpret_cast<std::uintptr_t>(&StrideCallOriginalIndexWithOverrideStub);
    }
    return originalFunction;
}

extern "C" std::uintptr_t StrideResolveNewIndexTarget(void* thread)
{
    const auto originalFunction = gOriginalNewIndexFunction.load(std::memory_order_acquire);
    if (originalFunction < kMinUserAddress)
    {
        return reinterpret_cast<std::uintptr_t>(&CallOriginalNewIndexError);
    }

    const auto originalClosure = gOriginalNewIndexClosure.load(std::memory_order_acquire);
    RestoreOriginalCallInfoClosure(thread, originalClosure);
    if (ShouldApplyScriptableOverride(gLibBase.load(std::memory_order_acquire), thread))
    {
        return reinterpret_cast<std::uintptr_t>(&StrideCallOriginalNewIndexWithOverrideStub);
    }
    return originalFunction;
}

extern "C" int StrideNamecallDispatcherStub(void* thread);
extern "C" int StrideIndexDispatcherStub(void* thread);
extern "C" int StrideNewIndexDispatcherStub(void* thread);

#if defined(__x86_64__)
asm(
    ".text\n"
    ".globl StrideNamecallDispatcherStub\n"
    ".type StrideNamecallDispatcherStub, @function\n"
    "StrideNamecallDispatcherStub:\n"
    "    push %rdi\n"
    "    call StrideResolveNamecallTarget@PLT\n"
    "    pop %rdi\n"
    "    jmp *%rax\n"
    ".size StrideNamecallDispatcherStub, .-StrideNamecallDispatcherStub\n"
    ".globl StrideIndexDispatcherStub\n"
    ".type StrideIndexDispatcherStub, @function\n"
    "StrideIndexDispatcherStub:\n"
    "    push %rdi\n"
    "    call StrideResolveIndexTarget@PLT\n"
    "    pop %rdi\n"
    "    jmp *%rax\n"
    ".size StrideIndexDispatcherStub, .-StrideIndexDispatcherStub\n"
    ".globl StrideNewIndexDispatcherStub\n"
    ".type StrideNewIndexDispatcherStub, @function\n"
    "StrideNewIndexDispatcherStub:\n"
    "    push %rdi\n"
    "    call StrideResolveNewIndexTarget@PLT\n"
    "    pop %rdi\n"
    "    jmp *%rax\n"
    ".size StrideNewIndexDispatcherStub, .-StrideNewIndexDispatcherStub\n"
);
#else
#error "StrideNamecallDispatcherStub requires x86_64"
#endif

namespace {

bool InstallMetamethodHook(
    std::uintptr_t libBase,
    void* thread,
    int metatableIndex,
    std::uintptr_t metatable,
    const char* metamethodName,
    const char* registryKey,
    Client::Functions::LuaCFunction stubFunction,
    Client::Functions::LuaContinuation continuation,
    std::atomic<std::uintptr_t>& originalClosureOut,
    std::atomic<std::uintptr_t>& originalFunctionOut)
{
    if (originalFunctionOut.load(std::memory_order_acquire) != 0)
    {
        const bool hasSavedOriginal = Client::Runtime::GetField(
            libBase,
            thread,
            Client::Runtime::kRegistryIndex,
            registryKey) == Client::Offsets::TValue::Function;
        Client::Runtime::Pop(thread, 1);
        if (hasSavedOriginal)
        {
            return true;
        }
    }

    const int fieldType = Client::Runtime::GetField(libBase, thread, metatableIndex, metamethodName);
    if (fieldType != Client::Offsets::TValue::Function)
    {
        Diagnostics::Error("bridge: hook install ", metamethodName, " is not a function (", fieldType, ")");
        return false;
    }

    std::uintptr_t closure = 0;
    Client::Functions::LuaCFunction currentFunction = nullptr;
    if (!TryGetCClosure(thread, -1, closure, currentFunction))
    {
        Diagnostics::Error("bridge: hook install ", metamethodName, " is not a valid C closure");
        return false;
    }
    if (currentFunction == stubFunction)
    {
        const bool ok = originalFunctionOut.load(std::memory_order_acquire) != 0 &&
            Client::Runtime::GetField(
                libBase,
                thread,
                Client::Runtime::kRegistryIndex,
                registryKey) == Client::Offsets::TValue::Function;
        Client::Runtime::Pop(thread, 1);
        return ok;
    }

    originalClosureOut.store(closure, std::memory_order_release);
    originalFunctionOut.store(
        reinterpret_cast<std::uintptr_t>(currentFunction),
        std::memory_order_release);

    Client::Runtime::PushValue(libBase, thread, -1);
    Client::Runtime::SetField(
        libBase,
        thread,
        Client::Runtime::kRegistryIndex,
        registryKey);

    const auto readOnlyFlags = *reinterpret_cast<const std::uint8_t*>(
        metatable + Client::Offsets::LuaTable::ReadonlyFlags);
    const bool wasReadOnly = (readOnlyFlags & 1U) != 0;
    if (wasReadOnly)
    {
        Client::Runtime::SetReadOnly(libBase, thread, metatableIndex, false);
    }

    Client::Runtime::PushCClosure(
        libBase,
        thread,
        stubFunction,
        metamethodName,
        continuation);
    Client::Runtime::SetField(libBase, thread, metatableIndex, metamethodName);

    if (wasReadOnly)
    {
        Client::Runtime::SetReadOnly(libBase, thread, metatableIndex, true);
    }

    Client::Runtime::Pop(thread, 1);
    return true;
}

}

bool RequestNamecallHook(NamecallHookRequest request)
{
    if (request.method.empty() || request.handler == nullptr)
    {
        return false;
    }

    std::lock_guard lock(gRequestsMutex);
    for (const auto& registered : gRequests)
    {
        if (registered.method != request.method)
        {
            continue;
        }
        return registered.handler == request.handler &&
            registered.continuation == request.continuation;
    }

    gRequests.push_back({
        .method = std::string(request.method),
        .handler = request.handler,
        .continuation = request.continuation});
    return true;
}

bool InstallRequestedHooks(std::uintptr_t libBase, void* thread)
{
    if (libBase == 0 || thread == nullptr)
    {
        return false;
    }

    std::lock_guard lock(gInstallMutex);
    bool hasRequests = false;
    {
        std::lock_guard requestsLock(gRequestsMutex);
        hasRequests = !gRequests.empty();
    }

    gLibBase.store(libBase, std::memory_order_release);
    StackTopRestore restore(thread);

    if (Client::Runtime::GetField(
            libBase,
            thread,
            Client::Runtime::kRegistryIndex,
            Execution::kRobloxEnvironmentRegistryKey) != Client::Runtime::kTypeTable)
    {
        Diagnostics::Error("bridge: namecall hook install missing roblox environment in registry");
        return false;
    }

    const int environmentIndex = Client::Runtime::GetTop(thread);
    const int gameType = Client::Runtime::GetField(
        libBase,
        thread,
        environmentIndex,
        "game");
    if (gameType != Client::Runtime::kTypeUserdata &&
        gameType != Client::Runtime::kTypeObject)
    {
        Diagnostics::Error("bridge: namecall hook install unexpected game type ", gameType);
        return false;
    }
    if (Client::Runtime::GetMetaTable(libBase, thread, -1) == 0)
    {
        Diagnostics::Error("bridge: namecall hook install game has no metatable");
        return false;
    }

    std::int32_t metatableType = 0;
    if (!Client::Runtime::TryGetValueType(thread, -1, metatableType) ||
        metatableType != Client::Runtime::kTypeTable)
    {
        Diagnostics::Error("bridge: namecall hook install metatable is not a table (", metatableType, ")");
        return false;
    }

    const int metatableIndex = Client::Runtime::GetTop(thread);
    std::uintptr_t metatable = 0;
    if (!TryGetStackValuePointer(thread, metatableIndex, metatable) ||
        metatable < kMinUserAddress ||
        metatable > kMaxUserAddress - Client::Offsets::LuaTable::ReadonlyFlags)
    {
        Diagnostics::Error("bridge: namecall hook install invalid metatable pointer");
        return false;
    }

    bool ok = true;
    if (hasRequests)
    {
        ok = InstallMetamethodHook(
            libBase,
            thread,
            metatableIndex,
            metatable,
            "__namecall",
            kOriginalNamecallRegistryKey,
            &StrideNamecallDispatcherStub,
            &NamecallContinuation,
            gOriginalNamecallClosure,
            gOriginalNamecallFunction);
    }

    return ok &&
        InstallMetamethodHook(
            libBase,
            thread,
            metatableIndex,
            metatable,
            "__index",
            kOriginalIndexRegistryKey,
            &StrideIndexDispatcherStub,
            nullptr,
            gOriginalIndexClosure,
            gOriginalIndexFunction) &&
        InstallMetamethodHook(
            libBase,
            thread,
            metatableIndex,
            metatable,
            "__newindex",
            kOriginalNewIndexRegistryKey,
            &StrideNewIndexDispatcherStub,
            nullptr,
            gOriginalNewIndexClosure,
            gOriginalNewIndexFunction);
}

}
