#include <Stride/App/Gui/Window/AboutPage.hpp>

#include <Stride/App/Gui/Style/Widgets.hpp>
#include <Stride/Client/Offsets.hpp>

#include <imgui.h>

#include <array>
#include <cstdio>

namespace Stride::App::Gui {

void DrawAboutPage()
{
    Heading("About", {24.0f, 22.0f});
    ImGui::SetCursorPos({24.0f, 64.0f});
    ImGui::TextDisabled("Couldn't be bothered more to add a proper description, replace it with yours");

    std::array<char, sizeof("You are on version ") + Client::Offsets::EngineVersion.size()> versionText{};
    std::snprintf(versionText.data(), versionText.size(), "You are on version %.*s",
                  static_cast<int>(Client::Offsets::EngineVersion.size()),
                  Client::Offsets::EngineVersion.data());
    const ImVec2 textSize = ImGui::CalcTextSize(versionText.data());
    ImGui::SetCursorPos({ImGui::GetWindowWidth() - textSize.x - 24.0f,
                         ImGui::GetWindowHeight() - textSize.y - 20.0f});
    ImGui::TextDisabled("%s", versionText.data());
}

}
