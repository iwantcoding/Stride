#pragma once

#include <cstdint>
#include <string_view>

namespace Stride::Bridge::Library {

class ScopedScriptableOverride
{
public:
    ScopedScriptableOverride(std::uintptr_t instance, std::string_view propName) noexcept;
    ~ScopedScriptableOverride() noexcept;

    ScopedScriptableOverride(const ScopedScriptableOverride&) = delete;
    ScopedScriptableOverride& operator=(const ScopedScriptableOverride&) = delete;

private:
    std::uint8_t* flags_ = nullptr;
    bool previous_ = false;
};

bool HasInstanceScriptableOverride(std::uintptr_t instance, std::string_view propName) noexcept;

}
