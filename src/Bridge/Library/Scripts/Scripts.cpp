#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Bridge/Compilation/Encoder.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/BuildProfile.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <zstd.h>

#include <sys/mman.h>

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <string>
#include <string_view>
#include <unordered_set>
#include <vector>

namespace Stride::Bridge::Library {
namespace {

constexpr std::uintptr_t kMinUserAddress = 0x10000;
constexpr std::uintptr_t kMaxUserAddress = 0x00007FFFFFFFFFFFULL;
constexpr std::size_t kMaxBytecodeSize = 16 * 1024 * 1024;

bool IsUserPointer(std::uintptr_t pointer)
{
    return pointer >= kMinUserAddress && pointer <= kMaxUserAddress;
}

bool IsReadableMemory(std::uintptr_t address, std::size_t size)
{
    if (!IsUserPointer(address) || size == 0 || size > kMaxUserAddress - address)
    {
        return false;
    }

    constexpr std::uintptr_t kPageSize = 4096;
    const std::uintptr_t firstPage = address & ~(kPageSize - 1);
    const std::uintptr_t lastPage = (address + size - 1) & ~(kPageSize - 1);
    for (std::uintptr_t page = firstPage; page <= lastPage; page += kPageSize)
    {
        unsigned char resident = 0;
        if (mincore(reinterpret_cast<void*>(page), kPageSize, &resident) != 0)
        {
            return false;
        }
    }
    return true;
}

std::uint32_t ReadLe32(const std::uint8_t* bytes)
{
    return static_cast<std::uint32_t>(bytes[0]) |
        (static_cast<std::uint32_t>(bytes[1]) << 8U) |
        (static_cast<std::uint32_t>(bytes[2]) << 16U) |
        (static_cast<std::uint32_t>(bytes[3]) << 24U);
}

std::uint32_t RotateLeft(std::uint32_t value, int count)
{
    return (value << count) | (value >> (32 - count));
}

std::uint32_t ComputeXxh32(const std::uint8_t* data, std::size_t size)
{
    constexpr std::uint32_t kPrime1 = 0x9E3779B1U;
    constexpr std::uint32_t kPrime2 = 0x85EBCA77U;
    constexpr std::uint32_t kPrime3 = 0xC2B2AE3DU;
    constexpr std::uint32_t kPrime4 = 0x27D4EB2FU;
    constexpr std::uint32_t kPrime5 = 0x165667B1U;
    constexpr std::uint32_t kSeed = 42U;

    std::size_t offset = 0;
    std::uint32_t hash = 0;
    if (size >= 16)
    {
        std::uint32_t v1 = kSeed + kPrime1 + kPrime2;
        std::uint32_t v2 = kSeed + kPrime2;
        std::uint32_t v3 = kSeed;
        std::uint32_t v4 = kSeed - kPrime1;
        const std::size_t limit = size - 16;
        while (offset <= limit)
        {
            v1 = RotateLeft(v1 + ReadLe32(data + offset) * kPrime2, 13) * kPrime1;
            v2 = RotateLeft(v2 + ReadLe32(data + offset + 4) * kPrime2, 13) * kPrime1;
            v3 = RotateLeft(v3 + ReadLe32(data + offset + 8) * kPrime2, 13) * kPrime1;
            v4 = RotateLeft(v4 + ReadLe32(data + offset + 12) * kPrime2, 13) * kPrime1;
            offset += 16;
        }
        hash = RotateLeft(v1, 1) + RotateLeft(v2, 7) +
            RotateLeft(v3, 12) + RotateLeft(v4, 18);
    }
    else
    {
        hash = kSeed + kPrime5;
    }

    hash += static_cast<std::uint32_t>(size);
    while (offset + 4 <= size)
    {
        hash = RotateLeft(hash + ReadLe32(data + offset) * kPrime3, 17) * kPrime4;
        offset += 4;
    }
    while (offset < size)
    {
        hash = RotateLeft(hash + static_cast<std::uint32_t>(data[offset]) * kPrime5, 11) * kPrime1;
        ++offset;
    }

    hash ^= hash >> 15U;
    hash *= kPrime2;
    hash ^= hash >> 13U;
    hash *= kPrime3;
    hash ^= hash >> 16U;
    return hash;
}

bool GetScriptSourceAddress(void* L, std::uintptr_t& outAddress)
{
    if (L == nullptr || Client::Runtime::GetTop(L) < 1)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(L);
    const auto stackBase = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Base);
    if (!IsUserPointer(stackBase))
    {
        return false;
    }

    const auto slot = stackBase;
    if (*reinterpret_cast<const std::int32_t*>(slot + Client::Offsets::TValue::Type) !=
        Client::Offsets::TValue::Userdata)
    {
        return false;
    }

    const auto userdata = *reinterpret_cast<const std::uintptr_t*>(slot);
    if (!IsUserPointer(userdata))
    {
        return false;
    }

    const auto instance = *reinterpret_cast<const std::uintptr_t*>(
        userdata + Client::Offsets::LuauUserdata::Data);
    if (!IsUserPointer(instance) ||
        *reinterpret_cast<const std::uintptr_t*>(instance + Client::Offsets::Instance::This) != instance)
    {
        return false;
    }

