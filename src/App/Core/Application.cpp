#include <Stride/App/Core/Application.hpp>

#include <Stride/App/Bridge/BridgeConnection.hpp>
#include <Stride/App/Gui/Editor/EditorPanel.hpp>
#include <Stride/App/Gui/Style/Theme.hpp>
#include <Stride/App/Platform/VulkanWindow.hpp>
#include <Stride/App/Runtime/RobloxSession.hpp>

#include <iostream>
#include <chrono>
#include <cstdint>
#include <future>
#include <optional>
#include <string>

namespace Stride::App {
namespace {

void AppendOutput(std::string& output, const std::string& text)
{
    output += text;
    if (output.empty() || output.back() != '\n')
        output.push_back('\n');
    constexpr std::size_t maxOutputSize = 1024 * 1024;
    if (output.size() > maxOutputSize)
        output.erase(0, output.size() - maxOutputSize);
}

}

int RunApplication(
    const Storage::Paths& paths,
    Winux::Core::Threading::BackgroundExecutor& executor)
{
    Platform::VulkanWindow window;
    if (!window.Initialize())
        return 1;
    std::string tabStorageError;
    if (!Gui::InitializeScriptTabs(paths.dataDirectory / "editor", tabStorageError))
        std::cerr << tabStorageError << '\n';
    Gui::ApplyTheme(paths.executableDirectory / "resources" / "UI" / "Fonts");
    Gui::SetAppIconTexture(window.LoadAppIcon(
        paths.executableDirectory / "resources" / "UI" / "Icons" / "AppIcon.png"));
    const auto loadingGif = window.LoadGif(
        paths.executableDirectory / "resources" / "UI" / "Images" / "LoadingAnimation.gif");

    BridgeConnection bridge;
    if (!bridge.Start())
        std::cerr << "Could not start the local bridge WebSocket server.\n";

    RobloxSession session;
    std::string output;
    std::string status = "Waiting for Roblox";
    std::string sessionError;
    std::optional<Deployment::InstalledVersion> installedVersion;
    std::future<Winux::Result<Deployment::InstalledVersion>> installTask;
    std::uint64_t requestId = 1;
    std::uint64_t pendingRequestId = 0;
    int exitCode = 0;
    const auto fnRuntimeEventCallback = [&bridge](const Stride::Runtime::RuntimeEvent& runtimeEvent) {
        if (!bridge.SendRuntimeEvent(runtimeEvent))
            std::cerr << "Could not forward runtime event to the bridge.\n";
    };
    const auto startRoblox = [&](const Deployment::InstalledVersion& version) {
        if (session.Start(
                paths,
                version,
                bridge.Address(),
                bridge.Token(),
                fnRuntimeEventCallback,
                sessionError))
        {
            status = "Opening Roblox";
        }
        else
        {
            status = "Roblox failed to start";
        }
    };

    while (!window.ShouldClose())
    {
        window.PollEvents();
        for (const auto& message : bridge.DrainMessages())
        {
            switch (message.type)
            {
            case Bridge::Protocol::MessageType::Ready:
                break;
            case Bridge::Protocol::MessageType::Output:
                AppendOutput(output, message.text);
                break;
            case Bridge::Protocol::MessageType::Complete:
                if (!message.succeeded && !message.text.empty())
                    AppendOutput(output, message.text);
                if (message.id == pendingRequestId)
                    pendingRequestId = 0;
                break;
            case Bridge::Protocol::MessageType::Error:
                AppendOutput(output, message.text);
                break;
            default:
                break;
            }
        }

        if (session.Running() && !session.Poll(exitCode, sessionError))
        {
            status = "Roblox stopped";
            sessionError.clear();
        }

        if (installTask.valid() &&
            installTask.wait_for(std::chrono::seconds(0)) == std::future_status::ready)
        {
            auto result = installTask.get();
            if (result.Failed())
            {
                status = "Roblox unavailable";
                session.CancelPreparation();
            }
            else
            {
                installedVersion = std::move(result).Value();
                startRoblox(*installedVersion);
            }
        }

        if (session.Running())
        {
            if (pendingRequestId != 0)
                status = "Executing script";
            else if (bridge.Connected())
                status = "Ready";
            else
                status = session.IsLoading() ? "Opening Roblox" : "Connecting to Roblox";
        }

        if (!window.BeginFrame())
        {
            window.WaitForEvents();
            continue;
        }

        const auto actions = Gui::DrawEditorPanel(
            session.Running() && bridge.Connected() && pendingRequestId == 0,
            session.Running(),
            status.c_str(),
            output,
            session.IsLoading(),
            window.GetGifTexture(loadingGif));
        if (actions.minimizeWindow)
            window.Minimize();
        if (actions.toggleMaximizeWindow)
            window.ToggleMaximize();
        if (actions.closeWindow)
            window.Close();
        if (actions.beginWindowDrag)
            window.BeginWindowDrag();
        if (actions.dragWindowToCursor)
            window.DragWindowToCursor();
        if (actions.endWindowDrag)
            window.EndWindowDrag();
        if (actions.launchRoblox && session.BeginPreparation())
        {
            if (loadingGif != 0 && !window.RestartGif(loadingGif))
                std::cerr << "Could not restart the Roblox loading animation.\n";
            if (installedVersion)
            {
                startRoblox(*installedVersion);
            }
            else
            {
                status = "Preparing Roblox";
                installTask = std::async(std::launch::async, [&paths, &executor] {
                    return Deployment::EnsureInstalled(paths, executor);
                });
            }
        }
        if (actions.stopRoblox)
        {
            session.Stop();
            status = "Roblox stopped";
        }
        if (actions.execute)
        {
            const auto id = requestId++;
            if (bridge.SendExecute(id, Gui::GetEditorText()))
            {
                pendingRequestId = id;
            }
        }
        if (!bridge.Connected())
            pendingRequestId = 0;
        if (actions.clearOutput)
            output.clear();

        window.RenderFrame();
    }

    session.Stop();
    bridge.Stop();
    window.Shutdown();
    return exitCode;
}

}
