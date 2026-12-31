#include <Stride/App/Platform/VulkanRenderer.hpp>
#include <Stride/App/Platform/GifAnimation.hpp>

#define GLFW_INCLUDE_VULKAN
#include <GLFW/glfw3.h>
#include <imgui.h>
#include <imgui_impl_vulkan.h>

#define STB_IMAGE_STATIC
#define STB_IMAGE_IMPLEMENTATION
#include <stb/stb_image.h>

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstring>
#include <filesystem>
#include <iostream>
#include <limits>
#include <utility>
#include <vector>

namespace Stride::App::Platform {
namespace {

struct VulkanState
{
    struct Texture
    {
        VkImage image = VK_NULL_HANDLE;
        VkDeviceMemory memory = VK_NULL_HANDLE;
        VkImageView view = VK_NULL_HANDLE;
        VkDescriptorSet descriptor = VK_NULL_HANDLE;
    };

    struct GifTexture
    {
        GifAnimation animation;
        std::vector<Texture> frames;
        std::chrono::steady_clock::time_point startedAt = std::chrono::steady_clock::now();
    };

    Texture icon;
    std::vector<GifTexture> gifTextures;

    VkInstance instance = VK_NULL_HANDLE;
    VkPhysicalDevice physicalDevice = VK_NULL_HANDLE;
    VkDevice device = VK_NULL_HANDLE;
    VkQueue queue = VK_NULL_HANDLE;
    std::uint32_t queueFamily = 0;
    VkSurfaceKHR surface = VK_NULL_HANDLE;
    ImGui_ImplVulkanH_Window window;
};

void CheckVk(VkResult result)
{
    if (result != VK_SUCCESS)
        std::cerr << "Vulkan operation failed with code " << result << '\n';
}

PFN_vkVoidFunction LoadVkFunction(const char* name, void* userData)
{
    const auto instance = static_cast<VkInstance>(userData);
    return reinterpret_cast<PFN_vkVoidFunction>(glfwGetInstanceProcAddress(instance, name));
}

bool InitializeVulkan(GLFWwindow* nativeWindow, VulkanState& state)
{
    std::uint32_t extensionCount = 0;
    const char** extensions = glfwGetRequiredInstanceExtensions(&extensionCount);
    if (extensions == nullptr || extensionCount == 0)
        return false;

    VkApplicationInfo applicationInfo{VK_STRUCTURE_TYPE_APPLICATION_INFO};
    applicationInfo.pApplicationName = "Stride";
    applicationInfo.applicationVersion = VK_MAKE_VERSION(1, 0, 0);
    applicationInfo.pEngineName = "Stride";
    applicationInfo.engineVersion = VK_MAKE_VERSION(1, 0, 0);
    applicationInfo.apiVersion = VK_API_VERSION_1_0;
    VkInstanceCreateInfo instanceInfo{VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO};
    instanceInfo.pApplicationInfo = &applicationInfo;
    instanceInfo.enabledExtensionCount = extensionCount;
    instanceInfo.ppEnabledExtensionNames = extensions;
    if (vkCreateInstance(&instanceInfo, nullptr, &state.instance) != VK_SUCCESS)
        return false;
    if (!ImGui_ImplVulkan_LoadFunctions(VK_API_VERSION_1_0, &LoadVkFunction, state.instance))
        return false;
    if (glfwCreateWindowSurface(state.instance, nativeWindow, nullptr, &state.surface) != VK_SUCCESS)
        return false;

    std::uint32_t physicalCount = 0;
    vkEnumeratePhysicalDevices(state.instance, &physicalCount, nullptr);
    if (physicalCount == 0)
        return false;
    std::vector<VkPhysicalDevice> physicalDevices(physicalCount);
    vkEnumeratePhysicalDevices(state.instance, &physicalCount, physicalDevices.data());

    for (const auto physical : physicalDevices)
    {
        std::uint32_t queueCount = 0;
        vkGetPhysicalDeviceQueueFamilyProperties(physical, &queueCount, nullptr);
        std::vector<VkQueueFamilyProperties> queues(queueCount);
        vkGetPhysicalDeviceQueueFamilyProperties(physical, &queueCount, queues.data());
        for (std::uint32_t index = 0; index < queueCount; ++index)
        {
            VkBool32 present = VK_FALSE;
            vkGetPhysicalDeviceSurfaceSupportKHR(physical, index, state.surface, &present);
            if ((queues[index].queueFlags & VK_QUEUE_GRAPHICS_BIT) != 0 && present == VK_TRUE)
            {
                state.physicalDevice = physical;
                state.queueFamily = index;
                break;
            }
        }
        if (state.physicalDevice != VK_NULL_HANDLE)
            break;
    }
    if (state.physicalDevice == VK_NULL_HANDLE)
        return false;

    constexpr float priority = 1.0f;
    VkDeviceQueueCreateInfo queueInfo{VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO};
    queueInfo.queueFamilyIndex = state.queueFamily;
    queueInfo.queueCount = 1;
    queueInfo.pQueuePriorities = &priority;
    const char* deviceExtensions[] = {VK_KHR_SWAPCHAIN_EXTENSION_NAME};
    VkDeviceCreateInfo deviceInfo{VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO};
    deviceInfo.queueCreateInfoCount = 1;
    deviceInfo.pQueueCreateInfos = &queueInfo;
    deviceInfo.enabledExtensionCount = 1;
    deviceInfo.ppEnabledExtensionNames = deviceExtensions;
    if (vkCreateDevice(state.physicalDevice, &deviceInfo, nullptr, &state.device) != VK_SUCCESS)
        return false;
    vkGetDeviceQueue(state.device, state.queueFamily, 0, &state.queue);

    int width = 0;
    int height = 0;
    glfwGetFramebufferSize(nativeWindow, &width, &height);
    state.window.Surface = state.surface;
    const VkFormat formats[] = {VK_FORMAT_B8G8R8A8_UNORM, VK_FORMAT_R8G8B8A8_UNORM};
    state.window.SurfaceFormat = ImGui_ImplVulkanH_SelectSurfaceFormat(
        state.physicalDevice,
        state.surface,
        formats,
        2,
        VK_COLOR_SPACE_SRGB_NONLINEAR_KHR);
    state.window.PresentMode = VK_PRESENT_MODE_FIFO_KHR;
    ImGui_ImplVulkanH_CreateOrResizeWindow(
        state.instance,
        state.physicalDevice,
        state.device,
        &state.window,
        state.queueFamily,
        nullptr,
        std::max(width, 1),
        std::max(height, 1),
        2,
        VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT);
    return state.window.RenderPass != VK_NULL_HANDLE;
}

bool InitializeImGuiRenderer(VulkanState& state)
{
    ImGui_ImplVulkan_InitInfo info{};
    info.ApiVersion = VK_API_VERSION_1_0;
    info.Instance = state.instance;
    info.PhysicalDevice = state.physicalDevice;
    info.Device = state.device;
    info.QueueFamily = state.queueFamily;
    info.Queue = state.queue;
    info.DescriptorPoolSize = 4096;
    info.MinImageCount = 2;
    info.ImageCount = state.window.ImageCount;
    info.PipelineInfoMain.RenderPass = state.window.RenderPass;
    info.PipelineInfoMain.Subpass = 0;
    info.PipelineInfoMain.MSAASamples = VK_SAMPLE_COUNT_1_BIT;
    return ImGui_ImplVulkan_Init(&info);
}

std::uint32_t FindMemoryType(
    VulkanState& state,
    std::uint32_t candidates,
    VkMemoryPropertyFlags required)
{
    VkPhysicalDeviceMemoryProperties properties{};
    vkGetPhysicalDeviceMemoryProperties(state.physicalDevice, &properties);
    for (std::uint32_t index = 0; index < properties.memoryTypeCount; ++index)
    {
        const auto bit = (1u << index);
        if ((candidates & bit) != 0 &&
            (properties.memoryTypes[index].propertyFlags & required) == required)
            return index;
    }
    return std::numeric_limits<std::uint32_t>::max();
}

void DestroyTexture(VulkanState& state, VulkanState::Texture& texture)
{
    if (texture.descriptor != VK_NULL_HANDLE)
        ImGui_ImplVulkan_RemoveTexture(texture.descriptor);
    if (texture.view != VK_NULL_HANDLE)
        vkDestroyImageView(state.device, texture.view, nullptr);
    if (texture.image != VK_NULL_HANDLE)
        vkDestroyImage(state.device, texture.image, nullptr);
    if (texture.memory != VK_NULL_HANDLE)
        vkFreeMemory(state.device, texture.memory, nullptr);
    texture = {};
}

std::uint64_t UploadRgbaTexture(
    VulkanState& state,
    int width,
    int height,
    const stbi_uc* pixels,
    VulkanState::Texture& texture)
{
    const VkDeviceSize imageBytes = static_cast<VkDeviceSize>(width) *
        static_cast<VkDeviceSize>(height) * 4;
    VkBuffer staging = VK_NULL_HANDLE;
    VkDeviceMemory stagingMemory = VK_NULL_HANDLE;
    VkBufferCreateInfo bufferInfo{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO};
    bufferInfo.size = imageBytes;
    bufferInfo.usage = VK_BUFFER_USAGE_TRANSFER_SRC_BIT;
    bufferInfo.sharingMode = VK_SHARING_MODE_EXCLUSIVE;
    if (vkCreateBuffer(state.device, &bufferInfo, nullptr, &staging) != VK_SUCCESS)
        return 0;
    VkMemoryRequirements stagingRequirements{};
    vkGetBufferMemoryRequirements(state.device, staging, &stagingRequirements);
    const auto hostType = FindMemoryType(state, stagingRequirements.memoryTypeBits,
        VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT);
    if (hostType == std::numeric_limits<std::uint32_t>::max())
    {
        vkDestroyBuffer(state.device, staging, nullptr);
        return 0;
    }
    VkMemoryAllocateInfo stagingAllocation{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO};
    stagingAllocation.allocationSize = stagingRequirements.size;
    stagingAllocation.memoryTypeIndex = hostType;
    if (vkAllocateMemory(state.device, &stagingAllocation, nullptr, &stagingMemory) != VK_SUCCESS)
    {
        vkDestroyBuffer(state.device, staging, nullptr);
        return 0;
    }
    vkBindBufferMemory(state.device, staging, stagingMemory, 0);
    void* mapped = nullptr;
    if (vkMapMemory(state.device, stagingMemory, 0, imageBytes, 0, &mapped) != VK_SUCCESS || mapped == nullptr)
    {
        vkFreeMemory(state.device, stagingMemory, nullptr);
        vkDestroyBuffer(state.device, staging, nullptr);
        return 0;
    }
    std::memcpy(mapped, pixels, static_cast<std::size_t>(imageBytes));
    vkUnmapMemory(state.device, stagingMemory);

    VkImageCreateInfo imageInfo{VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO};
    imageInfo.imageType = VK_IMAGE_TYPE_2D;
    imageInfo.format = VK_FORMAT_R8G8B8A8_UNORM;
    imageInfo.extent = {static_cast<std::uint32_t>(width), static_cast<std::uint32_t>(height), 1};
    imageInfo.mipLevels = 1;
    imageInfo.arrayLayers = 1;
    imageInfo.samples = VK_SAMPLE_COUNT_1_BIT;
    imageInfo.tiling = VK_IMAGE_TILING_OPTIMAL;
    imageInfo.usage = VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT;
    imageInfo.sharingMode = VK_SHARING_MODE_EXCLUSIVE;

    const auto cleanup = [&] {
        DestroyTexture(state, texture);
    };

    if (vkCreateImage(state.device, &imageInfo, nullptr, &texture.image) != VK_SUCCESS)
    {
        cleanup();
        vkFreeMemory(state.device, stagingMemory, nullptr);
        vkDestroyBuffer(state.device, staging, nullptr);
        return 0;
    }
    VkMemoryRequirements imageRequirements{};
    vkGetImageMemoryRequirements(state.device, texture.image, &imageRequirements);
    const auto deviceType = FindMemoryType(state, imageRequirements.memoryTypeBits,
        VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT);
    if (deviceType == std::numeric_limits<std::uint32_t>::max())
    {
        cleanup();
        vkFreeMemory(state.device, stagingMemory, nullptr);
        vkDestroyBuffer(state.device, staging, nullptr);
        return 0;
    }
    VkMemoryAllocateInfo imageAllocation{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO};
    imageAllocation.allocationSize = imageRequirements.size;
    imageAllocation.memoryTypeIndex = deviceType;
    if (vkAllocateMemory(state.device, &imageAllocation, nullptr, &texture.memory) != VK_SUCCESS)
    {
        cleanup();
        vkFreeMemory(state.device, stagingMemory, nullptr);
        vkDestroyBuffer(state.device, staging, nullptr);
        return 0;
    }
    vkBindImageMemory(state.device, texture.image, texture.memory, 0);

    VkImageViewCreateInfo viewInfo{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO};
    viewInfo.image = texture.image;
    viewInfo.viewType = VK_IMAGE_VIEW_TYPE_2D;
    viewInfo.format = VK_FORMAT_R8G8B8A8_UNORM;
    viewInfo.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
    if (vkCreateImageView(state.device, &viewInfo, nullptr, &texture.view) != VK_SUCCESS)
    {
        cleanup();
        vkFreeMemory(state.device, stagingMemory, nullptr);
        vkDestroyBuffer(state.device, staging, nullptr);
        return 0;
    }

    VkCommandPool pool = VK_NULL_HANDLE;
    VkCommandPoolCreateInfo poolInfo{VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO};
    poolInfo.flags = VK_COMMAND_POOL_CREATE_TRANSIENT_BIT;
    poolInfo.queueFamilyIndex = state.queueFamily;
    if (vkCreateCommandPool(state.device, &poolInfo, nullptr, &pool) != VK_SUCCESS)
    {
        cleanup();
        vkFreeMemory(state.device, stagingMemory, nullptr);
        vkDestroyBuffer(state.device, staging, nullptr);
        return 0;
    }
    VkCommandBuffer command = VK_NULL_HANDLE;
    VkCommandBufferAllocateInfo commandInfo{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO};
    commandInfo.commandPool = pool;
    commandInfo.level = VK_COMMAND_BUFFER_LEVEL_PRIMARY;
    commandInfo.commandBufferCount = 1;
    bool uploaded = vkAllocateCommandBuffers(state.device, &commandInfo, &command) == VK_SUCCESS;
    if (uploaded)
    {
        VkCommandBufferBeginInfo begin{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
        begin.flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
        uploaded = vkBeginCommandBuffer(command, &begin) == VK_SUCCESS;
        if (uploaded)
        {
            VkImageMemoryBarrier toTransfer{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER};
            toTransfer.dstAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT;
            toTransfer.oldLayout = VK_IMAGE_LAYOUT_UNDEFINED;
            toTransfer.newLayout = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;
            toTransfer.srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
            toTransfer.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
            toTransfer.image = texture.image;
            toTransfer.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
            vkCmdPipelineBarrier(command, VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT, VK_PIPELINE_STAGE_TRANSFER_BIT,
                0, 0, nullptr, 0, nullptr, 1, &toTransfer);

            VkBufferImageCopy copy{};
            copy.imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1};
            copy.imageExtent = {static_cast<std::uint32_t>(width), static_cast<std::uint32_t>(height), 1};
            vkCmdCopyBufferToImage(command, staging, texture.image, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1, &copy);

            VkImageMemoryBarrier toShader{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER};
            toShader.srcAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT;
            toShader.dstAccessMask = VK_ACCESS_SHADER_READ_BIT;
            toShader.oldLayout = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;
            toShader.newLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL;
            toShader.srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
            toShader.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
            toShader.image = texture.image;
            toShader.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
            vkCmdPipelineBarrier(command, VK_PIPELINE_STAGE_TRANSFER_BIT, VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
                0, 0, nullptr, 0, nullptr, 1, &toShader);
            uploaded = vkEndCommandBuffer(command) == VK_SUCCESS;
        }
    }
    if (uploaded)
    {
        VkSubmitInfo submit{VK_STRUCTURE_TYPE_SUBMIT_INFO};
        submit.commandBufferCount = 1;
        submit.pCommandBuffers = &command;
        uploaded = vkQueueSubmit(state.queue, 1, &submit, VK_NULL_HANDLE) == VK_SUCCESS &&
                   vkQueueWaitIdle(state.queue) == VK_SUCCESS;
    }
    vkDestroyCommandPool(state.device, pool, nullptr);
    vkFreeMemory(state.device, stagingMemory, nullptr);
    vkDestroyBuffer(state.device, staging, nullptr);
    if (!uploaded)
    {
        cleanup();
        return 0;
    }
    texture.descriptor = ImGui_ImplVulkan_AddTexture(texture.view, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
    if (texture.descriptor == VK_NULL_HANDLE)
    {
        cleanup();
        return 0;
    }
    return static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(texture.descriptor));
}

std::uint64_t UploadAppIcon(
    VulkanState& state,
    GLFWwindow* nativeWindow,
    const std::filesystem::path& path)
{
    int width = 0;
    int height = 0;
    int channels = 0;
    stbi_uc* pixels = stbi_load(path.c_str(), &width, &height, &channels, STBI_rgb_alpha);
    if (pixels == nullptr || width <= 0 || height <= 0)
    {
        std::cerr << "Could not load Stride app icon: " << path << '\n';
        stbi_image_free(pixels);
        return 0;
    }

    if (nativeWindow != nullptr)
    {
        GLFWimage windowIcon{width, height, pixels};
        glfwSetWindowIcon(nativeWindow, 1, &windowIcon);
    }
    const std::uint64_t textureId = UploadRgbaTexture(state, width, height, pixels, state.icon);
    stbi_image_free(pixels);
    return textureId;
}

void DestroyGifTexture(VulkanState& state, VulkanState::GifTexture& gifTexture)
{
    for (auto& frame : gifTexture.frames)
        DestroyTexture(state, frame);
    gifTexture.frames.clear();
}

std::uint64_t CreateGifTexture(VulkanState& state, const std::filesystem::path& path)
{
    VulkanState::GifTexture gifTexture;
    std::string error;
    if (!gifTexture.animation.Load(path, error))
    {
        std::cerr << "Could not load GIF " << path << ": " << error << '\n';
        return 0;
    }

    std::size_t frameIndex = 0;
    for (const auto& decodedFrame : gifTexture.animation.Frames())
    {
        VulkanState::Texture texture{};
        const auto* pixels = reinterpret_cast<const stbi_uc*>(decodedFrame.pixels.data());
        if (UploadRgbaTexture(state, decodedFrame.width, decodedFrame.height, pixels, texture) == 0)
        {
            DestroyGifTexture(state, gifTexture);
            std::cerr << "Could not upload GIF frame " << frameIndex << " to Vulkan.\n";
            return 0;
        }
        gifTexture.frames.push_back(std::move(texture));
        ++frameIndex;
    }

    gifTexture.startedAt = std::chrono::steady_clock::now();
    state.gifTextures.push_back(std::move(gifTexture));
    return static_cast<std::uint64_t>(state.gifTextures.size());
}

std::uint64_t GetGifFrameTexture(const VulkanState& state, std::uint64_t gifId)
{
    if (gifId == 0 || gifId > state.gifTextures.size())
        return 0;

    const auto& gifTexture = state.gifTextures[static_cast<std::size_t>(gifId - 1)];
    const auto elapsed = std::chrono::duration_cast<std::chrono::milliseconds>(
        std::chrono::steady_clock::now() - gifTexture.startedAt);
    const auto frameIndex = gifTexture.animation.FrameAt(elapsed);
    const auto descriptor = gifTexture.frames[frameIndex].descriptor;
    return static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(descriptor));
}

bool RestartGifTexture(VulkanState& state, std::uint64_t gifId)
{
    if (gifId == 0 || gifId > state.gifTextures.size())
        return false;

    state.gifTextures[static_cast<std::size_t>(gifId - 1)].startedAt =
        std::chrono::steady_clock::now();
    return true;
}

void RecreateSwapchain(GLFWwindow* nativeWindow, VulkanState& state)
{
    int width = 0;
    int height = 0;
    glfwGetFramebufferSize(nativeWindow, &width, &height);
    if (width <= 0 || height <= 0)
        return;
    vkDeviceWaitIdle(state.device);
    ImGui_ImplVulkanH_CreateOrResizeWindow(
        state.instance,
        state.physicalDevice,
        state.device,
        &state.window,
        state.queueFamily,
        nullptr,
        width,
        height,
        2,
        VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT);
    ImGui_ImplVulkan_SetMinImageCount(2);
}

void RenderVulkanFrame(GLFWwindow* nativeWindow, VulkanState& state)
{
    auto& window = state.window;
    const auto semaphoreIndex = window.SemaphoreIndex;
    auto& semaphore = window.FrameSemaphores[semaphoreIndex];
    VkResult result = vkAcquireNextImageKHR(
        state.device,
        window.Swapchain,
        UINT64_MAX,
        semaphore.ImageAcquiredSemaphore,
        VK_NULL_HANDLE,
        &window.FrameIndex);
    window.SemaphoreIndex = (window.SemaphoreIndex + 1) % window.SemaphoreCount;
    if (result == VK_ERROR_OUT_OF_DATE_KHR)
    {
        RecreateSwapchain(nativeWindow, state);
        return;
    }
    if (result != VK_SUCCESS && result != VK_SUBOPTIMAL_KHR)
    {
        CheckVk(result);
        return;
    }

    auto& frame = window.Frames[window.FrameIndex];
    vkWaitForFences(state.device, 1, &frame.Fence, VK_TRUE, UINT64_MAX);
    vkResetFences(state.device, 1, &frame.Fence);
    vkResetCommandPool(state.device, frame.CommandPool, 0);
    VkCommandBufferBeginInfo beginInfo{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
    beginInfo.flags |= VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
    vkBeginCommandBuffer(frame.CommandBuffer, &beginInfo);

    VkRenderPassBeginInfo renderInfo{VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO};
    renderInfo.renderPass = window.RenderPass;
    renderInfo.framebuffer = frame.Framebuffer;
    renderInfo.renderArea.extent.width = static_cast<std::uint32_t>(window.Width);
    renderInfo.renderArea.extent.height = static_cast<std::uint32_t>(window.Height);
    renderInfo.clearValueCount = 1;
    renderInfo.pClearValues = &window.ClearValue;
    vkCmdBeginRenderPass(frame.CommandBuffer, &renderInfo, VK_SUBPASS_CONTENTS_INLINE);
    ImGui_ImplVulkan_RenderDrawData(ImGui::GetDrawData(), frame.CommandBuffer);
    vkCmdEndRenderPass(frame.CommandBuffer);
    vkEndCommandBuffer(frame.CommandBuffer);

    const VkPipelineStageFlags waitStage = VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT;
    VkSubmitInfo submit{VK_STRUCTURE_TYPE_SUBMIT_INFO};
    submit.waitSemaphoreCount = 1;
    submit.pWaitSemaphores = &semaphore.ImageAcquiredSemaphore;
    submit.pWaitDstStageMask = &waitStage;
    submit.commandBufferCount = 1;
    submit.pCommandBuffers = &frame.CommandBuffer;
    submit.signalSemaphoreCount = 1;
    submit.pSignalSemaphores = &semaphore.RenderCompleteSemaphore;
    CheckVk(vkQueueSubmit(state.queue, 1, &submit, frame.Fence));

    VkPresentInfoKHR present{VK_STRUCTURE_TYPE_PRESENT_INFO_KHR};
    present.waitSemaphoreCount = 1;
    present.pWaitSemaphores = &semaphore.RenderCompleteSemaphore;
    present.swapchainCount = 1;
    present.pSwapchains = &window.Swapchain;
    present.pImageIndices = &window.FrameIndex;
    result = vkQueuePresentKHR(state.queue, &present);
    if (result == VK_ERROR_OUT_OF_DATE_KHR || result == VK_SUBOPTIMAL_KHR)
        RecreateSwapchain(nativeWindow, state);
    else
        CheckVk(result);
}

}

struct VulkanRenderer::State
{
    VulkanState vulkan;
    bool initialized = false;
};

VulkanRenderer::VulkanRenderer()
    : state_(std::make_unique<State>())
{
}

VulkanRenderer::~VulkanRenderer()
{
    Shutdown();
}

bool VulkanRenderer::Initialize(GLFWwindow* window)
{
    if (!InitializeVulkan(window, state_->vulkan))
    {
        std::cerr << "Could not initialize Vulkan for the Stride window.\n";
        Shutdown();
        return false;
    }
    if (!InitializeImGuiRenderer(state_->vulkan))
    {
        std::cerr << "Could not initialize the ImGui Vulkan renderer.\n";
        ImGui_ImplVulkan_Shutdown();
        Shutdown();
        return false;
    }
    state_->initialized = true;
    return true;
}

std::uint64_t VulkanRenderer::LoadAppIcon(
    GLFWwindow* window,
    const std::filesystem::path& path)
{
    if (!state_->initialized)
        return 0;
    return UploadAppIcon(state_->vulkan, window, path);
}

std::uint64_t VulkanRenderer::LoadGif(const std::filesystem::path& path)
{
    if (!state_->initialized)
        return 0;
    return CreateGifTexture(state_->vulkan, path);
}

std::uint64_t VulkanRenderer::GetGifTexture(std::uint64_t gifId) const
{
    return GetGifFrameTexture(state_->vulkan, gifId);
}

bool VulkanRenderer::RestartGif(std::uint64_t gifId)
{
    return state_->initialized && RestartGifTexture(state_->vulkan, gifId);
}

void VulkanRenderer::Resize(GLFWwindow* window)
{
    if (state_->vulkan.device != VK_NULL_HANDLE)
        RecreateSwapchain(window, state_->vulkan);
}

void VulkanRenderer::Render(GLFWwindow* window)
{
    if (state_->initialized)
        RenderVulkanFrame(window, state_->vulkan);
}

void VulkanRenderer::Shutdown()
{
    if (!state_)
        return;
    auto& vulkan = state_->vulkan;
    if (vulkan.device != VK_NULL_HANDLE)
        vkDeviceWaitIdle(vulkan.device);
    if (state_->initialized)
    {
        for (auto& gifTexture : vulkan.gifTextures)
            DestroyGifTexture(vulkan, gifTexture);
        vulkan.gifTextures.clear();
        DestroyTexture(vulkan, vulkan.icon);
    }
    if (state_->initialized)
        ImGui_ImplVulkan_Shutdown();
    if (vulkan.device != VK_NULL_HANDLE)
        ImGui_ImplVulkanH_DestroyWindow(vulkan.instance, vulkan.device, &vulkan.window, nullptr);
    if (vulkan.device != VK_NULL_HANDLE)
        vkDestroyDevice(vulkan.device, nullptr);
    if (vulkan.surface != VK_NULL_HANDLE)
        vkDestroySurfaceKHR(vulkan.instance, vulkan.surface, nullptr);
    if (vulkan.instance != VK_NULL_HANDLE)
        vkDestroyInstance(vulkan.instance, nullptr);
    state_->initialized = false;
    state_->vulkan = {};
}

}
