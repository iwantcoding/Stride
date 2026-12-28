#ifndef CORDIAL_RUNTIME_H
#define CORDIAL_RUNTIME_H

#include <stdint.h>

#ifdef __cplusplus
namespace Stride::Runtime {
#endif

typedef struct Handle Handle;

enum RuntimeEventType {
    RuntimeEventNone = 0,
    RuntimeEventEntireGameSwitched = 1,
    RuntimeEventPlaceIdSwitched = 2,

    RuntimeEventGameSwitched = RuntimeEventEntireGameSwitched,
    RuntimeEventPlaceSwitched = RuntimeEventPlaceIdSwitched
};

typedef struct RuntimeEvent {
    uint32_t structSize;
    uint32_t type;
    uint64_t previousPlaceId;
    uint64_t placeId;
    uint64_t previousUniverseId;
    uint64_t universeId;
    uint64_t timestampMs;
} RuntimeEvent;

typedef void (*RuntimeEventCallback)(
    const RuntimeEvent *event,
    void *userData
);

typedef struct LaunchConfig {
    uint32_t structSize;
    uint32_t flags;
    const char *runnerPath;
    const char *libDir;
    const char *library;
    const char *apkPath;
    const char *dataDir;
    const char *joinUrl;
    const char *preloadPath;
    /* Invoked synchronously on the thread calling Poll or PollEvent. Requires dataDir. */
    RuntimeEventCallback eventCallback;
    void *eventUserData;
} LaunchConfig;

enum {
    GameActivity = 1,
    AppBridge = 2,
    HostLibc = 4
};

typedef struct CordialVulkanSwapchainInfo {
    uint32_t structSize;
    uint32_t pad0;
    uint64_t instance;
    uint64_t physicalDevice;
    uint64_t device;
    uint32_t queueFamilyIndex;
    uint32_t pad1;
    uint64_t queue;
    uint64_t swapchain;
    uint32_t format;
    uint32_t width;
    uint32_t height;
    uint32_t minImageCount;
    uint32_t imageCount;
    uint32_t pad2;
    const uint64_t *images;
    void *getInstanceProcAddr;
    void *getDeviceProcAddr;
} CordialVulkanSwapchainInfo;

typedef struct CordialVulkanPresentInfo {
    uint32_t structSize;
    uint32_t pad0;
    uint64_t device;
    uint64_t queue;
    uint64_t swapchain;
    uint32_t imageIndex;
    uint32_t waitSemaphoreCount;
    const uint64_t *waitSemaphores;
} CordialVulkanPresentInfo;

typedef struct CordialVulkanOverlayCallbacks {
    uint32_t structSize;
    uint32_t pad0;
    void (*onSwapchainCreated)(const CordialVulkanSwapchainInfo *info, void *userData);
    void (*onSwapchainDestroyed)(uint64_t swapchain, void *userData);
    uint64_t (*onPresent)(const CordialVulkanPresentInfo *info, void *userData);
    void *userData;
} CordialVulkanOverlayCallbacks;

#ifdef __cplusplus
extern "C" {
#endif
int32_t Start(
    const LaunchConfig *config,
    Handle **outHandle
);
int32_t Poll(
    Handle *handle,
    int32_t *outExitCode
);
int32_t Stop(Handle *handle);
int32_t Release(Handle *handle);
const char *LastError(void);

/* Registers a callback invoked synchronously during Poll or PollEvent. Pass NULL to clear. */
int32_t SetEventCallback(
    Handle *handle,
    RuntimeEventCallback callback,
    void *userData
);
/* Returns 1 if an event was popped, 0 if empty (outEvent->type == RuntimeEventNone), -1 on error. */
int32_t PollEvent(
    Handle *handle,
    RuntimeEvent *outEvent
);

#ifdef __cplusplus
}
} // Stride::Runtime
#endif

#endif
