#include <Stride/Diagnostics/CrashHandler.hpp>

#include <array>
#include <atomic>
#include <csignal>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <execinfo.h>
#include <fcntl.h>
#include <sys/syscall.h>
#include <ucontext.h>
#include <unistd.h>

namespace Stride::Diagnostics {
namespace {

constexpr std::array<int, 5> kCrashSignals = {
    SIGSEGV,
    SIGABRT,
    SIGBUS,
    SIGFPE,
    SIGILL,
};

struct CrashState
{
    std::atomic<std::uintptr_t> libBase{0};
    std::atomic<std::uintptr_t> codeBase{0};
    std::atomic<std::size_t> codeSize{0};
    std::array<char, 512> crashLogPath{};
    bool hasCrashLogPath = false;
    std::array<struct sigaction, kCrashSignals.size()> previousActions{};
    std::atomic_flag inHandler = ATOMIC_FLAG_INIT;
};

CrashState gCrashState;

void WriteAll(int fd, const char* data, std::size_t length)
{
    std::size_t written = 0;
    while (written < length)
    {
        const ssize_t result = ::write(fd, data + written, length - written);
        if (result <= 0)
        {
            break;
        }
        written += static_cast<std::size_t>(result);
    }
}

class SignalBuffer
{
public:
    void Append(const char* text)
    {
        if (text == nullptr)
        {
            return;
        }
        while (*text != '\0' && size_ < data_.size())
        {
            data_[size_++] = *text++;
        }
    }

    void AppendHex(std::uintptr_t value)
    {
        Append("0x");
        if (value == 0)
        {
            Append("0");
            return;
        }

        char digits[2 * sizeof(std::uintptr_t)]{};
        std::size_t count = 0;
        while (value != 0)
        {
            const auto nibble = static_cast<unsigned int>(value & 0xFU);
            digits[count++] = static_cast<char>(
                nibble < 10 ? ('0' + nibble) : ('a' + (nibble - 10)));
            value >>= 4U;
        }
        while (count > 0 && size_ < data_.size())
        {
            data_[size_++] = digits[--count];
        }
    }

    void AppendSigned(long value)
    {
        if (value < 0)
        {
            Append("-");
            const auto absValue = static_cast<std::uintptr_t>(-(value + 1)) + 1U;
            AppendUnsigned(absValue);
            return;
        }
        AppendUnsigned(static_cast<std::uintptr_t>(value));
    }

    void AppendUnsigned(std::uintptr_t value)
    {
        if (value == 0)
        {
            Append("0");
            return;
        }

        char digits[32]{};
        std::size_t count = 0;
        while (value != 0)
        {
            digits[count++] = static_cast<char>('0' + (value % 10U));
            value /= 10U;
        }
        while (count > 0 && size_ < data_.size())
        {
            data_[size_++] = digits[--count];
        }
    }

    void FlushTo(int fd) const
    {
        WriteAll(fd, data_.data(), size_);
    }

