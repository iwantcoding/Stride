#include <Stride/Bridge/Protocol/WebSocketClient.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <atomic>
#include <mutex>
#include <queue>
#include <utility>

namespace Stride::Bridge::Protocol {
namespace {

std::atomic<WebSocketClient*>& ActiveClient()
{
    static std::atomic<WebSocketClient*> client{nullptr};
    return client;
}

}

struct WebSocketClient::State
{
    Winux::Core::Threading::BackgroundExecutor* executor = nullptr;
    std::unique_ptr<Winux::WebSocketClient> socket;
    mutable std::mutex mutex;
    std::queue<Message> requests;
    std::queue<Message> runtimeEvents;
    std::string token;
    std::atomic<bool> connected{false};
};

WebSocketClient::WebSocketClient()
    : state_(std::make_unique<State>())
{
}

WebSocketClient::~WebSocketClient()
{
    if (ActiveClient().load(std::memory_order_acquire) == this)
        ActiveClient().store(nullptr, std::memory_order_release);
    if (state_->socket && state_->executor)
        (void)state_->socket->StopAsync(*state_->executor).Get();
}

bool WebSocketClient::Start(
    const std::string& address,
    const std::string& token,
    Winux::Core::Threading::BackgroundExecutor& executor)
{
    Winux::WebSocketClientOptions options;
    options.url = address;
    auto created = Winux::Get<Winux::WebSocket>().CreateClient(std::move(options));
    if (created.Failed())
    {
        Diagnostics::Error("bridge: could not create WebSocket client: ", created.Message());
        return false;
    }
    state_->socket = std::move(created).Value();
    state_->executor = &executor;
    state_->token = token;
    state_->socket->SetHandler([this](const Winux::WebSocketEvent& event) {
        if (event.type == Winux::WebSocketEventType::Open)
        {
            Message hello;
            hello.type = MessageType::Hello;
            hello.token = state_->token;
            (void)Send(hello);
            return;
        }
        if (event.type == Winux::WebSocketEventType::Close ||
            event.type == Winux::WebSocketEventType::Error)
        {
            state_->connected.store(false, std::memory_order_release);
            if (event.type == Winux::WebSocketEventType::Error)
                Diagnostics::Error("bridge: WebSocket error: ", event.error);
            return;
        }
        if (event.type != Winux::WebSocketEventType::Message || event.binary)
            return;

        Message message;
        if (!Parse(event.data, message))
            return;
        if (message.type == MessageType::Ready)
        {
            state_->connected.store(true, std::memory_order_release);
            Diagnostics::Info("bridge: application connected");
            return;
        }
        if (message.type == MessageType::Execute)
        {
            std::lock_guard lock(state_->mutex);
            state_->requests.push(std::move(message));
            return;
        }
        if (message.type == MessageType::RuntimeEvent)
        {
            std::lock_guard lock(state_->mutex);
            state_->runtimeEvents.push(std::move(message));
        }
    });

    auto started = state_->socket->StartAsync(executor).Get();
    if (started.Failed())
    {
        Diagnostics::Error("bridge: WebSocket start failed: ", started.Message());
        return false;
    }
    ActiveClient().store(this, std::memory_order_release);
    return true;
}

bool WebSocketClient::TryPopExecution(ExecutionRequest& request)
{
    std::lock_guard lock(state_->mutex);
    if (state_->requests.empty())
        return false;
    auto message = std::move(state_->requests.front());
    state_->requests.pop();
    request.id = message.id;
    request.chunkName = "@stride_websocket_" + std::to_string(message.id);
    request.source = std::move(message.source);
    return true;
}

bool WebSocketClient::TryPopRuntimeEvent(Message& message)
{
    std::lock_guard lock(state_->mutex);
    if (state_->runtimeEvents.empty())
        return false;

    message = std::move(state_->runtimeEvents.front());
    state_->runtimeEvents.pop();
    return true;
}

bool WebSocketClient::Connected() const noexcept
{
    return state_->connected.load(std::memory_order_acquire);
}

bool WebSocketClient::Send(const Message& message)
{
    if (!state_->socket || !state_->executor)
        return false;
    const auto result = state_->socket->SendAsync(
        *state_->executor, Serialize(message), false).Get();
    return result.Succeeded();
}

void SetActiveWebSocketClient(WebSocketClient* client) noexcept
{
    ActiveClient().store(client, std::memory_order_release);
}

void SendOutput(std::string text)
{
    auto* client = ActiveClient().load(std::memory_order_acquire);
    if (client == nullptr || !client->Connected())
        return;
    Message message;
    message.type = MessageType::Output;
    message.text = std::move(text);
    (void)client->Send(message);
}

void SendCompletion(const ExecutionResult& result)
{
    auto* client = ActiveClient().load(std::memory_order_acquire);
    if (client == nullptr || !client->Connected())
        return;
    Message message;
    message.type = MessageType::Complete;
    message.id = result.requestId;
    message.succeeded = result.status == ExecutionStatus::Succeeded;
    message.text = result.message;
    (void)client->Send(message);
}

}
