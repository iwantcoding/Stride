#pragma once

#include <StrideRuntime.h>

#include <cstdint>

namespace Stride::Bridge::Drawing {

class VulkanOverlay
{
public:
    static void Register(
        void (*registerFn)(const Stride::Runtime::CordialVulkanOverlayCallbacks* callbacks));
};

} // namespace Stride::Bridge::Drawing
