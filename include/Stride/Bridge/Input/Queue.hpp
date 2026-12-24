#pragma once

#include <Stride/Bridge/LuauExecution.hpp>

#include <deque>
#include <mutex>

namespace Stride::Bridge::Input {

class RequestQueue
{
public:
    void Push(ExecutionRequest request);
    bool TryPop(ExecutionRequest& outRequest);
    bool Empty() const;
    void Clear();

private:
    mutable std::mutex mutex_;
    std::deque<ExecutionRequest> queue_;
};

}
