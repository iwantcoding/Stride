#pragma once

#include <Stride/Deployment/Deployment.hpp>
#include <Stride/Storage/Paths.hpp>

#include <StrideRuntime.h>

#include <chrono>
#include <functional>
#include <string>

namespace Stride::App {

enum class RobloxState
{
    Idle,
    Preparing,
    Starting,
    Running
};

class RobloxSession
{
public:
    RobloxSession() = default;
    ~RobloxSession();

    RobloxSession(const RobloxSession&) = delete;
    RobloxSession& operator=(const RobloxSession&) = delete;

    bool Start(
        const Storage::Paths& paths,
        const Deployment::InstalledVersion& installedVersion,
        const std::string& bridgeAddress,
        const std::string& bridgeToken,
        std::function<void(const Stride::Runtime::RuntimeEvent&)> runtimeEventCallback,
        std::string& error);
    bool BeginPreparation() noexcept;
    void CancelPreparation() noexcept;
    bool Poll(int& exitCode, std::string& error);
    void Stop();
    bool Running() const noexcept;
    bool IsLoading() const noexcept;

private:
    RobloxState state_ = RobloxState::Idle;
    std::chrono::steady_clock::time_point startedAt_{};
    Stride::Runtime::Handle* handle_ = nullptr;
    std::function<void(const Stride::Runtime::RuntimeEvent&)> fnRuntimeEventCallback_;
};

}
