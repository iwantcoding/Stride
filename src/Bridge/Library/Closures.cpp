#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Bridge/Compilation/Compiler.hpp>
#include <Stride/Bridge/Compilation/Encoder.hpp>
#include <Stride/Bridge/LuauExecution.hpp>
#include <Stride/Client/Runtime/BuildProfile.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <cstdint>
#include <string>

namespace Stride::Bridge::Library {

namespace {

int WrappedClosure(void* L);

int ReturnFailure(std::uintptr_t libBase, void* L, const std::string& message)
{
    Client::Runtime::PushNil(libBase, L);
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return 2;
}

std::string DisplayName(const std::string& chunkName)
{
    return "[string \"" + chunkName + "\"]";
}

int IsCClosure(void* L)
{
    bool isCClosure = false;
    const bool isClosure = Client::Runtime::TryGetClosureType(L, 1, isCClosure);
    Client::Runtime::PushBoolean(L, isClosure && isCClosure);
    return 1;
}

int IsLClosure(void* L)
{
    bool isCClosure = false;
    const bool isClosure = Client::Runtime::TryGetClosureType(L, 1, isCClosure);
    Client::Runtime::PushBoolean(L, isClosure && !isCClosure);
    return 1;
}

int IsExecutorClosure(void* L)
{
    bool isExecutorClosure = false;
    const bool isClosure =
        Client::Runtime::TryIsExecutorClosure(
            GetLibBase(),
            L,
            1,
            isExecutorClosure);
    Client::Runtime::PushBoolean(L, isClosure && isExecutorClosure);
    return 1;
}

int WrappedClosure(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    return Client::Runtime::CallClosureYieldable(
        libBase,
        L,
        Client::Runtime::GetTop(L),
        "__stride_original");
}

int WrappedClosureContinuation(void* L, int)
{
    return Client::Runtime::GetTop(L);
}

int NewCClosure(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    bool isCClosure = false;
    if (!Client::Runtime::TryGetClosureType(L, 1, isCClosure) || isCClosure)
    {
        return ReturnFailure(libBase, L, "bad argument #1 to 'newcclosure' (function expected)");
    }

    Client::Runtime::CreateTable(libBase, L, 0, 0);
    Client::Runtime::PushBoolean(L, true);
    Client::Runtime::SetField(libBase, L, -2, "__stride_newcclosure");
    Client::Runtime::PushValue(libBase, L, 1);
    Client::Runtime::SetField(libBase, L, -2, "__stride_original");

    Client::Runtime::PushCClosure(
        libBase,
        L,
        &WrappedClosure,
        "newcclosure",
        &WrappedClosureContinuation);
    Client::Runtime::SetClosureEnvironment(L, -1, 2);
    Client::Runtime::Remove(L, 2);
    Client::Runtime::Replace(libBase, L, 1);
    return 1;
}

int CloneFunction(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (!Client::Runtime::TryCloneClosure(libBase, L, 1))
    {
        constexpr std::string_view message =
            "bad argument #1 to 'clonefunction' (function expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
    }
    return 1;
}

}

int LoadString(void* L)
{
    const std::uintptr_t libBase = GetLibBase();

    std::size_t sourceLength = 0;
    const char* sourceText = Client::Runtime::ToLString(libBase, L, 1, &sourceLength);
    if (sourceText == nullptr)
    {
        return ReturnFailure(libBase, L, "bad argument #1 to 'loadstring' (string expected)");
    }
    const std::string source(sourceText, sourceLength);

    std::string chunkName = source.substr(0, source.find('\n'));
    std::size_t nameLength = 0;
    const char* nameText = Client::Runtime::ToLString(libBase, L, 2, &nameLength);
    if (nameText != nullptr)
    {
        chunkName.assign(nameText, nameLength);
    }

    ExecutionRequest request;
    request.chunkName = chunkName;
    request.source = source;
    request.options.minBytecodeSize = 0;
    auto compiled = Compilation::CompileSource(request);
    if (!compiled.success)
    {
        return ReturnFailure(libBase, L, DisplayName(chunkName) + ":" + compiled.error);
    }

    const auto profile = Client::Runtime::CreateBuildProfile(libBase);
    if (!Compilation::EncodeForClient(compiled.bytecode, profile))
    {
        return ReturnFailure(libBase, L, "loadstring: failed to encode bytecode for client VM");
    }

    const int environmentIndex = Client::Runtime::GetTop(L) + 1;
    if (!Client::Runtime::PushCallerEnvironment(L))
    {
        return ReturnFailure(libBase, L, "loadstring: could not read the calling closure environment");
    }

    const int loadStatus = Client::Runtime::LoadBytecode(
        libBase,
        L,
        chunkName.c_str(),
        compiled.bytecode.data(),
        compiled.bytecode.size(),
        environmentIndex);
    if (loadStatus != 0)
    {
        std::size_t messageLength = 0;
        const char* messageText = Client::Runtime::ToLString(libBase, L, -1, &messageLength);
        std::string message = messageText != nullptr
            ? std::string(messageText, messageLength)
            : std::string("loadstring: unknown load error");
        Client::Runtime::Pop(L, 1);
        return ReturnFailure(libBase, L, message);
    }

    const std::uint64_t* callerCapabilities = nullptr;
    if (!Client::Runtime::TryGetCallerCapabilities(L, callerCapabilities) ||
        !Client::Runtime::SetTopClosureCapabilities(L, -1, callerCapabilities))
    {
        Client::Runtime::Pop(L, 1);
        return ReturnFailure(libBase, L, "loadstring: could not inherit caller capabilities");
    }

    return 1;
}

void RegisterClosures(Execution::Environment& env)
{
    env.RegisterFunction("loadstring", &LoadString);
    env.RegisterFunction("clonefunction", &CloneFunction);
    env.RegisterFunction("newcclosure", &NewCClosure);
    env.RegisterFunction("iscclosure", &IsCClosure);
    env.RegisterFunction("islclosure", &IsLClosure);
    env.RegisterFunction("isexecutorclosure", &IsExecutorClosure);
}

}
