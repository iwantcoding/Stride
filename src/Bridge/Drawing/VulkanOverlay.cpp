#include <Stride/Bridge/Drawing/VulkanOverlay.hpp>

#include <Stride/Bridge/Drawing/DrawingStore.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#define VK_NO_PROTOTYPES
#include <vulkan/vulkan.h>

#include <imgui.h>
#include <imgui_impl_vulkan.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <mutex>
#include <unordered_map>
#include <vector>

namespace Stride::Bridge::Drawing {

namespace {

struct VulkanFunctions
{
    PFN_vkGetInstanceProcAddr getInstanceProcAddr = nullptr;
    PFN_vkGetDeviceProcAddr getDeviceProcAddr = nullptr;

    PFN_vkGetPhysicalDeviceMemoryProperties getPhysicalDeviceMemoryProperties = nullptr;

    PFN_vkDeviceWaitIdle deviceWaitIdle = nullptr;
    PFN_vkCreateRenderPass createRenderPass = nullptr;
    PFN_vkDestroyRenderPass destroyRenderPass = nullptr;
    PFN_vkCreateImageView createImageView = nullptr;
    PFN_vkDestroyImageView destroyImageView = nullptr;
    PFN_vkCreateFramebuffer createFramebuffer = nullptr;
    PFN_vkDestroyFramebuffer destroyFramebuffer = nullptr;
    PFN_vkCreateCommandPool createCommandPool = nullptr;
    PFN_vkDestroyCommandPool destroyCommandPool = nullptr;
    PFN_vkAllocateCommandBuffers allocateCommandBuffers = nullptr;
    PFN_vkResetCommandBuffer resetCommandBuffer = nullptr;
    PFN_vkBeginCommandBuffer beginCommandBuffer = nullptr;
    PFN_vkEndCommandBuffer endCommandBuffer = nullptr;
    PFN_vkCmdBeginRenderPass cmdBeginRenderPass = nullptr;
    PFN_vkCmdEndRenderPass cmdEndRenderPass = nullptr;
    PFN_vkCmdPipelineBarrier cmdPipelineBarrier = nullptr;
    PFN_vkCmdCopyBufferToImage cmdCopyBufferToImage = nullptr;
    PFN_vkCreateFence createFence = nullptr;
    PFN_vkDestroyFence destroyFence = nullptr;
    PFN_vkWaitForFences waitForFences = nullptr;
    PFN_vkResetFences resetFences = nullptr;
    PFN_vkCreateSemaphore createSemaphore = nullptr;
    PFN_vkDestroySemaphore destroySemaphore = nullptr;
    PFN_vkQueueSubmit queueSubmit = nullptr;
    PFN_vkQueueWaitIdle queueWaitIdle = nullptr;
    PFN_vkCreateImage createImage = nullptr;
    PFN_vkDestroyImage destroyImage = nullptr;
    PFN_vkGetImageMemoryRequirements getImageMemoryRequirements = nullptr;
    PFN_vkAllocateMemory allocateMemory = nullptr;
    PFN_vkFreeMemory freeMemory = nullptr;
    PFN_vkBindImageMemory bindImageMemory = nullptr;
    PFN_vkCreateBuffer createBuffer = nullptr;
    PFN_vkDestroyBuffer destroyBuffer = nullptr;
    PFN_vkGetBufferMemoryRequirements getBufferMemoryRequirements = nullptr;
    PFN_vkBindBufferMemory bindBufferMemory = nullptr;
    PFN_vkMapMemory mapMemory = nullptr;
    PFN_vkUnmapMemory unmapMemory = nullptr;

