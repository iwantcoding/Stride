#pragma once

#include <Stride/Storage/Paths.hpp>

#include <Winux/Winux.h>

#include <filesystem>
#include <string>

namespace Stride::Deployment {

struct InstalledVersion
{
    std::string version;
    std::filesystem::path directory;
};

Winux::Result<InstalledVersion> EnsureInstalled(
    const Storage::Paths& paths,
    Winux::Core::Threading::BackgroundExecutor& executor);

}
