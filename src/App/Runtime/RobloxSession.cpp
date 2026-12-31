#include <Stride/App/Runtime/RobloxSession.hpp>

#include <Stride/Client/Offsets.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <Winux/Winux.h>

#include <array>
#include <cstddef>
#include <cstdlib>
#include <filesystem>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace Stride::App {
namespace {

constexpr auto MinimumStartingDuration = std::chrono::milliseconds(800);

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
    std::function<void(const Stride::Runtime::RuntimeEvent&)> runtimeEventCallback,
    std::string& error)
{
    if (handle_ != nullptr)
    {
        error = "Roblox is already running.";
        return false;
    }
    state_ = RobloxState::Idle;
    if (!IsUsableVersion(installedVersion.directory / "lib" / "libroblox.so", error))
        return false;

    auto& rEnvironment = Winux::Get<Winux::Environment>();
    const std::array<std::wstring, 5> environmentNames{
        L"LD_PRELOAD", L"LD_LIBRARY_PATH", L"LD_AUDIT",
        L"STRIDE_BRIDGE_URL", L"STRIDE_BRIDGE_TOKEN"};
    std::array<std::optional<std::wstring>, 5> savedValues;
    for (std::size_t index = 0; index < environmentNames.size(); ++index)
    {
        const auto result = rEnvironment.GetEnv(environmentNames[index]);
        if (result.Succeeded())
            savedValues[index] = result.Value();
    }
    const auto restoreEnvironment = [&] {
        bool restored = true;
        for (std::size_t index = 0; index < environmentNames.size(); ++index)
        {
            const auto result = savedValues[index]
                ? rEnvironment.SetEnv(environmentNames[index], *savedValues[index])
                : rEnvironment.UnsetEnv(environmentNames[index]);
            if (result.Failed())
            {
                Diagnostics::Error("runtime: could not restore environment variable ",
                                   String::ToString(environmentNames[index]), ": ", result.Message());
                restored = false;
            }
        }
        return restored;
    };
    for (const std::wstring& variable : {L"LD_PRELOAD", L"LD_LIBRARY_PATH", L"LD_AUDIT"})
    {
        const auto result = rEnvironment.UnsetEnv(variable);
        if (result.Failed())
        {
            error = "Could not clear runtime loader environment variable: " + result.Message();
            (void)restoreEnvironment();
            return false;
        }
    }
    const auto wideBridgeAddress = String::FromUtf8(bridgeAddress);
    const auto wideBridgeToken = String::FromUtf8(bridgeToken);
    if (wideBridgeAddress.Failed() || wideBridgeToken.Failed())
    {
        error = "Could not convert bridge connection settings for the runtime.";
        (void)restoreEnvironment();
        return false;
    }
    const auto setEnvironment = [&rEnvironment, &error](
                                    const std::wstring& name,
                                    const std::wstring& value) {
        const auto result = rEnvironment.SetEnv(name, value);
        if (result.Failed())
            error = "Could not set runtime environment variable: " + result.Message();
        return !result.Failed();
    };
    if (!setEnvironment(L"STRIDE_BRIDGE_URL", wideBridgeAddress.Value()) ||
        !setEnvironment(L"STRIDE_BRIDGE_TOKEN", wideBridgeToken.Value()))
    {
        (void)restoreEnvironment();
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
    fnRuntimeEventCallback_ = std::move(runtimeEventCallback);
    if (fnRuntimeEventCallback_)
    {
        config.eventCallback = [](const Stride::Runtime::RuntimeEvent* pEvent, void* pUserData) {
            if (pEvent == nullptr)
            {
                Diagnostics::Error("runtime: received a null event");
                return;
            }
            if (pEvent->structSize < sizeof(Stride::Runtime::RuntimeEvent))
            {
                Diagnostics::Error("runtime: received an incomplete event");
                return;
            }
            if (pEvent->type == Stride::Runtime::RuntimeEventNone)
                return;

            auto* fnCallback =
                static_cast<std::function<void(const Stride::Runtime::RuntimeEvent&)>*>(pUserData);
            if (fnCallback == nullptr || !*fnCallback)
            {
                Diagnostics::Error("runtime: event callback is unavailable");
                return;
            }
            Diagnostics::Info("runtime: forwarding event type=", pEvent->type);
            (*fnCallback)(*pEvent);
        };
        config.eventUserData = &fnRuntimeEventCallback_;
    }
    if (Stride::Runtime::Start(&config, &handle_) != 0)
    {
        const auto* detail = Stride::Runtime::LastError();
        error = "Could not start Roblox runtime: ";
        error += detail != nullptr ? detail : "unknown runtime error";
        handle_ = nullptr;
        fnRuntimeEventCallback_ = {};
        (void)restoreEnvironment();
        return false;
    }
    if (!restoreEnvironment())
    {
        error = "Could not restore the process environment after starting Roblox.";
        (void)Stride::Runtime::Stop(handle_);
        (void)Stride::Runtime::Release(handle_);
        handle_ = nullptr;
        fnRuntimeEventCallback_ = {};
        return false;
    }
    startedAt_ = std::chrono::steady_clock::now();
    state_ = RobloxState::Starting;
    return true;
}

bool RobloxSession::BeginPreparation() noexcept
{
    if (handle_ != nullptr || state_ != RobloxState::Idle)
        return false;

    state_ = RobloxState::Preparing;
    return true;
}

void RobloxSession::CancelPreparation() noexcept
{
    if (state_ == RobloxState::Preparing)
        state_ = RobloxState::Idle;
}

bool RobloxSession::Poll(int& exitCode, std::string& error)
{
    if (handle_ == nullptr)
        return false;
    const int32_t state = Stride::Runtime::Poll(handle_, &exitCode);
    if (state == 0)
    {
        if (state_ == RobloxState::Starting &&
            std::chrono::steady_clock::now() - startedAt_ >= MinimumStartingDuration)
        {
            state_ = RobloxState::Running;
        }
        return true;
    }
    if (state < 0)
    {
        const auto* detail = Stride::Runtime::LastError();
        error = "Could not monitor Roblox runtime: ";
        error += detail != nullptr ? detail : "unknown runtime error";
        exitCode = 1;
    }
    (void)Stride::Runtime::Release(handle_);
    handle_ = nullptr;
    fnRuntimeEventCallback_ = {};
    state_ = RobloxState::Idle;
    return false;
}

void RobloxSession::Stop()
{
    if (handle_ != nullptr)
    {
        (void)Stride::Runtime::Stop(handle_);
        (void)Stride::Runtime::Release(handle_);
        handle_ = nullptr;
    }
    fnRuntimeEventCallback_ = {};
    state_ = RobloxState::Idle;
}

bool RobloxSession::Running() const noexcept
{
    return state_ == RobloxState::Starting || state_ == RobloxState::Running;
}

bool RobloxSession::IsLoading() const noexcept
{
    return state_ == RobloxState::Preparing || state_ == RobloxState::Starting;
}

}