    void Reset()
    {
        size_ = 0;
    }

private:
    std::array<char, 4096> data_{};
    std::size_t size_ = 0;
};

const char* SignalName(int sig)
{
    switch (sig)
    {
    case SIGSEGV:
        return "SIGSEGV";
    case SIGABRT:
        return "SIGABRT";
    case SIGBUS:
        return "SIGBUS";
    case SIGFPE:
        return "SIGFPE";
    case SIGILL:
        return "SIGILL";
    default:
        return "UNKNOWN";
    }
}

void RestoreAndReraise(int sig)
{
    struct sigaction fallback{};
    fallback.sa_handler = SIG_DFL;
    sigemptyset(&fallback.sa_mask);

    for (std::size_t i = 0; i < kCrashSignals.size(); ++i)
    {
        if (kCrashSignals[i] == sig)
        {
            const auto& prev = gCrashState.previousActions[i];
            if ((prev.sa_flags & SA_SIGINFO) != 0 ||
                (prev.sa_handler != SIG_DFL && prev.sa_handler != SIG_IGN))
            {
                ::sigaction(sig, &prev, nullptr);
            }
            else
            {
                ::sigaction(sig, &fallback, nullptr);
            }
            ::raise(sig);
            return;
        }
    }

    ::sigaction(sig, &fallback, nullptr);
    ::raise(sig);
}

void WriteCrashReport(int fd, int sig, const siginfo_t* info, const void* context, void* const* frames, int frameCount)
{
    const auto libBase = gCrashState.libBase.load(std::memory_order_acquire);
    const auto codeBase = gCrashState.codeBase.load(std::memory_order_acquire);
    const auto codeSize = gCrashState.codeSize.load(std::memory_order_acquire);
    const auto tid = static_cast<long>(::syscall(SYS_gettid));

    SignalBuffer buf;
    buf.Append("\n[Stride][CRASH] signal=");
    buf.Append(SignalName(sig));
    buf.Append(" (");
    buf.AppendSigned(sig);
    buf.Append(") si_code=");
    buf.AppendSigned(info != nullptr ? info->si_code : 0);
    buf.Append(" fault=");
    buf.AppendHex(info != nullptr ? reinterpret_cast<std::uintptr_t>(info->si_addr) : 0);
    buf.Append(" tid=");
    buf.AppendSigned(tid);
    buf.Append("\n[Stride][CRASH] libBase=");
    buf.AppendHex(libBase);
    buf.Append(" code=");
    buf.AppendHex(codeBase);
    buf.Append("+");
    buf.AppendHex(codeSize);
    buf.Append("\n");

#if defined(__x86_64__)
    if (context != nullptr)
    {
        const auto* uctx = static_cast<const ucontext_t*>(context);
        const auto& gregs = uctx->uc_mcontext.gregs;
        const auto rip = static_cast<std::uintptr_t>(gregs[REG_RIP]);
        buf.Append("[Stride][CRASH] rip=");
        buf.AppendHex(rip);
        if (libBase != 0 && rip >= codeBase && rip < codeBase + codeSize)
        {
            buf.Append(" (lib+");
            buf.AppendHex(rip - libBase);
            buf.Append(")");
        }
        buf.Append(" rsp=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_RSP]));
        buf.Append(" rbp=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_RBP]));
        buf.Append("\n[Stride][CRASH] rax=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_RAX]));
        buf.Append(" rbx=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_RBX]));
        buf.Append(" rcx=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_RCX]));
        buf.Append(" rdx=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_RDX]));
        buf.Append("\n[Stride][CRASH] rsi=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_RSI]));
        buf.Append(" rdi=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_RDI]));
        buf.Append(" r8=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_R8]));
        buf.Append(" r9=");
        buf.AppendHex(static_cast<std::uintptr_t>(gregs[REG_R9]));
        buf.Append("\n");
    }
#endif

    buf.Append("[Stride][CRASH] backtrace:\n");
    buf.FlushTo(fd);
    if (frameCount > 0)
    {
        ::backtrace_symbols_fd(frames, frameCount, fd);
    }
}

void HandleCrashSignal(int sig, siginfo_t* info, void* context)
{
    if (gCrashState.inHandler.test_and_set(std::memory_order_acq_rel))
    {
        RestoreAndReraise(sig);
        return;
    }

    std::array<void*, 32> frames{};
    const int frameCount = ::backtrace(frames.data(), static_cast<int>(frames.size()));

    WriteCrashReport(STDERR_FILENO, sig, info, context, frames.data(), frameCount);

    if (gCrashState.hasCrashLogPath)
    {
        const int logFd = ::open(
            gCrashState.crashLogPath.data(),
            O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC,
            0644);
        if (logFd >= 0)
        {
            WriteCrashReport(logFd, sig, info, context, frames.data(), frameCount);
            ::close(logFd);
        }
    }

    RestoreAndReraise(sig);
}

}

void InstallCrashHandler(
    std::uintptr_t libBase,
    std::uintptr_t codeBase,
    std::size_t codeSize)
{
    gCrashState.libBase.store(libBase, std::memory_order_release);
    gCrashState.codeBase.store(codeBase, std::memory_order_release);
    gCrashState.codeSize.store(codeSize, std::memory_order_release);

    const char* crashLogEnv = std::getenv("STRIDE_CRASH_LOG");
    if (crashLogEnv != nullptr && crashLogEnv[0] != '\0')
    {
        const std::size_t len = std::strlen(crashLogEnv);
        if (len < gCrashState.crashLogPath.size())
        {
            std::memcpy(gCrashState.crashLogPath.data(), crashLogEnv, len + 1);
            gCrashState.hasCrashLogPath = true;
        }
    }

    // warm up libgcc_s before a signal hits
    std::array<void*, 2> warmupFrames{};
    (void)::backtrace(warmupFrames.data(), static_cast<int>(warmupFrames.size()));

    struct sigaction action{};
    action.sa_sigaction = &HandleCrashSignal;
    sigemptyset(&action.sa_mask);
    action.sa_flags = SA_SIGINFO | SA_NODEFER;

    for (std::size_t i = 0; i < kCrashSignals.size(); ++i)
    {
        ::sigaction(kCrashSignals[i], &action, &gCrashState.previousActions[i]);
    }
}

}
