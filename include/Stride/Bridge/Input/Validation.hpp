#pragma once

#include <Stride/Bridge/LuauExecution.hpp>

#include <string>

namespace Stride::Bridge::Input {

struct ValidationResult
{
    bool valid = false;
    std::string error;
};

ValidationResult ValidateRequest(const ExecutionRequest& request);

}
