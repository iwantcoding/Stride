#pragma once

#include <Stride/Bridge/LuauExecution.hpp>

#include <string>
#include <vector>

namespace Stride::Bridge::Compilation {

struct CompileResult
{
    bool success = false;
    std::vector<char> bytecode;
    std::string error;
};

CompileResult CompileSource(const ExecutionRequest& request);
CompileResult CompileTaskWrapper();

}
