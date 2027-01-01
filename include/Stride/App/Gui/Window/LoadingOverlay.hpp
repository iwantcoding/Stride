#pragma once

#include <cstdint>

struct ImVec2;

namespace Stride::App::Gui {

void DrawLoadingOverlay(
    ImVec2 areaPosition,
    ImVec2 areaSize,
    ImVec2 centerPosition,
    ImVec2 centerSize,
    std::uint64_t textureId);

}
