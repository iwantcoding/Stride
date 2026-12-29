#pragma once

#include <Stride/Bridge/Protocol/Messages.hpp>

#include <StrideRuntime.h>

#include <cstdint>
#include <memory>
#include <string>
#include <vector>

namespace Stride::App {

class BridgeConnection
{
public:
    BridgeConnection();
    ~BridgeConnection();

    BridgeConnection(const BridgeConnection&) = delete;
    BridgeConnection& operator=(const BridgeConnection&) = delete;

    bool Start();
    void Stop();
    bool Connected() const noexcept;
    std::string Address() const;
    std::string Token() const;
    bool SendExecute(std::uint64_t id, const std::string& source);
    bool SendRuntimeEvent(const Stride::Runtime::RuntimeEvent& runtimeEvent);
    std::vector<Bridge::Protocol::Message> DrainMessages();

private:
    struct State;
    std::unique_ptr<State> state_;
};

}
