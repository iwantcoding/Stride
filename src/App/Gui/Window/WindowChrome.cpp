#include <Stride/App/Gui/Editor/EditorPanel.hpp>
#include <Stride/App/Gui/Style/Theme.hpp>

#include <UI/Icons/ImGuiFontAwesome6.h>
#include <imgui.h>

#include <array>

namespace Stride::App::Gui {
namespace {

constexpr ImU32 kWindow = IM_COL32(21, 22, 24, 255);
constexpr ImU32 kButton = IM_COL32(32, 34, 37, 255);
constexpr ImU32 kSelected = IM_COL32(40, 46, 42, 255);
constexpr ImU32 kLine = IM_COL32(255, 255, 255, 28);
constexpr ImU32 kText = IM_COL32(232, 234, 237, 255);
constexpr ImU32 kMuted = IM_COL32(135, 140, 148, 255);
constexpr ImU32 kAccent = IM_COL32(163, 211, 156, 255);
constexpr const char* kTitle = "Stride";
ImTextureID gLogoTexture{};
bool gShowingAbout = false;

enum class Page
{
    Home,
    About
};

ImU32 Color(ImU32 color)
{
    return ImGui::GetColorU32(color);
}

bool Surface(const char* id, ImVec2 position, ImVec2 size, ImU32 fill = kButton, ImU32 border = kLine)
{
    ImGui::SetCursorPos(position);
    const bool clicked = ImGui::InvisibleButton(id, size);
    const ImVec2 min = ImGui::GetItemRectMin();
    const ImVec2 max = ImGui::GetItemRectMax();
    auto* draw = ImGui::GetWindowDrawList();
    draw->AddRectFilled(min, max, Color(fill), 8.0f);
    if (ImGui::IsItemHovered())
        draw->AddRectFilled(min, max, IM_COL32(255, 255, 255, 14), 8.0f);
    draw->AddRect(min, max, Color(border), 8.0f);
    return clicked;
}

ImVec2 ItemCenter()
{
    const ImVec2 min = ImGui::GetItemRectMin();
    const ImVec2 max = ImGui::GetItemRectMax();
    return {(min.x + max.x) * 0.5f, (min.y + max.y) * 0.5f};
}

void Line(ImVec2 a, ImVec2 b, ImU32 color = kLine, float thickness = 1.0f)
{
    ImGui::GetWindowDrawList()->AddLine(a, b, Color(color), thickness);
}

template <std::size_t N>
void Outline(ImVec2 center, const std::array<ImVec2, N>& points, ImU32 color = kText, float thickness = 1.5f)
{
    for (std::size_t i = 1; i < N; ++i)
        Line({center.x + points[i - 1].x, center.y + points[i - 1].y},
             {center.x + points[i].x, center.y + points[i].y}, color, thickness);
}

void Heading(const char* text, ImVec2 position)
{
    ImGui::SetCursorPos(position);
    if (HeadingFont() != nullptr)
        ImGui::PushFont(HeadingFont());
    ImGui::TextUnformatted(text);
    if (HeadingFont() != nullptr)
        ImGui::PopFont();
}

void BeginPanel(const char* id, ImVec2 size, ImU32 fill)
{
    ImGui::PushStyleColor(ImGuiCol_ChildBg, fill);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(0.0f, 0.0f));
    ImGui::BeginChild(id, size, ImGuiChildFlags_None);
}

void EndPanel()
{
    ImGui::EndChild();
    ImGui::PopStyleVar();
    ImGui::PopStyleColor();
}

bool TextButton(const char* id, const char* label, ImVec2 position, ImVec2 size)
{
    const bool clicked = Surface(id, position, size);
    const ImVec2 center = ItemCenter();
    const ImVec2 textSize = ImGui::CalcTextSize(label);
    ImGui::GetWindowDrawList()->AddText({center.x - textSize.x * 0.5f, center.y - textSize.y * 0.5f},
                                        Color(kText), label);
    return clicked;
}

void DrawHeader(EditorActions& actions)
{
    BeginPanel("##header", {0.0f, 52.0f}, kWindow);
    const ImVec2 origin = ImGui::GetWindowPos();
    const float width = ImGui::GetWindowWidth();
    if (gLogoTexture != ImTextureID{})
    {
        const ImVec2 min{origin.x + 16.0f, origin.y + 10.0f};
        ImGui::GetWindowDrawList()->AddImage(gLogoTexture, min, {min.x + 32.0f, min.y + 32.0f});
    }
    Heading(kTitle, {60.0f, 12.0f});

    constexpr std::array minimize{ImVec2{-8.0f, 0.0f}, ImVec2{8.0f, 0.0f}};
    constexpr std::array maximize{ImVec2{-7.0f, -7.0f}, ImVec2{7.0f, -7.0f}, ImVec2{7.0f, 7.0f},
                                  ImVec2{-7.0f, 7.0f}, ImVec2{-7.0f, -7.0f}};
    if (Surface("##minimize", {width - 132.0f, 9.0f}, {34.0f, 34.0f}, 0, 0))
        actions.minimizeWindow = true;
    Outline(ItemCenter(), minimize);
    if (Surface("##maximize", {width - 86.0f, 9.0f}, {34.0f, 34.0f}, 0, 0))
        actions.toggleMaximizeWindow = true;
    Outline(ItemCenter(), maximize);
    if (Surface("##close", {width - 40.0f, 9.0f}, {34.0f, 34.0f}, 0, 0))
        actions.closeWindow = true;
    const ImVec2 center = ItemCenter();
    Line({center.x - 7.0f, center.y - 7.0f}, {center.x + 7.0f, center.y + 7.0f}, kText, 1.5f);
    Line({center.x - 7.0f, center.y + 7.0f}, {center.x + 7.0f, center.y - 7.0f}, kText, 1.5f);

    static bool draggingHeader = false;
    if (!draggingHeader && ImGui::IsWindowHovered() && !ImGui::IsAnyItemHovered() &&
        ImGui::IsMouseClicked(ImGuiMouseButton_Left))
    {
        draggingHeader = true;
        actions.beginWindowDrag = true;
    }
    if (draggingHeader && ImGui::IsMouseDown(ImGuiMouseButton_Left))
        actions.dragWindowToCursor = true;
    if (draggingHeader && ImGui::IsMouseReleased(ImGuiMouseButton_Left))
    {
        draggingHeader = false;
        actions.endWindowDrag = true;
    }
    Line({origin.x, origin.y + 51.0f}, {origin.x + width, origin.y + 51.0f});
    EndPanel();
}

void DrawNavItem(Page page, Page active, const char* label, float y)
{
    const bool selected = page == active;
    if (Surface(label, {14.0f, y}, {144.0f, 36.0f}, selected ? kSelected : 0, 0))
        gShowingAbout = page == Page::About;
    const ImVec2 min = ImGui::GetItemRectMin();
    const ImVec2 icon{min.x + 22.0f, min.y + 18.0f};
    auto* draw = ImGui::GetWindowDrawList();
    if (page == Page::Home)
    {
        const ImVec2 size = ImGui::CalcTextSize(ICON_FA_HOUSE);
        draw->AddText({icon.x - size.x * 0.5f, icon.y - size.y * 0.5f}, Color(selected ? kAccent : kText),
                      ICON_FA_HOUSE);
    }
    else
    {
        const ImU32 color = Color(selected ? kAccent : kText);
        draw->AddCircle(icon, 10.0f, color, 0, 1.5f);
        draw->AddLine({icon.x, icon.y - 1.0f}, {icon.x, icon.y + 5.0f}, color, 2.0f);
        draw->AddCircleFilled({icon.x, icon.y - 5.0f}, 1.5f, color);
    }
    draw->AddText({min.x + 46.0f, icon.y - ImGui::GetTextLineHeight() * 0.5f}, Color(kText), label);
}

void DrawSidebar(
    EditorActions& actions,
    bool sessionRunning,
    bool sessionLoading,
    const char* statusText)
{
    BeginPanel("##sidebar", {172.0f, 0.0f}, kWindow);
    const Page active = gShowingAbout ? Page::About : Page::Home;
    DrawNavItem(Page::Home, active, "Home", 14.0f);
    DrawNavItem(Page::About, active, "About", 58.0f);

    const float height = ImGui::GetWindowHeight();
    const ImVec2 origin = ImGui::GetWindowPos();
    const bool isPreparing = sessionLoading && !sessionRunning;
    const char* label = sessionRunning
        ? ICON_FA_STOP "  Stop Roblox"
        : ICON_FA_ROCKET "  Launch Roblox";
    if (isPreparing)
        ImGui::BeginDisabled();
    const bool clicked = TextButton("##session", label, {14.0f, 104.0f}, {144.0f, 34.0f});
    if (isPreparing)
        ImGui::EndDisabled();
    if (clicked)
    {
        if (sessionRunning)
            actions.stopRoblox = true;
        else if (!sessionLoading)
            actions.launchRoblox = true;
    }

    Line({origin.x, origin.y + height - 50.0f}, {origin.x + 172.0f, origin.y + height - 50.0f});
    ImGui::GetWindowDrawList()->AddCircleFilled({origin.x + 28.0f, origin.y + height - 25.0f}, 5.0f,
                                                Color(sessionRunning ? kAccent : kMuted));
    ImGui::SetCursorPos({42.0f, height - 25.0f - ImGui::GetTextLineHeight() * 0.5f});
    ImGui::TextUnformatted(statusText);
    Line({origin.x + 171.0f, origin.y}, {origin.x + 171.0f, origin.y + height});
    EndPanel();
}

}

void SetAppIconTexture(std::uint64_t textureId)
{
    gLogoTexture = static_cast<ImTextureID>(textureId);
}

bool DrawWindowChrome(
    EditorActions& actions,
    bool sessionRunning,
    bool sessionLoading,
    const char* statusText)
{
    DrawHeader(actions);
    DrawSidebar(actions, sessionRunning, sessionLoading, statusText);
    return gShowingAbout;
}

void ShowHomePage()
{
    gShowingAbout = false;
}

}
