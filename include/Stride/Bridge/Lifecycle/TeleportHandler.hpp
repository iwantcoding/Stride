#pragma once

#include <Stride/Bridge/Protocol/Messages.hpp>

#include <functional>

namespace Stride::Bridge::Lifecycle {

void OnTeleport(const Protocol::Message& message);
void SetTeleportCallback(std::function<void()> callback);

}