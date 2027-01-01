#include <Stride/App/Gui/Editor/EditorCards.hpp>
#include <Stride/App/Gui/Style/Palette.hpp>
#include <Stride/App/Gui/Style/Widgets.hpp>

#include <UI/Icons/ImGuiFontAwesome6.h>
#include <Winux/Winux.h>
#include <imgui.h>

#include <span>
#include <string>

namespace Stride::App::Gui {

void DrawOutputCard(EditorActions& actions, std::string& output, ImVec2 size)
{
    BeginPanel("##output-card", size, kCard, {10.0f, 10.0f}, true);
    Heading("Output", {12.0f, 16.0f});
    constexpr float clearWidth = 100.0f;
    constexpr float copyWidth = 34.0f;
    constexpr float buttonGap = 8.0f;
    const float clearX = ImGui::GetWindowWidth() - clearWidth - 10.0f;
    if (Surface("##copy-output", {clearX - buttonGap - copyWidth, 10.0f}, {copyWidth, 34.0f}))
    {
        if (!output.empty())
        {
            const std::span<const char> text{output.data(), output.size()};
            const auto result = Winux::Get<Winux::System>().SetClipboardData(
                "text/plain;charset=utf-8", std::as_bytes(text));
            if (result.Failed())
                output += "Could not copy output: " + result.Message() + "\n";
        }
    }
    CenterText(ICON_FA_COPY, kMuted);
    if (ImGui::IsItemHovered())
        ImGui::SetTooltip(output.empty() ? "Nothing to copy" : "Copy output");

    if (TextButton("##clear-output", "Clear output", {clearX, 10.0f},
                   {clearWidth, 34.0f}))
        actions.clearOutput = true;
    ImGui::SetCursorPos({10.0f, 60.0f});
    BeginPanel("##output-inset", {-10.0f, -10.0f}, kInset, {12.0f, 10.0f}, true,
               ImGuiWindowFlags_AlwaysVerticalScrollbar);
    ImGui::TextUnformatted(output.c_str());
    EndPanel();
    EndPanel();
}

}
