#pragma once

#include <Stride/Bridge/Execution/Environment.hpp>
#include <Stride/Bridge/LuauExecution.hpp>
#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Runtime/BuildProfile.hpp>

#include <cstdint>
#include <memory>
#include <string>
#include <string_view>
#include <vector>

namespace Stride::Bridge::Execution {

class Executor
{
public:
    Executor(
        std::uintptr_t libBase,
        std::uintptr_t scriptContext,
        void* rootState,
        Client::Runtime::BuildProfile profile,
        std::shared_ptr<Environment> environment = nullptr);

    void RegisterFunction(std::string name, Client::Functions::LuaCFunction fn) const;
    bool Execute(const ExecutionRequest& request) const;
    bool ExecuteBytecode(
        std::uint64_t requestId,
        std::string_view chunkName,
        std::vector<char> bytecode,
        FunctionAccess access = FunctionAccess::Script) const;

private:
    bool DispatchBytecode(
        std::uint64_t requestId,
        std::string chunkName,
        std::vector<char> bytecode,
        FunctionAccess access = FunctionAccess::Script) const;

    std::uintptr_t libBase_ = 0;
    std::uintptr_t scriptContext_ = 0;
    void* rootState_ = nullptr;
    Client::Runtime::BuildProfile profile_;
    std::shared_ptr<Environment> environment_;
};

}
