#include <Stride/Bridge/Library/Debug.hpp>

#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <limits>

namespace Stride::Bridge::Library::DebugDetail {

namespace {

template <typename T>
T ReadDebugField(const std::byte* base, std::uintptr_t offset) noexcept
{
    T value{};
    std::memcpy(&value, base + offset, sizeof(T));
    return value;
}

}

int DebugGetInfo(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (Client::Runtime::GetTop(L) < 1)
    {
        return ThrowDebugError(libBase, L, "bad argument #1 to 'debug.getinfo' (function or level expected)");
    }

    alignas(8) std::array<std::byte, Client::Offsets::LuaDebug::StructSize> ar{};
    std::int32_t arg1Type = 0;
    if (!Client::Runtime::TryGetValueType(L, 1, arg1Type))
    {
        return ThrowDebugError(libBase, L, "bad argument #1 to 'debug.getinfo' (function or level expected)");
    }

    int infoStatus = 0;
    bool pushedFunc = false;

    if (arg1Type == Client::Offsets::TValue::Function)
    {
        Client::Runtime::PushValue(libBase, L, 1);
        infoStatus = Client::Runtime::GetInfo(libBase, L, -1, "slnauf", ar.data());
        if (infoStatus != 0)
        {
            // f pushed the function on top, remove the duplicate we pushed below it
            Client::Runtime::Remove(L, -2);
            pushedFunc = true;
        }
        else
        {
            Client::Runtime::Pop(L, 1);
        }
    }
    else
    {
        double rawLevel = 0.0;
        if (!Client::Runtime::TryGetNumber(L, 1, rawLevel) ||
            !std::isfinite(rawLevel) ||
            rawLevel < 0.0 ||
            rawLevel > static_cast<double>((std::numeric_limits<int>::max)()) ||
            std::floor(rawLevel) != rawLevel)
        {
            return ThrowDebugError(libBase, L, "bad argument #1 to 'debug.getinfo' (invalid level)");
        }

        const int level = static_cast<int>(rawLevel);
        infoStatus = Client::Runtime::GetInfo(libBase, L, level, "slnauf", ar.data());
        pushedFunc = (infoStatus != 0);
    }

    if (infoStatus == 0)
    {
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }

    Client::Runtime::CreateTable(libBase, L, 0, 10);

    const auto* const raw = ar.data();
    const char* const rawSource = ReadDebugField<const char*>(raw, Client::Offsets::LuaDebug::Source);
    const char* const source = rawSource != nullptr ? rawSource : "";
    Client::Runtime::PushLString(libBase, L, source, std::strlen(source));
    Client::Runtime::SetField(libBase, L, -2, "source");

    const char* const rawShortSrc = ReadDebugField<const char*>(raw, Client::Offsets::LuaDebug::ShortSrc);
    const char* const shortSrc = rawShortSrc != nullptr ? rawShortSrc : "";
    Client::Runtime::PushLString(libBase, L, shortSrc, std::strlen(shortSrc));
    Client::Runtime::SetField(libBase, L, -2, "short_src");

    const char* const rawWhat = ReadDebugField<const char*>(raw, Client::Offsets::LuaDebug::What);
    const char* const what = rawWhat != nullptr ? rawWhat : "";
    Client::Runtime::PushLString(libBase, L, what, std::strlen(what));
    Client::Runtime::SetField(libBase, L, -2, "what");

    const auto currentLine = ReadDebugField<std::int32_t>(raw, Client::Offsets::LuaDebug::CurrentLine);
    Client::Runtime::PushNumber(L, static_cast<double>(currentLine));
    Client::Runtime::SetField(libBase, L, -2, "currentline");

    const auto nUpvals = ReadDebugField<std::uint8_t>(raw, Client::Offsets::LuaDebug::NUpvals);
    Client::Runtime::PushNumber(L, static_cast<double>(nUpvals));
    Client::Runtime::SetField(libBase, L, -2, "nups");

    const auto nParams = ReadDebugField<std::uint8_t>(raw, Client::Offsets::LuaDebug::NParams);
    Client::Runtime::PushNumber(L, static_cast<double>(nParams));
    Client::Runtime::SetField(libBase, L, -2, "numparams");

    const auto isVararg = ReadDebugField<std::uint8_t>(raw, Client::Offsets::LuaDebug::IsVararg);
    Client::Runtime::PushNumber(L, static_cast<double>(isVararg));
    Client::Runtime::SetField(libBase, L, -2, "is_vararg");

    const char* const name = ReadDebugField<const char*>(raw, Client::Offsets::LuaDebug::Name);
    if (name != nullptr)
    {
        Client::Runtime::PushLString(libBase, L, name, std::strlen(name));
        Client::Runtime::SetField(libBase, L, -2, "name");
    }

    if (pushedFunc)
    {
        Client::Runtime::PushValue(libBase, L, -2);
        Client::Runtime::SetField(libBase, L, -2, "func");
        Client::Runtime::Remove(L, -2);
    }

    return 1;
}

}
