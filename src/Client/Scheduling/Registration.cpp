#include <Stride/Client/Scheduling/Registration.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>

#include <atomic>
#include <iostream>
#include <sys/mman.h>
#include <unistd.h>

namespace Stride::Client::Scheduling {

namespace {

struct HookState
{
    std::uintptr_t libBase = 0;
    Functions::JobStepFn origStep = nullptr;
    StepCallback callback = nullptr;
    void* userData = nullptr;
    std::atomic<bool> armed{false};
};

HookState gHookState;

std::uintptr_t HookedWaitingHybridScriptsStep(void* job, void* stats)
{
    const Functions::JobStepFn origStep = gHookState.origStep;
    const StepCallback callback = gHookState.callback;
    void* const userData = gHookState.userData;
    const bool invokeCallback = gHookState.armed.exchange(false, std::memory_order_acq_rel);

    if (invokeCallback)
    {
        auto* const slot = reinterpret_cast<std::uintptr_t*>(
            gHookState.libBase + Offsets::Scheduler::WaitingHybridScriptsJobStepSlot);
        *slot = reinterpret_cast<std::uintptr_t>(origStep);
    }

    if (invokeCallback && callback != nullptr)
    {
        Diagnostics::Debug("client: WaitingHybridScriptsJob::step callback reached");
        callback(job, userData);
    }
    return origStep(job, stats);
}

}

bool InstallStepHook(std::uintptr_t libBase, StepCallback callback, void* userData)
{
    const auto slotAddr = libBase + Offsets::Scheduler::WaitingHybridScriptsJobStepSlot;
    const auto pageSize = static_cast<std::uintptr_t>(::sysconf(_SC_PAGESIZE));
    const auto pageStart = slotAddr & ~(pageSize - 1);

    if (::mprotect(reinterpret_cast<void*>(pageStart), pageSize, PROT_READ | PROT_WRITE) != 0)
    {
        return false;
    }

    auto* const slot = reinterpret_cast<std::uintptr_t*>(slotAddr);
    gHookState.libBase = libBase;
    gHookState.origStep = reinterpret_cast<Functions::JobStepFn>(*slot);
    gHookState.callback = callback;
    gHookState.userData = userData;
    gHookState.armed.store(true, std::memory_order_release);

    *slot = reinterpret_cast<std::uintptr_t>(&HookedWaitingHybridScriptsStep);
    Diagnostics::Debug("client: hook installed for WaitingHybridScriptsJob::step");
    return true;
}

void UninstallStepHook(std::uintptr_t libBase)
{
    gHookState.armed.store(false, std::memory_order_release);
    if (gHookState.origStep != nullptr)
    {
        auto* const slot = reinterpret_cast<std::uintptr_t*>(
            libBase + Offsets::Scheduler::WaitingHybridScriptsJobStepSlot);
        *slot = reinterpret_cast<std::uintptr_t>(gHookState.origStep);
    }
}

}
