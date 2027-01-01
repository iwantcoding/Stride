#include <Stride/App/Gui/Window/LoadingOverlay.hpp>

#include <Stride/App/Gui/Style/Palette.hpp>
#include <Stride/App/Gui/Style/Widgets.hpp>

#include <imgui.h>

namespace Stride::App::Gui {

void DrawLoadingOverlay(
    ImVec2 areaPosition,
    ImVec2 areaSize,
    ImVec2 centerPosition,
    ImVec2 centerSize,
    std::uint64_t textureId)
{
    auto* draw = ImGui::GetForegroundDrawList();
    const ImVec2 areaMax{areaPosition.x + areaSize.x, areaPosition.y + areaSize.y};
    draw->AddRectFilled(areaPosition, areaMax, IM_COL32(9, 10, 12, 170), 10.0f);

    constexpr ImVec2 cardSize{300.0f, 318.0f};
    const ImVec2 cardPosition{
        centerPosition.x + (centerSize.x - cardSize.x) * 0.5f,
        centerPosition.y + (centerSize.y - cardSize.y) * 0.5f};
    const ImVec2 cardMax{cardPosition.x + cardSize.x, cardPosition.y + cardSize.y};
    draw->AddRectFilled(cardPosition, cardMax, IM_COL32(26, 28, 31, 255), 14.0f);
    draw->AddRect(cardPosition, cardMax, Color(kLine), 14.0f);

    constexpr ImVec2 imageSize{128.0f, 163.0f};
    const ImVec2 imagePosition{
        cardPosition.x + (cardSize.x - imageSize.x) * 0.5f,
        cardPosition.y + 28.0f};
    if (textureId != 0)
    {
        const ImTextureID texture = static_cast<ImTextureID>(textureId);
        draw->AddImage(texture, imagePosition, {imagePosition.x + imageSize.x, imagePosition.y + imageSize.y});
    }

    constexpr const char* title = "Opening Roblox";
    const ImVec2 titleSize = ImGui::CalcTextSize(title);
    draw->AddText({cardPosition.x + (cardSize.x - titleSize.x) * 0.5f, cardPosition.y + 218.0f},
                  Color(kText), title);

    constexpr const char* message = "This may take a moment";
    const ImVec2 messageSize = ImGui::CalcTextSize(message);
    draw->AddText({cardPosition.x + (cardSize.x - messageSize.x) * 0.5f, cardPosition.y + 250.0f},
                  Color(kMuted), message);
}

}
