#pragma once

#include <Winux/Winux.h>

#include <filesystem>
#include <string>
#include <string_view>

namespace Stride::Deployment::Manifest {

struct ReleaseManifest
{
    std::string version;
    std::string downloadUrl;
    bool forceDownload = false;
};

Winux::Result<ReleaseManifest> FetchReleaseManifest(
    Winux::Core::Threading::BackgroundExecutor& executor,
    const std::filesystem::path& executableDirectory);

bool IsValidVersion(std::string_view version);

}
