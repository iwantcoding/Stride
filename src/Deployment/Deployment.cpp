#include <Stride/Deployment/Deployment.hpp>

#include <Stride/Deployment/Install/Install.hpp>
#include <Stride/Deployment/Manifest/Manifest.hpp>

#include <Nlohmann/Json.h>
#include <Winux/Winux.h>

#include <filesystem>
#include <iostream>
#include <string>

namespace Stride::Deployment {
namespace {

Winux::Result<InstalledVersion> ReadInstalledVersion(const Storage::Paths& paths)
{
    const auto file = Winux::Get<Winux::FileSystem>().ReadFile(paths.installedFile);
    if (file.Failed())
    {
        return Winux::Result<InstalledVersion>::Failure(
            "Could not read installed version: " + file.Message());
    }

    try
    {
        const auto json = nlohmann::json::parse(file.Value());
        const auto version = json.at("version").get<std::string>();
        if (!Manifest::IsValidVersion(version))
        {
            return Winux::Result<InstalledVersion>::Failure(
                "Installed version metadata contains an invalid version.");
        }
        return Winux::Result<InstalledVersion>::Success(
            InstalledVersion{version, paths.VersionDirectory(version)});
    }
    catch (const nlohmann::json::exception& error)
    {
        return Winux::Result<InstalledVersion>::Failure(
            "Could not parse installed version metadata: " + std::string(error.what()));
    }
}

bool IsUsableInstall(const InstalledVersion& installedVersion)
{
    auto& fileSystem = Winux::Get<Winux::FileSystem>();
    for (const auto& file : {
             installedVersion.directory / "apk" / "base.apk",
             installedVersion.directory / "lib" / "libroblox.so",
         })
    {
        const auto exists = fileSystem.Exists(file);
        if (exists.Failed() || !exists.Value())
        {
            return false;
        }
    }
    return true;
}

}

Winux::Result<InstalledVersion> EnsureInstalled(
    const Storage::Paths& paths,
    Winux::Core::Threading::BackgroundExecutor& executor)
{
    const auto installedResult = ReadInstalledVersion(paths);
    const bool hasUsableInstall =
        installedResult.Succeeded() && IsUsableInstall(installedResult.Value());

    const auto manifestResult = Manifest::FetchReleaseManifest(executor, paths.executableDirectory);
    if (manifestResult.Failed())
    {
        if (hasUsableInstall)
        {
            std::cerr << "Could not fetch a release manifest; using installed version "
                      << installedResult.Value().version << ": " << manifestResult.Message() << '\n';
            return installedResult;
        }
        return Winux::Result<InstalledVersion>::Failure(
            manifestResult.Message() + "; no usable installed version is available");
    }

    const auto& manifest = manifestResult.Value();
    if (hasUsableInstall
        && installedResult.Value().version == manifest.version
        && !manifest.forceDownload)
    {
        return installedResult;
    }

    const auto installResult = Install::InstallPackage(manifest, paths, executor);
    if (installResult.Succeeded())
    {
        return Winux::Result<InstalledVersion>::Success(
            InstalledVersion{manifest.version, installResult.Value()});
    }

    if (hasUsableInstall)
    {
        std::cerr << "Update failed; continuing with installed version "
                  << installedResult.Value().version << ": " << installResult.Message() << '\n';
        return installedResult;
    }

    return Winux::Result<InstalledVersion>::Failure(installResult.Message());
}

}
