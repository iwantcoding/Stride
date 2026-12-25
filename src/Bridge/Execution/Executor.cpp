#include <Stride/Bridge/Execution/Executor.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <Stride/Bridge/Compilation/Compiler.hpp>
#include <Stride/Bridge/Compilation/Encoder.hpp>
#include <Stride/Bridge/Execution/Completion.hpp>
#include <Stride/Bridge/Input/Validation.hpp>
#include <Stride/Client/Scheduling/Dispatch.hpp>

#include <iostream>
#include <utility>

namespace Stride::Bridge::Execution {

Executor::Executor(
    std::uintptr_t libBase,
    std::uintptr_t scriptContext,
    void* rootState,
    Client::Runtime::BuildProfile profile,
    std::shared_ptr<Environment> environment)
    : libBase_(libBase)
    , scriptContext_(scriptContext)
    , rootState_(rootState)
    , profile_(std::move(profile))
    , environment_(environment ? std::move(environment) : std::make_shared<Environment>())
{
}

void Executor::RegisterFunction(std::string name, Client::Functions::LuaCFunction fn) const
{
    environment_->RegisterFunction(std::move(name), fn);
}

bool Executor::Execute(const ExecutionRequest& request) const
{
    const auto validation = Input::ValidateRequest(request);
    if (!validation.valid)
    {
        ReportCompletion(ExecutionResult{
            .requestId = request.id,
            .status = ExecutionStatus::ValidationFailed,
            .message = validation.error,
        });
        return false;
    }

    auto compiled = Compilation::CompileSource(request);
    if (!compiled.success)
    {
        ReportCompletion(ExecutionResult{
            .requestId = request.id,
            .status = ExecutionStatus::CompilationFailed,
            .message = compiled.error,
        });
        return false;
    }

    return DispatchBytecode(
        request.id,
        request.chunkName,
        std::move(compiled.bytecode),
        FunctionAccess::Script);
}

bool Executor::ExecuteBytecode(
    std::uint64_t requestId,
    std::string_view chunkName,
    std::vector<char> bytecode,
    FunctionAccess access) const
{
    if (chunkName.empty() || bytecode.empty())
    {
        ReportCompletion(ExecutionResult{
            .requestId = requestId,
            .status = ExecutionStatus::ValidationFailed,
            .message = "Chunk name and bytecode must not be empty.",
        });
        return false;
    }

    return DispatchBytecode(requestId, std::string(chunkName), std::move(bytecode), access);
}

bool Executor::DispatchBytecode(
    std::uint64_t requestId,
    std::string chunkName,
    std::vector<char> bytecode,
    FunctionAccess access) const
{
    if (!Compilation::EncodeForClient(bytecode, profile_))
    {
        ReportCompletion(ExecutionResult{
            .requestId = requestId,
            .status = ExecutionStatus::EncodingFailed,
            .message = "Failed to encode Luau bytecode for client VM.",
        });
        return false;
    }

    auto taskWrapper = Compilation::CompileTaskWrapper();
    if (!taskWrapper.success || !Compilation::EncodeForClient(taskWrapper.bytecode, profile_))
    {
        ReportCompletion(ExecutionResult{
            .requestId = requestId,
            .status = ExecutionStatus::EncodingFailed,
            .message = taskWrapper.success
                ? std::string{"Failed to encode Luau task wrapper for client VM."}
                : std::move(taskWrapper.error),
        });
        return false;
    }

    const std::uintptr_t libBase = libBase_;
    const std::shared_ptr<Environment> environment = environment_;

    Client::Scheduling::DispatchRequest dispatch{
        .libBase = libBase_,
        .scriptContext = scriptContext_,
        .rootState = rootState_,
        .chunkName = std::move(chunkName),
        .payload = std::move(bytecode),
        .taskWrapper = std::move(taskWrapper.bytecode),
        .internalExecution = access == FunctionAccess::Internal,
        .onBeforeLoad = [libBase, environment, access](void* thread, bool isExecutorState) {
            const FunctionAccess threadAccess =
                !isExecutorState && access == FunctionAccess::Internal
                    ? FunctionAccess::Internal
                    : FunctionAccess::Script;
            const bool applied =
                environment && environment->ApplyToThread(libBase, thread, threadAccess);
            Diagnostics::Debug("client: thread environment setup ", applied ? "ok" : "failed");
            return applied;
        },
        .onComplete = [requestId](int loadStatus, int resumeStatus, std::string error) {
            const bool ok = (loadStatus == 0 && resumeStatus == 0);
            ReportCompletion(ExecutionResult{
                .requestId = requestId,
                .status = ok ? ExecutionStatus::Succeeded : ExecutionStatus::RuntimeError,
                .loadStatus = loadStatus,
                .resumeStatus = resumeStatus,
                .message = ok
                    ? std::string{}
                    : (error.empty() ? std::string{"Luau load or resume returned non-zero status."} : std::move(error)),
            });
        },
    };

    if (!Client::Scheduling::QueueDispatch(std::move(dispatch)))
    {
        ReportCompletion(ExecutionResult{
            .requestId = requestId,
            .status = ExecutionStatus::DispatchFailed,
            .message = "Failed to install scheduler step hook.",
        });
        return false;
    }

    return true;
}

}
