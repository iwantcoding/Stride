#include <Stride/App/RobloxSession.hpp>

#include <Stride/Client/Offsets.hpp>

#include <Winux/Winux.h>

#include <array>
#include <cstddef>
#include <cstdlib>
#include <filesystem>
#include <span>
#include <string>
#include <string_view>
#include <vector>

namespace Stride::App {
namespace {

bool IsUsableVersion(const std::filesystem::path& libraryPath, std::string& error)
{
    const auto contents = Winux::Get<Winux::FileSystem>().ReadFile(libraryPath);
    if (contents.Failed())
    {
        error = "Could not read Roblox library for version verification: " + contents.Message();
        return false;
    }
    const auto bytes = std::as_bytes(
        std::span<const char>(contents.Value().data(), contents.Value().size()));
    const auto digest = Winux::Get<Winux::Crypto>().Sha256(bytes);
    if (digest.Failed())
    {
        error = "Could not calculate Roblox library SHA-256: " + digest.Message();
        return false;
    }

    static constexpr char hexDigits[] = "0123456789abcdef";
    std::string actualHash;
    actualHash.reserve(digest.Value().size() * 2);
    for (const std::byte value : digest.Value())
    {
        const auto byte = std::to_integer<unsigned char>(value);
        actualHash.push_back(hexDigits[byte >> 4]);
        actualHash.push_back(hexDigits[byte & 0x0F]);
    }
    if (actualHash == Stride::Client::Offsets::BinaryHash)
        return true;
    error = "Installed Roblox version does not match Stride's supported build.";
    return false;
}

}

RobloxSession::~RobloxSession()
{
    Stop();
}

bool RobloxSession::Start(
    const Storage::Paths& paths,
    const Deployment::InstalledVersion& installedVersion,
    const std::string& bridgeAddress,
    const std::string& bridgeToken,
    std::string& error)
{
    if (handle_ != nullptr)
    {
        error = "Roblox is already running.";
        return false;
    }
    if (!IsUsableVersion(installedVersion.directory / "lib" / "libroblox.so", error))
        return false;

    struct SavedEnvironment
    {
        std::string name;
        bool present = false;
        std::string value;
    };
    std::array<SavedEnvironment, 5> saved{
        SavedEnvironment{"LD_PRELOAD"},
        SavedEnvironment{"LD_LIBRARY_PATH"},
        SavedEnvironment{"LD_AUDIT"},
        SavedEnvironment{"STRIDE_BRIDGE_URL"},
        SavedEnvironment{"STRIDE_BRIDGE_TOKEN"}};
    for (auto& item : saved)
    {
        if (const char* value = std::getenv(item.name.c_str()))
        {
            item.present = true;
            item.value = value;
        }
    }
    const auto restoreEnvironment = [&saved] {
        for (const auto& item : saved)
        {
            if (item.present)
                (void)setenv(item.name.c_str(), item.value.c_str(), 1);
            else
                (void)unsetenv(item.name.c_str());
        }
    };
    for (const char* variable : {"LD_PRELOAD", "LD_LIBRARY_PATH", "LD_AUDIT"})
    {
        if (unsetenv(variable) != 0)
        {
            error = std::string("Could not clear runtime loader environment variable: ") + variable;
            restoreEnvironment();
            return false;
        }
    }
    if (setenv("STRIDE_BRIDGE_URL", bridgeAddress.c_str(), 1) != 0 ||
        setenv("STRIDE_BRIDGE_TOKEN", bridgeToken.c_str(), 1) != 0)
    {
        error = "Could not pass bridge connection settings to Roblox.";
        restoreEnvironment();
        return false;
    }

    const auto libraryDirectory = installedVersion.directory / "lib";
    const auto baseApk = installedVersion.directory / "apk" / "base.apk";
    auto runnerPath = paths.runnerPath.string();
    auto preloadPath = paths.preloadPath.string();
    auto libraryDirectoryString = libraryDirectory.string();
    auto apkPath = baseApk.string();
    auto dataDirectory = paths.dataDirectory.string();

    Stride::Runtime::LaunchConfig config{};
    config.structSize = sizeof(config);
    config.flags = Stride::Runtime::GameActivity | Stride::Runtime::HostLibc;
    config.runnerPath = runnerPath.c_str();
    config.libDir = libraryDirectoryString.c_str();
    config.apkPath = apkPath.c_str();
    config.dataDir = dataDirectory.c_str();
    config.preloadPath = preloadPath.c_str();
    if (Stride::Runtime::Start(&config, &handle_) != 0)
    {
        const auto* detail = Stride::Runtime::LastError();
        error = "Could not start Roblox runtime: ";
        error += detail != nullptr ? detail : "unknown runtime error";
        handle_ = nullptr;
        restoreEnvironment();
        return false;
    }
    restoreEnvironment();
    return true;
}

bool RobloxSession::Poll(int& exitCode, std::string& error)
{
    if (handle_ == nullptr)
        return false;
    const int32_t state = Stride::Runtime::Poll(handle_, &exitCode);
    if (state == 0)
        return true;
    if (state < 0)
    {
        const auto* detail = Stride::Runtime::LastError();
        error = "Could not monitor Roblox runtime: ";
        error += detail != nullptr ? detail : "unknown runtime error";
        exitCode = 1;
    }
    (void)Stride::Runtime::Release(handle_);
    handle_ = nullptr;
    return false;
}

void RobloxSession::Stop()
{
    if (handle_ == nullptr)
        return;
    (void)Stride::Runtime::Stop(handle_);
    (void)Stride::Runtime::Release(handle_);
    handle_ = nullptr;
}

bool RobloxSession::Running() const noexcept
{
    return handle_ != nullptr;
}

}
