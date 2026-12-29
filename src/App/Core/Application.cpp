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
    Gui::ApplyTheme(paths.executableDirectory / "resources" / "UI" / "Fonts");
    Gui::SetAppIconTexture(window.LoadAppIcon(
        paths.executableDirectory / "resources" / "UI" / "Icons" / "AppIcon.png"));

    BridgeConnection bridge;
    if (!bridge.Start())
        std::cerr << "Could not start the local bridge WebSocket server.\n";

    RobloxSession session;
    std::string output;
    std::string status = "Not launched";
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

    while (!window.ShouldClose())
    {
        window.PollEvents();
        for (const auto& message : bridge.DrainMessages())
        {
            switch (message.type)
            {
            case Bridge::Protocol::MessageType::Ready:
                status = "Bridge connected";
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

        if (session.Running())
        {
            if (session.Poll(exitCode, sessionError))
            {
                status = "Roblox running";
            }
            else
            {
                status = "Roblox stopped";
                sessionError.clear();
            }
        }
        else if (bridge.Connected())
        {
            status = "Bridge connected";
        }

        if (installTask.valid() &&
            installTask.wait_for(std::chrono::seconds(0)) == std::future_status::ready)
        {
            auto result = installTask.get();
            if (result.Failed())
            {
                status = "Roblox unavailable";
            }
            else
            {
                installedVersion = std::move(result).Value();
                if (!session.Start(
                        paths,
                        *installedVersion,
                        bridge.Address(),
                        bridge.Token(),
                        fnRuntimeEventCallback,
                        sessionError))
                {
                    status = "Roblox failed to start";
                }
                else
                    status = "Roblox starting · waiting for bridge";
            }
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
            output);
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
        if (actions.launchRoblox)
        {
            if (installedVersion)
            {
                if (session.Start(
                        paths,
                        *installedVersion,
                        bridge.Address(),
                        bridge.Token(),
                        fnRuntimeEventCallback,
                        sessionError))
                    status = "Roblox starting · waiting for bridge";
                else
                    status = "Roblox failed to start";
            }
            else if (!installTask.valid())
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
