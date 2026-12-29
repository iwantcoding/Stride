#pragma once

#include <cstdint>
#include <string>
#include <string_view>

namespace Stride::Bridge::Protocol {

enum class MessageType
{
    Unknown,
    Hello,
    Ready,
    Execute,
    Output,
    Complete,
    Error
};

struct Message
{
    MessageType type = MessageType::Unknown;
    std::uint64_t id = 0;
    std::string token;
    std::string source;
    std::string text;
    bool succeeded = false;
};

std::string Serialize(const Message& message);
bool Parse(std::string_view text, Message& message);

}
