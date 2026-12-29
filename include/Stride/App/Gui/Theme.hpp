#pragma once

#include <filesystem>

struct ImFont;

namespace Stride::App::Gui {

void ApplyTheme(const std::filesystem::path& fontDirectory);
ImFont* HeadingFont() noexcept;
ImFont* CodeFont() noexcept;

}
