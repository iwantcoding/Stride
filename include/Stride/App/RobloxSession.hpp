#pragma once

#include <Stride/Deployment/Deployment.hpp>
#include <Stride/Storage/Paths.hpp>

#include <StrideRuntime.h>

#include <string>

namespace Stride::App {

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
        std::string& error);
    bool Poll(int& exitCode, std::string& error);
    void Stop();
    bool Running() const noexcept;

private:
    Stride::Runtime::Handle* handle_ = nullptr;
};

}