    bool Load(
        VkInstance instance,
        VkDevice device,
        void* rawGetInstanceProcAddr,
        void* rawGetDeviceProcAddr)
    {
        getInstanceProcAddr = reinterpret_cast<PFN_vkGetInstanceProcAddr>(rawGetInstanceProcAddr);
        getDeviceProcAddr = reinterpret_cast<PFN_vkGetDeviceProcAddr>(rawGetDeviceProcAddr);
        if (getInstanceProcAddr == nullptr || getDeviceProcAddr == nullptr)
        {
            return false;
        }

        auto loadInst = [&](auto& fn, const char* name) {
            fn = reinterpret_cast<std::decay_t<decltype(fn)>>(getInstanceProcAddr(instance, name));
            return fn != nullptr;
        };
        auto loadDev = [&](auto& fn, const char* name) {
            fn = reinterpret_cast<std::decay_t<decltype(fn)>>(getDeviceProcAddr(device, name));
            return fn != nullptr;
        };

        return loadInst(getPhysicalDeviceMemoryProperties, "vkGetPhysicalDeviceMemoryProperties") &&
            loadDev(deviceWaitIdle, "vkDeviceWaitIdle") &&
            loadDev(createRenderPass, "vkCreateRenderPass") &&
            loadDev(destroyRenderPass, "vkDestroyRenderPass") &&
            loadDev(createImageView, "vkCreateImageView") &&
            loadDev(destroyImageView, "vkDestroyImageView") &&
            loadDev(createFramebuffer, "vkCreateFramebuffer") &&
            loadDev(destroyFramebuffer, "vkDestroyFramebuffer") &&
            loadDev(createCommandPool, "vkCreateCommandPool") &&
            loadDev(destroyCommandPool, "vkDestroyCommandPool") &&
            loadDev(allocateCommandBuffers, "vkAllocateCommandBuffers") &&
            loadDev(resetCommandBuffer, "vkResetCommandBuffer") &&
            loadDev(beginCommandBuffer, "vkBeginCommandBuffer") &&
            loadDev(endCommandBuffer, "vkEndCommandBuffer") &&
            loadDev(cmdBeginRenderPass, "vkCmdBeginRenderPass") &&
            loadDev(cmdEndRenderPass, "vkCmdEndRenderPass") &&
            loadDev(cmdPipelineBarrier, "vkCmdPipelineBarrier") &&
            loadDev(cmdCopyBufferToImage, "vkCmdCopyBufferToImage") &&
            loadDev(createFence, "vkCreateFence") &&
            loadDev(destroyFence, "vkDestroyFence") &&
            loadDev(waitForFences, "vkWaitForFences") &&
            loadDev(resetFences, "vkResetFences") &&
            loadDev(createSemaphore, "vkCreateSemaphore") &&
            loadDev(destroySemaphore, "vkDestroySemaphore") &&
            loadDev(queueSubmit, "vkQueueSubmit") &&
            loadDev(queueWaitIdle, "vkQueueWaitIdle") &&
            loadDev(createImage, "vkCreateImage") &&
            loadDev(destroyImage, "vkDestroyImage") &&
            loadDev(getImageMemoryRequirements, "vkGetImageMemoryRequirements") &&
            loadDev(allocateMemory, "vkAllocateMemory") &&
            loadDev(freeMemory, "vkFreeMemory") &&
            loadDev(bindImageMemory, "vkBindImageMemory") &&
            loadDev(createBuffer, "vkCreateBuffer") &&
            loadDev(destroyBuffer, "vkDestroyBuffer") &&
            loadDev(getBufferMemoryRequirements, "vkGetBufferMemoryRequirements") &&
            loadDev(bindBufferMemory, "vkBindBufferMemory") &&
            loadDev(mapMemory, "vkMapMemory") &&
            loadDev(unmapMemory, "vkUnmapMemory");
    }
};

struct FrameResources
{
    VkImageView imageView = VK_NULL_HANDLE;
    VkFramebuffer framebuffer = VK_NULL_HANDLE;
    VkCommandBuffer commandBuffer = VK_NULL_HANDLE;
    VkFence inFlightFence = VK_NULL_HANDLE;
    VkSemaphore renderFinishedSemaphore = VK_NULL_HANDLE;
};

struct CachedTexture
{
    std::uint64_t revision = 0;
    int width = 0;
    int height = 0;
    VkImage image = VK_NULL_HANDLE;
    VkDeviceMemory memory = VK_NULL_HANDLE;
    VkImageView imageView = VK_NULL_HANDLE;
    VkDescriptorSet descriptorSet = VK_NULL_HANDLE;
};

struct OverlayState
{
    std::mutex mutex;
    bool initialized = false;
    bool imguiInitialized = false;

    VkInstance instance = VK_NULL_HANDLE;
    VkPhysicalDevice physicalDevice = VK_NULL_HANDLE;
    VkDevice device = VK_NULL_HANDLE;
    std::uint32_t queueFamilyIndex = 0;
    VkQueue queue = VK_NULL_HANDLE;
    VkSwapchainKHR swapchain = VK_NULL_HANDLE;
    VkFormat format = VK_FORMAT_B8G8R8A8_UNORM;
    std::uint32_t width = 0;
    std::uint32_t height = 0;

    VulkanFunctions vk;
    VkRenderPass renderPass = VK_NULL_HANDLE;
    VkCommandPool commandPool = VK_NULL_HANDLE;
    VkCommandPool uploadCommandPool = VK_NULL_HANDLE;
    std::vector<FrameResources> frames;

