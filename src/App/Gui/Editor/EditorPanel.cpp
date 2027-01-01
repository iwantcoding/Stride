#include <Stride/App/Gui/Editor/EditorPanel.hpp>
#include <Stride/App/Gui/Editor/EditorCards.hpp>
#include <Stride/App/Gui/Window/AboutPage.hpp>
#include <Stride/App/Gui/Window/LoadingOverlay.hpp>
#include <Stride/App/Gui/Style/Palette.hpp>
#include <Stride/App/Gui/Style/Widgets.hpp>

#include <imgui.h>

#include <string>

namespace Stride::App::Gui {
EditorActions DrawEditorPanel(
    bool canExecute,
    bool sessionRunning,
    const char* statusText,
    std::string& output,
    bool showLoadingAnimation,
    std::uint64_t loadingAnimationTexture)
{
    EditorActions actions;
    PollScriptFileDialog(output);
    const ImGuiViewport* viewport = ImGui::GetMainViewport();
    ImGui::SetNextWindowPos(viewport->WorkPos);
    ImGui::SetNextWindowSize(viewport->WorkSize);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowRounding, 12.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowBorderSize, 0.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(0.0f, 0.0f));
    ImGui::PushStyleVar(ImGuiStyleVar_ChildRounding, 10.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, ImVec2(0.0f, 0.0f));
    ImGui::Begin("##stride-root", nullptr,
                 ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoMove | ImGuiWindowFlags_NoSavedSettings |
                 ImGuiWindowFlags_NoBringToFrontOnFocus | ImGuiWindowFlags_NoNavFocus);

    const bool showingAbout = DrawWindowChrome(
        actions, sessionRunning, showLoadingAnimation, statusText);
    ImGui::SameLine();
    BeginPanel("##main", {0.0f, 0.0f}, kWindow);
    const ImVec2 mainPosition = ImGui::GetWindowPos();
    const ImVec2 mainSize = ImGui::GetWindowSize();
    ImGui::BeginDisabled(showLoadingAnimation);
    if (!showingAbout)
    {
        DrawScriptTabs();
        const float width = ImGui::GetWindowWidth() - 32.0f;
        const float cardTop = 64.0f;
        const float usable = ImGui::GetWindowHeight() - cardTop - 28.0f;
        ImGui::SetCursorPos({16.0f, cardTop});
        DrawScriptCard(actions, output, canExecute, {width, usable * 0.63f});
        ImGui::SetCursorPos({16.0f, cardTop + usable * 0.63f + 14.0f});
        DrawOutputCard(actions, output, {width, usable * 0.37f});
    }
    else
    {
        DrawAboutPage();
    }
    ImGui::EndDisabled();
    EndPanel();
    const ImVec2 rootPosition = ImGui::GetWindowPos();
    const ImVec2 rootSize = ImGui::GetWindowSize();
    if (showLoadingAnimation)
        DrawLoadingOverlay(mainPosition, mainSize, rootPosition, rootSize, loadingAnimationTexture);

    ImGui::GetWindowDrawList()->AddRect(rootPosition, {rootPosition.x + rootSize.x, rootPosition.y + rootSize.y},
                                        Color(kLine), 12.0f, 0, 1.0f);
    ImGui::End();
    ImGui::PopStyleVar(5);
    return actions;
}

}
