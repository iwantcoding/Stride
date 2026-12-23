#include <Stride/Storage/Paths.hpp>

#include <string>
#include <utility>

namespace Stride::Storage {

std::filesystem::path Paths::VersionDirectory(std::string_view version) const
{
    return versionsDirectory / std::string(version);
}

Winux::Result<Paths> CreatePaths()
{
    auto& fileSystem = Winux::Get<Winux::FileSystem>();
    auto& process = Winux::Get<Winux::Process>();

    const auto appData = fileSystem.AppData(Winux::AppDataScope::Local);
    if (appData.Failed())
    {
        return Winux::Result<Paths>::Failure("Could not resolve Stride data directory: " + appData.Message());
    }

    const auto home = fileSystem.Home();
    if (home.Failed())
    {
        return Winux::Result<Paths>::Failure("Could not resolve the user home directory: " + home.Message());
    }

    const auto executableDirectory = process.GetExecutableDirectory();
    if (executableDirectory.Failed())
    {
        return Winux::Result<Paths>::Failure(
            "Could not resolve the Stride executable directory: " + executableDirectory.Message());
    }

    Paths paths{
        .dataDirectory = appData.Value() / "Stride",
        .cacheDirectory = home.Value() / ".cache" / "Stride",
        .versionsDirectory = appData.Value() / "Stride" / "versions",
        .executableDirectory = executableDirectory.Value(),
        .runnerPath = executableDirectory.Value() / "cordial-run",
        .preloadPath = executableDirectory.Value() / "libstride_preload.so",
        .installedFile = appData.Value() / "Stride" / "installed.json",
    };

    for (const auto& directory : {paths.dataDirectory, paths.cacheDirectory, paths.versionsDirectory})
    {
        const auto result = fileSystem.CreateDirectories(directory);
        if (result.Failed())
        {
            return Winux::Result<Paths>::Failure("Could not create " + directory.string() + ": " + result.Message());
        }
    }

    return Winux::Result<Paths>::Success(std::move(paths));
}

}
