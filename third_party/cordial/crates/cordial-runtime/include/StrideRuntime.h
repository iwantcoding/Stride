#ifndef CORDIAL_RUNTIME_H
#define CORDIAL_RUNTIME_H

#include <stdint.h>

#ifdef __cplusplus
namespace Stride::Runtime {
#endif

typedef struct Handle Handle;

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
} LaunchConfig;

enum {
    GameActivity = 1,
    AppBridge = 2,
    HostLibc = 4
};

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

#ifdef __cplusplus
}
} // Stride::Runtime
#endif

#endif
