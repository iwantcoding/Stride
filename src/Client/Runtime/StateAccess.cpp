#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Runtime/Structs.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>

#include <array>
#include <cstddef>
#include <cstring>
#include <string_view>
#include <unordered_set>
#include <vector>

namespace Stride::Client::Runtime {

namespace {

std::uintptr_t FindFirstChildOfClass(std::uintptr_t instance, std::string_view className)
{
    const auto childrenVec = *reinterpret_cast<const std::uintptr_t*>(instance + Offsets::Instance::Children);
    if (childrenVec < 0x10000)
    {
        return 0;
    }

    const auto start = *reinterpret_cast<const std::uintptr_t*>(childrenVec);
    const auto end = *reinterpret_cast<const std::uintptr_t*>(childrenVec + Offsets::Children::End);
    if (start < 0x10000 || end <= start || (end - start) > 0x10000)
    {
        return 0;
    }

    for (std::uintptr_t slot = start; slot < end; slot += 16)
    {
        const auto child = *reinterpret_cast<const std::uintptr_t*>(slot);
        if (child < 0x10000)
        {
            continue;
        }
        const auto cd = *reinterpret_cast<const std::uintptr_t*>(child + Offsets::Instance::ClassDescriptor);
        if (cd < 0x10000)
        {
            continue;
        }
        const auto namePtr = *reinterpret_cast<const std::uintptr_t*>(cd + Offsets::ClassDescriptor::Name);
        const auto name = ReadString(namePtr, 256);
        if (name && *name == className)
        {
            return child;
        }
    }

    return 0;
}

}

std::optional<std::string_view> ReadString(
    std::uintptr_t address,
    std::size_t maxLength)
{
    constexpr std::uintptr_t kMinUserAddress = 0x10000;
    constexpr std::uintptr_t kMaxUserAddress = 0x00007FFFFFFFFFFFULL;
    constexpr std::size_t kStringObjectSize = 24;

    if (address < kMinUserAddress ||
        address > kMaxUserAddress - (kStringObjectSize - 1))
    {
        return std::nullopt;
    }

    const auto* const raw = reinterpret_cast<const std::uint8_t*>(address);
    if ((raw[0] & 1U) == 0U)
    {
        const std::size_t length = raw[0] >> 1U;
        if (length > 22 || length > maxLength)
        {
            return std::nullopt;
        }
        return std::string_view(reinterpret_cast<const char*>(raw + 1), length);
    }

    std::size_t length = 0;
    const char* data = nullptr;
    std::memcpy(&length, raw + 8, sizeof(length));
    std::memcpy(&data, raw + 16, sizeof(data));
    const auto dataAddress = reinterpret_cast<std::uintptr_t>(data);
    if (length > maxLength ||
        (length > 0 &&
         (dataAddress < kMinUserAddress ||
          dataAddress > kMaxUserAddress ||
          length - 1 > kMaxUserAddress - dataAddress)))
    {
        return std::nullopt;
    }

    return length == 0
        ? std::string_view{}
        : std::string_view(data, length);
}

bool TryAcquireDataModel(std::uintptr_t libBase, std::uintptr_t& outDataModel)
{
    const auto dataModel = *reinterpret_cast<const std::uintptr_t*>(libBase + Offsets::DataModel::Singleton);
    if (dataModel < 0x10000)
    {
        return false;
    }

    const auto placeId = *reinterpret_cast<const std::int64_t*>(dataModel + Offsets::DataModel::PlaceId);
    const auto gameLoaded = *reinterpret_cast<const std::uint8_t*>(dataModel + Offsets::DataModel::GameLoaded);
    if (placeId == 0 || gameLoaded == 0)
    {
        return false;
    }

    outDataModel = dataModel;
    return true;
}

bool TryAcquireScriptContext(std::uintptr_t dataModel, std::uintptr_t& outScriptContext)
{
    if (dataModel < 0x10000)
    {
        return false;
    }

    const auto scriptContext = FindFirstChildOfClass(dataModel + Offsets::DataModel::Instance, "ScriptContext");
    if (scriptContext < 0x10000)
    {
        return false;
    }

    outScriptContext = scriptContext;
    return true;
}

bool TryAcquireLuaState(std::uintptr_t scriptContext, void*& outLuaState)
{
    if (scriptContext < 0x10000)
    {
        return false;
    }

    const auto decrypted = Offsets::Codegen::DecryptSelfAdd(scriptContext + Offsets::ScriptContext::GlobalState);
    if (decrypted <= 0x10000)
    {
        return false;
    }

    outLuaState = reinterpret_cast<void*>(decrypted);
    return true;
}

bool TryAcquireRuntimeState(std::uintptr_t libBase, RuntimeState& outState)
{
    if (outState.dataModel < 0x10000 && !TryAcquireDataModel(libBase, outState.dataModel))
    {
        return false;
    }

    if (outState.scriptContext < 0x10000 && !TryAcquireScriptContext(outState.dataModel, outState.scriptContext))
    {
        return false;
    }

    if (outState.luaState == nullptr && !TryAcquireLuaState(outState.scriptContext, outState.luaState))
    {
        return false;
    }

    return true;
}

bool TryGetThreadScriptContext(void* thread, std::uintptr_t& outScriptContext)
{
    if (thread == nullptr)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto extraSpace = *reinterpret_cast<const std::uintptr_t*>(
        state + Offsets::LuaState::Userdata);
    if (extraSpace < 0x10000)
    {
        return false;
    }

    const auto sharedState =
        reinterpret_cast<const Luau::RobloxExtraSpace*>(extraSpace)->sharedState;
    if (sharedState < 0x10000)
    {
        return false;
    }

    outScriptContext =
        reinterpret_cast<const Luau::ExtraSpaceSharedState*>(sharedState)->scriptContext;
    return outScriptContext >= 0x10000;
}

bool EnableRequireBypass(std::uintptr_t scriptContext)
{
    return TrySetRequireBypass(scriptContext, 1);
}

bool TrySetRequireBypass(
    std::uintptr_t scriptContext,
    std::uint8_t value,
    std::uint8_t* outPrevious)
{
    if (scriptContext < 0x10000)
    {
        return false;
    }

    auto* const bypass = reinterpret_cast<std::uint8_t*>(
        scriptContext + Offsets::ScriptContext::RequireBypass);
    if (outPrevious != nullptr)
    {
        *outPrevious = *bypass;
    }

    if (*bypass != value)
    {
        *bypass = value;
        Diagnostics::Debug(
            "client: set ScriptContext::RequireBypass=",
            static_cast<unsigned int>(value),
            " at ",
            Diagnostics::Hex(scriptContext + Offsets::ScriptContext::RequireBypass));
    }

    return true;
}

void* NewThread(std::uintptr_t libBase, void* rootState)
{
    const auto fn = Functions::Resolve<Functions::LuaNewThreadFn>(libBase, Functions::Luau::lua_newthread);
    return fn(rootState);
}

int LoadBytecode(
    std::uintptr_t libBase,
    void* thread,
    const char* chunkName,
    const char* data,
    std::size_t size,
    int env)
{
    const auto fn = Functions::Resolve<Functions::LuauLoadFn>(libBase, Functions::Luau::luau_load);
    return fn(thread, chunkName, data, size, env);
}

int ResumeThread(std::uintptr_t libBase, void* thread, void* from, int nargs)
{
    const auto resume = Functions::Resolve<Functions::LuaResumeFn>(libBase, Functions::Luau::lua_resume);
    return resume(thread, from, nargs);
}

int ResumeThroughScriptContext(
    std::uintptr_t libBase,
    std::uintptr_t scriptContext,
    void* thread,
    std::uint32_t nargs,
    bool forceQueue)
{
    if (libBase == 0 || scriptContext < 0x10000 || thread == nullptr)
    {
        return -1;
    }

    const auto initializeAllocator =
        Functions::Resolve<Functions::LiveThreadRefAllocatorInitFn>(
            libBase,
            Functions::Luau::LiveThreadRefAllocatorInit);
    Diagnostics::Debug("client: initializing live thread reference allocator");
    if (initializeAllocator() == 0)
    {
        Diagnostics::Error("client: failed to initialize live thread reference allocator");
        return -1;
    }
    Diagnostics::Debug("client: live thread reference allocator ready");

    SharedLiveThreadRef liveThreadRef{};
    void* threadPointer = thread;
    const auto createLiveThreadRef =
        Functions::Resolve<Functions::LiveThreadRefCreateFn>(
            libBase,
            Functions::Luau::LiveThreadRefCreate);
    void* allocator = reinterpret_cast<void*>(
        libBase + Functions::Luau::LiveThreadRefAllocator);
    createLiveThreadRef(
        &liveThreadRef,
        &allocator,
        &threadPointer);
    Diagnostics::Debug("client: live thread reference created");
    const auto moveAssign = Functions::Resolve<Functions::SharedPtrMoveAssignFn>(
        libBase,
        Functions::Luau::SharedPtrMoveAssign);
    if (liveThreadRef.object == nullptr || liveThreadRef.control == nullptr)
    {
        SharedLiveThreadRef emptyRef{};
        moveAssign(&liveThreadRef, &emptyRef);
        Diagnostics::Error("client: failed to create live thread reference");
        return -1;
    }

    std::array<std::byte, Offsets::ScriptResumeResult::Size> result{};

    const auto resume = Functions::Resolve<Functions::ScriptContextResumeFn>(
        libBase,
        Functions::Luau::ScriptContextResume);
    Diagnostics::Debug("client: calling ScriptContext resume");
    resume(
        result.data(),
        reinterpret_cast<void*>(scriptContext + Offsets::ScriptContext::ResumeContext),
        reinterpret_cast<void* const*>(&liveThreadRef),
        nargs,
        static_cast<std::uint8_t>(forceQueue));
    Diagnostics::Debug("client: ScriptContext resume returned");

    SharedLiveThreadRef emptyRef{};
    moveAssign(&liveThreadRef, &emptyRef);
    Diagnostics::Debug("client: live thread reference released");

    std::int32_t status = -1;
    std::memcpy(
        &status,
        result.data() + Offsets::ScriptResumeResult::Status,
        sizeof(status));
    return status;
}

void PopThread(void* rootState)
{
    Pop(rootState, 1);
}

void PushCFunction(std::uintptr_t libBase, void* thread, Functions::LuaCFunction fn, const char* debugName)
{
    const auto push = Functions::Resolve<Functions::LuaPushCClosureKFn>(libBase, Functions::Luau::lua_pushcclosurek);
    push(thread, fn, debugName, 0, nullptr);
}

void PushCClosure(
    std::uintptr_t libBase,
    void* thread,
    Functions::LuaCFunction fn,
    const char* debugName,
    Functions::LuaContinuation continuation,
    int nupvalues)
{
    const auto push = Functions::Resolve<Functions::LuaPushCClosureKFn>(
        libBase,
        Functions::Luau::lua_pushcclosurek);
    push(thread, fn, debugName, nupvalues, continuation);
}

void PushLightUserdata(void* thread, void* pointer)
{
    if (thread == nullptr)
    {
        return;
    }

    auto* const topAddr = reinterpret_cast<std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Top);
    const std::uintptr_t slot = *topAddr;
    *reinterpret_cast<std::uintptr_t*>(slot) = reinterpret_cast<std::uintptr_t>(pointer);
    *reinterpret_cast<std::int32_t*>(slot + 12) = 2; // LUA_TLIGHTUSERDATA
    *topAddr = slot + 16;
}

