#include <Stride/Client/Scheduling/Dispatch.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Scheduling/Registration.hpp>

#include <atomic>
#include <iostream>
#include <utility>

namespace Stride::Client::Scheduling {

namespace {

struct PendingDispatch
{
    DispatchRequest request{};
    std::atomic<bool> ready{false};
};

PendingDispatch gPendingDispatch;

void OnSchedulerStep(void* /*userData*/)
{
    if (!gPendingDispatch.ready.exchange(false, std::memory_order_acq_rel))
    {
        return;
    }

    const DispatchRequest& req = gPendingDispatch.request;
    void* const thread = Runtime::NewThread(req.libBase, req.rootState);

    if (req.onBeforeLoad)
    {
        req.onBeforeLoad(thread);
    }

    std::clog << "[StrideClient] calling luau_load(thread=" << thread
              << ", size=" << req.payload.size() << ")\n";

    const int loadStatus = Runtime::LoadBytecode(
        req.libBase,
        thread,
        req.chunkName.c_str(),
        req.payload.data(),
        req.payload.size(),
        0);

    int resumeStatus = 0;
    if (loadStatus == 0)
    {
        resumeStatus = Runtime::ResumeThread(req.libBase, thread, nullptr, 0);
    }

    std::string errorMessage;
    if (loadStatus != 0 || resumeStatus != 0)
    {
        std::size_t errLen = 0;
        const char* errPtr = Runtime::ToLString(req.libBase, thread, -1, &errLen);
        if (errPtr != nullptr && errLen > 0)
        {
            errorMessage.assign(errPtr, errLen);
        }
    }

    Runtime::PopThread(req.rootState);

    if (req.onComplete)
    {
        req.onComplete(loadStatus, resumeStatus, std::move(errorMessage));
    }
}

}

bool QueueDispatch(DispatchRequest request)
{
    if (request.libBase == 0 || request.rootState == nullptr || request.payload.empty())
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
        return false;
    }

    std::clog << "[StrideClient] queued bytecode (size=" << payloadSize
              << ") for WaitingHybridScriptsJob::step\n";
    return true;
}

}