    const auto classDescriptor = *reinterpret_cast<const std::uintptr_t*>(
        instance + Client::Offsets::Instance::ClassDescriptor);
    if (!IsUserPointer(classDescriptor))
    {
        return false;
    }
    const auto className = *reinterpret_cast<const std::uintptr_t*>(
        classDescriptor + Client::Offsets::ClassDescriptor::Name);

    const auto classNameText = Client::Runtime::ReadString(className, 256);
    if (!classNameText)
    {
        return false;
    }

    if (*classNameText == "Script")
    {
        outAddress = instance + Client::Offsets::Script::Source;
    }
    else if (*classNameText == "LocalScript")
    {
        outAddress = instance + Client::Offsets::LocalScript::Source;
    }
    else if (*classNameText == "ModuleScript")
    {
        outAddress = instance + Client::Offsets::ModuleScript::Source;
    }
    else
    {
        return false;
    }
    return true;
}

bool DecodeProtectedBytecode(std::string_view wrapped, std::string& bytecode)
{
    if (wrapped.empty() || wrapped.size() > kMaxBytecodeSize)
    {
        return false;
    }

    const auto* const bytes = reinterpret_cast<const std::uint8_t*>(wrapped.data());
    constexpr std::array<std::uint8_t, 8> kLegacyMagic = {
        0x52, 0x7A, 0x10, 0x4A, 0x5B, 0x32, 0x09, 0xE0
    };
    if (wrapped.size() > kLegacyMagic.size() &&
        std::memcmp(bytes, kLegacyMagic.data(), kLegacyMagic.size()) == 0)
    {
        bytecode.assign(wrapped.data() + kLegacyMagic.size(), wrapped.size() - kLegacyMagic.size());
        return !bytecode.empty();
    }

    if (wrapped.size() < 8)
    {
        return false;
    }

    constexpr std::array<std::uint8_t, 4> kXorMask = {'R', 'S', 'B', '1'};
    constexpr std::array<std::uint8_t, 4> kAddMask = {0x00, 0xD7, 0xAE, 0x85};
    std::array<std::uint8_t, 4> key{};
    for (std::size_t i = 0; i < key.size(); ++i)
    {
        key[i] = static_cast<std::uint8_t>((bytes[i] ^ kXorMask[i]) + kAddMask[i]);
    }

    std::vector<std::uint8_t> plain(wrapped.size());
    for (std::size_t i = 0; i < wrapped.size(); ++i)
    {
        const auto pad = static_cast<std::uint8_t>(key[i & 3U] + 41U * i);
        plain[i] = bytes[i] ^ pad;
    }

    if (ComputeXxh32(plain.data(), plain.size()) != ReadLe32(key.data()) ||
        std::memcmp(plain.data(), "RSB1", 4) != 0)
    {
        return false;
    }

    const std::uint32_t decompressedSize = ReadLe32(plain.data() + 4);
    const std::size_t payloadSize = plain.size() - 8;
    const auto* const payload = plain.data() + 8;
    if (decompressedSize == 0)
    {
        bytecode.assign(reinterpret_cast<const char*>(payload), payloadSize);
        return !bytecode.empty();
    }

    constexpr std::array<std::uint8_t, 4> kZstdMagic = {0x28, 0xB5, 0x2F, 0xFD};
    if (decompressedSize > kMaxBytecodeSize || payloadSize < kZstdMagic.size() ||
        std::memcmp(payload, kZstdMagic.data(), kZstdMagic.size()) != 0)
    {
        return false;
    }

    bytecode.resize(decompressedSize);
    const std::size_t result = ZSTD_decompress(
        bytecode.data(),
        bytecode.size(),
        payload,
        payloadSize);
    if (ZSTD_isError(result) || result != decompressedSize)
    {
        bytecode.clear();
        return false;
    }
    return !bytecode.empty();
}

bool TryReadProtectedScriptBytecode(
    void* L,
    std::string& outBytecode,
    std::string_view callerName,
    std::string& outError)
{
    std::uintptr_t sourceAddress = 0;
    if (!GetScriptSourceAddress(L, sourceAddress))
    {
        outError = std::string(callerName) + ": expected a Script, LocalScript, or ModuleScript";
        return false;
    }

    const auto owner = *reinterpret_cast<const std::uintptr_t*>(
        sourceAddress + Client::Offsets::ByteCode::Owner);
    if (!IsUserPointer(owner))
    {
        return false;
    }

    std::optional<std::string_view> wrapped;
    const auto isExternal = *reinterpret_cast<const std::uint32_t*>(
        owner + Client::Offsets::ByteCode::IsExternal);
    if (isExternal != 0)
    {
        const auto externalBuffer = *reinterpret_cast<const std::uintptr_t*>(
            owner + Client::Offsets::ByteCode::String);
        if (IsUserPointer(externalBuffer))
        {
            const auto dataAddress = *reinterpret_cast<const std::uintptr_t*>(
                externalBuffer + Client::Offsets::ByteCode::ExternalData);
            const auto dataSize = *reinterpret_cast<const std::size_t*>(
                externalBuffer + Client::Offsets::ByteCode::ExternalSize);
            if (dataSize == 0)
            {
                wrapped = std::string_view{};
            }
            else if (dataSize <= kMaxBytecodeSize &&
                     IsUserPointer(dataAddress) &&
                     dataSize - 1 <= kMaxUserAddress - dataAddress)
            {
                wrapped = std::string_view(reinterpret_cast<const char*>(dataAddress), dataSize);
            }
        }
    }
    else
    {
        wrapped = Client::Runtime::ReadString(
            owner + Client::Offsets::ByteCode::String,
            kMaxBytecodeSize);
    }

    if (!wrapped)
    {
        outError = std::string(callerName) + ": failed to read the script bytecode payload";
        return false;
    }
    if (wrapped->empty())
    {
        return false;
    }

    if (!DecodeProtectedBytecode(*wrapped, outBytecode))
    {
        outError = std::string(callerName) + ": unsupported or invalid protected bytecode payload";
        return false;
    }

    return true;
}

int GetScriptBytecode(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string bytecode;
    std::string error;
    if (!TryReadProtectedScriptBytecode(L, bytecode, "getscriptbytecode", error))
    {
        if (!error.empty())
        {
            Diagnostics::Error(error);
        }
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }

    static const auto profile = Client::Runtime::CreateBuildProfile(libBase);
    if (!Compilation::DecodeForClient(bytecode, profile))
    {
        Diagnostics::Debug("getscriptbytecode: opcode decode skipped (size=", bytecode.size(), ")");
    }

    Client::Runtime::PushLString(libBase, L, bytecode.data(), bytecode.size());
    return 1;
}

int GetScriptClosure(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string bytecode;
    std::string error;
    if (!TryReadProtectedScriptBytecode(L, bytecode, "getscriptclosure", error))
    {
        if (!error.empty())
        {
            Client::Runtime::PushLString(libBase, L, error.data(), error.size());
            return Client::Runtime::kThrowErrorSentinel;
        }
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }

    const int loadStatus = Client::Runtime::LoadBytecode(
        libBase,
        L,
        "getscriptclosure",
        bytecode.data(),
        bytecode.size(),
        Client::Runtime::kGlobalsIndex);
    if (loadStatus != 0)
    {
        Client::Runtime::Pop(L, 1);
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }

    const std::uint64_t* callerCapabilities = nullptr;
    if (Client::Runtime::TryGetCallerCapabilities(L, callerCapabilities))
    {
        Client::Runtime::SetTopClosureCapabilities(L, -1, callerCapabilities);
    }

    return 1;
}

bool TryGetRunningScriptInstance(void* L, std::uintptr_t& outScript)
{
    if (L == nullptr || Client::Runtime::GetTop(L) < 1)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(L);
    const auto stackBase = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Base);
    if (!IsUserPointer(stackBase))
    {
        return false;
    }

