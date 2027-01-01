#include <Stride/App/Gui/Style/Widgets.hpp>
#include <Stride/App/Gui/Style/Theme.hpp>

#include <imgui.h>

namespace Stride::App::Gui {

ImU32 Color(ImU32 color)
{
    return ImGui::GetColorU32(color);
}

bool Surface(const char* id, ImVec2 position, ImVec2 size, ImU32 fill, ImU32 border)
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

void CenterText(const char* text, ImU32 color)
{
    const ImVec2 center = ItemCenter();
    const ImVec2 size = ImGui::CalcTextSize(text);
    ImGui::GetWindowDrawList()->AddText(
        {center.x - size.x * 0.5f, center.y - size.y * 0.5f}, Color(color), text);
}

bool TextButton(const char* id, const char* label, ImVec2 position, ImVec2 size)
{
    const bool clicked = Surface(id, position, size);
    CenterText(label);
    return clicked;
}

void Line(ImVec2 a, ImVec2 b, ImU32 color, float thickness)
{
    ImGui::GetWindowDrawList()->AddLine(a, b, Color(color), thickness);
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

void BeginPanel(const char* id, ImVec2 size, ImU32 fill, ImVec2 padding, bool border,
                ImGuiWindowFlags windowFlags)
{
    ImGui::PushStyleColor(ImGuiCol_ChildBg, fill);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, padding);
    ImGui::BeginChild(id, size, border ? ImGuiChildFlags_Borders : ImGuiChildFlags_None, windowFlags);
}

void EndPanel()
{
    ImGui::EndChild();
    ImGui::PopStyleVar();
    ImGui::PopStyleColor();
}

}
