#include <Stride/Bridge/Bootstrap/Startup.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <Stride/Bridge/Execution/Environment.hpp>
#include <Stride/Bridge/Execution/Executor.hpp>
#include <Stride/Bridge/Generated/InitBytecode.hpp>
#include <Stride/Bridge/Lifecycle/TeleportHandler.hpp>
#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Bridge/Protocol/WebSocketClient.hpp>
#include <Stride/Client/Runtime/BuildProfile.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <Winux/Winux.h>

#include <chrono>
#include <iostream>
#include <memory>
#include <thread>
#include <utility>
#include <vector>

namespace Stride::Bridge::Bootstrap {
namespace {

int CaptureOutput(void* thread, bool warning)
{
    const auto libBase = Library::GetLibBase();
    std::string text;
    if (warning)
        text = "warn: ";
    const int count = Client::Runtime::GetTop(thread);
    for (int index = 1; index <= count; ++index)
    {
        if (index > 1)
            text.push_back('\t');
        std::size_t length = 0;
        const char* value = Client::Runtime::ToLString(libBase, thread, index, &length);
        if (value != nullptr)
            text.append(value, length);
        else
            text += "<value>";
    }
    Protocol::SendOutput(std::move(text));
    return 0;
}

int CapturePrint(void* thread)
{
    return CaptureOutput(thread, false);
}

int CaptureWarn(void* thread)
{
    return CaptureOutput(thread, true);
}

}

void RunStartupWorker(StartupData data)
{
    void* const jniOnLoad = data.resolveSymbol != nullptr ? data.resolveSymbol("JNI_OnLoad") : nullptr;
    Diagnostics::Info("bridge: initialized libBase=", Diagnostics::Hex(data.libBase), " code=", Diagnostics::Hex(data.codeBase),
                      "+", Diagnostics::Hex(data.codeSize), " JNI_OnLoad=", jniOnLoad);

    Client::Runtime::RuntimeState runtimeState{};
    bool settled = false;

    for (;;)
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

    // if we execute too early before game fully loads, our script may not run properly
    // for example print("hello son") wouldn't print anything 
    std::this_thread::sleep_for(std::chrono::milliseconds{200});

    auto environment = std::make_shared<Execution::Environment>();
    Library::RegisterAll(*environment, data.libBase);
    environment->RegisterFunction(
        "print",
        &CapturePrint,
        Execution::FunctionAccess::Script,
        false);
    environment->RegisterFunction(
        "warn",
        &CaptureWarn,
        Execution::FunctionAccess::Script,
        false);

    const auto profile = Client::Runtime::CreateBuildProfile(data.libBase);
    auto executor = std::make_unique<Execution::Executor>(
        data.libBase,
        runtimeState.scriptContext,
        runtimeState.luaState,
        profile,
        environment);
    const auto runtimeStateChanged = [](const Client::Runtime::RuntimeState& left,
                                        const Client::Runtime::RuntimeState& right) {
        return left.dataModel != right.dataModel ||
               left.scriptContext != right.scriptContext ||
               left.luaState != right.luaState;
    };
    bool bRuntimeStatePending = false;
    std::chrono::steady_clock::time_point tpInitDue{};
    Lifecycle::SetTeleportCallback([&bRuntimeStatePending, &tpInitDue] {
        bRuntimeStatePending = true;
        tpInitDue = std::chrono::steady_clock::now() + std::chrono::seconds{2};
    });
    executor->ExecuteBytecode(
        1,
        "@stride_init",
        std::vector<char>(Generated::kInitBytecode.begin(), Generated::kInitBytecode.end()),
        Execution::FunctionAccess::Internal);

    const auto addressValue = Winux::Get<Winux::Environment>().GetEnv(L"STRIDE_BRIDGE_URL");
    const auto tokenValue = Winux::Get<Winux::Environment>().GetEnv(L"STRIDE_BRIDGE_TOKEN");
    if (addressValue.Failed() || tokenValue.Failed())
    {
        Diagnostics::Error(
            "bridge: app WebSocket settings are unavailable: ",
            addressValue.Failed() ? addressValue.Message() : tokenValue.Message());
        return;
    }

    const auto address = String::ToUtf8(addressValue.Value());
    const auto token = String::ToUtf8(tokenValue.Value());
    if (address.Failed() || token.Failed())
    {
        Diagnostics::Error("bridge: app WebSocket settings are not valid UTF-8");
        return;
    }

    Winux::Core::Threading::BackgroundExecutor socketExecutor{2};
    Protocol::WebSocketClient client;
    if (!client.Start(address.Value(), token.Value(), socketExecutor))
        return;

    for (;;)
    {
        Protocol::Message runtimeEvent;
        if (client.TryPopRuntimeEvent(runtimeEvent))
        {
            Lifecycle::OnTeleport(runtimeEvent);
            continue;
        }

        if (!bRuntimeStatePending)
        {
            Client::Runtime::RuntimeState observedState{};
            if (Client::Runtime::TryAcquireRuntimeState(data.libBase, observedState) &&
                runtimeStateChanged(observedState, runtimeState))
            {
                bRuntimeStatePending = true;
                tpInitDue = std::chrono::steady_clock::now() + std::chrono::seconds{2};
                Diagnostics::Info("teleport: runtime state changed; waiting before init");
                continue;
            }
        }

        if (bRuntimeStatePending)
        {
            if (std::chrono::steady_clock::now() < tpInitDue)
            {
                std::this_thread::sleep_for(std::chrono::milliseconds{20});
                continue;
            }

            Client::Runtime::RuntimeState refreshedState{};
            if (!Client::Runtime::TryAcquireRuntimeState(data.libBase, refreshedState) ||
                !runtimeStateChanged(refreshedState, runtimeState))
            {
                std::this_thread::sleep_for(std::chrono::milliseconds{20});
                continue;
            }

            runtimeState = refreshedState;
            executor = std::make_unique<Execution::Executor>(
                data.libBase,
                runtimeState.scriptContext,
                runtimeState.luaState,
                profile,
                environment);
            bRuntimeStatePending = false;
            Diagnostics::Info("teleport: runtime state refreshed");
            if (!executor->ExecuteBytecode(
                    2,
                    "@stride_init",
                    std::vector<char>(Generated::kInitBytecode.begin(), Generated::kInitBytecode.end()),
                    Execution::FunctionAccess::Internal))
                Diagnostics::Error("teleport: failed to queue the init resource");
            continue;
        }

        ExecutionRequest request;
        if (client.TryPopExecution(request))
        {
            Diagnostics::Info("bridge: received execution request id=", request.id);
            executor->Execute(request);
        }
        else
        {
            std::this_thread::sleep_for(std::chrono::milliseconds{20});
        }
    }
}

}
