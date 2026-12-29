#include <Stride/App/Bridge/BridgeConnection.hpp>

#include <Stride/Diagnostics/Logger.hpp>

#include <Winux/Winux.h>

#include <atomic>
#include <mutex>
#include <queue>
#include <random>
#include <utility>

namespace Stride::App {

struct BridgeConnection::State
{
    Winux::Core::Threading::BackgroundExecutor executor{2};
    std::unique_ptr<Winux::WebSocketServer> server;
    mutable std::mutex mutex;
    std::vector<Bridge::Protocol::Message> messages;
    std::queue<Bridge::Protocol::Message> pendingRuntimeEvents;
    Winux::WebSocketClientId clientId;
    std::string token;
    std::string address;
    std::atomic<bool> connected{false};
};

BridgeConnection::BridgeConnection()
    : state_(std::make_unique<State>())
{
}

BridgeConnection::~BridgeConnection()
{
    Stop();
}

bool BridgeConnection::Start()
{
    if (state_->server)
        return true;

    std::random_device random;
    std::uniform_int_distribution<unsigned int> portDistribution(24000, 54000);
    std::uniform_int_distribution<unsigned int> tokenDistribution(0, 15);
    static constexpr char digits[] = "0123456789abcdef";
    state_->token.clear();
    for (int i = 0; i < 64; ++i)
        state_->token.push_back(digits[tokenDistribution(random)]);

    for (int attempt = 0; attempt < 12; ++attempt)
    {
        Winux::WebSocketServerOptions options;
        options.host = "127.0.0.1";
        options.port = static_cast<std::uint16_t>(portDistribution(random));
        options.maxConnections = 4;
        auto created = Winux::Get<Winux::WebSocket>().CreateServer(std::move(options));
        if (created.Failed())
            continue;

        auto server = std::move(created).Value();
        server->SetHandler([this](const Winux::WebSocketClientId& clientId,
                                  const Winux::WebSocketEvent& event) {
            if (event.type == Winux::WebSocketEventType::Close ||
                event.type == Winux::WebSocketEventType::Error)
            {
                bool wasActive = false;
                {
                    std::lock_guard lock(state_->mutex);
                    wasActive = state_->clientId == clientId;
                    if (wasActive)
                        state_->clientId.clear();
                }
                if (wasActive)
                    state_->connected.store(false, std::memory_order_release);
                return;
            }
            if (event.type != Winux::WebSocketEventType::Message || event.binary)
                return;

            Bridge::Protocol::Message message;
            if (!Bridge::Protocol::Parse(event.data, message))
                return;

            if (message.type == Bridge::Protocol::MessageType::Hello)
            {
                if (message.token != state_->token)
                    return;
                std::queue<Bridge::Protocol::Message> pendingRuntimeEvents;
                {
                    std::lock_guard lock(state_->mutex);
                    state_->clientId = clientId;
                    state_->messages.push_back({.type = Bridge::Protocol::MessageType::Ready});
                    state_->connected.store(true, std::memory_order_release);
                    pendingRuntimeEvents.swap(state_->pendingRuntimeEvents);
                }
                auto ready = Bridge::Protocol::Serialize(
                    {.type = Bridge::Protocol::MessageType::Ready});
                (void)state_->server->SendAsync(state_->executor, clientId, std::move(ready)).Get();
                while (!pendingRuntimeEvents.empty())
                {
                    const auto pendingEvent =
                        Bridge::Protocol::Serialize(pendingRuntimeEvents.front());
                    pendingRuntimeEvents.pop();
                    const auto sent = state_->server->SendAsync(
                        state_->executor, clientId, pendingEvent).Get();
                    if (sent.Failed())
                        Diagnostics::Error(
                            "app: could not forward a queued runtime event: ", sent.Message());
                }
                return;
            }

            {
                std::lock_guard lock(state_->mutex);
                const bool isActive = state_->clientId == clientId;
                if (isActive &&
                    (message.type == Bridge::Protocol::MessageType::Output ||
                     message.type == Bridge::Protocol::MessageType::Complete ||
                     message.type == Bridge::Protocol::MessageType::Error))
                    state_->messages.push_back(std::move(message));
            }
        });

        if (server->StartAsync(state_->executor).Get().Failed())
            continue;
        state_->address = "ws://127.0.0.1:" + std::to_string(server->GetPort());
        state_->server = std::move(server);
        return true;
    }
    return false;
}

void BridgeConnection::Stop()
{
    if (!state_ || !state_->server)
        return;
    state_->connected.store(false, std::memory_order_release);
    (void)state_->server->StopAsync(state_->executor).Get();
    state_->server.reset();
}

bool BridgeConnection::Connected() const noexcept
{
    return state_->connected.load(std::memory_order_acquire);
}

std::string BridgeConnection::Address() const
{
    return state_->address;
}

std::string BridgeConnection::Token() const
{
    return state_->token;
}

bool BridgeConnection::SendExecute(std::uint64_t id, const std::string& source)
{
    if (!Connected())
        return false;
    Winux::WebSocketClientId clientId;
    {
        std::lock_guard lock(state_->mutex);
        clientId = state_->clientId;
    }
    Bridge::Protocol::Message message;
    message.type = Bridge::Protocol::MessageType::Execute;
    message.id = id;
    message.source = source;
    const auto sent = state_->server->SendAsync(
        state_->executor, clientId, Bridge::Protocol::Serialize(message)).Get();
    return sent.Succeeded();
}

bool BridgeConnection::SendRuntimeEvent(const Stride::Runtime::RuntimeEvent& runtimeEvent)
{
    Bridge::Protocol::Message message;
    message.type = Bridge::Protocol::MessageType::RuntimeEvent;
    switch (runtimeEvent.type)
    {
    case Stride::Runtime::RuntimeEventEntireGameSwitched:
        message.runtimeEventKind = Bridge::Protocol::RuntimeEventKind::EntireGameSwitched;
        break;
    case Stride::Runtime::RuntimeEventPlaceIdSwitched:
        message.runtimeEventKind = Bridge::Protocol::RuntimeEventKind::PlaceIdSwitched;
        break;
    default:
        return false;
    }
    message.previousPlaceId = runtimeEvent.previousPlaceId;
    message.placeId = runtimeEvent.placeId;
    message.previousUniverseId = runtimeEvent.previousUniverseId;
    message.universeId = runtimeEvent.universeId;
    Winux::WebSocketClientId clientId;
    {
        std::lock_guard lock(state_->mutex);
        if (!state_->connected.load(std::memory_order_acquire))
        {
            state_->pendingRuntimeEvents.push(std::move(message));
            return true;
        }
        clientId = state_->clientId;
    }
    const auto sent = state_->server->SendAsync(
        state_->executor, clientId, Bridge::Protocol::Serialize(message)).Get();
    return sent.Succeeded();
}

std::vector<Bridge::Protocol::Message> BridgeConnection::DrainMessages()
{
    std::lock_guard lock(state_->mutex);
    std::vector<Bridge::Protocol::Message> messages;
    messages.swap(state_->messages);
    return messages;
}

}