void SetClosureEnvironment(void* thread, int closureIndex, int environmentIndex)
{
    if (thread == nullptr)
    {
        return;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Base);
    const int topCount = GetTop(thread);
    const int absoluteClosureIndex =
        closureIndex > 0 ? closureIndex : topCount + closureIndex + 1;
    const int absoluteEnvironmentIndex =
        environmentIndex > 0 ? environmentIndex : topCount + environmentIndex + 1;
    if (absoluteClosureIndex < 1 || absoluteEnvironmentIndex < 1)
    {
        return;
    }

    const auto closureSlot =
        base + static_cast<std::uintptr_t>(absoluteClosureIndex - 1) * 16;
    const auto environmentSlot =
        base + static_cast<std::uintptr_t>(absoluteEnvironmentIndex - 1) * 16;
    const auto closure = *reinterpret_cast<const std::uintptr_t*>(closureSlot);
    const auto environment = *reinterpret_cast<const std::uintptr_t*>(environmentSlot);
    if (closure >= 0x10000 && environment >= 0x10000)
    {
        *reinterpret_cast<std::uintptr_t*>(closure + Offsets::Closure::Env) = environment;
    }
}

void Remove(void* thread, int index)
{
    if (thread == nullptr)
    {
        return;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<std::uintptr_t*>(state + Offsets::LuaState::Base);
    const auto top = *reinterpret_cast<std::uintptr_t*>(state + Offsets::LuaState::Top);
    const int topCount = GetTop(thread);
    const int absoluteIndex = index > 0 ? index : topCount + index + 1;
    if (absoluteIndex < 1 || absoluteIndex > topCount)
    {
        return;
    }

    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    if (slot >= top)
    {
        return;
    }

    std::memmove(
        reinterpret_cast<void*>(slot),
        reinterpret_cast<const void*>(slot + 16),
        top - (slot + 16));
    *reinterpret_cast<std::uintptr_t*>(state + Offsets::LuaState::Top) = top - 16;
}

bool PrepareClosureCall(
    std::uintptr_t libBase,
    void* thread,
    int nargs,
    const char* fieldName)
{
    const int originalTop = GetTop(thread);
    if (nargs < 0 || nargs > originalTop)
    {
        return false;
    }

    if (!PushCallerEnvironment(thread))
    {
        return false;
    }

    const int environmentIndex = GetTop(thread);
    if (GetField(libBase, thread, environmentIndex, fieldName) !=
        Offsets::TValue::Function)
    {
        const int top = GetTop(thread);
        if (top > originalTop)
        {
            Pop(thread, top - originalTop);
        }
        return false;
    }

    Remove(thread, environmentIndex);
    if (nargs > 0)
    {
        const auto state = reinterpret_cast<std::uintptr_t>(thread);
        const auto base = *reinterpret_cast<const std::uintptr_t*>(
            state + Offsets::LuaState::Base);
        const auto firstArgSlot =
            base + static_cast<std::uintptr_t>(originalTop - nargs) * 16;
        const auto closureSlot =
            base + static_cast<std::uintptr_t>(originalTop) * 16;
        const auto targetClosure =
            *reinterpret_cast<const Luau::TValue*>(closureSlot);
        std::memmove(
            reinterpret_cast<void*>(firstArgSlot + 16),
            reinterpret_cast<const void*>(firstArgSlot),
            static_cast<std::size_t>(nargs) * 16);
        *reinterpret_cast<Luau::TValue*>(firstArgSlot) = targetClosure;
    }

    return true;
}

void Call(
    std::uintptr_t libBase,
    void* thread,
    int nargs,
    int nresults)
{
    if (libBase == 0 || thread == nullptr)
    {
        return;
    }

    const auto call = Functions::Resolve<Functions::LuaCallFn>(
        libBase,
        Functions::Luau::lua_call);
    call(thread, nargs, nresults);
}

bool CallStackClosureYieldable(
    std::uintptr_t libBase,
    void* thread,
    int nargs,
    int& resultCount)
{
    if (thread == nullptr || nargs < 0)
    {
        return false;
    }

    const int top = GetTop(thread);
    if (top < nargs + 1)
    {
        return false;
    }

    std::int32_t functionType = 0;
    if (!TryGetValueType(thread, top - nargs, functionType) ||
        functionType != Offsets::TValue::Function)
    {
        return false;
    }

    const auto call = Functions::Resolve<Functions::LuaCallYieldableFn>(
        libBase,
        Functions::Luau::lua_callyieldable);
    resultCount = call(thread, nargs, -1);
    return true;
}

void SetField(std::uintptr_t libBase, void* thread, int idx, const char* key)
{
    const auto setField = Functions::Resolve<Functions::LuaSetFieldFn>(libBase, Functions::Luau::lua_setfield);
    setField(thread, idx, key);
}

int GetField(std::uintptr_t libBase, void* thread, int idx, const char* key)
{
    const auto getField = Functions::Resolve<Functions::LuaGetFieldFn>(libBase, Functions::Luau::lua_getfield);
    return getField(thread, idx, key);
}

void PushLString(std::uintptr_t libBase, void* thread, const char* str, std::size_t len)
{
    const auto pushLString = Functions::Resolve<Functions::LuaPushLStringFn>(libBase, Functions::Luau::lua_pushlstring);
    pushLString(thread, str, len);
}

const char* ToLString(std::uintptr_t libBase, void* thread, int idx, std::size_t* len)
{
    const auto toLString = Functions::Resolve<Functions::LuaToLStringFn>(libBase, Functions::Luau::lua_tolstring);
    return toLString(thread, idx, len);
}

void PushValue(std::uintptr_t libBase, void* thread, int idx)
{
    const auto pushValue = Functions::Resolve<Functions::LuaPushValueFn>(libBase, Functions::Luau::lua_pushvalue);
    pushValue(thread, idx);
}

int Next(std::uintptr_t libBase, void* thread, int idx)
{
    const auto next = Functions::Resolve<Functions::LuaNextFn>(
        libBase,
        Functions::Luau::lua_next);
    return next(thread, idx);
}

int PushThread(std::uintptr_t libBase, void* thread)
{
    const auto pushThread = Functions::Resolve<Functions::LuaPushThreadFn>(
        libBase,
        Functions::Luau::lua_pushthread);
    return pushThread(thread);
}

int Yield(std::uintptr_t libBase, void* thread, int nresults)
{
    const auto yield = Functions::Resolve<Functions::LuaYieldFn>(
        libBase,
        Functions::Luau::lua_yield);
    return yield(thread, nresults);
}

bool PushCallerEnvironment(void* thread)
{
    if (thread == nullptr)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto callInfo = *reinterpret_cast<const std::uintptr_t*>(
        state + Offsets::LuaState::Ci);
    if (callInfo < 0x10000)
    {
        return false;
    }

    const auto functionSlot = *reinterpret_cast<const std::uintptr_t*>(
        callInfo + Offsets::CallInfo::Func);
    if (functionSlot < 0x10000 ||
        *reinterpret_cast<const std::int32_t*>(functionSlot + Offsets::TValue::Type) !=
            Offsets::TValue::Function)
    {
        return false;
    }

    const auto closure = *reinterpret_cast<const std::uintptr_t*>(functionSlot);
    if (closure < 0x10000 ||
        *reinterpret_cast<const std::uint8_t*>(closure + Offsets::Closure::Tt) !=
            Offsets::Closure::GcType)
    {
        return false;
    }

    const auto environment = *reinterpret_cast<const std::uintptr_t*>(
        closure + Offsets::Closure::Env);
    if (environment < 0x10000)
    {
        return false;
    }

    auto* const topAddress = reinterpret_cast<std::uintptr_t*>(
        state + Offsets::LuaState::Top);
    const std::uintptr_t slot = *topAddress;
    *reinterpret_cast<std::uintptr_t*>(slot) = environment;
    *reinterpret_cast<std::uint32_t*>(slot + 8) = 0;
    *reinterpret_cast<std::int32_t*>(slot + Offsets::TValue::Type) =
        Offsets::TValue::Table;
    *topAddress = slot + 16;
    return true;
}

bool TryGetCallerCapabilities(void* thread, const std::uint64_t*& capabilities)
{
    if (thread == nullptr)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto currentCi =
        *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Ci);
    const auto baseCi =
        *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::BaseCi);
    if (currentCi <= baseCi + Offsets::CallInfo::Stride)
    {
        return false;
    }

    for (auto ci = currentCi - Offsets::CallInfo::Stride;;)
    {
        const auto& callInfo = *reinterpret_cast<const Luau::CallInfo*>(ci);
        const auto functionSlot = callInfo.func;
        if (functionSlot >= 0x10000 &&
            *reinterpret_cast<const std::int32_t*>(
                functionSlot + Offsets::TValue::Type) == Offsets::TValue::Function)
        {
            const auto closureAddress =
                *reinterpret_cast<const std::uintptr_t*>(functionSlot);
            if (closureAddress >= 0x10000)
            {
                const auto& closure =
                    *reinterpret_cast<const Luau::Closure*>(closureAddress);
                if (closure.tt == Offsets::Closure::GcType && closure.isC == 0)
                {
                    const auto protoAddress =
                        *reinterpret_cast<const std::uintptr_t*>(
                            closureAddress + Offsets::LuauClosure::Prototype);
                    if (protoAddress >= 0x10000 &&
                        *reinterpret_cast<const std::uint8_t*>(protoAddress + 1) == 14)
                    {
                        capabilities =
                            reinterpret_cast<const Luau::Proto*>(protoAddress)->userdata;
                        if (capabilities != nullptr)
                        {
                            return true;
                        }
                    }
                }
            }
        }

        if (ci == baseCi)
        {
            break;
        }
        ci -= Offsets::CallInfo::Stride;
    }

    return false;
}

