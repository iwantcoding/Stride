#pragma once

#include <Stride/Bridge/LuauExecution.hpp>
#include <Stride/Bridge/Protocol/Messages.hpp>

#include <Winux/Winux.h>

#include <memory>
#include <string>

namespace Stride::Bridge::Protocol {

class WebSocketClient
{
public:
    WebSocketClient();
    ~WebSocketClient();

    WebSocketClient(const WebSocketClient&) = delete;
    WebSocketClient& operator=(const WebSocketClient&) = delete;

    bool Start(
        const std::string& address,
        const std::string& token,
        Winux::Core::Threading::BackgroundExecutor& executor);
    bool TryPopExecution(ExecutionRequest& request);
    bool TryPopRuntimeEvent(Message& message);
    bool Connected() const noexcept;
    bool Send(const Message& message);

private:
    struct State;
    std::unique_ptr<State> state_;
};

void SetActiveWebSocketClient(WebSocketClient* client) noexcept;
void SendOutput(std::string text);
void SendCompletion(const ExecutionResult& result);

}
