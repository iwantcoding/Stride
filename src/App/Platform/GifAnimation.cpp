#include <Stride/App/Platform/GifAnimation.hpp>

#include <gibf/gibf.h>

#include <fstream>
#include <iterator>
#include <limits>
#include <memory>
#include <utility>

namespace Stride::App::Platform {

bool GifAnimation::Load(const std::filesystem::path& path, std::string& error)
{
    error.clear();
    std::ifstream file(path, std::ios::binary);
    if (!file)
    {
        error = "Could not open GIF file.";
        return false;
    }

    const std::vector<char> encodedGif{std::istreambuf_iterator<char>(file), {}};
    if (file.bad() || encodedGif.empty())
    {
        error = "Could not read GIF file.";
        return false;
    }

    const auto* gifBytes = reinterpret_cast<const std::uint8_t*>(encodedGif.data());
    gibf_easy_animation* rawAnimation = nullptr;
    const auto openResult = gibf_easy_animation_open(gifBytes, encodedGif.size(), &rawAnimation);
    if (openResult != gibf_result_ok)
    {
        error = "gibf could not open the GIF (error " +
            std::to_string(static_cast<int>(openResult)) + ").";
        return false;
    }
    const std::unique_ptr<gibf_easy_animation, decltype(&gibf_easy_animation_close)> animation(
        rawAnimation, &gibf_easy_animation_close);

    gibf_easy_animation_frame frame{};
    auto result = gibf_easy_animation_next_frame(animation.get(), &frame);
    if (result != gibf_result_ok)
    {
        error = "gibf could not decode the first GIF frame (error " +
            std::to_string(static_cast<int>(result)) + ").";
        return false;
    }

    const std::size_t firstPlayIndex = frame.play_index;
    std::optional<std::size_t> playCount = 1;
    if (frame.loop_info.has_loop_extension != 0)
    {
        if (frame.loop_info.loop_count == 0)
            playCount.reset();
        else
            playCount = static_cast<std::size_t>(frame.loop_info.loop_count) + 1;
    }
    std::vector<Frame> frames;
    std::chrono::milliseconds duration{};
    while (result == gibf_result_ok && frame.play_index == firstPlayIndex)
    {
        const bool hasValidSize = frame.width > 0 && frame.height > 0 &&
            frame.width <= static_cast<std::size_t>(std::numeric_limits<int>::max()) &&
            frame.height <= static_cast<std::size_t>(std::numeric_limits<int>::max()) &&
            frame.width <= std::numeric_limits<std::size_t>::max() / frame.height &&
            frame.width * frame.height <= std::numeric_limits<std::size_t>::max() / 4;
        const std::size_t expectedSize = hasValidSize ? frame.width * frame.height * 4 : 0;
        if (!hasValidSize || frame.rgba_canvas == nullptr || frame.rgba_canvas_size != expectedSize)
        {
            result = gibf_result_invalid_data;
            break;
        }

        Frame decodedFrame;
        decodedFrame.width = static_cast<int>(frame.width);
        decodedFrame.height = static_cast<int>(frame.height);
        decodedFrame.delay = std::chrono::milliseconds(
            frame.delay_time == 0 ? 100 : static_cast<int>(frame.delay_time) * 10);
        decodedFrame.pixels.assign(frame.rgba_canvas, frame.rgba_canvas + expectedSize);
        duration += decodedFrame.delay;
        frames.push_back(std::move(decodedFrame));
        result = gibf_easy_animation_next_frame(animation.get(), &frame);
    }

    const bool completedFirstPlay = result == gibf_result_end_of_animation ||
        (result == gibf_result_ok && frame.play_index != firstPlayIndex);
    if (!completedFirstPlay || frames.empty())
    {
        error = "gibf could not decode the GIF after " + std::to_string(frames.size()) +
            " frames (error " + std::to_string(static_cast<int>(result)) + ").";
        return false;
    }

    frames_ = std::move(frames);
    duration_ = duration;
    playCount_ = playCount;
    return true;
}

std::size_t GifAnimation::FrameAt(std::chrono::milliseconds elapsed) const noexcept
{
    if (frames_.empty() || duration_ <= std::chrono::milliseconds::zero())
        return 0;
    if (elapsed < std::chrono::milliseconds::zero())
        elapsed = std::chrono::milliseconds::zero();
    const auto playIndex = elapsed.count() / duration_.count();
    if (playCount_ && playIndex >= static_cast<std::chrono::milliseconds::rep>(*playCount_))
        return frames_.size() - 1;

    auto position = elapsed % duration_;
    for (std::size_t index = 0; index < frames_.size(); ++index)
    {
        if (position < frames_[index].delay)
            return index;
        position -= frames_[index].delay;
    }
    return frames_.size() - 1;
}

const std::vector<GifAnimation::Frame>& GifAnimation::Frames() const noexcept
{
    return frames_;
}

}
