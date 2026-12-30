#include <Stride/Bridge/Library/Signals.hpp>

#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <array>
#include <cstdint>
#include <cstring>
#include <vector>

namespace Stride::Bridge::Library::Signals {

namespace {

struct alignas(16) ReflectionVariant {
    std::byte bytes[Client::Offsets::ReflectionVariant::Size]{};
};

// lock on the Instance weak_ptr control block so it cannot die mid-call
class StrongRefGuard {
public:
    StrongRefGuard() = default;

    explicit StrongRefGuard(std::uintptr_t libBase, std::uintptr_t controlBlock) noexcept
        : m_libBase(libBase)
    {
        if (!IsUserPointer(controlBlock))
            return;

        const auto tryAdd = Client::Functions::Resolve<Client::Functions::TryAddStrongRefFn>(
            libBase,
            Client::Functions::Luau::TryAddStrongRef);
        m_controlBlock = tryAdd(controlBlock);
    }

    ~StrongRefGuard()
    {
        if (m_controlBlock == 0)
            return;

        // __sync_fetch_and_add(..., -1) == 0 means we dropped the last strong ref
        auto* strongRef = reinterpret_cast<volatile std::int64_t*>(
            m_controlBlock + Client::Offsets::LuauUserdata::SharedPtrStrongRefCount);
        if (__sync_fetch_and_add(strongRef, -1) == 0) {
            const auto vtable = *reinterpret_cast<const std::uintptr_t*>(m_controlBlock);
            if (IsUserPointer(vtable)) {
                using DestroyFn = void (*)(std::uintptr_t);
                const auto destroy = *reinterpret_cast<const DestroyFn*>(vtable + 0x10);
                if (destroy != nullptr)
                    destroy(m_controlBlock);
            }
            const auto releaseWeak = Client::Functions::Resolve<Client::Functions::ReleaseWeakRefFn>(
                m_libBase,
                Client::Functions::Luau::ReleaseWeakRef);
            releaseWeak(m_controlBlock);
        }
    }

    StrongRefGuard(const StrongRefGuard&) = delete;
    StrongRefGuard& operator=(const StrongRefGuard&) = delete;

    [[nodiscard]] bool IsLocked() const noexcept { return m_controlBlock != 0; }

private:
    std::uintptr_t m_libBase{0};
    std::uintptr_t m_controlBlock{0};
};

// container for Reflection::Variant elements so every variant is destroyed on error or exit
class VariantVectorGuard {
public:
    explicit VariantVectorGuard(std::uintptr_t nullType) noexcept
        : m_nullType(nullType)
    {
    }

    ~VariantVectorGuard()
    {
        for (auto& variant : m_variants) {
            const auto storage = *reinterpret_cast<const std::uintptr_t*>(
                variant.bytes + Client::Offsets::ReflectionVariant::Storage);
            if (IsUserPointer(storage)) {
                using DestroyStorageFn = void (*)(void*);
                const auto destroy = *reinterpret_cast<const DestroyStorageFn*>(
                    storage + Client::Offsets::ReflectionVariant::StorageDestroySlot);
                if (destroy != nullptr)
                    destroy(variant.bytes + Client::Offsets::ReflectionVariant::Value);
            }
        }
    }

    VariantVectorGuard(const VariantVectorGuard&) = delete;
    VariantVectorGuard& operator=(const VariantVectorGuard&) = delete;

    ReflectionVariant& EmplaceNull()
    {
        auto& variant = m_variants.emplace_back();
        std::memset(variant.bytes, 0, sizeof(variant.bytes));
        std::memcpy(
            variant.bytes + Client::Offsets::ReflectionVariant::Type,
            &m_nullType,
            sizeof(m_nullType));
        return variant;
    }

