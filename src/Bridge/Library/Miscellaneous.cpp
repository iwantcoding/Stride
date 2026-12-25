#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <Winux/Winux.h>

#include <cstddef>
#include <span>
#include <string>
#include <string_view>

namespace Stride::Bridge::Library {

namespace {

constexpr std::string_view kExecutorName = "Stride";
constexpr std::string_view kExecutorVersion = "0.1.0";
constexpr std::string_view kClipboardMimeType = "text/plain;charset=utf-8";

int ReturnFailure(std::uintptr_t libBase, void* L, const std::string& message)
{
    Client::Runtime::PushNil(libBase, L);
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return 2;
}

int IdentifyExecutor(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    Client::Runtime::PushLString(libBase, L, kExecutorName.data(), kExecutorName.size());
    Client::Runtime::PushLString(libBase, L, kExecutorVersion.data(), kExecutorVersion.size());
    return 2;
}

int SetClipboard(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::size_t textLength = 0;
    const char* text = Client::Runtime::ToLString(libBase, L, 1, &textLength);
    if (text == nullptr)
    {
        return ReturnFailure(libBase, L, "bad argument #1 to 'setclipboard' (string expected)");
    }

    const std::span<const char> textSpan{text, textLength};
    const auto result = Winux::Get<Winux::System>().SetClipboardData(
        kClipboardMimeType,
        std::as_bytes(textSpan));
    if (result.Failed())
    {
        return ReturnFailure(libBase, L, "setclipboard: " + result.Message());
    }
    return 0;
}

}

void RegisterMiscellaneous(Execution::Environment& env)
{
    env.RegisterFunction("identifyexecutor", &IdentifyExecutor);

    env.RegisterFunction("setclipboard", &SetClipboard);
    env.RegisterFunction("toclipboard", &SetClipboard);
}

}
