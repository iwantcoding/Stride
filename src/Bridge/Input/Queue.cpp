#include <Stride/Bridge/Input/Queue.hpp>

#include <utility>

namespace Stride::Bridge::Input {

void RequestQueue::Push(ExecutionRequest request)
{
    std::lock_guard<std::mutex> lock(mutex_);
    queue_.push_back(std::move(request));
}

bool RequestQueue::TryPop(ExecutionRequest& outRequest)
{
    std::lock_guard<std::mutex> lock(mutex_);
    if (queue_.empty())
    {
        return false;
    }

    outRequest = std::move(queue_.front());
    queue_.pop_front();
    return true;
}

bool RequestQueue::Empty() const
{
    std::lock_guard<std::mutex> lock(mutex_);
    return queue_.empty();
}

void RequestQueue::Clear()
{
    std::lock_guard<std::mutex> lock(mutex_);
    queue_.clear();
}

}
