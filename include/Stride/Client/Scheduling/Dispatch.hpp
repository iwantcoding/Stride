#pragma once

#include <cstdint>
#include <functional>
#include <string>
#include <vector>

namespace Stride::Client::Scheduling {

struct DispatchRequest
{
    std::uintptr_t libBase = 0;
    std::uintptr_t scriptContext = 0;
    void* rootState = nullptr;
    std::string chunkName;
    std::vector<char> payload;
    std::vector<char> taskWrapper;
    bool internalExecution = false;
    std::function<bool(void* thread, bool isExecutorState)> onBeforeLoad;
    std::function<void(int loadStatus, int resumeStatus, std::string error)> onComplete;
};

bool QueueDispatch(DispatchRequest request);

}
