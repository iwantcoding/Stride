#include <Stride/App/Gui/Style/Theme.hpp>

#include <imgui.h>

#include <UI/Icons/ImGuiFontAwesome6.h>

#include <filesystem>

namespace Stride::App::Gui {
namespace {

ImFont* gHeadingFont = nullptr;
ImFont* gCodeFont = nullptr;

}

void ApplyTheme(const std::filesystem::path& fontDirectory)
{
    auto& io = ImGui::GetIO();
    const auto regularPath = fontDirectory / "NotoSans-Regular.ttf";
    const auto solidIconsPath = fontDirectory / "fa-solid-900.ttf";
    const auto codePath = fontDirectory / "NotoSansMono-Regular.ttf";
    ImFont* bodyFont = io.Fonts->AddFontFromFileTTF(regularPath.c_str(), 16.0f);

    static constexpr ImWchar iconRange[] = {ICON_MIN_FA, ICON_MAX_FA, 0};
    ImFontConfig iconConfig{};
    iconConfig.MergeMode = true;
    iconConfig.PixelSnapH = true;
    iconConfig.GlyphMinAdvanceX = 20.0f;
    (void)io.Fonts->AddFontFromFileTTF(solidIconsPath.c_str(), 18.0f, &iconConfig, iconRange);
    gHeadingFont = io.Fonts->AddFontFromFileTTF(regularPath.c_str(), 21.0f);

    gCodeFont = io.Fonts->AddFontFromFileTTF(codePath.c_str(), 16.0f);
    if (bodyFont != nullptr)
        io.FontDefault = bodyFont;

    auto& style = ImGui::GetStyle();
    style.WindowRounding = 12.0f;
    style.ChildRounding = 8.0f;
    style.FrameRounding = 6.0f;
    style.PopupRounding = 6.0f;
    style.ScrollbarRounding = 7.0f;
    style.WindowPadding = ImVec2(12.0f, 10.0f);
    style.FramePadding = ImVec2(7.0f, 4.0f);
    style.ItemSpacing = ImVec2(8.0f, 6.0f);
    const auto set = [&style](ImGuiCol index, int r, int g, int b, int a = 255) {
        style.Colors[index] = ImGui::ColorConvertU32ToFloat4(IM_COL32(r, g, b, a));
    };
    set(ImGuiCol_Text, 232, 234, 237);
    set(ImGuiCol_TextDisabled, 135, 140, 148);
    set(ImGuiCol_WindowBg, 21, 22, 24);
    set(ImGuiCol_ChildBg, 21, 22, 24);
    set(ImGuiCol_PopupBg, 26, 27, 30);
    set(ImGuiCol_ScrollbarBg, 18, 19, 21);
    set(ImGuiCol_ScrollbarGrab, 55, 58, 63);
    set(ImGuiCol_ScrollbarGrabHovered, 75, 79, 85);
    set(ImGuiCol_ScrollbarGrabActive, 95, 100, 107);
    set(ImGuiCol_Border, 255, 255, 255, 20);
}

ImFont* HeadingFont() noexcept
{
    return gHeadingFont;
}

ImFont* CodeFont() noexcept
{
    return gCodeFont;
}

}
