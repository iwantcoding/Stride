#pragma once

#include <Stride/Bridge/Execution/Environment.hpp>

#include <cstdint>
#include <string>
#include <string_view>

namespace Stride::Bridge::Library {

void RegisterAll(Execution::Environment& env, std::uintptr_t libBase);
std::uintptr_t GetLibBase() noexcept;

bool TryPushRawMetatable(std::uintptr_t libBase, void* L, int objectIndex);
bool TrySetRawMetatable(std::uintptr_t libBase, void* L, int objectIndex, int metatableIndex);
bool TryHookClosure(
    std::uintptr_t libBase,
    void* L,
    int targetIndex,
    int hookIndex,
    std::string_view callerName,
    std::string& outError);

void RegisterExecutor(Execution::Environment& env);
void RegisterClipboard(Execution::Environment& env);
void RegisterHttp(Execution::Environment& env);
void RegisterScripts(Execution::Environment& env);
void RegisterReflection(Execution::Environment& env);
void RegisterMetatable(Execution::Environment& env);
void RegisterClosures(Execution::Environment& env);
void RegisterDrawing(Execution::Environment& env);
void RegisterEncoding(Execution::Environment& env);

}
