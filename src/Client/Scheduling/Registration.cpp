#include <Stride/Client/Scheduling/Registration.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <atomic>
#include <cstdint>
#include <iostream>
#include <mutex>
#include <sys/mman.h>
#include <unistd.h>
#include <vector>

namespace Stride::Client::Scheduling {

namespace {

struct HookState
{
    struct PendingCallback
    {
        StepCallback callback = nullptr;
        void* userData = nullptr;
    };

    std::uintptr_t libBase = 0;
    Functions::JobStepFn origStep = nullptr;
    std::mutex mutex;
    std::vector<PendingCallback> callbacks;
    std::atomic<bool> armed{false};
};

HookState gHookState;
std::atomic<bool> gLoggedLockMismatch{false};

std::uintptr_t HookedWaitingHybridScriptsStep(void* job, void* stats)
{
    Functions::JobStepFn origStep = nullptr;
    std::vector<HookState::PendingCallback> callbacks;
    {
        std::lock_guard lock(gHookState.mutex);
        origStep = gHookState.origStep;
        std::uintptr_t dataModel = 0;
        if (gHookState.libBase != 0 && Runtime::TryAcquireDataModel(gHookState.libBase, dataModel))
        {
            const auto parallelFlag = *reinterpret_cast<const std::uint8_t*>(
                dataModel + Offsets::DataModel::ParallelStepFlag);
            const auto writeLockOwner = *reinterpret_cast<const std::uintptr_t*>(
                dataModel + Offsets::DataModel::WriteLockOwner);
            const auto getLockThreadId = Functions::Resolve<Functions::GetLockThreadIdFn>(
                gHookState.libBase,
                Functions::Luau::GetLockThreadId);
            const auto currentLockThreadId = getLockThreadId();
            if ((parallelFlag & 1U) != 0 || writeLockOwner != currentLockThreadId)
            {
                if (!gLoggedLockMismatch.exchange(true, std::memory_order_acq_rel))
                {
                    Diagnostics::Debug(
                        "client: deferring WaitingHybridScriptsJob::step callback (parallel=",
                        (parallelFlag & 1U) != 0 ? "yes" : "no",
                        " lockOwner=",
                        Diagnostics::Hex(writeLockOwner),
                        " current=",
                        Diagnostics::Hex(currentLockThreadId),
                        ")");
                }
                return origStep(job, stats);
            }
        }

        if (gHookState.armed.exchange(false, std::memory_order_acq_rel))
        {
            auto* const slot = reinterpret_cast<std::uintptr_t*>(
                gHookState.libBase + Offsets::Scheduler::WaitingHybridScriptsJobStepSlot);
            *slot = reinterpret_cast<std::uintptr_t>(origStep);
            const auto pageSize = static_cast<std::uintptr_t>(::sysconf(_SC_PAGESIZE));
            if (pageSize != 0)
            {
                const auto slotAddr = reinterpret_cast<std::uintptr_t>(slot);
                const auto pageStart = slotAddr & ~(pageSize - 1);
                ::mprotect(reinterpret_cast<void*>(pageStart), pageSize, PROT_READ);
            }
            callbacks.swap(gHookState.callbacks);
            gLoggedLockMismatch.store(false, std::memory_order_release);
        }
    }

    for (const auto& entry : callbacks)
    {
        Diagnostics::Debug("client: WaitingHybridScriptsJob::step callback reached");
        if (entry.callback != nullptr)
        {
            entry.callback(job, entry.userData);
        }
    }
    return origStep(job, stats);
}

}

bool InstallStepHook(std::uintptr_t libBase, StepCallback callback, void* userData)
{
    if (libBase == 0 || callback == nullptr)
    {
        return false;
    }

    std::lock_guard lock(gHookState.mutex);
    const auto slotAddr = libBase + Offsets::Scheduler::WaitingHybridScriptsJobStepSlot;
    const auto pageSize = static_cast<std::uintptr_t>(::sysconf(_SC_PAGESIZE));
    if (pageSize == 0)
    {
        return false;
    }
    const auto pageStart = slotAddr & ~(pageSize - 1);

    if (::mprotect(reinterpret_cast<void*>(pageStart), pageSize, PROT_READ | PROT_WRITE) != 0)
    {
        return false;
    }

    auto* const slot = reinterpret_cast<std::uintptr_t*>(slotAddr);
    if (!gHookState.armed.load(std::memory_order_acquire))
    {
        gHookState.libBase = libBase;
        gHookState.origStep = reinterpret_cast<Functions::JobStepFn>(*slot);
        if (gHookState.origStep == nullptr)
        {
            return false;
        }
    }
    else if (gHookState.libBase != libBase)
    {
        return false;
    }

    gHookState.callbacks.push_back({callback, userData});
    if (gHookState.armed.load(std::memory_order_acquire))
    {
        return true;
    }

    gHookState.armed.store(true, std::memory_order_release);

    *slot = reinterpret_cast<std::uintptr_t>(&HookedWaitingHybridScriptsStep);
    Diagnostics::Debug("client: hook installed for WaitingHybridScriptsJob::step");
    return true;
}

bool ScheduleOnScheduler(std::uintptr_t libBase, StepCallback callback, void* userData)
{
    return InstallStepHook(libBase, callback, userData);
}

void UninstallStepHook(std::uintptr_t libBase)
{
    std::lock_guard lock(gHookState.mutex);
    gHookState.armed.store(false, std::memory_order_release);
    gHookState.callbacks.clear();
    if (gHookState.origStep != nullptr)
    {
        auto* const slot = reinterpret_cast<std::uintptr_t*>(
            libBase + Offsets::Scheduler::WaitingHybridScriptsJobStepSlot);
        *slot = reinterpret_cast<std::uintptr_t>(gHookState.origStep);
    }
}

}
