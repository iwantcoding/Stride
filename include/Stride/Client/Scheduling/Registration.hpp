#pragma once

#include <cstdint>

namespace Stride::Client::Scheduling {

using StepCallback = void (*)(void* userData);

bool InstallStepHook(std::uintptr_t libBase, StepCallback callback, void* userData);
void UninstallStepHook(std::uintptr_t libBase);

}
