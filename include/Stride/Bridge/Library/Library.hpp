#pragma once

#include <Stride/Bridge/Execution/Environment.hpp>

#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

namespace Stride::Bridge::Library {

struct GcObjectEntry
{
    std::uintptr_t object = 0;
    std::int32_t valueType = 0;
};

void RegisterAll(Execution::Environment& env, std::uintptr_t libBase);
std::uintptr_t GetLibBase() noexcept;

bool TryCollectGcObjects(
    void* L,
    bool includeTables,
    std::vector<GcObjectEntry>& outEntries,
    std::string& outError);

bool TryPushRawMetatable(std::uintptr_t libBase, void* L, int objectIndex);
bool TrySetRawMetatable(std::uintptr_t libBase, void* L, int objectIndex, int metatableIndex);
bool TryHookClosure(
    std::uintptr_t libBase,
    void* L,
    int targetIndex,
    int hookIndex,
    std::string_view callerName,
    std::string& outError);
void PropagateClonedClosureHook(
    std::uintptr_t libBase,
    void* L,
    std::uintptr_t sourceClosure,
    std::uintptr_t clonedClosure);

void RegisterExecutor(Execution::Environment& env);
void RegisterClipboard(Execution::Environment& env);
void RegisterHttp(Execution::Environment& env);
void RegisterScripts(Execution::Environment& env);
void RegisterReflection(Execution::Environment& env);
void RegisterMetatable(Execution::Environment& env);
void RegisterClosures(Execution::Environment& env);
void RegisterDebug(Execution::Environment& env);
void RegisterDrawing(Execution::Environment& env);
void RegisterEncoding(Execution::Environment& env);
void RegisterInput(Execution::Environment& env);

}