    ImGuiContext* imguiContext = nullptr;
    std::uint64_t lastClearEpoch = 0;
    std::unordered_map<std::uint64_t, CachedTexture> textures;
};

OverlayState& GetState()
{
    static OverlayState state;
    return state;
}

PFN_vkVoidFunction ImGuiVkLoader(const char* name, void* userData)
{
    auto* state = static_cast<OverlayState*>(userData);
    if (state == nullptr || name == nullptr)
    {
        return nullptr;
    }

    if (state->device != VK_NULL_HANDLE && state->vk.getDeviceProcAddr != nullptr)
    {
        if (auto fn = state->vk.getDeviceProcAddr(state->device, name))
        {
            return fn;
        }
    }
    if (state->vk.getInstanceProcAddr != nullptr)
    {
        return state->vk.getInstanceProcAddr(state->instance, name);
    }
    return nullptr;
}

std::uint32_t FindMemoryType(
    const OverlayState& state,
    std::uint32_t typeFilter,
    VkMemoryPropertyFlags properties)
{
    VkPhysicalDeviceMemoryProperties memProps{};
    state.vk.getPhysicalDeviceMemoryProperties(state.physicalDevice, &memProps);
    for (std::uint32_t i = 0; i < memProps.memoryTypeCount; ++i)
    {
        if ((typeFilter & (1u << i)) != 0 &&
            (memProps.memoryTypes[i].propertyFlags & properties) == properties)
        {
            return i;
        }
    }
    return UINT32_MAX;
}

void DestroyTexture(OverlayState& state, CachedTexture& tex)
{
    if (tex.descriptorSet != VK_NULL_HANDLE && state.imguiInitialized)
    {
        ImGui_ImplVulkan_RemoveTexture(tex.descriptorSet);
        tex.descriptorSet = VK_NULL_HANDLE;
    }
    if (tex.imageView != VK_NULL_HANDLE && state.vk.destroyImageView != nullptr)
    {
        state.vk.destroyImageView(state.device, tex.imageView, nullptr);
        tex.imageView = VK_NULL_HANDLE;
    }
    if (tex.image != VK_NULL_HANDLE && state.vk.destroyImage != nullptr)
    {
        state.vk.destroyImage(state.device, tex.image, nullptr);
        tex.image = VK_NULL_HANDLE;
    }
    if (tex.memory != VK_NULL_HANDLE && state.vk.freeMemory != nullptr)
    {
        state.vk.freeMemory(state.device, tex.memory, nullptr);
        tex.memory = VK_NULL_HANDLE;
    }
}

void DestroyAllTextures(OverlayState& state)
{
    for (auto& [id, tex] : state.textures)
    {
        DestroyTexture(state, tex);
    }
    state.textures.clear();
}

bool UploadTexture(
    OverlayState& state,
    const DecodedImageData& data,
    CachedTexture& outTex)
{
    if (data.width <= 0 || data.height <= 0 || data.rgbaPixels.empty())
    {
        return false;
    }

    const VkDeviceSize imageSize =
        static_cast<VkDeviceSize>(data.width) * static_cast<VkDeviceSize>(data.height) * 4;

    VkBuffer stagingBuffer = VK_NULL_HANDLE;
    VkDeviceMemory stagingMemory = VK_NULL_HANDLE;

    VkBufferCreateInfo bufferInfo{};
    bufferInfo.sType = VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO;
    bufferInfo.size = imageSize;
    bufferInfo.usage = VK_BUFFER_USAGE_TRANSFER_SRC_BIT;
    bufferInfo.sharingMode = VK_SHARING_MODE_EXCLUSIVE;
    if (state.vk.createBuffer(state.device, &bufferInfo, nullptr, &stagingBuffer) != VK_SUCCESS)
    {
        return false;
    }

    VkMemoryRequirements bufReqs{};
    state.vk.getBufferMemoryRequirements(state.device, stagingBuffer, &bufReqs);
    const std::uint32_t bufMemType = FindMemoryType(
        state,
        bufReqs.memoryTypeBits,
        VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT);
    if (bufMemType == UINT32_MAX)
    {
        state.vk.destroyBuffer(state.device, stagingBuffer, nullptr);
        return false;
    }

    VkMemoryAllocateInfo bufAlloc{};
    bufAlloc.sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO;
    bufAlloc.allocationSize = bufReqs.size;
    bufAlloc.memoryTypeIndex = bufMemType;
    if (state.vk.allocateMemory(state.device, &bufAlloc, nullptr, &stagingMemory) != VK_SUCCESS)
    {
        state.vk.destroyBuffer(state.device, stagingBuffer, nullptr);
        return false;
    }

    state.vk.bindBufferMemory(state.device, stagingBuffer, stagingMemory, 0);

    void* mapped = nullptr;
    if (state.vk.mapMemory(state.device, stagingMemory, 0, imageSize, 0, &mapped) != VK_SUCCESS ||
        mapped == nullptr)
    {
        state.vk.freeMemory(state.device, stagingMemory, nullptr);
        state.vk.destroyBuffer(state.device, stagingBuffer, nullptr);
        return false;
    }
    std::memcpy(mapped, data.rgbaPixels.data(), static_cast<std::size_t>(imageSize));
    state.vk.unmapMemory(state.device, stagingMemory);

    CachedTexture tex;
    tex.revision = data.revision;
    tex.width = data.width;
    tex.height = data.height;

    VkImageCreateInfo imageInfo{};
    imageInfo.sType = VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO;
    imageInfo.imageType = VK_IMAGE_TYPE_2D;
    imageInfo.format = VK_FORMAT_R8G8B8A8_UNORM;
    imageInfo.extent = {
        static_cast<std::uint32_t>(data.width),
        static_cast<std::uint32_t>(data.height),
        1};
    imageInfo.mipLevels = 1;
    imageInfo.arrayLayers = 1;
    imageInfo.samples = VK_SAMPLE_COUNT_1_BIT;
    imageInfo.tiling = VK_IMAGE_TILING_OPTIMAL;
    imageInfo.usage = VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT;
    imageInfo.sharingMode = VK_SHARING_MODE_EXCLUSIVE;
    imageInfo.initialLayout = VK_IMAGE_LAYOUT_UNDEFINED;

    if (state.vk.createImage(state.device, &imageInfo, nullptr, &tex.image) != VK_SUCCESS)
    {
        state.vk.freeMemory(state.device, stagingMemory, nullptr);
        state.vk.destroyBuffer(state.device, stagingBuffer, nullptr);
        return false;
    }

    VkMemoryRequirements imgReqs{};
    state.vk.getImageMemoryRequirements(state.device, tex.image, &imgReqs);
    const std::uint32_t imgMemType = FindMemoryType(
        state,
        imgReqs.memoryTypeBits,
        VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT);
    if (imgMemType == UINT32_MAX)
    {
        DestroyTexture(state, tex);
        state.vk.freeMemory(state.device, stagingMemory, nullptr);
        state.vk.destroyBuffer(state.device, stagingBuffer, nullptr);
        return false;
    }

    VkMemoryAllocateInfo imgAlloc{};
    imgAlloc.sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO;
    imgAlloc.allocationSize = imgReqs.size;
    imgAlloc.memoryTypeIndex = imgMemType;
    if (state.vk.allocateMemory(state.device, &imgAlloc, nullptr, &tex.memory) != VK_SUCCESS)
    {
        DestroyTexture(state, tex);
        state.vk.freeMemory(state.device, stagingMemory, nullptr);
        state.vk.destroyBuffer(state.device, stagingBuffer, nullptr);
        return false;
    }

    state.vk.bindImageMemory(state.device, tex.image, tex.memory, 0);

    VkImageViewCreateInfo viewInfo{};
    viewInfo.sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO;
    viewInfo.image = tex.image;
    viewInfo.viewType = VK_IMAGE_VIEW_TYPE_2D;
    viewInfo.format = VK_FORMAT_R8G8B8A8_UNORM;
    viewInfo.subresourceRange.aspectMask = VK_IMAGE_ASPECT_COLOR_BIT;
    viewInfo.subresourceRange.baseMipLevel = 0;
    viewInfo.subresourceRange.levelCount = 1;
    viewInfo.subresourceRange.baseArrayLayer = 0;
    viewInfo.subresourceRange.layerCount = 1;

    if (state.vk.createImageView(state.device, &viewInfo, nullptr, &tex.imageView) != VK_SUCCESS)
    {
        DestroyTexture(state, tex);
        state.vk.freeMemory(state.device, stagingMemory, nullptr);
        state.vk.destroyBuffer(state.device, stagingBuffer, nullptr);
        return false;
    }

    VkCommandBuffer cmd = VK_NULL_HANDLE;
    VkCommandBufferAllocateInfo cmdAlloc{};
    cmdAlloc.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO;
    cmdAlloc.commandPool = state.uploadCommandPool;
    cmdAlloc.level = VK_COMMAND_BUFFER_LEVEL_PRIMARY;
    cmdAlloc.commandBufferCount = 1;
    if (state.vk.allocateCommandBuffers(state.device, &cmdAlloc, &cmd) != VK_SUCCESS)
    {
        DestroyTexture(state, tex);
        state.vk.freeMemory(state.device, stagingMemory, nullptr);
        state.vk.destroyBuffer(state.device, stagingBuffer, nullptr);
        return false;
    }

    VkCommandBufferBeginInfo beginInfo{};
    beginInfo.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO;
    beginInfo.flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
    state.vk.beginCommandBuffer(cmd, &beginInfo);

    VkImageMemoryBarrier toTransfer{};
    toTransfer.sType = VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER;
    toTransfer.dstAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT;
    toTransfer.oldLayout = VK_IMAGE_LAYOUT_UNDEFINED;
    toTransfer.newLayout = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;
    toTransfer.srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
    toTransfer.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
    toTransfer.image = tex.image;
    toTransfer.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
    state.vk.cmdPipelineBarrier(
        cmd,
        VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT,
        VK_PIPELINE_STAGE_TRANSFER_BIT,
        0,
        0,
        nullptr,
        0,
        nullptr,
        1,
        &toTransfer);

    VkBufferImageCopy region{};
    region.imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1};
    region.imageExtent = {
        static_cast<std::uint32_t>(data.width),
        static_cast<std::uint32_t>(data.height),
        1};
    state.vk.cmdCopyBufferToImage(
        cmd,
        stagingBuffer,
        tex.image,
        VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
        1,
        &region);