bool PushNil(std::uintptr_t libBase, void* thread)
{
    if (Functions::Luau::lua_pushnil == 0)
    {
        return false;
    }
    const auto pushNil = Functions::Resolve<Functions::LuaPushNilFn>(libBase, Functions::Luau::lua_pushnil);
    pushNil(thread);
    return true;
}

void CreateTable(std::uintptr_t libBase, void* thread, int narr, int nrec)
{
    const auto createTable = Functions::Resolve<Functions::LuaCreateTableFn>(libBase, Functions::Luau::lua_createtable);
    createTable(thread, narr, nrec);
}

void* NewUserdataTagged(std::uintptr_t libBase, void* thread, std::size_t size, int tag)
{
    const auto newUserdata = Functions::Resolve<Functions::LuaNewUserdataTaggedFn>(
        libBase,
        Functions::Luau::lua_newuserdatatagged);
    return newUserdata(thread, size, tag);
}

void* NewUserdataTaggedWithMetatable(std::uintptr_t libBase, void* thread, std::size_t size, int tag)
{
    const auto newUserdata = Functions::Resolve<Functions::LuaNewUserdataTaggedWithMetatableFn>(
        libBase,
        Functions::Luau::lua_newuserdatataggedwithmetatable);
    return newUserdata(thread, size, tag);
}

