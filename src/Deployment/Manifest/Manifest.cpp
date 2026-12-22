#include <Stride/Deployment/Manifest/Manifest.hpp>

#include <Nlohmann/Json.h>
#include <Winux/Winux.h>

#include <algorithm>
#include <chrono>
#include <string_view>
#include <utility>

namespace Stride::Deployment::Manifest {
namespace {

constexpr std::string_view manifestUrl =
    "https://raw.githubusercontent.com/iwantcoding/Stride/main/release.json";

Winux::Result<ReleaseManifest> ParseManifest(const std::string& text)
{
    try
    {
        const auto json = nlohmann::json::parse(text);
        ReleaseManifest manifest{
            .version = json.at("version").get<std::string>(),
            .downloadUrl = json.at("download_url").get<std::string>(),
            .forceDownload = json.value("force_download", false),
        };
        if (!IsValidVersion(manifest.version))
        {
            return Winux::Result<ReleaseManifest>::Failure("Manifest version contains invalid path characters.");
        }
        if (!manifest.downloadUrl.starts_with("https://"))
        {
            return Winux::Result<ReleaseManifest>::Failure("Manifest download_url must use HTTPS.");
        }
        return Winux::Result<ReleaseManifest>::Success(std::move(manifest));
    }
    catch (const nlohmann::json::exception& error)
    {
        return Winux::Result<ReleaseManifest>::Failure(
            "Could not parse release manifest: " + std::string(error.what()));
    }
}

Winux::Result<ReleaseManifest> ReadBundledManifest(const std::filesystem::path& executableDirectory)
{
    const auto file = Winux::Get<Winux::FileSystem>().ReadFile(executableDirectory / "release.json");
    if (file.Failed())
    {
        return Winux::Result<ReleaseManifest>::Failure(
            "Could not read bundled release.json: " + file.Message());
    }
    return ParseManifest(file.Value());
}

}

bool IsValidVersion(std::string_view version)
{
    return !version.empty()
        && version != "."
        && version != ".."
        && std::all_of(version.begin(), version.end(), [](char character) {
               return (character >= '0' && character <= '9')
                   || (character >= 'a' && character <= 'z')
                   || (character >= 'A' && character <= 'Z')
                   || character == '.' || character == '-';
           });
}

Winux::Result<ReleaseManifest> FetchReleaseManifest(
    Winux::Core::Threading::BackgroundExecutor& executor,
    const std::filesystem::path& executableDirectory)
{
    Winux::NetworkRequest request;
    request.Url = manifestUrl;
    request.FollowRedirects = true;
    request.Timeout = std::chrono::minutes{15};

    const auto task = Winux::Get<Winux::Network>().SendAsync(std::move(request), executor).Get();
    if (task.Succeeded())
    {
        const auto& response = task.Value();
        if (response.StatusCode == 200)
        {
            if (!response.Body.empty())
            {
                const std::string text(
                    reinterpret_cast<const char*>(response.Body.data()),
                    response.Body.size());
                auto manifest = ParseManifest(text);
                if (manifest.Succeeded())
                {
                    return manifest;
                }
            }
        }
    }

    auto bundledManifest = ReadBundledManifest(executableDirectory);
    if (bundledManifest.Succeeded())
    {
        return bundledManifest;
    }

    if (task.Failed())
    {
        return Winux::Result<ReleaseManifest>::Failure(
            "Could not fetch remote release manifest (" + task.Message()
            + "); " + bundledManifest.Message());
    }
    if (task.Value().StatusCode != 200)
    {
        return Winux::Result<ReleaseManifest>::Failure(
            "Remote release manifest returned HTTP "
            + std::to_string(task.Value().StatusCode) + "; " + bundledManifest.Message());
    }
    return Winux::Result<ReleaseManifest>::Failure(
        "Remote release manifest is invalid; " + bundledManifest.Message());
}

}
