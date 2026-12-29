#pragma once

#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/Structs.hpp>

#include <cstddef>
#include <cstdint>
#include <optional>
#include <string_view>

namespace Stride::Client::Runtime {

inline constexpr int kRegistryIndex = -10000;
inline constexpr int kGlobalsIndex = -10002;
inline constexpr int kThrowErrorSentinel = -2;
inline constexpr int kTypeNil = 0;
inline constexpr int kTypeString = Offsets::TValue::String;
inline constexpr int kTypeTable = Offsets::TValue::Table;
inline constexpr int kTypeUserdata = Offsets::TValue::Userdata;
inline constexpr int kTypeObject = Offsets::TValue::Object;

struct RuntimeState
{
    std::uintptr_t dataModel = 0;
    std::uintptr_t scriptContext = 0;
    void* luaState = nullptr;
};

struct SharedLiveThreadRef
{
    void* object = nullptr;
    void* control = nullptr;
};

static_assert(sizeof(SharedLiveThreadRef) == 2 * sizeof(void*));
static_assert(offsetof(SharedLiveThreadRef, control) == sizeof(void*));

bool TryAcquireDataModel(std::uintptr_t libBase, std::uintptr_t& outDataModel);
bool TryAcquireScriptContext(std::uintptr_t dataModel, std::uintptr_t& outScriptContext);
bool TryAcquireLuaState(std::uintptr_t scriptContext, void*& outLuaState);
bool TryAcquireRuntimeState(std::uintptr_t libBase, RuntimeState& outState);
bool TryGetThreadScriptContext(void* thread, std::uintptr_t& outScriptContext);
bool EnableRequireBypass(std::uintptr_t scriptContext);
bool TrySetRequireBypass(
    std::uintptr_t scriptContext,
    std::uint8_t value,
    std::uint8_t* outPrevious = nullptr);
std::optional<std::string_view> ReadString(
    std::uintptr_t address,
    std::size_t maxLength);

void* NewThread(std::uintptr_t libBase, void* rootState);
int LoadBytecode(
    std::uintptr_t libBase,
    void* thread,
    const char* chunkName,
    const char* data,
    std::size_t size,
    int env);
int ResumeThread(std::uintptr_t libBase, void* thread, void* from, int nargs);
int ResumeThroughScriptContext(
    std::uintptr_t libBase,
    std::uintptr_t scriptContext,
    void* thread,
    std::uint32_t nargs,
    bool forceQueue = false);
void PopThread(void* rootState);

void PushCFunction(std::uintptr_t libBase, void* thread, Functions::LuaCFunction fn, const char* debugName);
void PushCClosure(
    std::uintptr_t libBase,
    void* thread,
    Functions::LuaCFunction fn,
    const char* debugName,
    Functions::LuaContinuation continuation,
    int nupvalues = 0);
void PushLightUserdata(void* thread, void* pointer);
void SetClosureEnvironment(void* thread, int closureIndex, int environmentIndex);
void Remove(void* thread, int index);
bool PrepareClosureCall(
    std::uintptr_t libBase,
    void* thread,
    int nargs,
    const char* fieldName);
void Call(
    std::uintptr_t libBase,
    void* thread,
    int nargs,
    int nresults);
bool CallStackClosureYieldable(
    std::uintptr_t libBase,
    void* thread,
    int nargs,
    int& resultCount);
void SetField(std::uintptr_t libBase, void* thread, int idx, const char* key);
int GetField(std::uintptr_t libBase, void* thread, int idx, const char* key);
void PushLString(std::uintptr_t libBase, void* thread, const char* str, std::size_t len);
const char* ToLString(std::uintptr_t libBase, void* thread, int idx, std::size_t* len);
void PushValue(std::uintptr_t libBase, void* thread, int idx);
int Next(std::uintptr_t libBase, void* thread, int idx);
int PushThread(std::uintptr_t libBase, void* thread);
int Yield(std::uintptr_t libBase, void* thread, int nresults);
bool TryGetValueType(void* thread, int idx, std::int32_t& type);
bool PushCallerEnvironment(void* thread);
bool TryGetCallerCapabilities(void* thread, const std::uint64_t*& capabilities);
bool PushNil(std::uintptr_t libBase, void* thread);
void CreateTable(std::uintptr_t libBase, void* thread, int narr, int nrec);
struct InstanceUserdataRef
{
    std::uintptr_t instance = 0;
    std::uintptr_t controlBlock = 0;
    std::int32_t tag = 0;
};

void* NewUserdataTagged(std::uintptr_t libBase, void* thread, std::size_t size, int tag = 0);
void* NewUserdataTaggedWithMetatable(std::uintptr_t libBase, void* thread, std::size_t size, int tag);
void* ToUserdata(std::uintptr_t libBase, void* thread, int idx);
bool TryGetInstanceUserdata(
    std::uintptr_t libBase,
    void* thread,
    int idx,
    InstanceUserdataRef& outRef);
void RawSetI(std::uintptr_t libBase, void* thread, int idx, int n);
int SetMetaTable(std::uintptr_t libBase, void* thread, int objIndex);
int GetMetaTable(std::uintptr_t libBase, void* thread, int objIndex);
void DisableUserdataDirectAccessForObject(void* thread, int idx);
void SetReadOnly(std::uintptr_t libBase, void* thread, int objIndex, bool enabled);
void Replace(std::uintptr_t libBase, void* thread, int idx);

int GetTop(void* thread);
void Pop(void* thread, int count);
void PushNumber(void* thread, double value);
void PushBoolean(void* thread, bool value);
void PushTable(void* thread, std::uintptr_t table);
void PushGcObject(void* thread, std::uintptr_t object, std::int32_t valueType);
bool TryGetNumber(void* thread, int idx, double& outValue);
bool TryGetBoolean(void* thread, int idx, bool& outValue);
bool TryIsTableReadOnly(void* thread, int idx, bool& outReadOnly);
bool TryGetClosureType(void* thread, int idx, bool& outIsCClosure);
bool TryCloneClosure(std::uintptr_t libBase, void* thread, int idx);
bool TryIsExecutorClosure(
    std::uintptr_t libBase,
    void* thread,
    int idx,
    bool& outIsExecutorClosure);
bool IsExecutorThread(
    std::uintptr_t libBase,
    void* thread,
    const char* executorEnvRegistryKey);
std::int32_t GetThreadIdentity(void* thread);
void SetThreadIdentity(void* thread, std::int32_t identity);
bool SetThreadCapabilities(
    void* thread,
    std::int32_t identity,
    std::uint64_t capabilities,
    std::uintptr_t libBase = 0);
bool SetTopClosureCapabilities(void* thread, int index, const std::uint64_t* capabilities);

bool PushTValue(std::uintptr_t libBase, void* thread, const Luau::TValue& value);
bool TryReadTValue(void* thread, int idx, Luau::TValue& outValue);
int GetInfo(std::uintptr_t libBase, void* thread, int level, const char* what, void* ar);

}