void* ToUserdata(std::uintptr_t libBase, void* thread, int idx)
{
    const auto toUserdata = Functions::Resolve<Functions::LuaToUserdataFn>(
        libBase,
        Functions::Luau::lua_touserdata);
    return toUserdata(thread, idx);
}

bool TryGetInstanceUserdata(
    std::uintptr_t libBase,
    void* thread,
    int idx,
    InstanceUserdataRef& outRef)
{
    outRef = {};
    if (libBase == 0 || thread == nullptr)
    {
        return false;
    }

    const int top = GetTop(thread);
    const int absIdx = idx > 0 ? idx : top + idx + 1;
    if (absIdx <= 0 || absIdx > top)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Base);
    if (base < 0x10000)
    {
        return false;
    }

    const auto slot = base + static_cast<std::uintptr_t>(absIdx - 1) * sizeof(Luau::TValue);
    if (*reinterpret_cast<const std::int32_t*>(slot + Offsets::TValue::Type) !=
        Offsets::TValue::Userdata)
    {
        return false;
    }

    const auto udata = *reinterpret_cast<const std::uintptr_t*>(slot);
    if (udata < 0x10000)
    {
        return false;
    }

    const auto expectedTag = *reinterpret_cast<const std::int32_t*>(
        libBase + Offsets::Instance::UserdataTag);
    if (expectedTag < 0 || expectedTag > 255)
    {
        return false;
    }

    const auto actualTag = *reinterpret_cast<const std::uint8_t*>(
        udata + Offsets::LuauUserdata::Tag);
    if (actualTag != static_cast<std::uint8_t>(expectedTag))
    {
        return false;
    }

    const auto dataAddr = udata + Offsets::LuauUserdata::Data;
    const auto instance = *reinterpret_cast<const std::uintptr_t*>(dataAddr);
    const auto controlBlock = *reinterpret_cast<const std::uintptr_t*>(
        dataAddr + sizeof(std::uintptr_t));
    if (instance < 0x10000 ||
        *reinterpret_cast<const std::uintptr_t*>(instance + Offsets::Instance::This) != instance)
    {
        return false;
    }
    if (controlBlock != 0 && controlBlock < 0x10000)
    {
        return false;
    }

    outRef.instance = instance;
    outRef.controlBlock = controlBlock;
    outRef.tag = expectedTag;
    return true;
}

