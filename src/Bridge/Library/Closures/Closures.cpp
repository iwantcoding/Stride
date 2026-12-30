#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Bridge/LuauExecution.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <cstdint>
#include <string>
#include <string_view>

namespace Stride::Bridge::Library {

void RegisterLoadstring(Execution::Environment& env);
void RegisterHookFunction(Execution::Environment& env);

namespace {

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

int WrappedClosureContinuation(void* L, int)
{
    return Client::Runtime::GetTop(L);
}

}

extern "C" std::uintptr_t StridePrepareWrappedClosureCall(void* L, int* outNargs)
{
    if (L == nullptr || outNargs == nullptr)
    {
        return 0;
    }

    const std::uintptr_t libBase = GetLibBase();
    const int nargs = Client::Runtime::GetTop(L);
    if (!Client::Runtime::PrepareClosureCall(libBase, L, nargs, "__stride_original"))
    {
        *outNargs = 0;
        return 0;
    }

    *outNargs = nargs;
    return libBase + Client::Functions::Luau::lua_callyieldable;
}

extern "C" int StrideWrappedClosureStub(void* L);

#if defined(__x86_64__)
asm(
    ".text\n"
    ".globl StrideWrappedClosureStub\n"
    ".type StrideWrappedClosureStub, @function\n"
    "StrideWrappedClosureStub:\n"
    "    sub $24, %rsp\n"
    "    mov %rdi, (%rsp)\n"
    "    lea 8(%rsp), %rsi\n"
    "    call StridePrepareWrappedClosureCall@PLT\n"
    "    test %rax, %rax\n"
    "    jz .L_stride_wrapped_closure_fail\n"
    "    mov (%rsp), %rdi\n"
    "    mov 8(%rsp), %esi\n"
    "    mov $-1, %edx\n"
    "    add $24, %rsp\n"
    "    jmp *%rax\n"
    ".L_stride_wrapped_closure_fail:\n"
    "    xor %eax, %eax\n"
    "    add $24, %rsp\n"
    "    ret\n"
    ".size StrideWrappedClosureStub, .-StrideWrappedClosureStub\n"
);
#else
#error "StrideWrappedClosureStub requires x86_64"
#endif

namespace {

int NewCClosure(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    bool isCClosure = false;
    if (!Client::Runtime::TryGetClosureType(L, 1, isCClosure))
    {
        constexpr std::string_view message =
            "bad argument #1 to 'newcclosure' (function expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
    }

    Client::Runtime::CreateTable(libBase, L, 0, 0);
    Client::Runtime::PushBoolean(L, true);
    Client::Runtime::SetField(libBase, L, -2, "__stride_newcclosure");
    Client::Runtime::PushValue(libBase, L, 1);
    Client::Runtime::SetField(libBase, L, -2, "__stride_original");

    Client::Runtime::PushCClosure(
        libBase,
        L,
        &StrideWrappedClosureStub,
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
    Client::Runtime::Luau::TValue sourceValue{};
    const bool hasSource = Client::Runtime::TryReadTValue(L, 1, sourceValue);
    if (!Client::Runtime::TryCloneClosure(libBase, L, 1))
    {
        constexpr std::string_view message =
            "bad argument #1 to 'clonefunction' (function expected)";
        Client::Runtime::PushLString(libBase, L, message.data(), message.size());
        return Client::Runtime::kThrowErrorSentinel;
    }

    Client::Runtime::Luau::TValue clonedValue{};
    if (hasSource && Client::Runtime::TryReadTValue(L, -1, clonedValue))
    {
        PropagateClonedClosureHook(libBase, L, sourceValue.value, clonedValue.value);
    }
    return 1;
}

int CheckCaller(void* L)
{
    const bool isExecutor = Client::Runtime::IsExecutorThread(
        GetLibBase(),
        L,
        Execution::kExecutorEnvironmentRegistryKey);
    Client::Runtime::PushBoolean(L, isExecutor);
    return 1;
}

}

void RegisterClosures(Execution::Environment& env)
{
    RegisterLoadstring(env);
    RegisterHookFunction(env);
    env.RegisterFunction("checkcaller", &CheckCaller);
    env.RegisterFunction("clonefunction", &CloneFunction);
    env.RegisterFunction("newcclosure", &NewCClosure);
    env.RegisterFunction("iscclosure", &IsCClosure);
    env.RegisterFunction("islclosure", &IsLClosure);
    env.RegisterFunction("isexecutorclosure", &IsExecutorClosure);
}

}
