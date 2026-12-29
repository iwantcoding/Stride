#pragma once

#include <cstdint>
#include <string>
#include <string_view>

namespace Stride::Bridge::Protocol {

enum class RuntimeEventKind
{
    Unknown,
    EntireGameSwitched,
    PlaceIdSwitched
};

enum class MessageType
{
    Unknown,
    Hello,
    Ready,
    Execute,
    RuntimeEvent,
    Output,
    Complete,
    Error
};

struct Message
{
    MessageType type = MessageType::Unknown;
    std::uint64_t id = 0;
    RuntimeEventKind runtimeEventKind = RuntimeEventKind::Unknown;
    std::uint64_t previousPlaceId = 0;
    std::uint64_t placeId = 0;
    std::uint64_t previousUniverseId = 0;
    std::uint64_t universeId = 0;
    std::string token;
    std::string source;
    std::string text;
    bool succeeded = false;
};

std::string Serialize(const Message& message);
bool Parse(std::string_view text, Message& message);

}
