#pragma once

#include <cstdint>
#include <sstream>
#include <string>
#include <string_view>
#include <utility>

namespace Stride::Diagnostics {

enum class Level : int
{
    Off = 0,
    Error = 1,
    Info = 2,
    Debug = 3,
};

void SetLevel(Level level);
Level CurrentLevel();
bool Enabled(Level level);
void SetShowTerminal(bool showTerminal);
void Write(Level level, std::string_view message);
std::string Hex(std::uintptr_t value);

template <typename... Args>
std::string Join(Args&&... args)
{
    std::ostringstream out;
    (out << ... << std::forward<Args>(args));
    return out.str();
}

template <typename... Args>
void Error(Args&&... args)
{
    if (Enabled(Level::Error))
    {
        Write(Level::Error, Join(std::forward<Args>(args)...));
    }
}

template <typename... Args>
void Info(Args&&... args)
{
    if (Enabled(Level::Info))
    {
        Write(Level::Info, Join(std::forward<Args>(args)...));
    }
}

template <typename... Args>
void Debug(Args&&... args)
{
    if (Enabled(Level::Debug))
    {
        Write(Level::Debug, Join(std::forward<Args>(args)...));
    }
}

}