    const auto slot = stackBase;
    if (*reinterpret_cast<const std::int32_t*>(slot + Client::Offsets::TValue::Type) !=
        Client::Offsets::TValue::Userdata)
    {
        return false;
    }

    const auto userdata = *reinterpret_cast<const std::uintptr_t*>(slot);
    if (!IsUserPointer(userdata))
    {
        return false;
    }

    const auto instance = *reinterpret_cast<const std::uintptr_t*>(
        userdata + Client::Offsets::LuauUserdata::Data);
    if (!IsUserPointer(instance) ||
        *reinterpret_cast<const std::uintptr_t*>(instance + Client::Offsets::Instance::This) != instance)
    {
        return false;
    }

    const auto classDescriptor = *reinterpret_cast<const std::uintptr_t*>(
        instance + Client::Offsets::Instance::ClassDescriptor);
    if (!IsUserPointer(classDescriptor))
    {
        return false;
    }

    const auto className = *reinterpret_cast<const std::uintptr_t*>(
        classDescriptor + Client::Offsets::ClassDescriptor::Name);
    const auto classNameText = Client::Runtime::ReadString(className, 256);
    if (!classNameText ||
        (*classNameText != "Script" && *classNameText != "LocalScript"))
    {
        return false;
    }

    outScript = instance;
    return true;
}

int ThrowScriptError(std::uintptr_t libBase, void* L, std::string_view message)
{
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return Client::Runtime::kThrowErrorSentinel;
}

