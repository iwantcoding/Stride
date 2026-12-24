#include <Stride/Bridge/Execution/Completion.hpp>

#include <iostream>

namespace Stride::Bridge::Execution {

namespace {

const char* StatusName(ExecutionStatus status)
{
    switch (status)
    {
    case ExecutionStatus::Succeeded:
        return "Succeeded";
    case ExecutionStatus::ValidationFailed:
        return "ValidationFailed";
    case ExecutionStatus::CompilationFailed:
        return "CompilationFailed";
    case ExecutionStatus::EncodingFailed:
        return "EncodingFailed";
    case ExecutionStatus::DispatchFailed:
        return "DispatchFailed";
    case ExecutionStatus::RuntimeError:
        return "RuntimeError";
    }
    return "Unknown";
}

}

void ReportCompletion(const ExecutionResult& result)
{
    std::clog << "[StrideBridge] request=" << result.requestId
              << " status=" << StatusName(result.status)
              << " loadStatus=" << result.loadStatus
              << " resumeStatus=" << result.resumeStatus;
    if (!result.message.empty())
    {
        std::clog << " message=\"" << result.message << "\"";
    }
    std::clog << '\n';
}

}
