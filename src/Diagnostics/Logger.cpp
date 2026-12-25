#include <Stride/Diagnostics/Logger.hpp>

#include <algorithm>
#include <atomic>
#include <cctype>
#include <cstdlib>
#include <iostream>
#include <mutex>

namespace Stride::Diagnostics {

namespace {

Level ParseLevel(std::string value, Level fallback)
{
    std::transform(value.begin(), value.end(), value.begin(), [](unsigned char c) {
        return static_cast<char>(std::tolower(c));
    });

    if (value == "off" || value == "0")
    {
        return Level::Off;
    }
    if (value == "error" || value == "1")
    {
        return Level::Error;
    }
    if (value == "info" || value == "2")
    {
        return Level::Info;
    }
    if (value == "debug" || value == "3")
    {
        return Level::Debug;
    }
    return fallback;
}

Level InitialLevel()
{
    const char* env = std::getenv("STRIDE_LOG");
    return env != nullptr ? ParseLevel(env, Level::Error) : Level::Error;
}

std::atomic<int>& LevelStorage()
{
    static std::atomic<int> level{static_cast<int>(InitialLevel())};
    return level;
}

std::mutex& WriteMutex()
{
    static std::mutex mutex;
    return mutex;
}

const char* Tag(Level level)
{
    switch (level)
    {
    case Level::Error:
        return "ERROR";
    case Level::Info:
        return "INFO";
    case Level::Debug:
        return "DEBUG";
    case Level::Off:
        break;
    }
    return "LOG";
}

}

void SetLevel(Level level)
{
    LevelStorage().store(static_cast<int>(level));
}

Level CurrentLevel()
{
    return static_cast<Level>(LevelStorage().load());
}

bool Enabled(Level level)
{
    return level != Level::Off && static_cast<int>(level) <= LevelStorage().load();
}

void Write(Level level, std::string_view message)
{
    std::lock_guard<std::mutex> lock(WriteMutex());
    std::clog << "[Stride][" << Tag(level) << "] " << message << '\n';
}

std::string Hex(std::uintptr_t value)
{
    std::ostringstream out;
    out << "0x" << std::hex << value;
    return out.str();
}

}