    [[nodiscard]] std::array<std::uintptr_t, 3> RawSpan() const noexcept
    {
        const auto begin = reinterpret_cast<std::uintptr_t>(m_variants.data());
        const auto end = begin + m_variants.size() * sizeof(ReflectionVariant);
        return {begin, end, end};
    }

private:
    std::uintptr_t m_nullType{0};
    std::vector<ReflectionVariant> m_variants;
};

[[nodiscard]] bool IsNumericTypeId(std::uint32_t typeId) noexcept
{
    return typeId == Client::Offsets::ReflectionType::IdInt ||
           typeId == Client::Offsets::ReflectionType::IdInt64 ||
           typeId == Client::Offsets::ReflectionType::IdFloat ||
           typeId == Client::Offsets::ReflectionType::IdDouble;
}

// EventDescriptor serialization expects exact Reflection::Type* (e.g. int/float), not Luau's double
void ConvertDoubleVariantToNumeric(
    ReflectionVariant& variant,
    std::uintptr_t expectedType,
    std::uint32_t expectedId) noexcept
{
    double numericValue = 0.0;
    std::memcpy(
        &numericValue,
        variant.bytes + Client::Offsets::ReflectionVariant::Value,
        sizeof(numericValue));

    std::memset(
        variant.bytes + Client::Offsets::ReflectionVariant::Value,
        0,
        Client::Offsets::ReflectionVariant::Size - Client::Offsets::ReflectionVariant::Value);

    switch (expectedId) {
    case Client::Offsets::ReflectionType::IdInt: {
        const auto intVal = static_cast<std::int32_t>(static_cast<std::int64_t>(numericValue));
        std::memcpy(
            variant.bytes + Client::Offsets::ReflectionVariant::Value,
            &intVal,
            sizeof(intVal));
        break;
    }
    case Client::Offsets::ReflectionType::IdInt64: {
        const auto int64Val = static_cast<std::int64_t>(numericValue);
        std::memcpy(
            variant.bytes + Client::Offsets::ReflectionVariant::Value,
            &int64Val,
            sizeof(int64Val));
        break;
    }
    case Client::Offsets::ReflectionType::IdFloat: {
        const auto floatVal = static_cast<float>(numericValue);
        std::memcpy(
            variant.bytes + Client::Offsets::ReflectionVariant::Value,
            &floatVal,
            sizeof(floatVal));
        break;
    }
    default:
        std::memcpy(
            variant.bytes + Client::Offsets::ReflectionVariant::Value,
            &numericValue,
            sizeof(numericValue));
        break;
    }

    std::memcpy(
        variant.bytes + Client::Offsets::ReflectionVariant::Type,
        &expectedType,
        sizeof(expectedType));
}

[[nodiscard]] bool IsInstanceMatchesClass(
    const ReflectionVariant& variant,
    std::uintptr_t expectedClassDesc) noexcept
{
    if (expectedClassDesc == 0)
        return true;

    const auto instPtr = *reinterpret_cast<const std::uintptr_t*>(
        variant.bytes + Client::Offsets::ReflectionVariant::Value);
    if (!IsUserPointer(instPtr))
        return false;

    const auto instClassDesc = *reinterpret_cast<const std::uintptr_t*>(instPtr + 0x18);
    if (!IsUserPointer(instClassDesc) || !IsUserPointer(expectedClassDesc))
        return false;

    const auto instIdx = *reinterpret_cast<const std::uint16_t*>(
        instClassDesc + Client::Offsets::ClassDescriptor::TypeIndex);
    const auto expectedIdx = *reinterpret_cast<const std::uint16_t*>(
        expectedClassDesc + Client::Offsets::ClassDescriptor::TypeIndex);
    const auto maxOffset = *reinterpret_cast<const std::uint16_t*>(
        expectedClassDesc + Client::Offsets::ClassDescriptor::MaxSubclassOffset);

    return static_cast<std::uint32_t>(instIdx - expectedIdx) <= static_cast<std::uint32_t>(maxOffset);
}

[[nodiscard]] bool ValidateAndCoerceVariantAgainstParam(
    ReflectionVariant& variant,
    std::uintptr_t paramAddr) noexcept
{
    const auto expectedType = *reinterpret_cast<const std::uintptr_t*>(
        paramAddr + Client::Offsets::ParameterDescriptor::Type);
    const auto actualType = *reinterpret_cast<const std::uintptr_t*>(
        variant.bytes + Client::Offsets::ReflectionVariant::Type);
    if (!IsUserPointer(expectedType) || !IsUserPointer(actualType))
        return false;

    const auto expectedId = *reinterpret_cast<const std::uint32_t*>(
        expectedType + Client::Offsets::ReflectionType::TypeId);

    if (actualType == expectedType) {
        if (expectedId == Client::Offsets::ReflectionType::IdInstance) {
            const auto expectedClass = *reinterpret_cast<const std::uintptr_t*>(
                paramAddr + Client::Offsets::ParameterDescriptor::ClassDescriptor);
            return IsInstanceMatchesClass(variant, expectedClass);
        }
        return true;
    }

    const auto actualId = *reinterpret_cast<const std::uint32_t*>(
        actualType + Client::Offsets::ReflectionType::TypeId);

    // Lua numbers arrive from LuaToVariant as Type::double, so coerce to int/int64/float/double
    if (IsNumericTypeId(expectedId) && actualId == Client::Offsets::ReflectionType::IdDouble) {
        ConvertDoubleVariantToNumeric(variant, expectedType, expectedId);
        return true;
    }

    // SharedPtr<Instance> or derived Instance reflection types share TypeId == 8
    if (expectedId == Client::Offsets::ReflectionType::IdInstance &&
        actualId == Client::Offsets::ReflectionType::IdInstance) {
        const auto expectedClass = *reinterpret_cast<const std::uintptr_t*>(
            paramAddr + Client::Offsets::ParameterDescriptor::ClassDescriptor);
        return IsInstanceMatchesClass(variant, expectedClass);
    }

    return false;
}

}

int ReplicateSignal(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0)
        return 0;

