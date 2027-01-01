#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Bridge/Library/Scriptable.hpp>

#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/Capabilities.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <exception>
#include <mutex>
#include <string>
#include <string_view>
#include <unordered_map>

namespace Stride::Bridge::Library {

namespace {

constexpr std::uint32_t kMaxMemberEntries = 4096;

[[nodiscard]] bool IsUserPointer(std::uintptr_t address) noexcept
{
    return address >= 0x10000 && address <= 0x00007FFFFFFFFFFFULL;
}

int ThrowReflectionError(std::uintptr_t libBase, void* L, std::string_view message)
{
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return Client::Runtime::kThrowErrorSentinel;
}

[[nodiscard]] std::uintptr_t FindPropertyDescriptor(
    std::uintptr_t instance,
    std::string_view propertyName) noexcept
{
    if (!IsUserPointer(instance))
    {
        return 0;
    }

    const auto classDescriptor = *reinterpret_cast<const std::uintptr_t*>(
        instance + Client::Offsets::Instance::ClassDescriptor);
    if (!IsUserPointer(classDescriptor))
    {
        return 0;
    }

    const std::uintptr_t memberMap = classDescriptor + Client::Offsets::ClassDescriptor::MemberMap;
    const auto count = *reinterpret_cast<const std::uint32_t*>(
        memberMap + Client::Offsets::MemberMap::Count);
    const auto entries = *reinterpret_cast<const std::uintptr_t*>(
        memberMap + Client::Offsets::MemberMap::Entries);
    if (count == 0 || count > kMaxMemberEntries || !IsUserPointer(entries))
    {
        return 0;
    }

    for (std::uint32_t i = 0; i < count; ++i)
    {
        const std::uintptr_t entry = entries + static_cast<std::size_t>(i) * Client::Offsets::MemberMap::EntryStride;
        const auto kind = *reinterpret_cast<const std::uint32_t*>(
            entry + Client::Offsets::MemberMap::EntryKind);
        if (kind != Client::Offsets::MemberMap::KindProperty)
        {
            continue;
        }

        const auto descriptor = *reinterpret_cast<const std::uintptr_t*>(
            entry + Client::Offsets::MemberMap::EntryDescriptor);
        if (!IsUserPointer(descriptor))
        {
            continue;
        }

        const auto nameAddr = *reinterpret_cast<const std::uintptr_t*>(
            descriptor + Client::Offsets::PropertyDescriptor::Name);
        const auto name = Client::Runtime::ReadString(nameAddr, 256);
        if (name && *name == propertyName)
        {
            return descriptor;
        }
    }

    return 0;
}

bool TryParseInstanceAndProperty(
    std::uintptr_t libBase,
    void* L,
    std::string_view fnName,
    std::uintptr_t& outInstance,
    std::string_view& outPropertyName,
    int& outError)
{
    Client::Runtime::InstanceUserdataRef ref{};
    if (Client::Runtime::GetTop(L) < 1 ||
        !Client::Runtime::TryGetInstanceUserdata(libBase, L, 1, ref) ||
        !IsUserPointer(ref.instance))
    {
        std::string msg = "bad argument #1 to '";
        msg.append(fnName);
        msg.append("' (Instance expected)");
        outError = ThrowReflectionError(libBase, L, msg);
        return false;
    }

    std::int32_t argType = 0;
    std::size_t nameLen = 0;
    const char* namePtr = nullptr;
    if (Client::Runtime::GetTop(L) < 2 ||
        !Client::Runtime::TryGetValueType(L, 2, argType) ||
        argType != Client::Runtime::kTypeString ||
        (namePtr = Client::Runtime::ToLString(libBase, L, 2, &nameLen)) == nullptr)
    {
        std::string msg = "bad argument #2 to '";
        msg.append(fnName);
        msg.append("' (string expected)");
        outError = ThrowReflectionError(libBase, L, msg);
        return false;
    }

    outInstance = ref.instance;
    outPropertyName = std::string_view(namePtr, nameLen);
    return true;
}

struct PropertyPair
{
    std::uintptr_t descriptor;
    std::uintptr_t instance;
};

// Luau errors throw C++ exceptions on this target, so RAII guarantees the scriptable bit is restored
class ScriptableGuard
{
public:
    explicit ScriptableGuard(std::uintptr_t descriptor, bool targetEnabled = true) noexcept
        : flags_(reinterpret_cast<std::uint8_t*>(
              descriptor + Client::Offsets::PropertyDescriptor::Flags))
        , wasScriptable_((*flags_ & Client::Offsets::PropertyDescriptor::ScriptableBit) != 0)
    {
        if (targetEnabled)
        {
            *flags_ |= Client::Offsets::PropertyDescriptor::ScriptableBit;
        }
        else
        {
            *flags_ &= static_cast<std::uint8_t>(~Client::Offsets::PropertyDescriptor::ScriptableBit);
        }
    }