    VkImageMemoryBarrier toShader{};
    toShader.sType = VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER;
    toShader.srcAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT;
    toShader.dstAccessMask = VK_ACCESS_SHADER_READ_BIT;
    toShader.oldLayout = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;
    toShader.newLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL;
    toShader.srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
    toShader.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
    toShader.image = tex.image;
    toShader.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
    state.vk.cmdPipelineBarrier(
        cmd,
        VK_PIPELINE_STAGE_TRANSFER_BIT,
        VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT,
        0,
        0,
        nullptr,
        0,
        nullptr,
        1,
        &toShader);

    state.vk.endCommandBuffer(cmd);

    VkSubmitInfo submit{};
    submit.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO;
    submit.commandBufferCount = 1;
    submit.pCommandBuffers = &cmd;
    state.vk.queueSubmit(state.queue, 1, &submit, VK_NULL_HANDLE);
    state.vk.queueWaitIdle(state.queue);

    state.vk.freeMemory(state.device, stagingMemory, nullptr);
    state.vk.destroyBuffer(state.device, stagingBuffer, nullptr);

    tex.descriptorSet = ImGui_ImplVulkan_AddTexture(
        tex.imageView,
        VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
    if (tex.descriptorSet == VK_NULL_HANDLE)
    {
        DestroyTexture(state, tex);
        return false;
    }

    outTex = tex;
    return true;
}

void DestroySwapchainResources(OverlayState& state)
{
    if (state.device != VK_NULL_HANDLE && state.vk.deviceWaitIdle != nullptr)
    {
        state.vk.deviceWaitIdle(state.device);
    }

    DestroyAllTextures(state);

    if (state.imguiInitialized)
    {
        if (state.imguiContext != nullptr)
        {
            ImGui::SetCurrentContext(state.imguiContext);
        }
        ImGui_ImplVulkan_Shutdown();
        state.imguiInitialized = false;
    }

    if (state.imguiContext != nullptr)
    {
        ImGui::DestroyContext(state.imguiContext);
        state.imguiContext = nullptr;
    }

    if (state.device != VK_NULL_HANDLE)
    {
        for (auto& frame : state.frames)
        {
            if (frame.renderFinishedSemaphore != VK_NULL_HANDLE && state.vk.destroySemaphore != nullptr)
            {
                state.vk.destroySemaphore(state.device, frame.renderFinishedSemaphore, nullptr);
            }
            if (frame.inFlightFence != VK_NULL_HANDLE && state.vk.destroyFence != nullptr)
            {
                state.vk.destroyFence(state.device, frame.inFlightFence, nullptr);
            }
            if (frame.framebuffer != VK_NULL_HANDLE && state.vk.destroyFramebuffer != nullptr)
            {
                state.vk.destroyFramebuffer(state.device, frame.framebuffer, nullptr);
            }
            if (frame.imageView != VK_NULL_HANDLE && state.vk.destroyImageView != nullptr)
            {
                state.vk.destroyImageView(state.device, frame.imageView, nullptr);
            }
        }
        state.frames.clear();

        if (state.uploadCommandPool != VK_NULL_HANDLE && state.vk.destroyCommandPool != nullptr)
        {
            state.vk.destroyCommandPool(state.device, state.uploadCommandPool, nullptr);
            state.uploadCommandPool = VK_NULL_HANDLE;
        }
        if (state.commandPool != VK_NULL_HANDLE && state.vk.destroyCommandPool != nullptr)
        {
            state.vk.destroyCommandPool(state.device, state.commandPool, nullptr);
            state.commandPool = VK_NULL_HANDLE;
        }
        if (state.renderPass != VK_NULL_HANDLE && state.vk.destroyRenderPass != nullptr)
        {
            state.vk.destroyRenderPass(state.device, state.renderPass, nullptr);
            state.renderPass = VK_NULL_HANDLE;
        }
    }

    state.swapchain = VK_NULL_HANDLE;
    state.device = VK_NULL_HANDLE;
    state.instance = VK_NULL_HANDLE;
    state.physicalDevice = VK_NULL_HANDLE;
    state.queue = VK_NULL_HANDLE;
    state.vk = {};
    state.initialized = false;
}

ImU32 ToImColor(const Color3& color, float alpha)
{
    const float r = std::clamp(color.r, 0.0f, 1.0f);
    const float g = std::clamp(color.g, 0.0f, 1.0f);
    const float b = std::clamp(color.b, 0.0f, 1.0f);
    const float a = std::clamp(alpha, 0.0f, 1.0f);
    return ImGui::ColorConvertFloat4ToU32(ImVec4(r, g, b, a));
}

void RenderItem(
    OverlayState& state,
    ImDrawList* drawList,
    const DrawingRenderSnapshotItem& item)
{
    const ImU32 color = ToImColor(item.color, item.transparency);
    const float thickness = std::max(item.thickness, 0.5f);

    switch (item.type)
    {
        case DrawingType::Line:
        {
            drawList->AddLine(
                ImVec2(item.from.x, item.from.y),
                ImVec2(item.to.x, item.to.y),
                color,
                thickness);
            break;
        }
        case DrawingType::Text:
        {
            if (item.text.empty())
            {
                break;
            }

            ImFont* font = ImGui::GetFont();
            const float fontSize = item.textSize > 0.0f ? item.textSize : 16.0f;
            ImVec2 pos(item.position.x, item.position.y);
            if (item.center && font != nullptr)
            {
                const ImVec2 measured = font->CalcTextSizeA(fontSize, FLT_MAX, 0.0f, item.text.c_str());
                pos.x -= measured.x * 0.5f;
            }

            if (item.outline)
            {
                const ImU32 outlineCol = ToImColor(item.outlineColor, item.transparency);
                drawList->AddText(font, fontSize, ImVec2(pos.x - 1.0f, pos.y), outlineCol, item.text.c_str());
                drawList->AddText(font, fontSize, ImVec2(pos.x + 1.0f, pos.y), outlineCol, item.text.c_str());
                drawList->AddText(font, fontSize, ImVec2(pos.x, pos.y - 1.0f), outlineCol, item.text.c_str());
                drawList->AddText(font, fontSize, ImVec2(pos.x, pos.y + 1.0f), outlineCol, item.text.c_str());
            }

            drawList->AddText(font, fontSize, pos, color, item.text.c_str());
            break;
        }
        case DrawingType::Image:
        {
            if (!item.decodedImage)
            {
                break;
            }

            auto it = state.textures.find(item.id);
            if (it == state.textures.end() || it->second.revision != item.decodedImage->revision)
            {
                if (it != state.textures.end())
                {
                    DestroyTexture(state, it->second);
                    state.textures.erase(it);
                }

                CachedTexture uploaded;
                if (UploadTexture(state, *item.decodedImage, uploaded))
                {
                    it = state.textures.emplace(item.id, uploaded).first;
                }
                else
                {
                    break;
                }
            }

            const float w = item.size.x > 0.0f ? item.size.x : static_cast<float>(it->second.width);
            const float h = item.size.y > 0.0f ? item.size.y : static_cast<float>(it->second.height);
            const ImVec2 pMin(item.position.x, item.position.y);
            const ImVec2 pMax(item.position.x + w, item.position.y + h);
            const ImTextureID texId = reinterpret_cast<ImTextureID>(it->second.descriptorSet);
            if (item.rounding > 0.0f)
            {
                drawList->AddImageRounded(
                    texId,
                    pMin,
                    pMax,
                    ImVec2(0.0f, 0.0f),
                    ImVec2(1.0f, 1.0f),
                    color,
                    item.rounding);
            }
            else
            {
                drawList->AddImage(texId, pMin, pMax, ImVec2(0.0f, 0.0f), ImVec2(1.0f, 1.0f), color);
            }
            break;
        }
        case DrawingType::Circle:
        {
            if (item.radius <= 0.0f)
            {
                break;
            }

            const ImVec2 center(item.position.x, item.position.y);
            const int segments = std::clamp(item.numSides, 3, 256);
            if (item.filled)
            {
                drawList->AddCircleFilled(center, item.radius, color, segments);
            }
            else
            {
                drawList->AddCircle(center, item.radius, color, segments, thickness);
            }
            break;
        }
        case DrawingType::Square:
        {
            const ImVec2 pMin(item.position.x, item.position.y);
            const ImVec2 pMax(item.position.x + item.size.x, item.position.y + item.size.y);
            if (item.filled)
            {
                drawList->AddRectFilled(pMin, pMax, color, item.rounding);
            }
            else
            {
                drawList->AddRect(pMin, pMax, color, item.rounding, 0, thickness);
            }
            break;
        }
        case DrawingType::Quad:
        {
            const ImVec2 pA(item.pointA.x, item.pointA.y);
            const ImVec2 pB(item.pointB.x, item.pointB.y);
            const ImVec2 pC(item.pointC.x, item.pointC.y);
            const ImVec2 pD(item.pointD.x, item.pointD.y);
            if (item.filled)
            {
                drawList->AddQuadFilled(pA, pB, pC, pD, color);
            }
            else
            {
                drawList->AddQuad(pA, pB, pC, pD, color, thickness);
            }
            break;
        }
        case DrawingType::Triangle:
        {
            const ImVec2 pA(item.pointA.x, item.pointA.y);
            const ImVec2 pB(item.pointB.x, item.pointB.y);
            const ImVec2 pC(item.pointC.x, item.pointC.y);
            if (item.filled)
            {
                drawList->AddTriangleFilled(pA, pB, pC, color);
            }
            else
            {
                drawList->AddTriangle(pA, pB, pC, color, thickness);
            }
            break;
        }
    }
}

void OnSwapchainCreated(const Stride::Runtime::CordialVulkanSwapchainInfo* info, void*)
{
    if (info == nullptr ||
        info->structSize < sizeof(Stride::Runtime::CordialVulkanSwapchainInfo) ||
        info->device == 0 ||
        info->swapchain == 0 ||
        info->imageCount == 0 ||
        info->images == nullptr)
    {
        return;
    }

    auto& state = GetState();
    std::lock_guard<std::mutex> lock(state.mutex);

    DestroySwapchainResources(state);

    state.instance = reinterpret_cast<VkInstance>(info->instance);
    state.physicalDevice = reinterpret_cast<VkPhysicalDevice>(info->physicalDevice);
    state.device = reinterpret_cast<VkDevice>(info->device);
    state.queueFamilyIndex = info->queueFamilyIndex;
    state.queue = reinterpret_cast<VkQueue>(info->queue);
    state.swapchain = reinterpret_cast<VkSwapchainKHR>(info->swapchain);
    state.format = static_cast<VkFormat>(info->format);
    state.width = info->width;
    state.height = info->height;

    if (!state.vk.Load(
            state.instance,
            state.device,
            info->getInstanceProcAddr,
            info->getDeviceProcAddr))
    {
        Diagnostics::Error("drawing: failed to resolve Vulkan device/instance functions");
        DestroySwapchainResources(state);
        return;
    }

    VkAttachmentDescription colorAttachment{};
    colorAttachment.format = state.format;
    colorAttachment.samples = VK_SAMPLE_COUNT_1_BIT;
    colorAttachment.loadOp = VK_ATTACHMENT_LOAD_OP_LOAD;
    colorAttachment.storeOp = VK_ATTACHMENT_STORE_OP_STORE;
    colorAttachment.stencilLoadOp = VK_ATTACHMENT_LOAD_OP_DONT_CARE;
    colorAttachment.stencilStoreOp = VK_ATTACHMENT_STORE_OP_DONT_CARE;
    colorAttachment.initialLayout = VK_IMAGE_LAYOUT_PRESENT_SRC_KHR;
    colorAttachment.finalLayout = VK_IMAGE_LAYOUT_PRESENT_SRC_KHR;

    VkAttachmentReference colorRef{};
    colorRef.attachment = 0;
    colorRef.layout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL;

    VkSubpassDescription subpass{};
    subpass.pipelineBindPoint = VK_PIPELINE_BIND_POINT_GRAPHICS;
    subpass.colorAttachmentCount = 1;
    subpass.pColorAttachments = &colorRef;

    VkSubpassDependency dependency{};
    dependency.srcSubpass = VK_SUBPASS_EXTERNAL;
    dependency.dstSubpass = 0;
    dependency.srcStageMask = VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT;
    dependency.dstStageMask = VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT;
    dependency.srcAccessMask = 0;
    dependency.dstAccessMask = VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT;

    VkRenderPassCreateInfo rpInfo{};
    rpInfo.sType = VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO;
    rpInfo.attachmentCount = 1;
    rpInfo.pAttachments = &colorAttachment;
    rpInfo.subpassCount = 1;
    rpInfo.pSubpasses = &subpass;
    rpInfo.dependencyCount = 1;
    rpInfo.pDependencies = &dependency;

    if (state.vk.createRenderPass(state.device, &rpInfo, nullptr, &state.renderPass) != VK_SUCCESS)
    {
        Diagnostics::Error("drawing: vkCreateRenderPass failed");
        DestroySwapchainResources(state);
        return;
    }

    VkCommandPoolCreateInfo poolInfo{};
    poolInfo.sType = VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO;
    poolInfo.flags = VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT;
    poolInfo.queueFamilyIndex = state.queueFamilyIndex;

    if (state.vk.createCommandPool(state.device, &poolInfo, nullptr, &state.commandPool) != VK_SUCCESS ||
        state.vk.createCommandPool(state.device, &poolInfo, nullptr, &state.uploadCommandPool) != VK_SUCCESS)
    {
        Diagnostics::Error("drawing: vkCreateCommandPool failed");
        DestroySwapchainResources(state);
        return;
    }

    state.frames.resize(info->imageCount);
    for (std::uint32_t i = 0; i < info->imageCount; ++i)
    {
        auto& frame = state.frames[i];
        const VkImage image = reinterpret_cast<VkImage>(info->images[i]);

        VkImageViewCreateInfo viewInfo{};
        viewInfo.sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO;
        viewInfo.image = image;
        viewInfo.viewType = VK_IMAGE_VIEW_TYPE_2D;
        viewInfo.format = state.format;
        viewInfo.subresourceRange.aspectMask = VK_IMAGE_ASPECT_COLOR_BIT;
        viewInfo.subresourceRange.baseMipLevel = 0;
        viewInfo.subresourceRange.levelCount = 1;
        viewInfo.subresourceRange.baseArrayLayer = 0;
        viewInfo.subresourceRange.layerCount = 1;

        if (state.vk.createImageView(state.device, &viewInfo, nullptr, &frame.imageView) != VK_SUCCESS)
        {
            DestroySwapchainResources(state);
            return;
        }

        VkFramebufferCreateInfo fbInfo{};
        fbInfo.sType = VK_STRUCTURE_TYPE_FRAMEBUFFER_CREATE_INFO;
        fbInfo.renderPass = state.renderPass;
        fbInfo.attachmentCount = 1;
        fbInfo.pAttachments = &frame.imageView;
        fbInfo.width = state.width;
        fbInfo.height = state.height;
        fbInfo.layers = 1;

        if (state.vk.createFramebuffer(state.device, &fbInfo, nullptr, &frame.framebuffer) != VK_SUCCESS)
        {
            DestroySwapchainResources(state);
            return;
        }

        VkCommandBufferAllocateInfo cmdAlloc{};
        cmdAlloc.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO;
        cmdAlloc.commandPool = state.commandPool;
        cmdAlloc.level = VK_COMMAND_BUFFER_LEVEL_PRIMARY;
        cmdAlloc.commandBufferCount = 1;
        if (state.vk.allocateCommandBuffers(state.device, &cmdAlloc, &frame.commandBuffer) != VK_SUCCESS)
        {
            DestroySwapchainResources(state);
            return;
        }

        VkFenceCreateInfo fenceInfo{};
        fenceInfo.sType = VK_STRUCTURE_TYPE_FENCE_CREATE_INFO;
        fenceInfo.flags = VK_FENCE_CREATE_SIGNALED_BIT;
        if (state.vk.createFence(state.device, &fenceInfo, nullptr, &frame.inFlightFence) != VK_SUCCESS)
        {
            DestroySwapchainResources(state);
            return;
        }

        VkSemaphoreCreateInfo semInfo{};
        semInfo.sType = VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO;
        if (state.vk.createSemaphore(state.device, &semInfo, nullptr, &frame.renderFinishedSemaphore) != VK_SUCCESS)
        {
            DestroySwapchainResources(state);
            return;
        }
    }

    state.imguiContext = ImGui::CreateContext();
    ImGui::SetCurrentContext(state.imguiContext);
    ImGui::GetIO().IniFilename = nullptr;
    ImGui::GetIO().LogFilename = nullptr;

    if (!ImGui_ImplVulkan_LoadFunctions(VK_API_VERSION_1_0, &ImGuiVkLoader, &state))
    {
        Diagnostics::Error("drawing: ImGui_ImplVulkan_LoadFunctions failed");
        DestroySwapchainResources(state);
        return;
    }

    ImGui_ImplVulkan_InitInfo initInfo{};
    initInfo.ApiVersion = VK_API_VERSION_1_0;
    initInfo.Instance = state.instance;
    initInfo.PhysicalDevice = state.physicalDevice;
    initInfo.Device = state.device;
    initInfo.QueueFamily = state.queueFamilyIndex;
    initInfo.Queue = state.queue;
    initInfo.DescriptorPoolSize = 128;
    initInfo.MinImageCount = std::max(info->minImageCount, 2u);
    initInfo.ImageCount = std::max(info->imageCount, initInfo.MinImageCount);
    initInfo.PipelineInfoMain.RenderPass = state.renderPass;
    initInfo.PipelineInfoMain.Subpass = 0;
    initInfo.PipelineInfoMain.MSAASamples = VK_SAMPLE_COUNT_1_BIT;

    if (!ImGui_ImplVulkan_Init(&initInfo))
    {
        Diagnostics::Error("drawing: ImGui_ImplVulkan_Init failed");
        DestroySwapchainResources(state);
        return;
    }

    state.imguiInitialized = true;
    state.initialized = true;
    state.lastClearEpoch = DrawingStore::Instance().GetClearEpoch();
    Diagnostics::Info(
        "drawing: Vulkan overlay initialized (",
        state.width,
        "x",
        state.height,
        ", ",
        info->imageCount,
        " images)");
}

void OnSwapchainDestroyed(std::uint64_t swapchain, void*)
{
    auto& state = GetState();
    std::lock_guard<std::mutex> lock(state.mutex);
    if (reinterpret_cast<std::uint64_t>(state.swapchain) == swapchain)
    {
        DestroySwapchainResources(state);
    }
}

std::uint64_t OnPresent(const Stride::Runtime::CordialVulkanPresentInfo* info, void*)
{
    if (info == nullptr ||
        info->structSize < sizeof(Stride::Runtime::CordialVulkanPresentInfo))
    {
        return 0;
    }

    auto& state = GetState();
    std::lock_guard<std::mutex> lock(state.mutex);

    if (!state.initialized ||
        !state.imguiInitialized ||
        reinterpret_cast<std::uint64_t>(state.swapchain) != info->swapchain ||
        info->imageIndex >= state.frames.size())
    {
        return 0;
    }

    const std::uint64_t clearEpoch = DrawingStore::Instance().GetClearEpoch();
    if (clearEpoch != state.lastClearEpoch)
    {
        state.vk.deviceWaitIdle(state.device);
        DestroyAllTextures(state);
        state.lastClearEpoch = clearEpoch;
    }

    const auto items = DrawingStore::Instance().SnapshotVisibleSorted();
    if (items.empty())
    {
        return 0;
    }

    static bool loggedFirstRender = false;
    if (!loggedFirstRender)
    {
        Diagnostics::Info("drawing: OnPresent first render items=", items.size());
    }

    auto& frame = state.frames[info->imageIndex];
    state.vk.waitForFences(state.device, 1, &frame.inFlightFence, VK_TRUE, UINT64_MAX);
    state.vk.resetFences(state.device, 1, &frame.inFlightFence);

    ImGui::SetCurrentContext(state.imguiContext);
    ImGui_ImplVulkan_NewFrame();
    ImGui::GetIO().DisplaySize = ImVec2(
        static_cast<float>(state.width),
        static_cast<float>(state.height));
    ImGui::NewFrame();

    ImDrawList* drawList = ImGui::GetBackgroundDrawList();
    for (const auto& item : items)
    {
        RenderItem(state, drawList, item);
    }

    ImGui::Render();

    state.vk.resetCommandBuffer(frame.commandBuffer, 0);
    VkCommandBufferBeginInfo beginInfo{};
    beginInfo.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO;
    beginInfo.flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
    if (state.vk.beginCommandBuffer(frame.commandBuffer, &beginInfo) != VK_SUCCESS)
    {
        return 0;
    }

    VkRenderPassBeginInfo rpBegin{};
    rpBegin.sType = VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO;
    rpBegin.renderPass = state.renderPass;
    rpBegin.framebuffer = frame.framebuffer;
    rpBegin.renderArea.offset = {0, 0};
    rpBegin.renderArea.extent = {state.width, state.height};

    state.vk.cmdBeginRenderPass(frame.commandBuffer, &rpBegin, VK_SUBPASS_CONTENTS_INLINE);
    ImGui_ImplVulkan_RenderDrawData(ImGui::GetDrawData(), frame.commandBuffer);
    state.vk.cmdEndRenderPass(frame.commandBuffer);

    if (state.vk.endCommandBuffer(frame.commandBuffer) != VK_SUCCESS)
    {
        return 0;
    }

    std::vector<VkSemaphore> waitSemaphores;
    std::vector<VkPipelineStageFlags> waitStages;
    if (info->waitSemaphoreCount > 0 && info->waitSemaphores != nullptr)
    {
        waitSemaphores.reserve(info->waitSemaphoreCount);
        waitStages.reserve(info->waitSemaphoreCount);
        for (std::uint32_t i = 0; i < info->waitSemaphoreCount; ++i)
        {
            waitSemaphores.push_back(reinterpret_cast<VkSemaphore>(info->waitSemaphores[i]));
            waitStages.push_back(VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT);
        }
    }

    VkSubmitInfo submit{};
    submit.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO;
    submit.waitSemaphoreCount = static_cast<std::uint32_t>(waitSemaphores.size());
    submit.pWaitSemaphores = waitSemaphores.empty() ? nullptr : waitSemaphores.data();
    submit.pWaitDstStageMask = waitStages.empty() ? nullptr : waitStages.data();
    submit.commandBufferCount = 1;
    submit.pCommandBuffers = &frame.commandBuffer;
    submit.signalSemaphoreCount = 1;
    submit.pSignalSemaphores = &frame.renderFinishedSemaphore;

    if (state.vk.queueSubmit(state.queue, 1, &submit, frame.inFlightFence) != VK_SUCCESS)
    {
        Diagnostics::Error("drawing: OnPresent vkQueueSubmit failed");
        return 0;
    }

    if (!loggedFirstRender)
    {
        Diagnostics::Info("drawing: OnPresent first render submitted ok");
        loggedFirstRender = true;
    }

    return static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(frame.renderFinishedSemaphore));
}

} // namespace

void VulkanOverlay::Register(
    void (*registerFn)(const Stride::Runtime::CordialVulkanOverlayCallbacks* callbacks))
{
    if (registerFn == nullptr)
    {
        return;
    }

    static const Stride::Runtime::CordialVulkanOverlayCallbacks callbacks{
        static_cast<std::uint32_t>(sizeof(Stride::Runtime::CordialVulkanOverlayCallbacks)),
        0,
        &OnSwapchainCreated,
        &OnSwapchainDestroyed,
        &OnPresent,
        nullptr,
    };
    registerFn(&callbacks);
}

} // namespace Stride::Bridge::Drawing
