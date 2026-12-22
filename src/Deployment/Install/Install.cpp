#include <Stride/Deployment/Install/Install.hpp>

#include <Stride/Deployment/Download/Download.hpp>

#include <Nlohmann/Json.h>
#include <Winux/Winux.h>

#include <filesystem>
#include <algorithm>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>
#include <vector>

namespace Stride::Deployment::Install {
namespace {

Winux::Result<void> ExtractRobloxLibrary(
    const std::vector<std::filesystem::path>& apkFiles,
    const std::filesystem::path& libraryPath)
{
    auto& zip = Winux::Get<Winux::Zip>();
    std::string lastError = "No APK contains lib/x86_64/libroblox.so.";
    constexpr std::string_view libraryEntry = "lib/x86_64/libroblox.so";

    for (const auto& apkFile : apkFiles)
    {
        const auto entries = zip.List(apkFile);
        if (entries.Failed())
        {
            lastError = "Could not inspect " + apkFile.string() + ": " + entries.Message();
            continue;
        }

        const bool containsLibrary = std::any_of(
            entries.Value().begin(),
            entries.Value().end(),
            [libraryEntry](const Winux::ZipEntry& entry) { return entry.Name == libraryEntry; });
        if (!containsLibrary)
        {
            continue;
        }

        const auto library = zip.ReadEntry(apkFile, libraryEntry, 1ull << 30);
        if (library.Failed())
        {
            return Winux::Result<void>::Failure(
                "Could not extract Roblox library from " + apkFile.string() + ": " + library.Message());
        }

        const std::string_view contents(
            reinterpret_cast<const char*>(library.Value().data()),
            library.Value().size());
        const auto writeResult = Winux::Get<Winux::FileSystem>().WriteFile(libraryPath, contents);
        if (writeResult.Failed())
        {
            return Winux::Result<void>::Failure(
                "Could not write Roblox library to " + libraryPath.string() + ": " + writeResult.Message());
        }
        return Winux::Result<void>::Success();
    }

    return Winux::Result<void>::Failure(std::move(lastError));
}

Winux::Result<void> WriteInstalledVersion(
    const std::filesystem::path& installedFile,
    const std::string& version)
{
    const auto temporaryFile = installedFile.string() + ".tmp";
    const auto contents = nlohmann::json{{"version", version}}.dump(2);
    const auto writeResult = Winux::Get<Winux::FileSystem>().WriteFile(temporaryFile, contents);
    if (writeResult.Failed())
    {
        return Winux::Result<void>::Failure(
            "Could not write installed version: " + writeResult.Message());
    }

    const auto moveResult = Winux::Get<Winux::FileSystem>().MoveFile(temporaryFile, installedFile);
    if (moveResult.Failed())
    {
        return Winux::Result<void>::Failure(
            "Could not activate installed version metadata: " + moveResult.Message());
    }
    return Winux::Result<void>::Success();
}

}

Winux::Result<std::filesystem::path> InstallPackage(
    const Manifest::ReleaseManifest& manifest,
    const Storage::Paths& paths,
    Winux::Core::Threading::BackgroundExecutor& executor)
{
    auto& fileSystem = Winux::Get<Winux::FileSystem>();
    auto& zip = Winux::Get<Winux::Zip>();

    const auto archivePath = paths.cacheDirectory / ("package-" + manifest.version + ".zip");
    const auto downloadResult = Download::DownloadPackage(manifest.downloadUrl, archivePath, executor);
    if (downloadResult.Failed())
    {
        return Winux::Result<std::filesystem::path>::Failure(downloadResult.Message());
    }

    const auto archiveEntries = zip.List(archivePath);
    if (archiveEntries.Failed())
    {
        return Winux::Result<std::filesystem::path>::Failure(
            "Could not inspect package archive: " + archiveEntries.Message());
    }

    std::vector<std::filesystem::path> apkFiles;
    bool hasBaseApk = false;
    for (const auto& entry : archiveEntries.Value())
    {
        if (entry.IsDirectory)
        {
            continue;
        }
        if (entry.Name.find('/') != std::string::npos
            || !entry.Name.ends_with(".apk")
            || (entry.Name != "base.apk" && !entry.Name.starts_with("split_config")))
        {
            return Winux::Result<std::filesystem::path>::Failure(
                "Package archive contains an unexpected file: " + entry.Name);
        }
        hasBaseApk = hasBaseApk || entry.Name == "base.apk";
        apkFiles.push_back(paths.versionsDirectory / (".staging-" + manifest.version)
            / "apk" / entry.Name);
    }
    if (!hasBaseApk)
    {
        return Winux::Result<std::filesystem::path>::Failure(
            "Package archive does not contain root-level base.apk.");
    }

    const auto stageDirectory = paths.versionsDirectory / (".staging-" + manifest.version);
    const auto backupDirectory = paths.versionsDirectory / (".backup-" + manifest.version);
    std::error_code fileError;
    std::filesystem::remove_all(stageDirectory, fileError);
    if (fileError)
    {
        return Winux::Result<std::filesystem::path>::Failure(
            "Could not clear staging directory: " + fileError.message());
    }
    std::filesystem::remove_all(backupDirectory, fileError);
    if (fileError)
    {
        return Winux::Result<std::filesystem::path>::Failure(
            "Could not clear previous install backup: " + fileError.message());
    }

    const auto apkDirectory = stageDirectory / "apk";
    const auto libraryDirectory = stageDirectory / "lib";
    for (const auto& directory : {apkDirectory, libraryDirectory})
    {
        const auto createResult = fileSystem.CreateDirectories(directory);
        if (createResult.Failed())
        {
            return Winux::Result<std::filesystem::path>::Failure(
                "Could not create staging directory " + directory.string() + ": " + createResult.Message());
        }
    }

    Winux::ZipExtractOptions extractOptions;
    extractOptions.Overwrite = Winux::ZipOverwrite::Fail;
    const auto extractionTask = zip.ExtractAsync(
        archivePath,
        apkDirectory,
        executor,
        std::move(extractOptions)).Get();
    if (extractionTask.Failed())
    {
        return Winux::Result<std::filesystem::path>::Failure(
            "Could not extract package archive: " + extractionTask.Message());
    }
    if (extractionTask.Value().Failed())
    {
        return Winux::Result<std::filesystem::path>::Failure(
            "Could not extract package archive: " + extractionTask.Value().Message());
    }

    const auto libraryResult = ExtractRobloxLibrary(apkFiles, libraryDirectory / "libroblox.so");
    if (libraryResult.Failed())
    {
        return Winux::Result<std::filesystem::path>::Failure(libraryResult.Message());
    }

    const auto versionDirectory = paths.VersionDirectory(manifest.version);
    const bool hadInstalledVersion = std::filesystem::exists(versionDirectory, fileError);
    if (fileError)
    {
        return Winux::Result<std::filesystem::path>::Failure(
            "Could not inspect existing version directory: " + fileError.message());
    }
    if (hadInstalledVersion)
    {
        std::filesystem::rename(versionDirectory, backupDirectory, fileError);
        if (fileError)
        {
            return Winux::Result<std::filesystem::path>::Failure(
                "Could not preserve existing version directory: " + fileError.message());
        }
    }

    std::filesystem::rename(stageDirectory, versionDirectory, fileError);
    if (fileError)
    {
        if (hadInstalledVersion)
        {
            std::error_code restoreError;
            std::filesystem::rename(backupDirectory, versionDirectory, restoreError);
        }
        return Winux::Result<std::filesystem::path>::Failure(
            "Could not activate staged version: " + fileError.message());
    }

    const auto metadataResult = WriteInstalledVersion(paths.installedFile, manifest.version);
    if (metadataResult.Failed())
    {
        std::error_code cleanupError;
        std::filesystem::remove_all(versionDirectory, cleanupError);
        if (hadInstalledVersion)
        {
            std::filesystem::rename(backupDirectory, versionDirectory, cleanupError);
        }
        return Winux::Result<std::filesystem::path>::Failure(metadataResult.Message());
    }

    if (hadInstalledVersion)
    {
        std::filesystem::remove_all(backupDirectory, fileError);
        if (fileError)
        {
            return Winux::Result<std::filesystem::path>::Failure(
                "Installed the new version, but could not remove its backup: " + fileError.message());
        }
    }

    return Winux::Result<std::filesystem::path>::Success(versionDirectory);
}

}