int GetSenv(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t targetScript = 0;
    if (!TryGetRunningScriptInstance(L, targetScript))
    {
        return ThrowScriptError(libBase, L, "bad argument #1 to 'getsenv' (LocalScript or Script expected)");
    }

    const auto currentState = reinterpret_cast<std::uintptr_t>(L);
    const auto currentGlobal = *reinterpret_cast<const std::uintptr_t*>(
        currentState + Client::Offsets::LuaState::GlobalState);
    if (!IsUserPointer(currentGlobal))
    {
        return ThrowScriptError(libBase, L, "getsenv: invalid global state");
    }

    const auto currentWhite = *reinterpret_cast<const std::uint8_t*>(
        currentGlobal + Client::Offsets::GlobalState::CurrentWhite);
    const std::uint8_t otherWhite = static_cast<std::uint8_t>(currentWhite ^ 3U);

    auto page = *reinterpret_cast<const std::uintptr_t*>(
        currentGlobal + Client::Offsets::GlobalState::AllGcPages);
    while (IsUserPointer(page))
    {
        const auto nextPage = *reinterpret_cast<const std::uintptr_t*>(
            page + Client::Offsets::LuaPage::ListNext);
        const auto pageSize = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::PageSize);
        const auto blockSize = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::BlockSize);
        const auto busyBlocks = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::BusyBlocks);
        const auto dataExternal = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::DataExternal);

        if (busyBlocks > 0 &&
            blockSize >= Client::Offsets::LuaState::MinBlockSize &&
            pageSize > static_cast<std::int32_t>(Client::Offsets::LuaPage::Data))
        {
            std::uintptr_t start = page + Client::Offsets::LuaPage::Data;
            if (dataExternal == 1)
            {
                start = *reinterpret_cast<const std::uintptr_t*>(start);
            }

            const std::int32_t usableBytes =
                pageSize - static_cast<std::int32_t>(Client::Offsets::LuaPage::Data);
            const std::int32_t blockCount = usableBytes / blockSize;
            const std::uintptr_t end = start +
                static_cast<std::uintptr_t>(blockCount) * static_cast<std::uintptr_t>(blockSize);

            if (!IsReadableMemory(start, end - start))
            {
                page = nextPage;
                continue;
            }

            for (std::uintptr_t pos = start; pos < end; pos += static_cast<std::uintptr_t>(blockSize))
            {
                const auto tt = *reinterpret_cast<const std::uint8_t*>(
                    pos + Client::Offsets::LuaState::Tt);
                if (tt != Client::Offsets::LuaState::ThreadGcType)
                {
                    continue;
                }

                const auto marked = *reinterpret_cast<const std::uint8_t*>(
                    pos + Client::Offsets::LuaState::Marked);
                if ((marked & 3U) == (otherWhite & 3U))
                {
                    continue;
                }

                const auto extraSpace = *reinterpret_cast<const std::uintptr_t*>(
                    pos + Client::Offsets::LuaState::Userdata);
                if (!IsUserPointer(extraSpace))
                {
                    continue;
                }

                const auto scriptPtr = *reinterpret_cast<const std::uintptr_t*>(
                    extraSpace + Client::Offsets::RobloxExtraSpace::Script);
                if (scriptPtr != targetScript)
                {
                    continue;
                }

                const auto scriptControl = *reinterpret_cast<const std::uintptr_t*>(
                    extraSpace + Client::Offsets::RobloxExtraSpace::Script + sizeof(std::uintptr_t));
                if (IsUserPointer(scriptControl))
                {
                    const auto useCount = *reinterpret_cast<const std::int32_t*>(
                        scriptControl + Client::Offsets::LuauUserdata::SharedPtrStrongRefCount);
                    if (useCount <= 0)
                    {
                        continue;
                    }
                }

                const auto threadGlobal = *reinterpret_cast<const std::uintptr_t*>(
                    pos + Client::Offsets::LuaState::GlobalState);
                if (threadGlobal != currentGlobal)
                {
                    return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
                }

                const auto globalTable = *reinterpret_cast<const std::uintptr_t*>(
                    pos + Client::Offsets::LuaState::GlobalTable);
                if (!IsUserPointer(globalTable))
                {
                    continue;
                }

                Client::Runtime::PushTable(L, globalTable);
                return 1;
            }
        }

        page = nextPage;
    }

    return ThrowScriptError(libBase, L, "getsenv: script is not running");
}

int GetCallingScript(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (L == nullptr || libBase == 0)
    {
        return 0;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(L);
    const auto ci = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Ci);
    const auto baseCi = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::BaseCi);
    if (!IsUserPointer(ci) || !IsUserPointer(baseCi) || ci <= baseCi)
    {
        return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
    }

    for (std::uintptr_t frame = ci - Client::Offsets::CallInfo::Stride;
         frame >= baseCi;
         frame -= Client::Offsets::CallInfo::Stride)
    {
        const auto funcSlot = *reinterpret_cast<const std::uintptr_t*>(
            frame + Client::Offsets::CallInfo::Func);
        if (!IsUserPointer(funcSlot))
        {
            if (frame == baseCi)
            {
                break;
            }
            continue;
        }

        const auto closure = *reinterpret_cast<const std::uintptr_t*>(funcSlot);
        if (!IsUserPointer(closure))
        {
            if (frame == baseCi)
            {
                break;
            }
            continue;
        }

        const auto isC = *reinterpret_cast<const std::uint8_t*>(
            closure + Client::Offsets::Closure::IsC);
        if (isC == 0)
        {
            const auto env = *reinterpret_cast<const std::uintptr_t*>(
                closure + Client::Offsets::Closure::Env);
            if (IsUserPointer(env))
            {
                Client::Runtime::PushTable(L, env);
                const int scriptType = Client::Runtime::GetField(libBase, L, -1, "script");
                Client::Runtime::Remove(L, -2);
                if (scriptType == Client::Offsets::TValue::Userdata ||
                    scriptType == Client::Offsets::TValue::Object)
                {
                    return 1;
                }
                Client::Runtime::Pop(L, 1);
            }
        }

        if (frame == baseCi)
        {
            break;
        }
    }

    return Client::Runtime::PushNil(libBase, L) ? 1 : 0;
}

