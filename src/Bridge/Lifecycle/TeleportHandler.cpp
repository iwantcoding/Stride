#include <Stride/Bridge/Lifecycle/TeleportHandler.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <mutex>
#include <utility>

namespace Stride::Bridge::Lifecycle {
namespace {

std::mutex teleportCallbackMutex;
std::function<void()> teleportCallback;

void RunTeleportCallback()
{
    std::function<void()> callback;
    {
        std::lock_guard lock(teleportCallbackMutex);
        callback = teleportCallback;
    }

    if (callback)
        callback();
}

}

void SetTeleportCallback(std::function<void()> callback)
{
    std::lock_guard lock(teleportCallbackMutex);
    teleportCallback = std::move(callback);
}

void OnTeleport(const Protocol::Message& message)
{
    if (message.type != Protocol::MessageType::RuntimeEvent)
    {
        Diagnostics::Error("teleport: received an unexpected bridge message");
        return;
    }

    switch (message.runtimeEventKind)
    {
    case Protocol::RuntimeEventKind::EntireGameSwitched:
        Diagnostics::Info("teleport: game switched place ", message.previousPlaceId, " -> ", message.placeId,
                          " (universe ", message.previousUniverseId, " -> ", message.universeId, ")");
        RunTeleportCallback();
        break;
    case Protocol::RuntimeEventKind::PlaceIdSwitched:
        Diagnostics::Info("teleport: place switched ", message.previousPlaceId, " -> ", message.placeId,
                          " (universe ", message.universeId, ")");
        RunTeleportCallback();
        break;
    case Protocol::RuntimeEventKind::Unknown:
    default:
        Diagnostics::Debug("teleport: ignoring unknown runtime event kind");
        break;
    }
}

}