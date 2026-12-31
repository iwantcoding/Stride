#include <Stride/App/Platform/VulkanWindow.hpp>

#include <Stride/App/Platform/GlfwInput.hpp>
#include <Stride/App/Platform/VulkanRenderer.hpp>

#include <GLFW/glfw3.h>
#include <imgui.h>
#include <imgui_impl_vulkan.h>

#include <chrono>
#include <iostream>

namespace Stride::App::Platform {

struct VulkanWindow::State
{
    GLFWwindow* nativeWindow = nullptr;
    VulkanRenderer renderer;
    bool glfwInitialized = false;
    bool imguiInitialized = false;
    int framebufferWidth = 0;
    int framebufferHeight = 0;
    bool maximized = false;
    bool dragging = false;
    int dragWindowX = 0;
    int dragWindowY = 0;
    double dragCursorX = 0.0;
    double dragCursorY = 0.0;
    std::chrono::steady_clock::time_point previousFrame = std::chrono::steady_clock::now();
};

VulkanWindow::VulkanWindow()
    : state_(std::make_unique<State>())
{
}

VulkanWindow::~VulkanWindow()
{
    Shutdown();
}

bool VulkanWindow::Initialize()
{
    if (glfwInit() != GLFW_TRUE)
    {
        std::cerr << "Could not initialize GLFW.\n";
        return false;
    }
    state_->glfwInitialized = true;
    glfwWindowHint(GLFW_CLIENT_API, GLFW_NO_API);
    glfwWindowHint(GLFW_RESIZABLE, GLFW_TRUE);
    glfwWindowHint(GLFW_DECORATED, GLFW_FALSE);
    state_->nativeWindow = glfwCreateWindow(1040, 760, "Stride", nullptr, nullptr);
    if (state_->nativeWindow == nullptr)
    {
        std::cerr << "Could not create the Stride window.\n";
        Shutdown();
        return false;
    }
    glfwSetWindowSizeLimits(state_->nativeWindow, 860, 600, GLFW_DONT_CARE, GLFW_DONT_CARE);

    IMGUI_CHECKVERSION();
    ImGui::CreateContext();
    state_->imguiInitialized = true;
    ImGui::GetIO().ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;
    ConfigureImGuiInput(state_->nativeWindow);
    if (!state_->renderer.Initialize(state_->nativeWindow))
    {
        Shutdown();
        return false;
    }

    glfwGetFramebufferSize(state_->nativeWindow, &state_->framebufferWidth, &state_->framebufferHeight);
    return true;
}

std::uint64_t VulkanWindow::LoadAppIcon(const std::filesystem::path& path)
{
    return state_->renderer.LoadAppIcon(state_->nativeWindow, path);
}

std::uint64_t VulkanWindow::LoadGif(const std::filesystem::path& path)
{
    return state_->renderer.LoadGif(path);
}

std::uint64_t VulkanWindow::GetGifTexture(std::uint64_t gifId) const
{
    return state_->renderer.GetGifTexture(gifId);
}

bool VulkanWindow::RestartGif(std::uint64_t gifId)
{
    return state_->renderer.RestartGif(gifId);
}

void VulkanWindow::Shutdown()
{
    if (!state_)
        return;
    state_->renderer.Shutdown();
    if (state_->imguiInitialized)
    {
        ImGui::DestroyContext();
        state_->imguiInitialized = false;
    }
    if (state_->nativeWindow != nullptr)
    {
        glfwDestroyWindow(state_->nativeWindow);
        state_->nativeWindow = nullptr;
    }
    if (state_->glfwInitialized)
    {
        glfwTerminate();
        state_->glfwInitialized = false;
    }
}

void VulkanWindow::PollEvents()
{
    glfwPollEvents();
}

void VulkanWindow::WaitForEvents()
{
    glfwWaitEvents();
}

bool VulkanWindow::ShouldClose() const noexcept
{
    return state_->nativeWindow == nullptr ||
        glfwWindowShouldClose(state_->nativeWindow) == GLFW_TRUE;
}

bool VulkanWindow::BeginFrame()
{
    if (state_->nativeWindow == nullptr)
        return false;
    int width = 0;
    int height = 0;
    glfwGetFramebufferSize(state_->nativeWindow, &width, &height);
    if (width <= 0 || height <= 0)
        return false;
    if (width != state_->framebufferWidth || height != state_->framebufferHeight)
    {
        state_->renderer.Resize(state_->nativeWindow);
        glfwGetFramebufferSize(state_->nativeWindow, &state_->framebufferWidth, &state_->framebufferHeight);
    }

    auto& io = ImGui::GetIO();
    int logicalWidth = 0;
    int logicalHeight = 0;
    glfwGetWindowSize(state_->nativeWindow, &logicalWidth, &logicalHeight);
    if (logicalWidth <= 0 || logicalHeight <= 0)
        return false;
    const auto now = std::chrono::steady_clock::now();
    io.DeltaTime = std::chrono::duration<float>(now - state_->previousFrame).count();
    state_->previousFrame = now;
    io.DisplaySize = ImVec2(static_cast<float>(logicalWidth), static_cast<float>(logicalHeight));
    io.DisplayFramebufferScale = ImVec2(
        static_cast<float>(width) / logicalWidth,
        static_cast<float>(height) / logicalHeight);
    ImGui_ImplVulkan_NewFrame();
    ImGui::NewFrame();
    return true;
}

void VulkanWindow::RenderFrame()
{
    ImGui::Render();
    state_->renderer.Render(state_->nativeWindow);
}

void VulkanWindow::Minimize()
{
    if (state_->nativeWindow != nullptr)
        glfwIconifyWindow(state_->nativeWindow);
}

void VulkanWindow::ToggleMaximize()
{
    if (state_->nativeWindow == nullptr)
        return;
    if (state_->maximized)
        glfwRestoreWindow(state_->nativeWindow);
    else
        glfwMaximizeWindow(state_->nativeWindow);
    state_->maximized = !state_->maximized;
}

void VulkanWindow::Close()
{
    if (state_->nativeWindow != nullptr)
        glfwSetWindowShouldClose(state_->nativeWindow, GLFW_TRUE);
}

void VulkanWindow::BeginWindowDrag()
{
    if (state_->nativeWindow == nullptr || state_->maximized)
        return;
    double cursorX = 0.0;
    double cursorY = 0.0;
    glfwGetWindowPos(state_->nativeWindow, &state_->dragWindowX, &state_->dragWindowY);
    glfwGetCursorPos(state_->nativeWindow, &cursorX, &cursorY);
    state_->dragCursorX = static_cast<double>(state_->dragWindowX) + cursorX;
    state_->dragCursorY = static_cast<double>(state_->dragWindowY) + cursorY;
    state_->dragging = true;
}

void VulkanWindow::DragWindowToCursor()
{
    if (state_->nativeWindow == nullptr || state_->maximized || !state_->dragging)
        return;
    int currentWindowX = 0;
    int currentWindowY = 0;
    double cursorX = 0.0;
    double cursorY = 0.0;
    glfwGetWindowPos(state_->nativeWindow, &currentWindowX, &currentWindowY);
    glfwGetCursorPos(state_->nativeWindow, &cursorX, &cursorY);
    const double screenCursorX = static_cast<double>(currentWindowX) + cursorX;
    const double screenCursorY = static_cast<double>(currentWindowY) + cursorY;
    const int targetX = state_->dragWindowX + static_cast<int>(screenCursorX - state_->dragCursorX);
    const int targetY = state_->dragWindowY + static_cast<int>(screenCursorY - state_->dragCursorY);
    glfwSetWindowPos(state_->nativeWindow, targetX, targetY);
}

void VulkanWindow::EndWindowDrag()
{
    state_->dragging = false;
}

}
