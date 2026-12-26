#pragma once

#include <Stride/Client/Functions.hpp>

#include <string_view>

namespace Stride::Bridge::Hooks {

struct NamecallHookRequest
{
    std::string_view method;
    Client::Functions::LuaCFunction handler = nullptr;
    Client::Functions::LuaContinuation continuation = nullptr;
};

bool RequestNamecallHook(NamecallHookRequest request);
bool InstallRequestedHooks(std::uintptr_t libBase, void* thread);

}
