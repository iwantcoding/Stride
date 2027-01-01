#include <Stride/Bridge/Library/Library.hpp>

#include <atomic>

namespace Stride::Bridge::Library {

void RegisterEnvironment(Execution::Environment& env);
void RegisterFileSystem(Execution::Environment& env);
void RegisterInstances(Execution::Environment& env);
void RegisterSignals(Execution::Environment& env);

namespace {

std::atomic<std::uintptr_t> gLibBase{0};

}

void RegisterAll(Execution::Environment& env, std::uintptr_t libBase)
{
    gLibBase.store(libBase, std::memory_order_release);
    RegisterExecutor(env);
    RegisterClipboard(env);
    RegisterHttp(env);
    RegisterEnvironment(env);
    RegisterFileSystem(env);
    RegisterInput(env);
    RegisterInstances(env);
    RegisterSignals(env);
    RegisterEncoding(env);
    RegisterScripts(env);
    RegisterReflection(env);
    RegisterMetatable(env);
    RegisterClosures(env);
    RegisterDebug(env);
    RegisterDrawing(env);
}

std::uintptr_t GetLibBase() noexcept
{
    return gLibBase.load(std::memory_order_acquire);
}

}
