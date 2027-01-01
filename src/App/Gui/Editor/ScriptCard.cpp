#include <Stride/App/Gui/Editor/EditorCards.hpp>
#include <Stride/App/Gui/Style/Palette.hpp>
#include <Stride/App/Gui/Style/Widgets.hpp>
#include <Stride/App/Platform/FileDialog.hpp>

#include <UI/Icons/ImGuiFontAwesome6.h>
#include <Winux/Winux.h>
#include <imgui.h>

#include <array>
#include <chrono>
#include <filesystem>
#include <fstream>
#include <future>
#include <iterator>
#include <string>
#include <system_error>

namespace Stride::App::Gui {
namespace {

std::future<Platform::FileDialogResult> gFileDialogTask;

void LoadScript(const Platform::FileDialogResult& dialog, std::string& output)
{
    if (!dialog.available)
        output += "Install zenity or kdialog to open a script file.\n";
    else if (!dialog.path.empty())
    {
        std::ifstream file(dialog.path, std::ios::binary);
        if (file)
        {
            const std::string contents(std::istreambuf_iterator<char>(file), {});
            AddTab(std::filesystem::path(dialog.path).filename().string());
            SetEditorText(contents);
        }
        else
            output += "Could not open file: " + dialog.path + "\n";
    }
}

void OpenScript(std::string& output)
{
    if (gFileDialogTask.valid())
        return;
    try
    {
        gFileDialogTask = std::async(std::launch::async, [] {
            return Platform::OpenFileDialog();
        });
    }
    catch (const std::system_error& error)
    {
        output += "Could not open file dialog: ";
        output += error.what();
        output.push_back('\n');
    }
}

}

void PollScriptFileDialog(std::string& output)
{
    if (!gFileDialogTask.valid() ||
        gFileDialogTask.wait_for(std::chrono::seconds(0)) != std::future_status::ready)
        return;

    LoadScript(gFileDialogTask.get(), output);
}

void DrawScriptCard(EditorActions& actions, std::string& output, bool canExecute, ImVec2 size)
{
    BeginPanel("##script-card", size, kCard, {10.0f, 10.0f}, true);
    Heading("Execute Script", {12.0f, 16.0f});
    const float right = ImGui::GetWindowWidth() - 10.0f;
    constexpr float buttonHeight = 34.0f;
    constexpr float gap = 8.0f;
    constexpr float clearWidth = 34.0f;
    constexpr float executeGroupWidth = 92.0f;
    constexpr float executeOptionsWidth = 36.0f;
    constexpr float openWidth = 34.0f;
    const float clearX = right - clearWidth;
    const float executeX = clearX - gap - executeGroupWidth;
    const float openX = executeX - gap - openWidth;

    if (Surface("##open", {openX, 10.0f}, {openWidth, buttonHeight}))
        OpenScript(output);
    constexpr std::array folder{ImVec2{-9.0f, -7.0f}, ImVec2{-3.0f, -7.0f}, ImVec2{0.0f, -4.0f}, ImVec2{9.0f, -4.0f},
                                ImVec2{9.0f, 7.0f}, ImVec2{-9.0f, 7.0f}, ImVec2{-9.0f, -7.0f}};
    Outline(ItemCenter(), folder);

    ImGui::BeginDisabled(!canExecute);
    if (Surface("##execute-group", {executeX, 10.0f}, {executeGroupWidth, buttonHeight}, kSelected, 0))
    {
        const float localX = ImGui::GetIO().MousePos.x - ImGui::GetItemRectMin().x;
        if (localX < executeGroupWidth - executeOptionsWidth)
            actions.execute = true;
        else
            ImGui::OpenPopup("execution-options");
    }
    const ImVec2 executeMin = ImGui::GetItemRectMin();
    const ImVec2 executeMax = ImGui::GetItemRectMax();
    auto* draw = ImGui::GetWindowDrawList();
    const ImVec2 playSize = ImGui::CalcTextSize(ICON_FA_PLAY);
    draw->AddText({executeMin.x + (executeGroupWidth - executeOptionsWidth - playSize.x) * 0.5f,
                   (executeMin.y + executeMax.y - playSize.y) * 0.5f}, Color(kAccent), ICON_FA_PLAY);
    const ImVec2 chevronSize = ImGui::CalcTextSize(ICON_FA_ANGLE_DOWN);
    draw->AddText({executeMax.x - 18.0f - chevronSize.x * 0.5f,
                   (executeMin.y + executeMax.y - chevronSize.y) * 0.5f}, Color(kAccent), ICON_FA_ANGLE_DOWN);
    ImGui::EndDisabled();
    if (ImGui::BeginPopup("execution-options"))
        ImGui::EndPopup();

    if (Surface("##clear-script", {clearX, 10.0f}, {clearWidth, buttonHeight}))
        SetEditorText("");
    CenterText(ICON_FA_TRASH_CAN, kMuted);
    if (ImGui::IsItemHovered())
        ImGui::SetTooltip("Clear script");

    ImGui::SetCursorPos({10.0f, 60.0f});
    DrawActiveEditor();
    EndPanel();
}

}
