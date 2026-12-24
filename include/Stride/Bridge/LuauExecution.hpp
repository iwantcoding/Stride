#pragma once

#include <cstddef>
#include <cstdint>
#include <string>

namespace Stride::Bridge {

struct ExecutionOptions
{
    int optimizationLevel = 0;
    int debugLevel = 1;
    std::size_t minBytecodeSize = 512;
};

struct ExecutionRequest
{
    std::uint64_t id = 0;
    std::string chunkName = "@stride";
    std::string source;
    ExecutionOptions options{};
};

enum class ExecutionStatus
{
    Succeeded,
    ValidationFailed,
    CompilationFailed,
    EncodingFailed,
    DispatchFailed,
    RuntimeError
};

struct ExecutionResult
{
    std::uint64_t requestId = 0;
    ExecutionStatus status = ExecutionStatus::Succeeded;
    int loadStatus = 0;
    int resumeStatus = 0;
    std::string message;
};

}
