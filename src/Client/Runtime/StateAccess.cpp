#include <Stride/Client/Runtime/StateAccess.hpp>

#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>

#include <array>
#include <cstddef>
#include <cstring>
#include <iostream>
#include <string_view>
#include <unordered_set>
#include <vector>

namespace Stride::Client::Runtime {

namespace {

std::string_view ReadLibCxxString(std::uintptr_t addr)
{
    if (addr < 0x10000)
    {
        return {};
    }
    const auto* raw = reinterpret_cast<const std::uint8_t*>(addr);
    if ((raw[0] & 1U) == 0U)
    {
        const std::size_t len = static_cast<std::size_t>(raw[0] >> 1U);
        if (len > 22)
        {
            return {};
        }
        return {reinterpret_cast<const char*>(raw + 1), len};
    }

    std::size_t len = 0;
    const char* ptr = nullptr;
    std::memcpy(&len, raw + 8, sizeof(len));
    std::memcpy(&ptr, raw + 16, sizeof(ptr));
    if (len == 0 || len > 256 || ptr == nullptr)
    {
        return {};
    }
    return {ptr, len};
}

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
        if (ReadLibCxxString(namePtr) == className)
        {
            return child;
        }
    }

    return 0;
}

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
    std::uint32_t nargs)
{
    if (libBase == 0 || scriptContext < 0x10000 || thread == nullptr)
    {
        return -1;
    }

    LiveThreadRef liveThread{};
    liveThread.thread = thread;
    LiveThreadRef* liveThreadPointer = &liveThread;
    std::array<std::byte, Offsets::ScriptResumeResult::Size> result{};

    const auto resume = Functions::Resolve<Functions::ScriptContextResumeFn>(
        libBase,
        Functions::Luau::ScriptContextResume);
    resume(
        result.data(),
        reinterpret_cast<void*>(scriptContext + Offsets::ScriptContext::ResumeFacet),
        reinterpret_cast<void* const*>(&liveThreadPointer),
        nargs,
        0,
        nullptr);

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

void CreateTable(std::uintptr_t libBase, void* thread, int narr, int nrec)
{
    const auto createTable = Functions::Resolve<Functions::LuaCreateTableFn>(libBase, Functions::Luau::lua_createtable);
    createTable(thread, narr, nrec);
}

int SetMetaTable(std::uintptr_t libBase, void* thread, int objIndex)
{
    const auto setMetaTable = Functions::Resolve<Functions::LuaSetMetaTableFn>(libBase, Functions::Luau::lua_setmetatable);
    return setMetaTable(thread, objIndex);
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

bool SetThreadCapabilities(void* thread, std::int32_t identity, std::uint64_t capabilities)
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

    *reinterpret_cast<std::uint64_t*>(extraSpace + Offsets::RobloxExtraSpace::Capabilities) = capabilities;
    *reinterpret_cast<std::int32_t*>(extraSpace + Offsets::RobloxExtraSpace::Identity) = identity;
    return *reinterpret_cast<const std::uint64_t*>(extraSpace + Offsets::RobloxExtraSpace::Capabilities) == capabilities &&
        *reinterpret_cast<const std::int32_t*>(extraSpace + Offsets::RobloxExtraSpace::Identity) == identity;
}

bool SetTopClosureCapabilities(void* thread, int index, const std::uint64_t* capabilities)
{
    if (thread == nullptr || capabilities == nullptr)
    {
        std::clog << "[StrideClient] SetTopClosureCapabilities failed: null arg"
                  << " thread=" << thread
                  << " capabilities=" << capabilities << "\n";
        return false;
    }

    const int top = GetTop(thread);
    const int absoluteIndex = index > 0 ? index : top + index + 1;
    if (absoluteIndex <= 0 || absoluteIndex > top)
    {
        std::clog << "[StrideClient] SetTopClosureCapabilities failed: invalid index"
                  << " index=" << index
                  << " top=" << top
                  << " absoluteIndex=" << absoluteIndex << "\n";
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(thread);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(state + Offsets::LuaState::Base);
    const auto slot = base + static_cast<std::uintptr_t>(absoluteIndex - 1) * 16;
    const auto slotTag = *reinterpret_cast<const std::int32_t*>(slot + 12);
    const auto closure = *reinterpret_cast<const std::uintptr_t*>(slot);
    if (closure < 0x10000 || *reinterpret_cast<const std::uint8_t*>(closure + 1) != 7 ||
        *reinterpret_cast<const std::uint8_t*>(closure + 3) != 0)
    {
        std::clog << "[StrideClient] SetTopClosureCapabilities failed: closure check"
                  << " index=" << index
                  << " slotTag=" << slotTag
                  << " closure=0x" << std::hex << closure << std::dec;
        if (closure >= 0x10000)
        {
            std::clog << " b0=" << static_cast<unsigned>(*reinterpret_cast<const std::uint8_t*>(closure + 0))
                      << " b1=" << static_cast<unsigned>(*reinterpret_cast<const std::uint8_t*>(closure + 1))
                      << " b2=" << static_cast<unsigned>(*reinterpret_cast<const std::uint8_t*>(closure + 2))
                      << " b3=" << static_cast<unsigned>(*reinterpret_cast<const std::uint8_t*>(closure + 3));
        }
        std::clog << "\n";
        return false;
    }

    const auto rootProto = *reinterpret_cast<const std::uintptr_t*>(
        closure + Offsets::LuauClosure::Prototype);
    if (rootProto < 0x10000 || *reinterpret_cast<const std::uint8_t*>(rootProto + 1) != 14)
    {
        std::clog << "[StrideClient] SetTopClosureCapabilities failed: proto check"
                  << " index=" << index
                  << " closure=0x" << std::hex << closure
                  << " rootProto=0x" << rootProto << std::dec;
        if (rootProto >= 0x10000)
        {
            std::clog << " b0=" << static_cast<unsigned>(*reinterpret_cast<const std::uint8_t*>(rootProto + 0))
                      << " b1=" << static_cast<unsigned>(*reinterpret_cast<const std::uint8_t*>(rootProto + 1))
                      << " b2=" << static_cast<unsigned>(*reinterpret_cast<const std::uint8_t*>(rootProto + 2))
                      << " b3=" << static_cast<unsigned>(*reinterpret_cast<const std::uint8_t*>(rootProto + 3));
        }
        std::clog << "\n";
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
            std::clog << "[StrideClient] SetTopClosureCapabilities failed: invalid childCount"
                      << " index=" << index
                      << " proto=0x" << std::hex << proto << std::dec
                      << " childCount=" << childCount << "\n";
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
            std::clog << "[StrideClient] SetTopClosureCapabilities failed: invalid children ptr"
                      << " index=" << index
                      << " proto=0x" << std::hex << proto
                      << " children=0x" << children << std::dec
                      << " childCount=" << childCount << "\n";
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

}
