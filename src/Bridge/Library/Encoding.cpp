#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>

#include <cstddef>
#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

namespace Stride::Bridge::Library {
namespace {

constexpr std::string_view kBase64Alphabet =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

int ReturnFailure(std::uintptr_t libBase, void* L, std::string_view message)
{
    Client::Runtime::PushNil(libBase, L);
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return 2;
}

bool ReadString(std::uintptr_t libBase, void* L, std::string_view function, std::string& value)
{
    std::size_t length = 0;
    const char* data = Client::Runtime::ToLString(libBase, L, 1, &length);
    if (data == nullptr)
    {
        ReturnFailure(libBase, L, std::string("bad argument #1 to '") +
            std::string(function) + "' (string expected)");
        return false;
    }
    value.assign(data, length);
    return true;
}

int Base64Encode(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string input;
    if (!ReadString(libBase, L, "base64encode", input))
    {
        return 2;
    }

    std::string output;
    output.reserve(((input.size() + 2) / 3) * 4);
    for (std::size_t i = 0; i < input.size(); i += 3)
    {
        const auto first = static_cast<std::uint8_t>(input[i]);
        const auto second = i + 1 < input.size()
            ? static_cast<std::uint8_t>(input[i + 1]) : 0;
        const auto third = i + 2 < input.size()
            ? static_cast<std::uint8_t>(input[i + 2]) : 0;

        output.push_back(kBase64Alphabet[first >> 2]);
        output.push_back(kBase64Alphabet[((first & 0x03) << 4) | (second >> 4)]);
        output.push_back(i + 1 < input.size()
            ? kBase64Alphabet[((second & 0x0f) << 2) | (third >> 6)] : '=');
        output.push_back(i + 2 < input.size()
            ? kBase64Alphabet[third & 0x3f] : '=');
    }

    Client::Runtime::PushLString(libBase, L, output.data(), output.size());
    return 1;
}

int DecodeValue(unsigned char value)
{
    const auto position = kBase64Alphabet.find(static_cast<char>(value));
    return position == std::string_view::npos ? -1 : static_cast<int>(position);
}

int Base64Decode(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string input;
    if (!ReadString(libBase, L, "base64decode", input))
    {
        return 2;
    }

    if (input.size() % 4 != 0)
    {
        return ReturnFailure(libBase, L, "base64decode: invalid Base64 length");
    }

    std::string output;
    output.reserve((input.size() / 4) * 3);
    for (std::size_t i = 0; i < input.size(); i += 4)
    {
        const bool lastBlock = i + 4 == input.size();
        const int first = DecodeValue(static_cast<unsigned char>(input[i]));
        const int second = DecodeValue(static_cast<unsigned char>(input[i + 1]));
        const bool hasThird = input[i + 2] != '=';
        const bool hasFourth = input[i + 3] != '=';
        const int third = hasThird ? DecodeValue(static_cast<unsigned char>(input[i + 2])) : 0;
        const int fourth = hasFourth ? DecodeValue(static_cast<unsigned char>(input[i + 3])) : 0;

        if (first < 0 || second < 0 ||
            (hasThird && third < 0) || (hasFourth && fourth < 0) ||
            (!hasThird && hasFourth) || (!lastBlock && (!hasThird || !hasFourth)) ||
            (!hasThird && (second & 0x0f) != 0) ||
            (!hasFourth && hasThird && (third & 0x03) != 0))
        {
            return ReturnFailure(libBase, L, "base64decode: invalid Base64 data");
        }

        output.push_back(static_cast<char>((first << 2) | (second >> 4)));
        if (hasThird)
        {
            output.push_back(static_cast<char>((second << 4) | (third >> 2)));
        }
        if (hasFourth)
        {
            output.push_back(static_cast<char>((third << 6) | fourth));
        }
    }

    Client::Runtime::PushLString(libBase, L, output.data(), output.size());
    return 1;
}

}

void RegisterEncoding(Execution::Environment& env)
{
    env.RegisterFunction("base64encode", &Base64Encode);
    env.RegisterFunction("base64decode", &Base64Decode);
}

}
