#pragma once

#include <Stride/Deployment/Manifest/Manifest.hpp>
#include <Stride/Storage/Paths.hpp>

#include <Winux/Winux.h>

#include <filesystem>

namespace Stride::Deployment::Install {

Winux::Result<std::filesystem::path> InstallPackage(
    const Manifest::ReleaseManifest& manifest,
    const Storage::Paths& paths,
    Winux::Core::Threading::BackgroundExecutor& executor);

}