    if (Client::Runtime::GetTop(L) < 1 || !TryGetSignalUserdata(libBase, L, 1))
        return ThrowSignalError(libBase, L, "invalid argument #1 to 'replicatesignal' (RBXScriptSignal expected)");

    const auto toUserdata = Client::Functions::Resolve<Client::Functions::LuaToUserdataFn>(
        libBase,
        Client::Functions::Luau::lua_touserdata);
    const auto signalUdata = reinterpret_cast<std::uintptr_t>(toUserdata(L, 1));
    if (!IsUserPointer(signalUdata))
        return ThrowSignalError(libBase, L, "invalid RBXScriptSignal userdata");

    const auto signalBridge = *reinterpret_cast<const std::uintptr_t*>(
        signalUdata + Client::Offsets::RBXScriptSignal::SignalBridge);
    if (!IsUserPointer(signalBridge))
        return ThrowSignalError(libBase, L, "invalid RBXScriptSignal bridge");

    const auto eventDesc = *reinterpret_cast<const std::uintptr_t*>(
        signalBridge + Client::Offsets::RBXScriptSignal::BridgeEventDescriptor);
    if (!IsUserPointer(eventDesc))
        return ThrowSignalError(libBase, L, "signal cannot be replicated (missing event descriptor)");

    const auto eventSource = *reinterpret_cast<const std::uintptr_t*>(
        signalBridge + Client::Offsets::RBXScriptSignal::BridgeEventSource);
    const auto weakControl = *reinterpret_cast<const std::uintptr_t*>(
        signalBridge + Client::Offsets::RBXScriptSignal::BridgeWeakControl);
    if (!IsUserPointer(eventSource) || !IsUserPointer(weakControl))
        return ThrowSignalError(libBase, L, "signal cannot be replicated (missing instance)");

    StrongRefGuard instanceLock(libBase, weakControl);
    if (!instanceLock.IsLocked())
        return ThrowSignalError(libBase, L, "signal cannot be replicated (instance destroyed)");

