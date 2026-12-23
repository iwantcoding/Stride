#pragma once

#include <Winux/Winux.h>

#include <filesystem>
#include <string_view>

namespace Stride::Storage {

struct Paths
{
    std::filesystem::path dataDirectory;
    std::filesystem::path cacheDirectory;
    std::filesystem::path versionsDirectory;
    std::filesystem::path executableDirectory;
    std::filesystem::path runnerPath;
    std::filesystem::path preloadPath;
    std::filesystem::path installedFile;

    std::filesystem::path VersionDirectory(std::string_view version) const;
};

Winux::Result<Paths> CreatePaths();

}
