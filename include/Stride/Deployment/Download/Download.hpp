#pragma once

#include <Winux/Winux.h>

#include <filesystem>
#include <string>

namespace Stride::Deployment::Download {

Winux::Result<void> DownloadPackage(
    const std::string& downloadUrl,
    const std::filesystem::path& archivePath,
    Winux::Core::Threading::BackgroundExecutor& executor);

}
