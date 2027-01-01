#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>

#include <Winux/Winux.h>

#include <cmath>
#include <cstdint>
#include <limits>
#include <string>
#include <string_view>

namespace Stride::Bridge::Library {
namespace {

int ThrowInputError(void* L, std::string_view message)
{
    const std::uintptr_t libBase = GetLibBase();
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return Client::Runtime::kThrowErrorSentinel;
}

int ThrowBadArgument(void* L, std::string_view function, int index)
{
    return ThrowInputError(
        L,
        "bad argument #" + std::to_string(index) + " to '" +
            std::string(function) + "' (integer expected)");
}

bool TryReadInteger(void* L, int index, std::int32_t& value)
{
    double number = 0;
    if (!Client::Runtime::TryGetNumber(L, index, number) ||
        !std::isfinite(number) ||
        std::trunc(number) != number ||
        number < std::numeric_limits<std::int32_t>::min() ||
        number > std::numeric_limits<std::int32_t>::max())
    {
        return false;
    }

    value = static_cast<std::int32_t>(number);
    return true;
}

int ReturnInputResult(void* L, std::string_view function, const Winux::Result<void>& result)
{
    if (result.Failed())
    {
        return ThrowInputError(L, std::string(function) + ": " + result.Message());
    }
    return 0;
}

int SendMouseButton(
    void* L,
    std::string_view function,
    Winux::MouseButton button,
    bool isPressed)
{
    auto& input = Winux::Get<Winux::Input>();
    const auto result = isPressed ? input.PressButton(button) : input.ReleaseButton(button);
    return ReturnInputResult(L, function, result);
}

int ClickMouseButton(void* L, std::string_view function, Winux::MouseButton button)
{
    const auto result = Winux::Get<Winux::Input>().ClickButton(button);
    return ReturnInputResult(L, function, result);
}

int Mouse1Click(void* L)
{
    return ClickMouseButton(L, "mouse1click", Winux::MouseButton::Left);
}

int Mouse1Press(void* L)
{
    return SendMouseButton(L, "mouse1press", Winux::MouseButton::Left, true);
}

int Mouse1Release(void* L)
{
    return SendMouseButton(L, "mouse1release", Winux::MouseButton::Left, false);
}

int Mouse2Click(void* L)
{
    return ClickMouseButton(L, "mouse2click", Winux::MouseButton::Right);
}

int Mouse2Press(void* L)
{
    return SendMouseButton(L, "mouse2press", Winux::MouseButton::Right, true);
}

int Mouse2Release(void* L)
{
    return SendMouseButton(L, "mouse2release", Winux::MouseButton::Right, false);
}

int MouseMoveAbs(void* L)
{
    std::int32_t x = 0;
    std::int32_t y = 0;
    if (!TryReadInteger(L, 1, x))
    {
        return ThrowBadArgument(L, "mousemoveabs", 1);
    }
    if (!TryReadInteger(L, 2, y))
    {
        return ThrowBadArgument(L, "mousemoveabs", 2);
    }

    const auto result = Winux::Get<Winux::Input>().MoveMouse({ x, y });
    return ReturnInputResult(L, "mousemoveabs", result);
}

int MouseMoveRel(void* L)
{
    std::int32_t x = 0;
    std::int32_t y = 0;
    if (!TryReadInteger(L, 1, x))
    {
        return ThrowBadArgument(L, "mousemoverel", 1);
    }
    if (!TryReadInteger(L, 2, y))
    {
        return ThrowBadArgument(L, "mousemoverel", 2);
    }

    const auto result = Winux::Get<Winux::Input>().MoveMouseBy(
        x,
        y,
        Winux::MotionMode::Pixels);
    return ReturnInputResult(L, "mousemoverel", result);
}

int MouseScroll(void* L)
{
    std::int32_t vertical = 0;
    std::int32_t horizontal = 0;
    if (!TryReadInteger(L, 1, vertical))
    {
        return ThrowBadArgument(L, "mousescroll", 1);
    }
    if (Client::Runtime::GetTop(L) >= 2 && !TryReadInteger(L, 2, horizontal))
    {
        return ThrowBadArgument(L, "mousescroll", 2);
    }

    const auto result = Winux::Get<Winux::Input>().ScrollMouse(vertical, horizontal);
    return ReturnInputResult(L, "mousescroll", result);
}

bool TryConvertVirtualKey(std::int32_t keyCode, Winux::Key& key)
{
    if (keyCode >= 'A' && keyCode <= 'Z')
    {
        key = static_cast<Winux::Key>(
            static_cast<int>(Winux::Key::A) + keyCode - 'A');
        return true;
    }
    if (keyCode >= '0' && keyCode <= '9')
    {
        key = static_cast<Winux::Key>(
            static_cast<int>(Winux::Key::Digit0) + keyCode - '0');
        return true;
    }
    if (keyCode >= 0x70 && keyCode <= 0x7B)
    {
        key = static_cast<Winux::Key>(
            static_cast<int>(Winux::Key::F1) + keyCode - 0x70);
        return true;
    }

    switch (keyCode)
    {
    case 0x0D: key = Winux::Key::Enter; return true;
    case 0x1B: key = Winux::Key::Escape; return true;
    case 0x08: key = Winux::Key::Backspace; return true;
    case 0x09: key = Winux::Key::Tab; return true;
    case 0x20: key = Winux::Key::Space; return true;
    case 0x14: key = Winux::Key::CapsLock; return true;
    case 0x25: key = Winux::Key::Left; return true;
    case 0x27: key = Winux::Key::Right; return true;
    case 0x26: key = Winux::Key::Up; return true;
    case 0x28: key = Winux::Key::Down; return true;
    case 0x2D: key = Winux::Key::Insert; return true;
    case 0x2E: key = Winux::Key::Delete; return true;
    case 0x24: key = Winux::Key::Home; return true;
    case 0x23: key = Winux::Key::End; return true;
    case 0x21: key = Winux::Key::PageUp; return true;
    case 0x22: key = Winux::Key::PageDown; return true;
    case 0x10:
    case 0xA0: key = Winux::Key::LeftShift; return true;
    case 0xA1: key = Winux::Key::RightShift; return true;
    case 0x11:
    case 0xA2: key = Winux::Key::LeftControl; return true;
    case 0xA3: key = Winux::Key::RightControl; return true;
    case 0x12:
    case 0xA4: key = Winux::Key::LeftAlt; return true;
    case 0xA5: key = Winux::Key::RightAlt; return true;
    case 0x5B: key = Winux::Key::LeftSuper; return true;
    case 0x5C: key = Winux::Key::RightSuper; return true;
    case 0xBD: key = Winux::Key::Minus; return true;
    case 0xBB: key = Winux::Key::Equals; return true;
    case 0xDB: key = Winux::Key::LeftBracket; return true;
    case 0xDD: key = Winux::Key::RightBracket; return true;
    case 0xDC: key = Winux::Key::Backslash; return true;
    case 0xBA: key = Winux::Key::Semicolon; return true;
    case 0xDE: key = Winux::Key::Apostrophe; return true;
    case 0xC0: key = Winux::Key::Grave; return true;
    case 0xBC: key = Winux::Key::Comma; return true;
    case 0xBE: key = Winux::Key::Period; return true;
    case 0xBF: key = Winux::Key::Slash; return true;
    default: return false;
    }
}

int SendKey(void* L, std::string_view function, bool isPressed)
{
    std::int32_t keyCode = 0;
    if (!TryReadInteger(L, 1, keyCode))
    {
        return ThrowBadArgument(L, function, 1);
    }

    Winux::Key key{};
    if (!TryConvertVirtualKey(keyCode, key))
    {
        return ThrowInputError(L, std::string(function) + ": unsupported virtual key code");
    }

    auto& input = Winux::Get<Winux::Input>();
    const auto result = isPressed ? input.PressKey(key) : input.ReleaseKey(key);
    return ReturnInputResult(L, function, result);
}

int KeyPress(void* L)
{
    return SendKey(L, "keypress", true);
}

int KeyRelease(void* L)
{
    return SendKey(L, "keyrelease", false);
}

}

void RegisterInput(Execution::Environment& env)
{
    env.RegisterFunction("mouse1click", &Mouse1Click);
    env.RegisterFunction("mouse1press", &Mouse1Press);
    env.RegisterFunction("mouse1release", &Mouse1Release);
    env.RegisterFunction("mouse2click", &Mouse2Click);
    env.RegisterFunction("mouse2press", &Mouse2Press);
    env.RegisterFunction("mouse2release", &Mouse2Release);
    env.RegisterFunction("mousemoveabs", &MouseMoveAbs);
    env.RegisterFunction("mousemoverel", &MouseMoveRel);
    env.RegisterFunction("mousescroll", &MouseScroll);
    env.RegisterFunction("keypress", &KeyPress);
    env.RegisterFunction("keyrelease", &KeyRelease);
}

}
