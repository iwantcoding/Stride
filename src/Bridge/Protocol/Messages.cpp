#include <Stride/Bridge/Protocol/Messages.hpp>

#include <Nlohmann/Json.h>

#include <utility>

namespace Stride::Bridge::Protocol {
namespace {

const char* TypeName(MessageType type)
{
    switch (type)
    {
    case MessageType::Hello: return "hello";
    case MessageType::Ready: return "ready";
    case MessageType::Execute: return "execute";
    case MessageType::RuntimeEvent: return "runtime_event";
    case MessageType::Output: return "output";
    case MessageType::Complete: return "complete";
    case MessageType::Error: return "error";
    case MessageType::Unknown: return "unknown";
    }
    return "unknown";
}

MessageType ParseType(const std::string& type)
{
    if (type == "hello") return MessageType::Hello;
    if (type == "ready") return MessageType::Ready;
    if (type == "execute") return MessageType::Execute;
    if (type == "runtime_event") return MessageType::RuntimeEvent;
    if (type == "output") return MessageType::Output;
    if (type == "complete") return MessageType::Complete;
    if (type == "error") return MessageType::Error;
    return MessageType::Unknown;
}

const char* EventKindName(RuntimeEventKind kind)
{
    switch (kind)
    {
    case RuntimeEventKind::EntireGameSwitched: return "entire_game_switched";
    case RuntimeEventKind::PlaceIdSwitched: return "place_id_switched";
    case RuntimeEventKind::Unknown: return "unknown";
    }
    return "unknown";
}

RuntimeEventKind ParseEventKind(const std::string& kind)
{
    if (kind == "entire_game_switched") return RuntimeEventKind::EntireGameSwitched;
    if (kind == "place_id_switched") return RuntimeEventKind::PlaceIdSwitched;
    return RuntimeEventKind::Unknown;
}

bool ReadUnsigned(const nlohmann::json& value, const char* name, std::uint64_t& result)
{
    if (!value.contains(name))
        return false;

    const auto& field = value[name];
    if (field.is_number_unsigned())
    {
        result = field.get<std::uint64_t>();
        return true;
    }
    if (field.is_number_integer())
    {
        const auto signedValue = field.get<std::int64_t>();
        if (signedValue < 0)
            return false;
        result = static_cast<std::uint64_t>(signedValue);
        return true;
    }
    return false;
}

}

std::string Serialize(const Message& message)
{
    nlohmann::json value{
        {"type", TypeName(message.type)},
        {"id", message.id},
        {"text", message.text},
        {"succeeded", message.succeeded},
    };
    if (message.type == MessageType::RuntimeEvent)
    {
        value["runtimeEventKind"] = EventKindName(message.runtimeEventKind);
        value["previousPlaceId"] = message.previousPlaceId;
        value["placeId"] = message.placeId;
        value["previousUniverseId"] = message.previousUniverseId;
        value["universeId"] = message.universeId;
    }
    if (!message.token.empty()) value["token"] = message.token;
    if (!message.source.empty()) value["source"] = message.source;

    // luau sometimes has invalid output so we need to do this to not crash
    return value.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace);
}

bool Parse(std::string_view text, Message& message)
{
    try
    {
        const auto value = nlohmann::json::parse(text);
        if (!value.is_object() || !value.contains("type") || !value["type"].is_string())
            return false;

        Message parsed;
        parsed.type = ParseType(value["type"].get<std::string>());
        if (parsed.type == MessageType::Unknown)
            return false;
        if (value.contains("id") && value["id"].is_number_unsigned())
            parsed.id = value["id"].get<std::uint64_t>();
        else if (value.contains("id") && value["id"].is_number_integer())
            parsed.id = static_cast<std::uint64_t>(value["id"].get<std::int64_t>());
        if (parsed.type == MessageType::RuntimeEvent)
        {
            if (!value.contains("runtimeEventKind") ||
                !value["runtimeEventKind"].is_string() ||
                !ReadUnsigned(value, "previousPlaceId", parsed.previousPlaceId) ||
                !ReadUnsigned(value, "placeId", parsed.placeId) ||
                !ReadUnsigned(value, "previousUniverseId", parsed.previousUniverseId) ||
                !ReadUnsigned(value, "universeId", parsed.universeId))
                return false;
            parsed.runtimeEventKind =
                ParseEventKind(value["runtimeEventKind"].get<std::string>());
            if (parsed.runtimeEventKind == RuntimeEventKind::Unknown)
                return false;
        }
        if (value.contains("token") && value["token"].is_string())
            parsed.token = value["token"].get<std::string>();
        if (value.contains("source") && value["source"].is_string())
            parsed.source = value["source"].get<std::string>();
        if (value.contains("text") && value["text"].is_string())
            parsed.text = value["text"].get<std::string>();
        if (value.contains("succeeded") && value["succeeded"].is_boolean())
            parsed.succeeded = value["succeeded"].get<bool>();
        message = std::move(parsed);
        return true;
    }
    catch (...)
    {
        return false;
    }
}

}