    ~ScriptableGuard() noexcept
    {
        if (wasScriptable_)
        {
            *flags_ |= Client::Offsets::PropertyDescriptor::ScriptableBit;
        }
        else
        {
            *flags_ &= static_cast<std::uint8_t>(~Client::Offsets::PropertyDescriptor::ScriptableBit);
        }
    }

    ScriptableGuard(const ScriptableGuard&) = delete;
    ScriptableGuard& operator=(const ScriptableGuard&) = delete;

    [[nodiscard]] bool WasScriptable() const noexcept
    {
        return wasScriptable_;
    }

private:
    std::uint8_t* flags_;
    bool wasScriptable_;
};

std::mutex gScriptableMutex;
std::unordered_map<std::uintptr_t, std::unordered_map<std::uintptr_t, bool>> gScriptableOverrides;

[[nodiscard]] bool IsScriptableEffective(std::uintptr_t instance, std::uintptr_t descriptor) noexcept
{
    {
        std::lock_guard lock(gScriptableMutex);
        if (const auto instIt = gScriptableOverrides.find(instance);
            instIt != gScriptableOverrides.end())
        {
            if (const auto propIt = instIt->second.find(descriptor);
                propIt != instIt->second.end())
            {
                return propIt->second;
            }
        }
    }

    const auto flags = *reinterpret_cast<const std::uint8_t*>(
        descriptor + Client::Offsets::PropertyDescriptor::Flags);
    return (flags & Client::Offsets::PropertyDescriptor::ScriptableBit) != 0;
}

[[nodiscard]] std::array<std::uintptr_t, 8> MakeElevatedContext(void* L) noexcept
{
    std::array<std::uintptr_t, 8> ctx{};
    ctx[3] = reinterpret_cast<std::uintptr_t>(L);
    ctx[5] = ~std::uintptr_t{0};
    ctx[6] = 0;
    return ctx;
}

using GetSetGetFn = void (*)(void* outValue, void* getSetImpl, void* instance);

bool PushLibcxxString(std::uintptr_t libBase, void* L, const std::uint8_t* bytes)
{
    if (bytes == nullptr)
    {
        return false;
    }

    if ((bytes[0] & 1U) == 0)
    {
        const auto len = static_cast<std::size_t>(bytes[0] >> 1U);
        const auto* data = reinterpret_cast<const char*>(bytes + 1);
        Client::Runtime::PushLString(libBase, L, data, len);
        return true;
    }

    std::size_t len = 0;
    std::uintptr_t ptr = 0;
    std::memcpy(&len, bytes + sizeof(std::uintptr_t), sizeof(len));
    std::memcpy(&ptr, bytes + (2U * sizeof(std::uintptr_t)), sizeof(ptr));
    if (len != 0 && !IsUserPointer(ptr))
    {
        return false;
    }

    const auto* data = len == 0 ? "" : reinterpret_cast<const char*>(ptr);
    Client::Runtime::PushLString(libBase, L, data, len);
    return true;
}

[[nodiscard]] std::uint32_t ReadPropertyTypeId(std::uintptr_t descriptor) noexcept
{
    const auto typePtr = *reinterpret_cast<const std::uintptr_t*>(
        descriptor + Client::Offsets::PropertyDescriptor::Type);
    if (!IsUserPointer(typePtr))
    {
        return 0;
    }
    return *reinterpret_cast<const std::uint32_t*>(
        typePtr + Client::Offsets::ReflectionType::TypeId);
}

// GetProperty/SetProperty omit SharedString and BinaryString and throw std::runtime_error
bool TryReadStringTypeProperty(
    std::uintptr_t libBase,
    void* L,
    std::uintptr_t descriptor,
    std::uintptr_t instance,
    std::uint32_t typeId,
    bool& handled,
    int& errorResult)
{
    handled = false;
    if (typeId != Client::Offsets::ReflectionType::IdSharedString &&
        typeId != Client::Offsets::ReflectionType::IdBinaryString)
    {
        return true;
    }

    handled = true;
    const auto getSetImpl = *reinterpret_cast<const std::uintptr_t*>(
        descriptor + Client::Offsets::PropertyDescriptor::GetSetImpl);
    if (!IsUserPointer(getSetImpl))
    {
        errorResult = ThrowReflectionError(libBase, L, "Property has no GetSetImpl");
        return false;
    }

    const auto vtable = *reinterpret_cast<const std::uintptr_t*>(getSetImpl);
    if (!IsUserPointer(vtable))
    {
        errorResult = ThrowReflectionError(libBase, L, "Property GetSetImpl has invalid vtable");
        return false;
    }

    const auto getFn = *reinterpret_cast<const GetSetGetFn*>(
        vtable + Client::Offsets::GetSetImpl::VtableGet);
    if (getFn == nullptr)
    {
        errorResult = ThrowReflectionError(libBase, L, "Property GetSetImpl getter is null");
        return false;
    }

    if (typeId == Client::Offsets::ReflectionType::IdSharedString)
    {
        std::uintptr_t impl = 0;
        getFn(&impl, reinterpret_cast<void*>(getSetImpl), reinterpret_cast<void*>(instance));
        if (!IsUserPointer(impl))
        {
            errorResult = ThrowReflectionError(libBase, L, "Failed to read SharedString property");
            return false;
        }

        const auto variantIndex = *reinterpret_cast<const std::uint32_t*>(
            impl + Client::Offsets::SharedString::ImplVariantIndex);
        bool pushed = false;
        if (variantIndex == 0)
        {
            pushed = PushLibcxxString(
                libBase,
                L,
                reinterpret_cast<const std::uint8_t*>(
                    impl + Client::Offsets::SharedString::ImplString));
        }

        Client::Functions::Resolve<Client::Functions::SharedStringReleaseFn>(
            libBase,
            Client::Functions::Luau::SharedStringRelease)(&impl);

        if (!pushed)
        {
            errorResult = ThrowReflectionError(
                libBase,
                L,
                "Unsupported SharedString storage variant");
            return false;
        }
        return true;
    }

    alignas(8) std::array<std::uint8_t, 24> outString{};
    getFn(outString.data(), reinterpret_cast<void*>(getSetImpl), reinterpret_cast<void*>(instance));
    const bool pushed = PushLibcxxString(libBase, L, outString.data());
    if ((outString[0] & 1U) != 0)
    {
        std::uintptr_t heapPtr = 0;
        std::memcpy(&heapPtr, outString.data() + (2U * sizeof(std::uintptr_t)), sizeof(heapPtr));
        if (IsUserPointer(heapPtr))
        {
            Client::Functions::Resolve<Client::Functions::RbxFreeFn>(
                libBase,
                Client::Functions::Luau::RbxFree)(reinterpret_cast<void*>(heapPtr));
        }
    }

    if (!pushed)
    {
        errorResult = ThrowReflectionError(libBase, L, "Failed to decode BinaryString property");
        return false;
    }
    return true;
}

int GetThreadIdentity(void* L)
{
    Client::Runtime::PushNumber(L, static_cast<double>(Client::Runtime::GetThreadIdentity(L)));
    return 1;
}

int SetThreadIdentity(void* L)
{
    double identity = 0.0;
    if (Client::Runtime::TryGetNumber(L, 1, identity))
    {
        const auto id = static_cast<std::int32_t>(identity);
        const std::uint64_t capabilities = id >= 8
            ? Client::Runtime::kInternalInitCapabilities
            : (id >= 3 ? Client::Runtime::kScriptCapabilities : 0ULL);
        Client::Runtime::SetThreadCapabilities(L, id, capabilities, GetLibBase());
    }
    return 0;
}

int SetThreadCapabilities(void* L)
{
    const bool ok = Client::Runtime::SetThreadCapabilities(
        L,
        8,
        Client::Runtime::kInternalInitCapabilities,
        GetLibBase());
    Client::Runtime::PushBoolean(L, ok);
    return 1;
}

int IsScriptable(void* L)
{
    const std::uintptr_t libBase = GetLibBase();

    std::uintptr_t instance = 0;
    std::string_view propName;
    int err = 0;
    if (!TryParseInstanceAndProperty(libBase, L, "isscriptable", instance, propName, err))
    {
        return err;
    }

    const std::uintptr_t descriptor = FindPropertyDescriptor(instance, propName);
    if (descriptor == 0)
    {
        Client::Runtime::PushNil(libBase, L);
        return 1;
    }

    Client::Runtime::PushBoolean(L, IsScriptableEffective(instance, descriptor));
    return 1;
}

int SetScriptable(void* L)
{
    const std::uintptr_t libBase = GetLibBase();

    std::uintptr_t instance = 0;
    std::string_view propName;
    int err = 0;
    if (!TryParseInstanceAndProperty(libBase, L, "setscriptable", instance, propName, err))
    {
        return err;
    }

    bool enabled = false;
    if (Client::Runtime::GetTop(L) < 3 || !Client::Runtime::TryGetBoolean(L, 3, enabled))
    {
        return ThrowReflectionError(
            libBase,
            L,
            "bad argument #3 to 'setscriptable' (boolean expected)");
    }

    const std::uintptr_t descriptor = FindPropertyDescriptor(instance, propName);
    if (descriptor == 0)
    {
        Client::Runtime::PushNil(libBase, L);
        return 1;
    }

    const bool previous = IsScriptableEffective(instance, descriptor);
    {
        std::lock_guard lock(gScriptableMutex);
        gScriptableOverrides[instance][descriptor] = enabled;
    }

    // Route Instance __index/__newindex through metatable so per-instance overrides apply
    Client::Runtime::DisableUserdataDirectAccessForObject(L, 1);

    Client::Runtime::PushBoolean(L, previous);
    return 1;
}

int GetHiddenProperty(void* L)
{
    const std::uintptr_t libBase = GetLibBase();

    std::uintptr_t instance = 0;
    std::string_view propName;
    int err = 0;
    if (!TryParseInstanceAndProperty(libBase, L, "gethiddenproperty", instance, propName, err))
    {
        return err;
    }

    const std::uintptr_t descriptor = FindPropertyDescriptor(instance, propName);
    if (descriptor == 0)
    {
        std::string msg = "Property '";
        msg.append(propName);
        msg.append("' does not exist");
        return ThrowReflectionError(libBase, L, msg);
    }

    const bool wasScriptable = IsScriptableEffective(instance, descriptor);
    const ScriptableGuard guard(descriptor, true);
    const std::uint32_t typeId = ReadPropertyTypeId(descriptor);
    try
    {
        bool handled = false;
        int readErr = 0;
        if (!TryReadStringTypeProperty(libBase, L, descriptor, instance, typeId, handled, readErr))
        {
            return readErr;
        }
        if (!handled)
        {
            const PropertyPair pair{descriptor, instance};
            auto ctx = MakeElevatedContext(L);
            Client::Functions::Resolve<Client::Functions::GetPropertyFn>(
                libBase,
                Client::Functions::Luau::GetProperty)(&pair, L, ctx.data());
        }
    }
    catch (const std::exception& ex)
    {
        return ThrowReflectionError(libBase, L, ex.what());
    }

    Client::Runtime::PushBoolean(L, !wasScriptable);
    return 2;
}

int SetHiddenProperty(void* L)
{
    const std::uintptr_t libBase = GetLibBase();

    std::uintptr_t instance = 0;
    std::string_view propName;
    int err = 0;
    if (!TryParseInstanceAndProperty(libBase, L, "sethiddenproperty", instance, propName, err))
    {
        return err;
    }

    if (Client::Runtime::GetTop(L) < 3)
    {
        return ThrowReflectionError(
            libBase,
            L,
            "missing argument #3 to 'sethiddenproperty' (value expected)");
    }

    const std::uintptr_t descriptor = FindPropertyDescriptor(instance, propName);
    if (descriptor == 0)
    {
        std::string msg = "Property '";
        msg.append(propName);
        msg.append("' does not exist");
        return ThrowReflectionError(libBase, L, msg);
    }

    const bool wasScriptable = IsScriptableEffective(instance, descriptor);
    const ScriptableGuard guard(descriptor, true);
    const PropertyPair pair{descriptor, instance};
    auto ctx = MakeElevatedContext(L);
    try
    {
        Client::Functions::Resolve<Client::Functions::SetPropertyFn>(
            libBase,
            Client::Functions::Luau::SetProperty)(&pair, L, ctx.data());
    }
    catch (const std::exception& ex)
    {
        return ThrowReflectionError(libBase, L, ex.what());
    }

    Client::Runtime::PushBoolean(L, !wasScriptable);
    return 1;
}

}

ScopedScriptableOverride::ScopedScriptableOverride(
    std::uintptr_t instance,
    std::string_view propName) noexcept
{
    if (!IsUserPointer(instance) || propName.empty())
    {
        return;
    }

    bool overrideEnabled = false;
    std::uintptr_t descriptor = 0;
    {
        std::lock_guard lock(gScriptableMutex);
        const auto instIt = gScriptableOverrides.find(instance);
        if (instIt == gScriptableOverrides.end())
        {
            return;
        }
        descriptor = FindPropertyDescriptor(instance, propName);
        if (descriptor == 0)
        {
            return;
        }
        const auto propIt = instIt->second.find(descriptor);
        if (propIt == instIt->second.end())
        {
            return;
        }
        overrideEnabled = propIt->second;
    }

    flags_ = reinterpret_cast<std::uint8_t*>(
        descriptor + Client::Offsets::PropertyDescriptor::Flags);
    previous_ = (*flags_ & Client::Offsets::PropertyDescriptor::ScriptableBit) != 0;
    if (overrideEnabled)
    {
        *flags_ |= Client::Offsets::PropertyDescriptor::ScriptableBit;
    }
    else
    {
        *flags_ &= static_cast<std::uint8_t>(~Client::Offsets::PropertyDescriptor::ScriptableBit);
    }
}

ScopedScriptableOverride::~ScopedScriptableOverride() noexcept
{
    if (flags_ == nullptr)
    {
        return;
    }

    if (previous_)
    {
        *flags_ |= Client::Offsets::PropertyDescriptor::ScriptableBit;
    }
    else
    {
        *flags_ &= static_cast<std::uint8_t>(~Client::Offsets::PropertyDescriptor::ScriptableBit);
    }
}

bool HasInstanceScriptableOverride(std::uintptr_t instance, std::string_view propName) noexcept
{
    if (!IsUserPointer(instance) || propName.empty())
    {
        return false;
    }

    std::lock_guard lock(gScriptableMutex);
    const auto instIt = gScriptableOverrides.find(instance);
    if (instIt == gScriptableOverrides.end())
    {
        return false;
    }

    const std::uintptr_t descriptor = FindPropertyDescriptor(instance, propName);
    return descriptor != 0 && instIt->second.find(descriptor) != instIt->second.end();
}

void RegisterReflection(Execution::Environment& env)
{
    env.RegisterFunction("getthreadidentity", &GetThreadIdentity);
    env.RegisterFunction("setthreadidentity", &SetThreadIdentity);
    env.RegisterFunction(
        "setthreadcapabilities",
        &SetThreadCapabilities,
        Execution::FunctionAccess::Internal);
    env.RegisterFunction("isscriptable", &IsScriptable);
    env.RegisterFunction("setscriptable", &SetScriptable);
    env.RegisterFunction("gethiddenproperty", &GetHiddenProperty);
    env.RegisterFunction("sethiddenproperty", &SetHiddenProperty);
}

}
