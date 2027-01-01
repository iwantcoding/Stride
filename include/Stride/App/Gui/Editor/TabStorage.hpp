#pragma once

#include <Winux/Winux.h>

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

namespace Stride::App::Gui::TabStorage {

struct Tab
{
    std::string guid;
    std::string title;
    std::string contents;
};

struct Snapshot
{
    std::vector<Tab> tabs;
    std::string activeGuid;
};

Winux::Result<std::optional<Snapshot>> Load(const std::filesystem::path& directory);
Winux::Result<void> SaveManifest(const std::filesystem::path& directory, const Snapshot& snapshot);
Winux::Result<void> SaveContent(
    const std::filesystem::path& directory,
    const std::string& guid,
    const std::string& contents);
Winux::Result<void> RemoveContent(const std::filesystem::path& directory, const std::string& guid);

}
