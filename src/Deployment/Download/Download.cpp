#include <Stride/Deployment/Download/Download.hpp>

#include <chrono>
#include <string_view>
#include <utility>

namespace Stride::Deployment::Download {

Winux::Result<void> DownloadPackage(
    const std::string& downloadUrl,
    const std::filesystem::path& archivePath,
    Winux::Core::Threading::BackgroundExecutor& executor)
{
    Winux::NetworkRequest request;
    request.Url = downloadUrl;
    request.FollowRedirects = true;
    request.Timeout = std::chrono::minutes{15};

    const auto task = Winux::Get<Winux::Network>().SendAsync(std::move(request), executor).Get();
    if (task.Failed())
    {
        return Winux::Result<void>::Failure("Package download failed: " + task.Message());
    }

    const auto& response = task.Value();
    if (response.StatusCode != 200)
    {
        return Winux::Result<void>::Failure(
            "Package download returned HTTP " + std::to_string(response.StatusCode) + ".");
    }
    if (response.Body.empty())
    {
        return Winux::Result<void>::Failure("Package download returned an empty archive.");
    }

    const std::string_view contents(
        reinterpret_cast<const char*>(response.Body.data()),
        response.Body.size());
    const auto writeResult = Winux::Get<Winux::FileSystem>().WriteFile(archivePath, contents);
    if (writeResult.Failed())
    {
        return Winux::Result<void>::Failure(
            "Could not write downloaded package to " + archivePath.string() + ": " + writeResult.Message());
    }

    return Winux::Result<void>::Success();
}

}
