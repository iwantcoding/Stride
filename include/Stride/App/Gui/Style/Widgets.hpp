#pragma once

#include <Stride/App/Gui/Style/Palette.hpp>

#include <array>
#include <cstddef>

namespace Stride::App::Gui {

ImU32 Color(ImU32 color);
bool Surface(
    const char* id,
    ImVec2 position,
    ImVec2 size,
    ImU32 fill = kButton,
    ImU32 border = kLine);
ImVec2 ItemCenter();
void CenterText(const char* text, ImU32 color = kText);
bool TextButton(const char* id, const char* label, ImVec2 position, ImVec2 size);
void Line(ImVec2 a, ImVec2 b, ImU32 color = kLine, float thickness = 1.0f);

template <std::size_t N>
void Outline(
    ImVec2 center,
    const std::array<ImVec2, N>& points,
    ImU32 color = kText,
    float thickness = 1.5f)
{
    for (std::size_t i = 1; i < N; ++i)
        Line({center.x + points[i - 1].x, center.y + points[i - 1].y},
             {center.x + points[i].x, center.y + points[i].y}, color, thickness);
}

void Heading(const char* text, ImVec2 position);
void BeginPanel(
    const char* id,
    ImVec2 size,
    ImU32 fill,
    ImVec2 padding = {},
    bool border = false,
    ImGuiWindowFlags windowFlags = 0);
void EndPanel();

}