    const auto dynCast = Client::Functions::Resolve<Client::Functions::DynamicCastFn>(
        libBase,
        Client::Functions::Luau::DynamicCast);
    const auto instancePtr = dynCast(
        eventSource,
        libBase + Client::Functions::Luau::RttiEventSource,
        libBase + Client::Functions::Luau::RttiInstance,
        0);
    if (!IsUserPointer(instancePtr))
        return ThrowSignalError(libBase, L, "signal cannot be replicated (owner is not an Instance)");

    const auto paramsBegin = *reinterpret_cast<const std::uintptr_t*>(
        eventDesc + Client::Offsets::EventDescriptor::SignatureBegin);
    const auto paramsEnd = *reinterpret_cast<const std::uintptr_t*>(
        eventDesc + Client::Offsets::EventDescriptor::SignatureEnd);

    std::size_t paramCount = 0;
    if (IsUserPointer(paramsBegin) && paramsEnd >= paramsBegin)
        paramCount = (paramsEnd - paramsBegin) / Client::Offsets::ParameterDescriptor::Stride;

    const int top = Client::Runtime::GetTop(L);
    const auto providedCount = static_cast<std::size_t>(top > 1 ? top - 1 : 0);

    const auto getNullType = Client::Functions::Resolve<Client::Functions::GetNullTypeFn>(
        libBase,
        Client::Functions::Luau::GetNullType);
    const auto nullType = reinterpret_cast<std::uintptr_t>(getNullType());

    std::size_t requiredCount = 0;
    for (std::size_t i = 0; i < paramCount; ++i) {
        const auto paramAddr = paramsBegin + i * Client::Offsets::ParameterDescriptor::Stride;
        const auto defaultType = *reinterpret_cast<const std::uintptr_t*>(
            paramAddr + Client::Offsets::ParameterDescriptor::DefaultValue +
            Client::Offsets::ReflectionVariant::Type);
        if (defaultType == 0 || defaultType == nullType)
            requiredCount = i + 1;
    }

    if (providedCount < requiredCount || providedCount > paramCount)
        return ThrowSignalError(libBase, L, "invalid number of arguments to 'replicatesignal'");

    const auto luaToVariant = Client::Functions::Resolve<Client::Functions::LuaToVariantFn>(
        libBase,
        Client::Functions::Luau::LuaToVariant);

    VariantVectorGuard args(nullType);
    for (std::size_t i = 0; i < providedCount; ++i) {
        const auto paramAddr = paramsBegin + i * Client::Offsets::ParameterDescriptor::Stride;
        auto& variant = args.EmplaceNull();

        if (luaToVariant(L, static_cast<int>(i + 2), variant.bytes, 1) == 0) {
            const auto defaultType = *reinterpret_cast<const std::uintptr_t*>(
                paramAddr + Client::Offsets::ParameterDescriptor::DefaultValue +
                Client::Offsets::ReflectionVariant::Type);
            if (defaultType == 0 || defaultType == nullType)
                return ThrowSignalError(libBase, L, "invalid argument to 'replicatesignal'");
            continue;
        }

        if (!ValidateAndCoerceVariantAgainstParam(variant, paramAddr))
            return ThrowSignalError(libBase, L, "invalid argument type to 'replicatesignal'");
    }

    const auto instVtable = *reinterpret_cast<const std::uintptr_t*>(instancePtr);
    if (!IsUserPointer(instVtable))
        return ThrowSignalError(libBase, L, "invalid Instance vtable");

    using FireEventInvocationFn = void (*)(
        std::uintptr_t inst,
        std::uintptr_t desc,
        const void* variantVector,
        const void* zeroSystemAddress);

    const auto fireEventInvocation = *reinterpret_cast<const FireEventInvocationFn*>(
        instVtable + Client::Offsets::Instance::FireEventInvocationSlot);
    if (fireEventInvocation == nullptr)
        return ThrowSignalError(libBase, L, "Instance does not support event replication");

    const auto span = args.RawSpan();
    alignas(16) const std::array<std::uint64_t, 2> zeroTarget{0, 0};
    fireEventInvocation(instancePtr, eventDesc, span.data(), zeroTarget.data());

    return 0;
}

} // namespace Stride::Bridge::Library::Signals
