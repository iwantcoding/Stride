#include <Stride/Client/Runtime/StateAccess.hpp>

#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>

#include <cstring>
#include <string_view>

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

int ResumeThread(std::uintptr_t libBase, void* thread, void* from, int narg)
{
    const auto fn = Functions::Resolve<Functions::LuaResumeFn>(libBase, Functions::Luau::lua_resume);
    return fn(thread, from, narg);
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

}