int GetGc(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (L == nullptr)
    {
        return 0;
    }

    bool includeTables = false;
    if (Client::Runtime::GetTop(L) >= 1)
    {
        std::int32_t argType = 0;
        if (Client::Runtime::TryGetValueType(L, 1, argType) &&
            argType != Client::Runtime::kTypeNil)
        {
            bool parsed = false;
            if (!Client::Runtime::TryGetBoolean(L, 1, parsed))
            {
                return ThrowScriptError(
                    libBase,
                    L,
                    "bad argument #1 to 'getgc' (boolean expected)");
            }
            includeTables = parsed;
        }
    }

    std::vector<GcObjectEntry> entries;
    std::string error;
    if (!TryCollectGcObjects(L, includeTables, entries, error))
    {
        return ThrowScriptError(libBase, L, error);
    }

    Client::Runtime::CreateTable(libBase, L, static_cast<int>(entries.size()), 0);

    int arrayIndex = 1;
    for (const auto& entry : entries)
    {
        Client::Runtime::PushGcObject(L, entry.object, entry.valueType);
        Client::Runtime::RawSetI(libBase, L, -2, arrayIndex++);
    }
    Diagnostics::Debug("getgc: done count=", arrayIndex - 1);
    return 1;
}

bool TryGetInstanceClassName(std::uintptr_t instance, std::string_view& outName)
{
    if (!IsUserPointer(instance) ||
        *reinterpret_cast<const std::uintptr_t*>(instance + Client::Offsets::Instance::This) != instance)
    {
        return false;
    }

    const auto classDescriptor = *reinterpret_cast<const std::uintptr_t*>(
        instance + Client::Offsets::Instance::ClassDescriptor);
    if (!IsUserPointer(classDescriptor))
    {
        return false;
    }

    const auto nameAddress = *reinterpret_cast<const std::uintptr_t*>(
        classDescriptor + Client::Offsets::ClassDescriptor::Name);
    const auto name = Client::Runtime::ReadString(nameAddress, 256);
    if (!name)
    {
        return false;
    }

    outName = *name;
    return true;
}

bool IsScriptClass(std::string_view className, bool modulesOnly)
{
    if (modulesOnly)
    {
        return className == "ModuleScript";
    }

    return className == "Script" ||
        className == "LocalScript" ||
        className == "ModuleScript";
}

bool IsDescendantOfCore(std::uintptr_t instance)
{
    std::uintptr_t current = instance;
    for (int depth = 0; depth < 256 && IsUserPointer(current); ++depth)
    {
        std::string_view className;
        if (TryGetInstanceClassName(current, className) &&
            (className == "CoreGui" || className == "CorePackages"))
        {
            return true;
        }

        current = *reinterpret_cast<const std::uintptr_t*>(
            current + Client::Offsets::Instance::Parent);
    }

    return false;
}

bool IsSharedRefAlive(std::uintptr_t controlBlock)
{
    if (controlBlock == 0)
    {
        return true;
    }
    if (!IsUserPointer(controlBlock))
    {
        return false;
    }

    const auto strongCount = *reinterpret_cast<const std::int64_t*>(
        controlBlock + Client::Offsets::LuauUserdata::SharedPtrStrongRefCount);
    return strongCount >= 0;
}

bool HasActiveScriptState(std::uintptr_t scriptPtr, std::string_view className)
{
    if (className != "Script" && className != "LocalScript")
    {
        return false;
    }

    const auto statePtr = *reinterpret_cast<const std::uintptr_t*>(
        scriptPtr + Client::Offsets::Script::State);
    if (!IsReadableMemory(statePtr, Client::Offsets::ScriptState::SlotsEnd + sizeof(std::uintptr_t)))
    {
        return false;
    }

    const auto disabled = *reinterpret_cast<const std::uint8_t*>(
        statePtr + Client::Offsets::ScriptState::Disabled);
    if (disabled != 0)
    {
        return false;
    }

    const auto slotsBegin = *reinterpret_cast<const std::uintptr_t*>(
        statePtr + Client::Offsets::ScriptState::SlotsBegin);
    const auto slotsEnd = *reinterpret_cast<const std::uintptr_t*>(
        statePtr + Client::Offsets::ScriptState::SlotsEnd);
    return IsUserPointer(slotsBegin) && slotsEnd > slotsBegin;
}

bool TryPushInstance(
    std::uintptr_t libBase,
    void* L,
    std::uintptr_t instance,
    std::uintptr_t controlBlock)
{
    if (!IsSharedRefAlive(controlBlock))
    {
        return false;
    }

    struct SharedInstancePair
    {
        std::uintptr_t instance;
        std::uintptr_t controlBlock;
    };

    const SharedInstancePair sharedRef{instance, controlBlock};
    const auto pushInstance = Client::Functions::Resolve<Client::Functions::PushInstanceFn>(
        libBase,
        Client::Functions::Luau::PushInstance);
    pushInstance(L, &sharedRef);

    std::int32_t pushedType = 0;
    if (!Client::Runtime::TryGetValueType(L, -1, pushedType) ||
        pushedType == Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(L, 1);
        return false;
    }

    return true;
}