void RawSetI(std::uintptr_t libBase, void* thread, int idx, int n)
{
    const auto rawSetI = Functions::Resolve<Functions::LuaRawSetIFn>(libBase, Functions::Luau::lua_rawseti);
    rawSetI(thread, idx, n);
}

int SetMetaTable(std::uintptr_t libBase, void* thread, int objIndex)
{
    const auto setMetaTable = Functions::Resolve<Functions::LuaSetMetaTableFn>(libBase, Functions::Luau::lua_setmetatable);
    return setMetaTable(thread, objIndex);
}

int GetMetaTable(std::uintptr_t libBase, void* thread, int objIndex)
{
    const auto getMetaTable = Functions::Resolve<Functions::LuaGetMetaTableFn>(
        libBase,
        Functions::Luau::lua_getmetatable);
    return getMetaTable(thread, objIndex);
}

void DisableUserdataDirectAccessForObject(void* thread, int idx)
{
    if (thread == nullptr)
    {
        return;
    }

    const int top = GetTop(thread);
    const int absoluteIndex = idx > 0 ? idx : top + idx + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        return;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Base);
    const auto globalState = *reinterpret_cast<const std::uintptr_t*>(
        state + Offsets::LuaState::GlobalState);
    if (base < 0x10000 || globalState < 0x10000)
    {
        return;
    }

    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    if (*reinterpret_cast<const std::int32_t*>(slot + Offsets::TValue::Type) !=
        Offsets::TValue::Userdata)
    {
        return;
    }

    const auto udata = *reinterpret_cast<const std::uintptr_t*>(slot);
    if (udata < 0x10000)
    {
        return;
    }

    const auto utag = static_cast<std::uintptr_t>(
        *reinterpret_cast<const std::uint8_t*>(udata + Offsets::LuauUserdata::Tag));

    const auto directEntry = globalState + Offsets::GlobalState::UdataDirect +
        utag * Offsets::GlobalState::UdataDirectStride;
    *reinterpret_cast<std::uintptr_t*>(directEntry + Offsets::UdataDirect::IndexCallback) = 0;
    *reinterpret_cast<std::uintptr_t*>(directEntry + Offsets::UdataDirect::NewIndexCallback) = 0;
    *reinterpret_cast<std::uintptr_t*>(directEntry + Offsets::UdataDirect::NamecallCallback) = 0;
    *reinterpret_cast<std::int32_t*>(
        directEntry + Offsets::UdataDirect::IndexTm + Offsets::TValue::Type) = 0;
    *reinterpret_cast<std::int32_t*>(
        directEntry + Offsets::UdataDirect::NewIndexTm + Offsets::TValue::Type) = 0;
    *reinterpret_cast<std::int32_t*>(
        directEntry + Offsets::UdataDirect::NamecallTm + Offsets::TValue::Type) = 0;

    *reinterpret_cast<std::uintptr_t*>(
        globalState + Offsets::GlobalState::UdataDirectFields + utag * sizeof(std::uintptr_t)) = 0;
}

void SetReadOnly(std::uintptr_t libBase, void* thread, int objIndex, bool enabled)
{
    const auto setReadOnly = Functions::Resolve<Functions::LuaSetReadOnlyFn>(
        libBase,
        Functions::Luau::lua_setreadonly);
    setReadOnly(thread, objIndex, enabled ? 1 : 0);
}

void Replace(std::uintptr_t libBase, void* thread, int idx)
{
    const auto replace = Functions::Resolve<Functions::LuaReplaceFn>(libBase, Functions::Luau::lua_replace);
    replace(thread, idx);
}

int GetTop(void* thread)
{
    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Base);
    const auto top = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Top);
    return static_cast<int>((top - base) >> 4);
}

bool TryGetValueType(void* thread, int idx, std::int32_t& type)
{
    if (thread == nullptr)
    {
        return false;
    }

    const int top = GetTop(thread);
    const int absoluteIndex = idx > 0 ? idx : top + idx + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        return false;
    }

    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Base);
    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    type = *reinterpret_cast<const std::int32_t*>(slot + Offsets::TValue::Type);
    return true;
}

void Pop(void* thread, int count)
{
    *reinterpret_cast<std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Top) -=
        static_cast<std::uintptr_t>(count) * 16;
}

void PushNumber(void* thread, double value)
{
    auto* const topAddr = reinterpret_cast<std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Top);
    const std::uintptr_t slot = *topAddr;
    *reinterpret_cast<double*>(slot) = value;
    *reinterpret_cast<std::int32_t*>(slot + 12) = 3; // LUA_TNUMBER
    *topAddr = slot + 16;
}

