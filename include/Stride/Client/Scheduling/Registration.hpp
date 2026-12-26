#pragma once

#include <cstdint>

namespace Stride::Client::Scheduling {

using StepCallback = void (*)(void* job, void* userData);

bool InstallStepHook(std::uintptr_t libBase, StepCallback callback, void* userData);
bool ScheduleOnScheduler(std::uintptr_t libBase, StepCallback callback, void* userData);
void UninstallStepHook(std::uintptr_t libBase);

}