bool IsModuleLoadedInVm(std::uintptr_t moduleInstance, std::uintptr_t vmBoundary)
{
    if (!IsUserPointer(vmBoundary))
    {
        return false;
    }

    const auto rawInlineVm = *reinterpret_cast<const std::uintptr_t*>(
        moduleInstance + Client::Offsets::ModuleScript::InlineVm);
    const std::uintptr_t inlineVm = rawInlineVm & ~std::uintptr_t{7};
    if (inlineVm == 0)
    {
        return false;
    }

    std::uintptr_t statePtr = 0;
    if (inlineVm == vmBoundary)
    {
        statePtr = moduleInstance + Client::Offsets::ModuleScript::InlineState;
    }
    else
    {
        const auto rawMap = *reinterpret_cast<const std::uintptr_t*>(
            moduleInstance + Client::Offsets::ModuleScript::VmStateMap);
        const std::uintptr_t vmMap = rawMap & ~std::uintptr_t{7};
        if (!IsUserPointer(vmMap))
        {
            return false;
        }

        auto node = *reinterpret_cast<const std::uintptr_t*>(
            vmMap + Client::Offsets::LibcxxUnorderedMap::FirstNode);
        for (int steps = 0; steps < 256 && IsUserPointer(node); ++steps)
        {
            if (*reinterpret_cast<const std::uintptr_t*>(
                    node + Client::Offsets::LibcxxUnorderedMap::NodeKey) == vmBoundary)
            {
                statePtr = node + Client::Offsets::LibcxxUnorderedMap::NodeValue;
                break;
            }
            node = *reinterpret_cast<const std::uintptr_t*>(node);
        }
    }

    if (!IsUserPointer(statePtr))
    {
        return false;
    }

    return *reinterpret_cast<const std::uint8_t*>(statePtr) ==
        Client::Offsets::ModuleScript::StateLoaded;
}

int CollectScriptInstances(
    void* L,
    bool modulesOnly,
    bool excludeCore,
    std::uintptr_t vmBoundary)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0 || L == nullptr)
    {
        return 0;
    }

    Client::Runtime::CreateTable(libBase, L, 0, 0);
    const int resultIdx = Client::Runtime::GetTop(L);

    std::unordered_set<std::uintptr_t> seen;
    int count = 0;

    std::uintptr_t dataModel = 0;
    if (Client::Runtime::TryAcquireDataModel(libBase, dataModel))
    {
        std::vector<std::uintptr_t> stack;
        stack.push_back(dataModel);
        std::unordered_set<std::uintptr_t> visited;
        visited.insert(dataModel);

        while (!stack.empty())
        {
            const std::uintptr_t node = stack.back();
            stack.pop_back();

            const auto childrenVec = *reinterpret_cast<const std::uintptr_t*>(
                node + Client::Offsets::Instance::Children);
            if (!IsReadableMemory(childrenVec, sizeof(std::uintptr_t) * 2))
            {
                continue;
            }

            const auto start = *reinterpret_cast<const std::uintptr_t*>(childrenVec);
            const auto end = *reinterpret_cast<const std::uintptr_t*>(
                childrenVec + Client::Offsets::Children::End);
            if (end <= start ||
                (end - start) > 0x400000 ||
                !IsReadableMemory(start, end - start))
            {
                continue;
            }

            for (std::uintptr_t pos = start; pos < end; pos += Client::Offsets::LuauUserdata::SharedInstanceSize)
            {
                const auto child = *reinterpret_cast<const std::uintptr_t*>(pos);
                const auto controlBlock = *reinterpret_cast<const std::uintptr_t*>(
                    pos + sizeof(std::uintptr_t));
                if (!IsSharedRefAlive(controlBlock) || !visited.insert(child).second)
                {
                    continue;
                }

                std::string_view className;
                if (!TryGetInstanceClassName(child, className))
                {
                    continue;
                }

                if (excludeCore && (className == "CoreGui" || className == "CorePackages"))
                {
                    continue;
                }

                if (IsScriptClass(className, modulesOnly) &&
                    (!modulesOnly || IsModuleLoadedInVm(child, vmBoundary)) &&
                    seen.insert(child).second &&
                    TryPushInstance(libBase, L, child, controlBlock))
                {
                    Client::Runtime::RawSetI(libBase, L, resultIdx, ++count);
                }

                stack.push_back(child);
            }
        }
    }

    // also scan InstanceBridge's registry cache to catch nil-parented scripts and modules
    const int cacheType = Client::Functions::Resolve<Client::Functions::LuaRawGetPTaggedFn>(
        libBase,
        Client::Functions::Luau::lua_rawgetptagged)(
        L,
        Client::Runtime::kRegistryIndex,
        reinterpret_cast<const void*>(libBase + Client::Offsets::Instance::BridgeCacheKey),
        0);
    if (cacheType != Client::Runtime::kTypeTable)
    {
        Client::Runtime::Pop(L, 1);
        return 1;
    }

    Client::Runtime::PushNil(libBase, L);
    while (Client::Runtime::Next(libBase, L, -2) != 0)
    {
        Client::Runtime::InstanceUserdataRef ref{};
        std::string_view className;
        if (Client::Runtime::TryGetInstanceUserdata(libBase, L, -1, ref) &&
            IsSharedRefAlive(ref.controlBlock) &&
            TryGetInstanceClassName(ref.instance, className) &&
            IsScriptClass(className, modulesOnly) &&
            (!excludeCore || !IsDescendantOfCore(ref.instance)) &&
            (!modulesOnly || IsModuleLoadedInVm(ref.instance, vmBoundary)) &&
            seen.insert(ref.instance).second)
        {
            Client::Runtime::PushValue(libBase, L, -1);
            Client::Runtime::RawSetI(libBase, L, resultIdx, ++count);
        }

        Client::Runtime::Pop(L, 1);
    }

    Client::Runtime::Pop(L, 1);
    return 1;
}