void PushBoolean(void* thread, bool value)
{
    auto* const topAddr = reinterpret_cast<std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Top);
    const std::uintptr_t slot = *topAddr;
    *reinterpret_cast<std::int32_t*>(slot) = value ? 1 : 0;
    *reinterpret_cast<std::int32_t*>(slot + 12) = 1; // LUA_TBOOLEAN
    *topAddr = slot + 16;
}

void PushTable(void* thread, std::uintptr_t table)
{
    PushGcObject(thread, table, Offsets::TValue::Table);
}

void PushGcObject(void* thread, std::uintptr_t object, std::int32_t valueType)
{
    if (thread == nullptr || object < 0x10000)
    {
        return;
    }

    auto* const topAddr = reinterpret_cast<std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Top);
    const std::uintptr_t slot = *topAddr;
    *reinterpret_cast<std::uint64_t*>(slot) = object;
    *reinterpret_cast<std::uint32_t*>(slot + 8) = 0;
    *reinterpret_cast<std::int32_t*>(slot + 12) = valueType;
    *topAddr = slot + 16;
}

bool TryGetNumber(void* thread, int idx, double& outValue)
{
    if (idx <= 0 || idx > GetTop(thread))
    {
        return false;
    }

    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Base);
    const std::uintptr_t slot = base + static_cast<std::uintptr_t>(idx - 1) * 16;
    if (*reinterpret_cast<const std::int32_t*>(slot + 12) != 3)
    {
        return false;
    }

    outValue = *reinterpret_cast<const double*>(slot);
    return true;
}

bool TryGetBoolean(void* thread, int idx, bool& outValue)
{
    if (thread == nullptr)
    {
        return false;
    }

    const int top = GetTop(thread);
    const int absoluteIndex = idx > 0 ? idx : top + idx + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        return false;
    }

    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Base);
    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    if (*reinterpret_cast<const std::int32_t*>(slot + Offsets::TValue::Type) != 1)
    {
        return false;
    }

    outValue = *reinterpret_cast<const std::int32_t*>(slot) != 0;
    return true;
}

bool TryIsTableReadOnly(void* thread, int idx, bool& outReadOnly)
{
    if (thread == nullptr)
    {
        return false;
    }

    const int top = GetTop(thread);
    const int absoluteIndex = idx > 0 ? idx : top + idx + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        return false;
    }

    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Base);
    if (base < 0x10000)
    {
        return false;
    }

    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    if (*reinterpret_cast<const std::int32_t*>(slot + Offsets::TValue::Type) != Offsets::TValue::Table)
    {
        return false;
    }

    const auto tableAddress = *reinterpret_cast<const std::uintptr_t*>(slot);
    if (tableAddress < 0x10000)
    {
        return false;
    }

    const auto flags = *reinterpret_cast<const std::uint8_t*>(
        tableAddress + Offsets::LuaTable::ReadonlyFlags);
    outReadOnly = (flags & 1U) != 0;
    return true;
}

bool TryGetClosureType(void* thread, int idx, bool& outIsCClosure)
{
    if (thread == nullptr)
    {
        return false;
    }

    const int top = GetTop(thread);
    const int absoluteIndex = idx > 0 ? idx : top + idx + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Base);
    if (base < 0x10000)
    {
        return false;
    }

    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    if (*reinterpret_cast<const std::int32_t*>(slot + Offsets::TValue::Type) != Offsets::TValue::Function)
    {
        return false;
    }

    const auto closureAddress = *reinterpret_cast<const std::uintptr_t*>(slot);
    if (closureAddress < 0x10000)
    {
        return false;
    }

    const auto& closure =
        *reinterpret_cast<const Luau::Closure*>(closureAddress);
    if (closure.tt != Offsets::Closure::GcType)
    {
        return false;
    }

    if (closure.isC > 1)
    {
        return false;
    }

    outIsCClosure = closure.isC != 0;
    return true;
}

bool TryCloneClosure(std::uintptr_t libBase, void* thread, int idx)
{
    bool isCClosure = false;
    if (libBase == 0 || !TryGetClosureType(thread, idx, isCClosure))
    {
        return false;
    }

    const int top = GetTop(thread);
    const int absoluteIndex = idx > 0 ? idx : top + idx + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Base);
    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    const auto originalClosure = *reinterpret_cast<const std::uintptr_t*>(slot);
    if (originalClosure < 0x10000)
    {
        return false;
    }

    const auto env = *reinterpret_cast<const std::uintptr_t*>(
        originalClosure + Offsets::Closure::Env);
    const auto nupvalues = *reinterpret_cast<const std::uint8_t*>(
        originalClosure + Offsets::Closure::NUpvalues);

    std::uintptr_t clonedClosure = 0;
    if (isCClosure)
    {
        const auto newCClosure = Functions::Resolve<Functions::LuaNewCClosureFn>(
            libBase,
            Functions::Luau::luaF_newCclosure);
        clonedClosure = newCClosure(thread, static_cast<int>(nupvalues), env);
        if (clonedClosure < 0x10000)
        {
            return false;
        }

        *reinterpret_cast<std::uintptr_t*>(clonedClosure + Offsets::CClosure::DebugName) =
            *reinterpret_cast<const std::uintptr_t*>(
                originalClosure + Offsets::CClosure::DebugName);
        *reinterpret_cast<std::uintptr_t*>(clonedClosure + Offsets::CClosure::Continuation) =
            *reinterpret_cast<const std::uintptr_t*>(
                originalClosure + Offsets::CClosure::Continuation);
        *reinterpret_cast<std::uintptr_t*>(clonedClosure + Offsets::CClosure::F) =
            *reinterpret_cast<const std::uintptr_t*>(
                originalClosure + Offsets::CClosure::F);

        if (nupvalues > 0)
        {
            std::memcpy(
                reinterpret_cast<void*>(clonedClosure + Offsets::CClosure::Upvalues),
                reinterpret_cast<const void*>(originalClosure + Offsets::CClosure::Upvalues),
                static_cast<std::size_t>(nupvalues) * sizeof(Luau::TValue));
        }
    }
    else
    {
        const auto proto = *reinterpret_cast<const std::uintptr_t*>(
            originalClosure + Offsets::LuauClosure::Prototype);
        if (proto < 0x10000)
        {
            return false;
        }

        const auto newLClosure = Functions::Resolve<Functions::LuaNewLClosureFn>(
            libBase,
            Functions::Luau::luaF_newLclosure);
        clonedClosure = newLClosure(thread, static_cast<int>(nupvalues), env, proto);
        if (clonedClosure < 0x10000)
        {
            return false;
        }

        if (nupvalues > 0)
        {
            std::memcpy(
                reinterpret_cast<void*>(clonedClosure + Offsets::LuauClosure::Uprefs),
                reinterpret_cast<const void*>(originalClosure + Offsets::LuauClosure::Uprefs),
                static_cast<std::size_t>(nupvalues) * sizeof(Luau::TValue));
        }
    }

    auto* const topAddr = reinterpret_cast<std::uintptr_t*>(state + Offsets::LuaState::Top);
    const std::uintptr_t outSlot = *topAddr;
    *reinterpret_cast<std::uintptr_t*>(outSlot) = clonedClosure;
    *reinterpret_cast<std::uint32_t*>(outSlot + 8) = 0;
    *reinterpret_cast<std::int32_t*>(outSlot + Offsets::TValue::Type) =
        Offsets::TValue::Function;
    *topAddr = outSlot + sizeof(Luau::TValue);
    return true;
}

