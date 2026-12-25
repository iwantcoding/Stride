#include <Stride/Client/Scheduling/Dispatch.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <Stride/Client/Runtime/Capabilities.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Scheduling/Registration.hpp>

#include <atomic>
#include <iostream>
#include <utility>

namespace Stride::Client::Scheduling {

namespace {

constexpr int kLuaOk = 0;
constexpr int kLuaYield = 1;
constexpr int kLuaRuntimeError = 2;

struct PendingDispatch
{
    DispatchRequest request{};
    std::atomic<bool> ready{false};
    std::atomic<bool> reserved{false};

    DispatchRequest activeRequest{};
    void* executorState = nullptr;
    void* executorRootState = nullptr;
    void* loaderParentState = nullptr;
    int activeLoadStatus = 0;
    bool taskScheduled = false;
    bool submissionInProgress = false;
    bool completionReady = false;
    int completionStatus = kLuaOk;
    std::string completionError;
};

PendingDispatch gPendingDispatch;

void FinishActiveRequest(int resumeStatus, std::string errorMessage)
{
    if (!gPendingDispatch.reserved.load(std::memory_order_acquire))
    {
        return;
    }

    if (gPendingDispatch.submissionInProgress)
    {
        gPendingDispatch.completionReady = true;
        gPendingDispatch.completionStatus = resumeStatus;
        gPendingDispatch.completionError = std::move(errorMessage);
        return;
    }

    if (gPendingDispatch.loaderParentState != nullptr)
    {
        Runtime::PopThread(gPendingDispatch.loaderParentState);
        gPendingDispatch.loaderParentState = nullptr;
    }

    auto onComplete = std::move(gPendingDispatch.activeRequest.onComplete);
    const int loadStatus = gPendingDispatch.activeLoadStatus;
    gPendingDispatch.activeRequest = {};
    gPendingDispatch.completionReady = false;
    gPendingDispatch.completionError.clear();
    gPendingDispatch.reserved.store(false, std::memory_order_release);

    if (onComplete)
    {
        onComplete(loadStatus, resumeStatus, std::move(errorMessage));
    }
}

int TaskCompleteSuccess(void* /*thread*/)
{
    FinishActiveRequest(kLuaOk, {});
    return 0;
}

int TaskCompleteFailure(void* thread)
{
    if (!gPendingDispatch.reserved.load(std::memory_order_acquire))
    {
        return 0;
    }

    std::size_t errorLength = 0;
    const char* error = Runtime::ToLString(
        gPendingDispatch.activeRequest.libBase,
        thread,
        1,
        &errorLength);

    FinishActiveRequest(
        kLuaRuntimeError,
        error != nullptr && errorLength > 0
            ? std::string(error, errorLength)
            : std::string{"Luau task failed without a string error value."});
    return 0;
}

int TaskScheduled(void* /*thread*/)
{
    gPendingDispatch.taskScheduled = true;
    return 0;
}

std::string ReadStackError(const DispatchRequest& request, void* thread)
{
    std::size_t errorLength = 0;
    const char* error = Runtime::ToLString(request.libBase, thread, -1, &errorLength);
    return error != nullptr && errorLength > 0
        ? std::string(error, errorLength)
        : std::string{"Luau returned a non-string error value."};
}

void OnSchedulerStep(void* /*job*/, void* /*userData*/)
{
    if (!gPendingDispatch.ready.exchange(false, std::memory_order_acq_rel))
    {
        return;
    }

    gPendingDispatch.activeRequest = std::move(gPendingDispatch.request);
    DispatchRequest& request = gPendingDispatch.activeRequest;

    if (gPendingDispatch.executorRootState != request.rootState)
    {
        gPendingDispatch.executorRootState = request.rootState;
        gPendingDispatch.executorState = nullptr;
    }

    bool executorStateCreated = false;
    if (gPendingDispatch.executorState == nullptr)
    {
        gPendingDispatch.executorState = Runtime::NewThread(request.libBase, request.rootState);
        if (gPendingDispatch.executorState == nullptr)
        {
            gPendingDispatch.activeLoadStatus = 0;
            FinishActiveRequest(kLuaRuntimeError, "lua_newthread returned null.");
            return;
        }
        executorStateCreated = true;

        if (request.onBeforeLoad)
        {
            if (!request.onBeforeLoad(gPendingDispatch.executorState, true))
            {
                Runtime::PopThread(request.rootState);
                gPendingDispatch.executorState = nullptr;
                gPendingDispatch.executorRootState = nullptr;
                gPendingDispatch.activeLoadStatus = 0;
                FinishActiveRequest(kLuaRuntimeError, "Failed to initialize executor state.");
                return;
            }
        }
    }

    const std::uint64_t threadCapabilities = request.internalExecution
        ? Runtime::kInternalInitCapabilities
        : Runtime::kScriptCapabilities;
    if (!Runtime::SetThreadCapabilities(
            gPendingDispatch.executorState,
            8,
            threadCapabilities))
    {
        if (executorStateCreated)
        {
            Runtime::PopThread(request.rootState);
            gPendingDispatch.executorState = nullptr;
            gPendingDispatch.executorRootState = nullptr;
        }
        gPendingDispatch.activeLoadStatus = 0;
        FinishActiveRequest(kLuaRuntimeError, "Failed to apply executor state capabilities.");
        return;
    }

    void* const thread = Runtime::NewThread(request.libBase, gPendingDispatch.executorState);
    if (thread == nullptr)
    {
        gPendingDispatch.activeLoadStatus = 0;
        FinishActiveRequest(kLuaRuntimeError, "lua_newthread returned null.");
        return;
    }

    gPendingDispatch.loaderParentState = gPendingDispatch.executorState;
    if (request.onBeforeLoad)
    {
        if (!request.onBeforeLoad(thread, false))
        {
            gPendingDispatch.activeLoadStatus = 0;
            FinishActiveRequest(kLuaRuntimeError, "Failed to initialize script thread.");
            return;
        }
    }

    if (!Runtime::SetThreadCapabilities(thread, 8, threadCapabilities))
    {
        gPendingDispatch.activeLoadStatus = 0;
        FinishActiveRequest(kLuaRuntimeError, "Failed to apply script thread capabilities.");
        return;
    }

    gPendingDispatch.activeLoadStatus = 0;
    gPendingDispatch.completionReady = false;
    gPendingDispatch.completionError.clear();

    Runtime::PushCFunction(
        request.libBase,
        thread,
        &TaskCompleteSuccess,
        "__stride_task_complete_success");
    Runtime::SetField(
        request.libBase,
        thread,
        Runtime::kGlobalsIndex,
        "__stride_task_complete_success");
    Runtime::PushCFunction(
        request.libBase,
        thread,
        &TaskCompleteFailure,
        "__stride_task_complete_failure");
    Runtime::SetField(
        request.libBase,
        thread,
        Runtime::kGlobalsIndex,
        "__stride_task_complete_failure");
    Runtime::PushCFunction(
        request.libBase,
        thread,
        &TaskScheduled,
        "__stride_task_scheduled");
    Runtime::SetField(
        request.libBase,
        thread,
        Runtime::kGlobalsIndex,
        "__stride_task_scheduled");

    Diagnostics::Debug("client: loading bytecode (", request.payload.size(), ")");
    int loadStatus = Runtime::LoadBytecode(
        request.libBase,
        thread,
        "@stride_task_wrapper",
        request.taskWrapper.data(),
        request.taskWrapper.size(),
        0);
    if (loadStatus == 0)
    {
        loadStatus = Runtime::LoadBytecode(
            request.libBase,
            thread,
            request.chunkName.c_str(),
            request.payload.data(),
            request.payload.size(),
            0);
    }

    gPendingDispatch.activeLoadStatus = loadStatus;
    gPendingDispatch.taskScheduled = false;
    gPendingDispatch.submissionInProgress = false;
    if (loadStatus != 0)
    {
        const std::string error = ReadStackError(request, thread);
        FinishActiveRequest(kLuaRuntimeError, error);
        return;
    }

    const std::uint64_t* const closureCapabilities = request.internalExecution
        ? &Runtime::kInternalInitCapabilities
        : &Runtime::kScriptCapabilities;
    const bool userCapabilitiesSet =
        Runtime::SetTopClosureCapabilities(thread, -1, closureCapabilities);
    const bool wrapperCapabilitiesSet =
        Runtime::SetTopClosureCapabilities(thread, -2, closureCapabilities);
    Diagnostics::Debug("client: closure capability setup user=",
                        userCapabilitiesSet ? "ok" : "failed",
                        " wrapper=", wrapperCapabilitiesSet ? "ok" : "failed");
    if (!userCapabilitiesSet || !wrapperCapabilitiesSet)
    {
        FinishActiveRequest(
            kLuaRuntimeError,
            std::string{"Closure capability setup failed (user="} +
                (userCapabilitiesSet ? "ok" : "failed") +
                ", wrapper=" +
                (wrapperCapabilitiesSet ? "ok" : "failed") +
                ")");
        return;
    }

    gPendingDispatch.submissionInProgress = true;
    Diagnostics::Debug("client: handing off to task.defer");
    const int resumeStatus = Runtime::ResumeThroughScriptContext(
        request.libBase,
        request.scriptContext,
        thread,
        1);
    gPendingDispatch.submissionInProgress = false;
    Diagnostics::Debug("client: handoff status=", resumeStatus,
                        " scheduled=", gPendingDispatch.taskScheduled ? "yes" : "no",
                        " callback=", gPendingDispatch.completionReady ? "yes" : "no");

    if (gPendingDispatch.completionReady)
    {
        FinishActiveRequest(
            gPendingDispatch.completionStatus,
            std::move(gPendingDispatch.completionError));
        return;
    }

    if (resumeStatus == kLuaYield)
    {
        return;
    }

    if (resumeStatus == kLuaOk && gPendingDispatch.taskScheduled)
    {
        return;
    }

    if (resumeStatus == kLuaOk)
    {
        FinishActiveRequest(kLuaRuntimeError, "task.defer returned without scheduling the chunk.");
        return;
    }

    const std::string error = ReadStackError(request, thread);
    FinishActiveRequest(resumeStatus, error);
}

}

bool QueueDispatch(DispatchRequest request)
{
    if (request.libBase == 0 || request.scriptContext < 0x10000 || request.rootState == nullptr ||
        request.payload.empty() || request.taskWrapper.empty())
    {
        return false;
    }

    bool expected = false;
    if (!gPendingDispatch.reserved.compare_exchange_strong(expected, true, std::memory_order_acq_rel))
    {
        return false;
    }

    const std::uintptr_t libBase = request.libBase;
    const std::size_t payloadSize = request.payload.size();
    gPendingDispatch.request = std::move(request);
    gPendingDispatch.ready.store(true, std::memory_order_release);

    if (!InstallStepHook(libBase, &OnSchedulerStep, nullptr))
    {
        gPendingDispatch.ready.store(false, std::memory_order_release);
        gPendingDispatch.reserved.store(false, std::memory_order_release);
        return false;
    }

    Diagnostics::Debug("client: queued bytecode (", payloadSize, ")");
    return true;
}

}
