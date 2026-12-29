#include <Stride/Bridge/Execution/Completion.hpp>

#include <Stride/Bridge/Protocol/WebSocketClient.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <string>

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
    std::string message = "bridge: request=" + std::to_string(result.requestId) +
        " status=" + StatusName(result.status) +
        " loadStatus=" + std::to_string(result.loadStatus) +
        " resumeStatus=" + std::to_string(result.resumeStatus);
    if (!result.message.empty())
    {
        message += " message=\"" + result.message + "\"";
    }

    if (result.status == ExecutionStatus::Succeeded)
    {
        Diagnostics::Info(message);
    }
    else
    {
        Diagnostics::Error(message);
    }
    Protocol::SendCompletion(result);
}

}
