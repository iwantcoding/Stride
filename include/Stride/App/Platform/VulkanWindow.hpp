#pragma once

#include <cstdint>
#include <filesystem>
#include <memory>

namespace Stride::App::Platform {

class VulkanWindow
{
public:
    VulkanWindow();
    ~VulkanWindow();

    VulkanWindow(const VulkanWindow&) = delete;
    VulkanWindow& operator=(const VulkanWindow&) = delete;

    bool Initialize();
    std::uint64_t LoadAppIcon(const std::filesystem::path& path);
    std::uint64_t LoadGif(const std::filesystem::path& path);
    std::uint64_t GetGifTexture(std::uint64_t gifId) const;
    bool RestartGif(std::uint64_t gifId);
    void Shutdown();
    void PollEvents();
    void WaitForEvents();
    bool ShouldClose() const noexcept;
    bool BeginFrame();
    void RenderFrame();
    void Minimize();
    void ToggleMaximize();
    void Close();
    void BeginWindowDrag();
    void DragWindowToCursor();
    void EndWindowDrag();

private:
    struct State;
    std::unique_ptr<State> state_;
};

}