bool TryIsExecutorClosure(
    std::uintptr_t libBase,
    void* thread,
    int idx,
    bool& outIsExecutorClosure)
{
    bool isCClosure = false;
    if (!TryGetClosureType(thread, idx, isCClosure))
    {
        return false;
    }

    const int top = GetTop(thread);
    const int absoluteIndex = idx > 0 ? idx : top + idx + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Base);
    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    const auto closureAddress = *reinterpret_cast<const std::uintptr_t*>(slot);
    const auto& closure =
        *reinterpret_cast<const Luau::Closure*>(closureAddress);
    const auto closureEnvironment = closure.env;
    const auto threadGlobalTable = *reinterpret_cast<const std::uintptr_t*>(
        state + Offsets::LuaState::GlobalTable);
    if (closureEnvironment < 0x10000 || threadGlobalTable < 0x10000)
    {
        return false;
    }

    if (closureEnvironment == threadGlobalTable)
    {
        outIsExecutorClosure = true;
        return true;
    }

    PushTable(thread, closureEnvironment);
    const int environmentIndex = GetTop(thread);
    const int fieldStatus =
        GetField(libBase, thread, environmentIndex, "__stride_newcclosure");
    if (fieldStatus == 0)
    {
        Pop(thread, 2);
        outIsExecutorClosure = false;
        return true;
    }

    const auto valueSlot = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Top) - 16;
    const auto type =
        *reinterpret_cast<const std::int32_t*>(valueSlot + 12);
    const auto value =
        *reinterpret_cast<const std::uint32_t*>(valueSlot);
    Pop(thread, 2);

    outIsExecutorClosure = type == 1 && value != 0;
    return true;
}

bool IsExecutorThread(
    std::uintptr_t libBase,
    void* thread,
    const char* executorEnvRegistryKey)
{
    if (libBase == 0 || thread == nullptr || executorEnvRegistryKey == nullptr)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto threadGlobalTable = *reinterpret_cast<const std::uintptr_t*>(
        state + Offsets::LuaState::GlobalTable);
    if (threadGlobalTable < 0x10000)
    {
        return false;
    }

    const int envType = GetField(libBase, thread, kRegistryIndex, executorEnvRegistryKey);
    const auto envSlot = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Top) -
        sizeof(Luau::TValue);
    const auto executorEnv = *reinterpret_cast<const std::uintptr_t*>(envSlot);
    Pop(thread, 1);
    if (envType != Offsets::TValue::Table || executorEnv < 0x10000)
    {
        return false;
    }

    if (threadGlobalTable == executorEnv)
    {
        return true;
    }

    PushTable(thread, threadGlobalTable);
    if (GetMetaTable(libBase, thread, -1) == 0)
    {
        Pop(thread, 1);
        return false;
    }

    const int indexType = GetField(libBase, thread, -1, "__index");
    const auto indexSlot = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Top) -
        sizeof(Luau::TValue);
    const auto indexTable = *reinterpret_cast<const std::uintptr_t*>(indexSlot);
    Pop(thread, 3);

    return indexType == Offsets::TValue::Table && indexTable == executorEnv;
}

std::int32_t GetThreadIdentity(void* thread)
{
    const auto extraSpace = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Userdata);
    if (extraSpace < 0x10000)
    {
        return 0;
    }

    return *reinterpret_cast<const std::int32_t*>(extraSpace + Offsets::RobloxExtraSpace::Identity);
}

void SetThreadIdentity(void* thread, std::int32_t identity)
{
    const auto extraSpace = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Userdata);
    if (extraSpace < 0x10000)
    {
        return;
    }

    *reinterpret_cast<std::int32_t*>(extraSpace + Offsets::RobloxExtraSpace::Identity) = identity;
}

