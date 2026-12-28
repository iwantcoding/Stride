#include <Stride/Diagnostics/Logger.hpp>

#include <algorithm>
#include <atomic>
#include <cctype>
#include <cerrno>
#include <chrono>
#include <cstring>
#include <cstdlib>
#include <fcntl.h>
#include <iostream>
#include <mutex>
#include <spawn.h>
#include <string>
#include <sys/stat.h>
#include <thread>
#include <unistd.h>
#include <vector>

extern char** environ;

namespace Stride::Diagnostics {

namespace {

#ifdef NDEBUG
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
#endif

Level InitialLevel()
{
#ifndef NDEBUG
    return Level::Debug;
#else
    const char* env = std::getenv("STRIDE_LOG");
    return env != nullptr ? ParseLevel(env, Level::Error) : Level::Error;
#endif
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

std::atomic<bool>& ShowTerminalStorage()
{
    static std::atomic<bool> showTerminal{false};
    return showTerminal;
}

const std::string& SharedDebugDirectory()
{
    static const std::string directory =
        "/tmp/stride_debug_" + std::to_string(static_cast<unsigned long>(getuid()));
    return directory;
}

const std::string& SharedDebugFifo()
{
    static const std::string fifo = SharedDebugDirectory() + "/logs";
    return fifo;
}

const std::string& SharedDebugEnabledFile()
{
    static const std::string enabledFile = SharedDebugDirectory() + "/enabled";
    return enabledFile;
}

struct TerminalOutput
{
    std::string directory;
    std::string fifo;
    bool attempted = false;
};

TerminalOutput& TerminalStorage()
{
    static TerminalOutput terminal;
    return terminal;
}

bool LaunchTerminal(const std::string& fifo)
{
    const std::vector<std::vector<std::string>> commands{
        {"xterm", "-title", "Stride Debug Console", "-e", "tail", "-f", fifo},
        {"gnome-terminal", "--title=Stride Debug Console", "--", "tail", "-f", fifo},
        {"konsole", "-e", "tail", "-f", fifo},
        {"x-terminal-emulator", "-e", "tail", "-f", fifo},
    };

    for (const auto& command : commands)
    {
        std::vector<char*> arguments;
        arguments.reserve(command.size() + 1);
        for (const auto& argument : command)
        {
            arguments.push_back(const_cast<char*>(argument.c_str()));
        }
        arguments.push_back(nullptr);

        std::vector<char*> childEnvironment;
        for (char** entry = environ; entry != nullptr && *entry != nullptr; ++entry)
        {
            const std::string_view variable{*entry};
            if (variable.starts_with("LD_PRELOAD=") ||
                variable.starts_with("LD_LIBRARY_PATH=") ||
                variable.starts_with("LD_AUDIT="))
            {
                continue;
            }
            childEnvironment.push_back(*entry);
        }
        childEnvironment.push_back(nullptr);

        pid_t process = 0;
        if (posix_spawnp(
                &process,
                arguments[0],
                nullptr,
                nullptr,
                arguments.data(),
                childEnvironment.data()) == 0)
        {
            for (int attempt = 0; attempt < 60; ++attempt)
            {
                const int writeFd = open(fifo.c_str(), O_WRONLY | O_NONBLOCK | O_CLOEXEC);
                if (writeFd >= 0)
                {
                    const int readFd = open(fifo.c_str(), O_RDONLY | O_NONBLOCK | O_CLOEXEC);
                    close(writeFd);
                    if (readFd >= 0)
                    {
                        close(readFd);
                        return true;
                    }
                    break;
                }

                if (errno != ENXIO)
                {
                    break;
                }
                std::this_thread::sleep_for(std::chrono::milliseconds{50});
            }
        }
    }
    return false;
}

bool EnsureSharedDirectory()
{
    const auto& directory = SharedDebugDirectory();
    if (mkdir(directory.c_str(), 0700) != 0 && errno != EEXIST)
    {
        std::clog << "[Stride][ERROR] unable to create debug console directory: "
                  << std::strerror(errno) << '\n';
        return false;
    }

    struct stat info
    {
    };
    if (lstat(directory.c_str(), &info) != 0 || !S_ISDIR(info.st_mode) ||
        info.st_uid != getuid() || (info.st_mode & 0077) != 0)
    {
        std::clog << "[Stride][ERROR] debug console directory is not private to this user\n";
        return false;
    }
    return true;
}

bool InitializeTerminal(TerminalOutput& terminal)
{
    if (!EnsureSharedDirectory())
    {
        return false;
    }

    terminal.directory = SharedDebugDirectory();
    terminal.fifo = SharedDebugFifo();
    if (mkfifo(terminal.fifo.c_str(), 0600) != 0 && errno != EEXIST)
    {
        std::clog << "[Stride][ERROR] unable to create debug console FIFO: "
                  << std::strerror(errno) << '\n';
        return false;
    }

    struct stat fifoInfo
    {
    };
    if (lstat(terminal.fifo.c_str(), &fifoInfo) != 0 || !S_ISFIFO(fifoInfo.st_mode) ||
        fifoInfo.st_uid != getuid())
    {
        std::clog << "[Stride][ERROR] debug console path is not a private FIFO\n";
        return false;
    }

    const int existingWriter = open(terminal.fifo.c_str(), O_WRONLY | O_NONBLOCK | O_CLOEXEC);
    if (existingWriter >= 0)
    {
        close(existingWriter);
        return true;
    }
    if (errno != ENXIO)
    {
        std::clog << "[Stride][ERROR] unable to connect to debug console FIFO: "
                  << std::strerror(errno) << '\n';
        return false;
    }

    if (!LaunchTerminal(terminal.fifo))
    {
        std::clog << "[Stride][ERROR] no terminal emulator opened the debug log FIFO\n";
        return false;
    }
    return true;
}

void WriteTerminal(std::string_view line)
{
    auto& terminal = TerminalStorage();
    if (ShowTerminalStorage().load() && !terminal.attempted)
    {
        terminal.attempted = true;
        if (!InitializeTerminal(terminal))
        {
            return;
        }
    }

    const bool enabled = ShowTerminalStorage().load() ||
                         access(SharedDebugEnabledFile().c_str(), F_OK) == 0;
    if (!enabled)
    {
        return;
    }

    const int writeFd = open(SharedDebugFifo().c_str(), O_WRONLY | O_NONBLOCK | O_CLOEXEC);
    if (writeFd < 0)
    {
        return;
    }

    const int readFd = open(SharedDebugFifo().c_str(), O_RDONLY | O_NONBLOCK | O_CLOEXEC);
    if (readFd < 0)
    {
        close(writeFd);
        return;
    }

    std::size_t written = 0;
    while (written < line.size())
    {
        const ssize_t result = write(writeFd, line.data() + written, line.size() - written);
        if (result > 0)
        {
            written += static_cast<std::size_t>(result);
            continue;
        }
        if (result < 0 && errno == EINTR)
        {
            continue;
        }

        std::clog << "[Stride][ERROR] debug console stopped accepting logs: "
                  << (result < 0 ? std::strerror(errno) : "zero-length write") << '\n';
        close(readFd);
        close(writeFd);
        return;
    }
    close(readFd);
    close(writeFd);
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
#ifndef NDEBUG
    (void)level;
    LevelStorage().store(static_cast<int>(Level::Debug));
#else
    LevelStorage().store(static_cast<int>(level));
#endif
}

Level CurrentLevel()
{
#ifndef NDEBUG
    return Level::Debug;
#else
    return static_cast<Level>(LevelStorage().load());
#endif
}

bool Enabled(Level level)
{
#ifndef NDEBUG
    return level != Level::Off;
#else
    return level != Level::Off && static_cast<int>(level) <= LevelStorage().load();
#endif
}

void SetShowTerminal(bool showTerminal)
{
    ShowTerminalStorage().store(showTerminal);
    if (!showTerminal)
    {
        unlink(SharedDebugEnabledFile().c_str());
        return;
    }

    if (EnsureSharedDirectory())
    {
        const int enabledFd =
            open(SharedDebugEnabledFile().c_str(), O_CREAT | O_WRONLY | O_CLOEXEC, 0600);
        if (enabledFd >= 0)
        {
            close(enabledFd);
        }
        else
        {
            std::clog << "[Stride][ERROR] unable to enable shared debug console: "
                      << std::strerror(errno) << '\n';
        }
    }

    Write(Level::Info, "debug terminal enabled");
}

void Write(Level level, std::string_view message)
{
    std::lock_guard<std::mutex> lock(WriteMutex());
    const std::string line = Join("[Stride][", Tag(level), "] ", message, '\n');
    std::clog << line << std::flush;
    if (ShowTerminalStorage().load() ||
        access(SharedDebugEnabledFile().c_str(), F_OK) == 0)
    {
        WriteTerminal(line);
    }
}

std::string Hex(std::uintptr_t value)
{
    std::ostringstream out;
    out << "0x" << std::hex << value;
    return out.str();
}

}
