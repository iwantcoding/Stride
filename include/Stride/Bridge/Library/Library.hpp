#pragma once

#include <Stride/Bridge/Execution/Environment.hpp>

#include <cstdint>

namespace Stride::Bridge::Library {

void RegisterAll(Execution::Environment& env, std::uintptr_t libBase);
std::uintptr_t GetLibBase() noexcept;

void RegisterMiscellaneous(Execution::Environment& env);
void RegisterScripts(Execution::Environment& env);
void RegisterReflection(Execution::Environment& env);
void RegisterClosures(Execution::Environment& env);

}