int GetScripts(void* L)
{
    return CollectScriptInstances(L, false, true, 0);
}

int GetLoadedModules(void* L)
{
    if (L == nullptr)
    {
        return 0;
    }

    const auto currentState = reinterpret_cast<std::uintptr_t>(L);
    const auto currentGlobal = *reinterpret_cast<const std::uintptr_t*>(
        currentState + Client::Offsets::LuaState::GlobalState);
    if (!IsUserPointer(currentGlobal))
    {
        return 0;
    }

    const auto vmBoundary = *reinterpret_cast<const std::uintptr_t*>(
        currentGlobal + Client::Offsets::GlobalState::VmBoundary);
    return CollectScriptInstances(L, true, false, vmBoundary);
}

int GetRunningScripts(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0 || L == nullptr)
    {
        return 0;
    }

    const auto currentState = reinterpret_cast<std::uintptr_t>(L);
    const auto currentGlobal = *reinterpret_cast<const std::uintptr_t*>(
        currentState + Client::Offsets::LuaState::GlobalState);
    if (!IsUserPointer(currentGlobal))
    {
        return 0;
    }

    Client::Runtime::CreateTable(libBase, L, 0, 0);
    const int resultIdx = Client::Runtime::GetTop(L);

    const auto currentWhite = *reinterpret_cast<const std::uint8_t*>(
        currentGlobal + Client::Offsets::GlobalState::CurrentWhite);
    const auto otherWhite = static_cast<std::uint8_t>(currentWhite ^ 3U);

    std::unordered_set<std::uintptr_t> seen;
    int count = 0;

    auto page = *reinterpret_cast<const std::uintptr_t*>(
        currentGlobal + Client::Offsets::GlobalState::AllGcPages);
    while (IsUserPointer(page))
    {
        const auto nextPage = *reinterpret_cast<const std::uintptr_t*>(
            page + Client::Offsets::LuaPage::ListNext);
        const auto pageSize = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::PageSize);
        const auto blockSize = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::BlockSize);
        const auto busyBlocks = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::BusyBlocks);
        const auto dataExternal = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::DataExternal);

        if (busyBlocks > 0 &&
            blockSize >= Client::Offsets::LuaState::MinBlockSize &&
            pageSize > static_cast<std::int32_t>(Client::Offsets::LuaPage::Data))
        {
            std::uintptr_t start = page + Client::Offsets::LuaPage::Data;
            if (dataExternal == 1)
            {
                start = *reinterpret_cast<const std::uintptr_t*>(start);
            }

            const std::int32_t usableBytes =
                pageSize - static_cast<std::int32_t>(Client::Offsets::LuaPage::Data);
            const std::int32_t blockCount = usableBytes / blockSize;
            const std::uintptr_t end = start +
                static_cast<std::uintptr_t>(blockCount) * static_cast<std::uintptr_t>(blockSize);

            if (!IsReadableMemory(start, end - start))
            {
                page = nextPage;
                continue;
            }

            for (std::uintptr_t pos = start; pos < end; pos += static_cast<std::uintptr_t>(blockSize))
            {
                const auto tt = *reinterpret_cast<const std::uint8_t*>(
                    pos + Client::Offsets::LuaState::Tt);
                if (tt != Client::Offsets::LuaState::ThreadGcType)
                {
                    continue;
                }

                const auto marked = *reinterpret_cast<const std::uint8_t*>(
                    pos + Client::Offsets::LuaState::Marked);
                if ((marked & 3U) == (otherWhite & 3U))
                {
                    continue;
                }

                const auto threadGlobal = *reinterpret_cast<const std::uintptr_t*>(
                    pos + Client::Offsets::LuaState::GlobalState);
                if (threadGlobal != currentGlobal)
                {
                    continue;
                }

                const auto status = *reinterpret_cast<const std::uint8_t*>(
                    pos + Client::Offsets::LuaState::Status);
                const auto ci = *reinterpret_cast<const std::uintptr_t*>(
                    pos + Client::Offsets::LuaState::Ci);
                const auto baseCi = *reinterpret_cast<const std::uintptr_t*>(
                    pos + Client::Offsets::LuaState::BaseCi);
                const auto top = *reinterpret_cast<const std::uintptr_t*>(
                    pos + Client::Offsets::LuaState::Top);
                const auto base = *reinterpret_cast<const std::uintptr_t*>(
                    pos + Client::Offsets::LuaState::Base);
                const bool hasFrames = IsUserPointer(ci) && IsUserPointer(baseCi) && ci > baseCi;
                const bool hasPendingCall = IsUserPointer(top) && IsUserPointer(base) && top > base;
                const bool threadActive =
                    status == Client::Offsets::LuaState::StatusYield ||
                    status == Client::Offsets::LuaState::StatusBreak ||
                    (status == Client::Offsets::LuaState::StatusOk && (hasFrames || hasPendingCall));
                if (!threadActive && status != Client::Offsets::LuaState::StatusOk)
                {
                    continue;
                }

                const auto extraSpace = *reinterpret_cast<const std::uintptr_t*>(
                    pos + Client::Offsets::LuaState::Userdata);
                if (!IsUserPointer(extraSpace))
                {
                    continue;
                }

                const auto scriptPtr = *reinterpret_cast<const std::uintptr_t*>(
                    extraSpace + Client::Offsets::RobloxExtraSpace::Script);
                const auto scriptControl = *reinterpret_cast<const std::uintptr_t*>(
                    extraSpace + Client::Offsets::RobloxExtraSpace::Script + sizeof(std::uintptr_t));
                if (!IsSharedRefAlive(scriptControl))
                {
                    continue;
                }

                std::string_view className;
                if (!TryGetInstanceClassName(scriptPtr, className) ||
                    !IsScriptClass(className, false) ||
                    IsDescendantOfCore(scriptPtr))
                {
                    continue;
                }

                if (!threadActive && !HasActiveScriptState(scriptPtr, className))
                {
                    continue;
                }

                if (!seen.insert(scriptPtr).second)
                {
                    continue;
                }

                if (TryPushInstance(libBase, L, scriptPtr, scriptControl))
                {
                    Client::Runtime::RawSetI(libBase, L, resultIdx, ++count);
                }
            }
        }

        page = nextPage;
    }

    return 1;
}

}

