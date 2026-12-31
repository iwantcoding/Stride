#pragma once

#include <chrono>
#include <cstdint>
#include <filesystem>
#include <optional>
#include <string>
#include <vector>

namespace Stride::App::Platform {

class GifAnimation
{
public:
    struct Frame
    {
        int width = 0;
        int height = 0;
        std::vector<std::uint8_t> pixels;
        std::chrono::milliseconds delay{};
    };

    bool Load(const std::filesystem::path& path, std::string& error);
    std::size_t FrameAt(std::chrono::milliseconds elapsed) const noexcept;
    const std::vector<Frame>& Frames() const noexcept;

private:
    std::vector<Frame> frames_;
    std::chrono::milliseconds duration_{};
    std::optional<std::size_t> playCount_ = 1;
};

}
