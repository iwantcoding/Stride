#include <Stride/Bridge/Bootstrap/Startup.hpp>

#include <Stride/Bridge/Execution/Environment.hpp>
#include <Stride/Bridge/Execution/Executor.hpp>
#include <Stride/Bridge/Generated/InitBytecode.hpp>
#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Runtime/BuildProfile.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <chrono>
#include <iostream>
#include <memory>
#include <thread>
#include <vector>

namespace Stride::Bridge::Bootstrap {

void RunStartupWorker(StartupData data)
{
    void* const jniOnLoad = data.resolveSymbol != nullptr ? data.resolveSymbol("JNI_OnLoad") : nullptr;
    std::clog << "[StrideBridge] initialized (libBase=0x" << std::hex << data.libBase
              << ", code=0x" << data.codeBase << "+0x" << data.codeSize
              << ", JNI_OnLoad=" << jniOnLoad << std::dec << ")\n";

    Client::Runtime::RuntimeState runtimeState{};
    bool settled = false;

    for (int attempt = 0; attempt < 240; ++attempt)
    {
        std::this_thread::sleep_for(std::chrono::milliseconds{500});

        if (runtimeState.dataModel == 0)
        {
            if (!Client::Runtime::TryAcquireDataModel(data.libBase, runtimeState.dataModel))
            {
                continue;
            }
        }

        if (!settled)
        {
            std::this_thread::sleep_for(std::chrono::seconds{2});
            settled = true;
        }

        if (Client::Runtime::TryAcquireRuntimeState(data.libBase, runtimeState))
        {
            break;
        }
    }

    if (runtimeState.luaState == nullptr)
    {
        std::clog << "[StrideBridge] timed out waiting for ScriptContext/lua_State\n";
        return;
    }

    // if we execute too early before game fully loads, our script may not run properly
    // for example print("hello son") wouldn't print anything 
    std::this_thread::sleep_for(std::chrono::seconds{1});

    auto environment = std::make_shared<Execution::Environment>();
    Library::RegisterAll(*environment, data.libBase);

    const auto profile = Client::Runtime::CreateBuildProfile(data.libBase);
    const Execution::Executor executor(
        data.libBase,
        runtimeState.scriptContext,
        runtimeState.luaState,
        profile,
        std::move(environment));
    executor.ExecuteBytecode(
        1,
        "@stride_init",
        std::vector<char>(Generated::kInitBytecode.begin(), Generated::kInitBytecode.end()));
}

}
