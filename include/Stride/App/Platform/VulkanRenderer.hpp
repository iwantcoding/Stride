#pragma once

#include <cstdint>
#include <filesystem>
#include <memory>

struct GLFWwindow;

namespace Stride::App::Platform {

class VulkanRenderer
{
public:
    VulkanRenderer();
    ~VulkanRenderer();

    VulkanRenderer(const VulkanRenderer&) = delete;
    VulkanRenderer& operator=(const VulkanRenderer&) = delete;

    bool Initialize(GLFWwindow* window);
    std::uint64_t LoadAppIcon(GLFWwindow* window, const std::filesystem::path& path);
    std::uint64_t LoadGif(const std::filesystem::path& path);
    std::uint64_t GetGifTexture(std::uint64_t gifId) const;
    bool RestartGif(std::uint64_t gifId);
    void Resize(GLFWwindow* window);
    void Render(GLFWwindow* window);
    void Shutdown();

private:
    struct State;
    std::unique_ptr<State> state_;
};

}