bool SetThreadCapabilities(
    void* thread,
    std::int32_t identity,
    std::uint64_t capabilities,
    std::uintptr_t libBase)
{
    if (thread == nullptr)
    {
        return false;
    }

    const auto extraSpace = *reinterpret_cast<const std::uintptr_t*>(
        reinterpret_cast<std::uintptr_t>(thread) + Offsets::LuaState::Userdata);
    if (extraSpace < 0x10000)
    {
        return false;
    }

    std::uint64_t effectiveCapabilities = capabilities;
    if (libBase != 0)
    {
        const auto toBasic =
            Functions::Resolve<Functions::IdentityToBasicCapabilitiesFn>(
                libBase,
                Functions::Luau::IdentityToBasicCapabilities);
        const auto getTlsContext =
            Functions::Resolve<Functions::GetThreadIdentityContextFn>(
                libBase,
                Functions::Luau::GetThreadIdentityContext);
        const std::uint64_t basic = toBasic(&identity);
        effectiveCapabilities = (capabilities & ~std::uint64_t{0xFF}) | (basic & 0xFFULL);

        const auto tls = getTlsContext(
            reinterpret_cast<void*>(libBase + Functions::Luau::ThreadIdentityContextKey),
            1);
        if (tls >= 0x10000)
        {
            *reinterpret_cast<std::int32_t*>(tls) = identity;
            *reinterpret_cast<std::uint64_t*>(tls + 40) = effectiveCapabilities;
        }
    }

    *reinterpret_cast<std::uint64_t*>(extraSpace + Offsets::RobloxExtraSpace::Capabilities) = effectiveCapabilities;
    *reinterpret_cast<std::int32_t*>(extraSpace + Offsets::RobloxExtraSpace::Identity) = identity;
    return *reinterpret_cast<const std::uint64_t*>(extraSpace + Offsets::RobloxExtraSpace::Capabilities) == effectiveCapabilities &&
        *reinterpret_cast<const std::int32_t*>(extraSpace + Offsets::RobloxExtraSpace::Identity) == identity;
}

bool SetTopClosureCapabilities(void* thread, int index, const std::uint64_t* capabilities)
{
    constexpr std::uint8_t kLuauProtoTag = 14;

    if (thread == nullptr || capabilities == nullptr)
    {
        Diagnostics::Error("SetTopClosureCapabilities: null thread or capabilities");
        return false;
    }

    const int top = GetTop(thread);
    const int absoluteIndex = index > 0 ? index : top + index + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        Diagnostics::Error("SetTopClosureCapabilities: invalid index ", index, " (top=", top, ")");
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Base);
    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    const auto closure = *reinterpret_cast<const std::uintptr_t*>(slot);
    bool isCClosure = false;
    if (!TryGetClosureType(thread, absoluteIndex, isCClosure) || isCClosure)
    {
        Diagnostics::Error("SetTopClosureCapabilities: closure check failed (index=", index,
                           ", closure=", Diagnostics::Hex(closure), ")");
        return false;
    }

    const auto rootProto = *reinterpret_cast<const std::uintptr_t*>(
        closure + Offsets::LuauClosure::Prototype);
    if (rootProto < 0x10000 || *reinterpret_cast<const std::uint8_t*>(rootProto + 1) != kLuauProtoTag)
    {
        Diagnostics::Error("SetTopClosureCapabilities: proto check failed (index=", index,
                           ", rootProto=", Diagnostics::Hex(rootProto), ")");
        return false;
    }

    std::vector<std::uintptr_t> pending{rootProto};
    std::unordered_set<std::uintptr_t> visited;
    while (!pending.empty())
    {
        const auto proto = pending.back();
        pending.pop_back();
        if (proto < 0x10000 || !visited.insert(proto).second)
        {
            continue;
        }

        *reinterpret_cast<const std::uint64_t**>(proto + Offsets::LuauPrototype::Userdata) = capabilities;

        const auto childCount = *reinterpret_cast<const std::int32_t*>(
            proto + Offsets::LuauPrototype::SizeChildPrototypes);
        if (childCount < 0 || childCount > 100000)
        {
            Diagnostics::Error("SetTopClosureCapabilities: invalid child count ", childCount,
                               " (index=", index, ", proto=", Diagnostics::Hex(proto), ")");
            return false;
        }

        if (childCount == 0)
        {
            continue;
        }

        const auto children = *reinterpret_cast<const std::uintptr_t*>(
            proto + Offsets::LuauPrototype::ChildPrototypes);
        if (children < 0x10000)
        {
            Diagnostics::Error("SetTopClosureCapabilities: invalid child prototype array (index=", index,
                               ", proto=", Diagnostics::Hex(proto), ", childCount=", childCount, ")");
            return false;
        }

        for (std::int32_t childIndex = 0; childIndex < childCount; ++childIndex)
        {
            pending.push_back(*reinterpret_cast<const std::uintptr_t*>(
                children + static_cast<std::uintptr_t>(childIndex) * sizeof(std::uintptr_t)));
        }
    }

    return true;
}

bool PushTValue(std::uintptr_t libBase, void* thread, const Luau::TValue& value)
{
    if (thread == nullptr || libBase == 0)
    {
        return false;
    }

    if (!PushNil(libBase, thread))
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto top = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Top);
    if (top < 0x10000 + sizeof(Luau::TValue))
    {
        return false;
    }

    *reinterpret_cast<Luau::TValue*>(top - sizeof(Luau::TValue)) = value;
    return true;
}

bool TryReadTValue(void* thread, int idx, Luau::TValue& outValue)
{
    if (thread == nullptr)
    {
        return false;
    }

    const int topCount = GetTop(thread);
    const int absIdx = idx > 0 ? idx : topCount + idx + 1;
    if (absIdx <= 0 || absIdx > topCount)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Base);
    if (base < 0x10000)
    {
        return false;
    }

    outValue = *reinterpret_cast<const Luau::TValue*>(
        base + static_cast<std::uintptr_t>(absIdx - 1) * sizeof(Luau::TValue));
    return true;
}

int GetInfo(std::uintptr_t libBase, void* thread, int level, const char* what, void* ar)
{
    if (libBase == 0 || thread == nullptr || what == nullptr || ar == nullptr)
    {
        return 0;
    }

    const auto fn = Functions::Resolve<Functions::LuaGetInfoFn>(
        libBase,
        Functions::Luau::lua_getinfo);
    return fn(thread, level, what, ar);
}

}
