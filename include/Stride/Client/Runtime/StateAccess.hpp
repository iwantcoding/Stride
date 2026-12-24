#pragma once

#include <Stride/Client/Functions.hpp>

#include <cstddef>
#include <cstdint>

namespace Stride::Client::Runtime {

inline constexpr int kRegistryIndex = -10000;
inline constexpr int kGlobalsIndex = -10002;
inline constexpr int kTypeNil = 0;

struct RuntimeState
{
    std::uintptr_t dataModel = 0;
    std::uintptr_t scriptContext = 0;
    void* luaState = nullptr;
};

bool TryAcquireDataModel(std::uintptr_t libBase, std::uintptr_t& outDataModel);
bool TryAcquireScriptContext(std::uintptr_t dataModel, std::uintptr_t& outScriptContext);
bool TryAcquireLuaState(std::uintptr_t scriptContext, void*& outLuaState);
bool TryAcquireRuntimeState(std::uintptr_t libBase, RuntimeState& outState);

void* NewThread(std::uintptr_t libBase, void* rootState);
int LoadBytecode(
    std::uintptr_t libBase,
    void* thread,
    const char* chunkName,
    const char* data,
    std::size_t size,
    int env);
int ResumeThread(std::uintptr_t libBase, void* thread, void* from, int narg);
void PopThread(void* rootState);

void PushCFunction(std::uintptr_t libBase, void* thread, Functions::LuaCFunction fn, const char* debugName);
void SetField(std::uintptr_t libBase, void* thread, int idx, const char* key);
int GetField(std::uintptr_t libBase, void* thread, int idx, const char* key);
void PushLString(std::uintptr_t libBase, void* thread, const char* str, std::size_t len);
const char* ToLString(std::uintptr_t libBase, void* thread, int idx, std::size_t* len);
void PushValue(std::uintptr_t libBase, void* thread, int idx);
void CreateTable(std::uintptr_t libBase, void* thread, int narr, int nrec);
int SetMetaTable(std::uintptr_t libBase, void* thread, int objIndex);
void Replace(std::uintptr_t libBase, void* thread, int idx);

int GetTop(void* thread);
void Pop(void* thread, int count);
void PushNumber(void* thread, double value);
bool TryGetNumber(void* thread, int idx, double& outValue);
std::int32_t GetThreadIdentity(void* thread);
void SetThreadIdentity(void* thread, std::int32_t identity);

}