bool TryCollectGcObjects(
    void* L,
    bool includeTables,
    std::vector<GcObjectEntry>& outEntries,
    std::string& outError)
{
    outEntries.clear();
    if (L == nullptr)
    {
        outError = "getgc: invalid state";
        return false;
    }

    const auto currentState = reinterpret_cast<std::uintptr_t>(L);
    const auto currentGlobal = *reinterpret_cast<const std::uintptr_t*>(
        currentState + Client::Offsets::LuaState::GlobalState);
    if (!IsUserPointer(currentGlobal))
    {
        outError = "getgc: invalid global state";
        return false;
    }

    const auto currentWhite = *reinterpret_cast<const std::uint8_t*>(
        currentGlobal + Client::Offsets::GlobalState::CurrentWhite);
    const std::uint8_t otherWhite = static_cast<std::uint8_t>(currentWhite ^ 3U);

    auto page = *reinterpret_cast<const std::uintptr_t*>(
        currentGlobal + Client::Offsets::GlobalState::AllGcPages);
    while (IsUserPointer(page))
    {
        const auto nextPage = *reinterpret_cast<const std::uintptr_t*>(
            page + Client::Offsets::LuaPage::ListNext);
        const auto pageSize = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::PageSize);
        const auto blockSize = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::BlockSize);
        const auto busyBlocks = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::BusyBlocks);
        const auto freeNext = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::FreeNext);
        const auto dataExternal = *reinterpret_cast<const std::int32_t*>(
            page + Client::Offsets::LuaPage::DataExternal);

        if (busyBlocks > 0 &&
            blockSize > 0 &&
            pageSize > static_cast<std::int32_t>(Client::Offsets::LuaPage::Data))
        {
            std::uintptr_t data = page + Client::Offsets::LuaPage::Data;
            if (dataExternal == 1)
            {
                data = *reinterpret_cast<const std::uintptr_t*>(data);
            }

            if (IsUserPointer(data))
            {
                const std::int32_t usableBytes =
                    pageSize - static_cast<std::int32_t>(Client::Offsets::LuaPage::Data);
                const std::int32_t blockCount = usableBytes / blockSize;
                const std::uintptr_t end = data +
                    static_cast<std::uintptr_t>(blockCount) * static_cast<std::uintptr_t>(blockSize);
                const std::uintptr_t start = data +
                    static_cast<std::uintptr_t>(
                        static_cast<std::intptr_t>(freeNext) +
                        static_cast<std::intptr_t>(blockSize));

                if (start >= data && start < end)
                {
                    for (std::uintptr_t pos = start;
                         pos < end;
                         pos += static_cast<std::uintptr_t>(blockSize))
                    {
                        const auto tt = *reinterpret_cast<const std::uint8_t*>(
                            pos + Client::Offsets::Closure::Tt);

                        std::int32_t pushType = 0;
                        if (tt == Client::Offsets::Closure::GcType)
                        {
                            pushType = Client::Offsets::TValue::Function;
                        }
                        else if (includeTables && tt == Client::Offsets::TValue::Table)
                        {
                            pushType = Client::Offsets::TValue::Table;
                        }
                        else if (includeTables && tt == Client::Offsets::TValue::Userdata)
                        {
                            pushType = Client::Offsets::TValue::Userdata;
                        }
                        else
                        {
                            continue;
                        }

                        const auto marked = *reinterpret_cast<const std::uint8_t*>(
                            pos + Client::Offsets::LuaState::Marked);
                        if (((otherWhite & (marked ^ 3U)) & 3U) == 0U)
                        {
                            continue;
                        }

                        outEntries.push_back(GcObjectEntry{pos, pushType});
                    }
                }
            }
        }

        page = nextPage;
    }

    return true;
}

void RegisterScripts(Execution::Environment& env)
{
    env.RegisterFunction("getscriptbytecode", &GetScriptBytecode);
    env.RegisterFunction("getscriptclosure", &GetScriptClosure);
    env.RegisterFunction("getsenv", &GetSenv);
    env.RegisterFunction("getcallingscript", &GetCallingScript);
    env.RegisterFunction("getgc", &GetGc);
    env.RegisterFunction("getloadedmodules", &GetLoadedModules);
    env.RegisterFunction("getrunningscripts", &GetRunningScripts);
    env.RegisterFunction("getscripts", &GetScripts);
}

}
