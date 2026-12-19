#ifndef CORDIAL_RUNTIME_H
#define CORDIAL_RUNTIME_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct CordialRuntimeHandle CordialRuntimeHandle;

typedef struct CordialRuntimeLaunchConfig {
    uint32_t struct_size;
    uint32_t flags;
    const char *runner_path;
    const char *lib_dir;
    const char *library;
    const char *apk_path;
    const char *data_dir;
    const char *join_url;
} CordialRuntimeLaunchConfig;

enum {
    CORDIAL_RUNTIME_GAME_ACTIVITY = 1,
    CORDIAL_RUNTIME_APP_BRIDGE = 2
};

int32_t cordial_runtime_start(
    const CordialRuntimeLaunchConfig *config,
    CordialRuntimeHandle **out_handle
);
int32_t cordial_runtime_poll(
    CordialRuntimeHandle *handle,
    int32_t *out_exit_code
);
int32_t cordial_runtime_stop(CordialRuntimeHandle *handle);
int32_t cordial_runtime_release(CordialRuntimeHandle *handle);
const char *cordial_runtime_last_error(void);

#ifdef __cplusplus
}
#endif

#endif
