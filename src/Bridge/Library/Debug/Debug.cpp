#include <Stride/Bridge/Library/Debug.hpp>

#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Runtime/Structs.hpp>

#include <cmath>
#include <cstdint>
#include <limits>
#include <string>

namespace Stride::Bridge::Library::DebugDetail {

bool IsUserPointer(std::uintptr_t pointer) noexcept
{
    return pointer >= kMinUserAddress && pointer <= kMaxUserAddress;
}

int ThrowDebugError(std::uintptr_t libBase, void* L, std::string_view message)
{
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return Client::Runtime::kThrowErrorSentinel;
}

bool TryParsePositiveInt32(void* L, int argIndex, int& outValue)
{
    double number = 0.0;
    if (!Client::Runtime::TryGetNumber(L, argIndex, number) || !std::isfinite(number))
    {
        return false;
    }

    if (number < 1.0 || number > static_cast<double>((std::numeric_limits<int>::max)()))
    {
        return false;
    }

    const double truncated = std::floor(number);
    if (truncated != number)
    {
        return false;
    }

    outValue = static_cast<int>(truncated);
    return true;
}

bool TryResolveCallInfoFrame(
    void* L,
    int argIndex,
    std::string_view callerName,
    std::uintptr_t& outCallInfo,
    int& outLevel,
    std::string& outError)
{
    double rawLevel = 0.0;
    if (!Client::Runtime::TryGetNumber(L, argIndex, rawLevel) || !std::isfinite(rawLevel))
    {
        outError = "bad argument #" + std::to_string(argIndex) + " to '" + std::string(callerName) + "' (number expected)";
        return false;
    }

    if (rawLevel < 1.0 ||
        rawLevel > static_cast<double>((std::numeric_limits<int>::max)()) ||
        std::floor(rawLevel) != rawLevel)
    {
        outError = "bad argument #" + std::to_string(argIndex) + " to '" + std::string(callerName) + "' (invalid level)";
        return false;
    }

    const int level = static_cast<int>(rawLevel);
    const auto state = reinterpret_cast<std::uintptr_t>(L);
    const auto ci = *reinterpret_cast<const std::uintptr_t*>(state + Client::Offsets::LuaState::Ci);
    const auto baseCi = *reinterpret_cast<const std::uintptr_t*>(state + Client::Offsets::LuaState::BaseCi);
    if (!IsUserPointer(ci) || !IsUserPointer(baseCi) || ci <= baseCi)
    {
        outError = std::string(callerName) + ": invalid call stack";
        return false;
    }

    const std::uintptr_t availableBytes = ci - baseCi;
    const std::uintptr_t neededBytes =
        static_cast<std::uintptr_t>(level) * Client::Offsets::CallInfo::Stride;
    if (neededBytes >= availableBytes)
    {
        outError = "bad argument #" + std::to_string(argIndex) + " to '" + std::string(callerName) + "' (level out of range)";
        return false;
    }

    const std::uintptr_t targetCi = ci - neededBytes;
    if (!IsUserPointer(targetCi) || targetCi <= baseCi)
    {
        outError = "bad argument #" + std::to_string(argIndex) + " to '" + std::string(callerName) + "' (level out of range)";
        return false;
    }

    outCallInfo = targetCi;
    outLevel = level;
    return true;
}

bool TryResolveClosure(
    void* L,
    int argIndex,
    std::string_view callerName,
    std::uintptr_t& outClosure,
    bool& outIsC,
    std::string& outError)
{
    std::int32_t valueType = 0;
    if (!Client::Runtime::TryGetValueType(L, argIndex, valueType))
    {
        outError = "bad argument #" + std::to_string(argIndex) + " to '" + std::string(callerName) + "' (function or level expected)";
        return false;
    }

    if (valueType == Client::Offsets::TValue::Function)
    {
        Client::Runtime::Luau::TValue tv{};
        if (!Client::Runtime::TryReadTValue(L, argIndex, tv) ||
            !IsUserPointer(static_cast<std::uintptr_t>(tv.value)))
        {
            outError = std::string(callerName) + ": invalid closure";
            return false;
        }
        outClosure = static_cast<std::uintptr_t>(tv.value);
        outIsC = *reinterpret_cast<const std::uint8_t*>(
            outClosure + Client::Offsets::Closure::IsC) != 0;
        return true;
    }

    std::uintptr_t targetCi = 0;
    int level = 0;
    if (!TryResolveCallInfoFrame(L, argIndex, callerName, targetCi, level, outError))
    {
        return false;
    }

    const auto funcSlot = *reinterpret_cast<const std::uintptr_t*>(
        targetCi + Client::Offsets::CallInfo::Func);
    if (!IsUserPointer(funcSlot) ||
        *reinterpret_cast<const std::int32_t*>(funcSlot + Client::Offsets::TValue::Type) !=
            Client::Offsets::TValue::Function)
    {
        outError = std::string(callerName) + ": stack frame has no function";
        return false;
    }

    const auto closure = *reinterpret_cast<const std::uintptr_t*>(funcSlot);
    if (!IsUserPointer(closure))
    {
        outError = std::string(callerName) + ": invalid frame closure";
        return false;
    }

    outClosure = closure;
    outIsC = *reinterpret_cast<const std::uint8_t*>(
        outClosure + Client::Offsets::Closure::IsC) != 0;
    return true;
}

bool TryResolveLuauPrototype(
    void* L,
    int argIndex,
    std::string_view callerName,
    std::uintptr_t& outProto,
    std::string& outError,
    std::uintptr_t* outClosure)
{
    std::uintptr_t closure = 0;
    bool isC = false;
    if (!TryResolveClosure(L, argIndex, callerName, closure, isC, outError))
    {
        return false;
    }

    if (isC)
    {
        outError = "bad argument #" + std::to_string(argIndex) + " to '" + std::string(callerName) + "' (Lua function expected)";
        return false;
    }

    const auto proto = *reinterpret_cast<const std::uintptr_t*>(
        closure + Client::Offsets::LuauClosure::Prototype);
    if (!IsUserPointer(proto))
    {
        outError = std::string(callerName) + ": invalid prototype";
        return false;
    }

    if (outClosure != nullptr)
    {
        *outClosure = closure;
    }
    outProto = proto;
    return true;
}

namespace {

void CopyExistingDebugEntries(std::uintptr_t libBase, void* thread)
{
    const int existingType = Client::Runtime::GetField(
        libBase,
        thread,
        Client::Runtime::kGlobalsIndex,
        "debug");
    if (existingType != Client::Offsets::TValue::Table)
    {
        Client::Runtime::Pop(thread, 1);
        return;
    }

    Client::Runtime::PushNil(libBase, thread);
    while (Client::Runtime::Next(libBase, thread, -2) != 0)
    {
        std::int32_t keyType = 0;
        if (Client::Runtime::TryGetValueType(thread, -2, keyType) &&
            keyType == Client::Offsets::TValue::String)
        {
            std::size_t keyLen = 0;
            const char* keyStr = Client::Runtime::ToLString(libBase, thread, -2, &keyLen);
            if (keyStr != nullptr && keyLen > 0)
            {
                std::string key(keyStr, keyLen);
                Client::Runtime::PushValue(libBase, thread, -1);
                Client::Runtime::SetField(libBase, thread, -5, key.c_str());
            }
        }
        Client::Runtime::Pop(thread, 1);
    }

    Client::Runtime::Pop(thread, 1);
}

void InitializeDebugNamespace(
    std::uintptr_t libBase,
    void* thread,
    int executorEnvIndex,
    bool executorEnvironmentCreated)
{
    if (!executorEnvironmentCreated || executorEnvIndex <= 0)
    {
        return;
    }

    std::int32_t envType = 0;
    if (!Client::Runtime::TryGetValueType(thread, executorEnvIndex, envType) ||
        envType != Client::Offsets::TValue::Table)
    {
        return;
    }

    Client::Runtime::CreateTable(libBase, thread, 0, 16);
    CopyExistingDebugEntries(libBase, thread);

    struct DebugEntry
    {
        const char* name;
        const char* debugName;
        Client::Functions::LuaCFunction fn;
    };

    constexpr DebugEntry kEntries[] = {
        {"getconstant", "debug.getconstant", &DebugGetConstant},
        {"getconstants", "debug.getconstants", &DebugGetConstants},
        {"setconstant", "debug.setconstant", &DebugSetConstant},
        {"getupvalue", "debug.getupvalue", &DebugGetUpvalue},
        {"getupvalues", "debug.getupvalues", &DebugGetUpvalues},
        {"setupvalue", "debug.setupvalue", &DebugSetUpvalue},
        {"getproto", "debug.getproto", &DebugGetProto},
        {"getprotos", "debug.getprotos", &DebugGetProtos},
        {"getstack", "debug.getstack", &DebugGetStack},
        {"setstack", "debug.setstack", &DebugSetStack},
        {"getinfo", "debug.getinfo", &DebugGetInfo},
    };

    for (const auto& entry : kEntries)
    {
        Execution::Environment::PushFunction(libBase, thread, entry.debugName, entry.fn);
        Client::Runtime::SetField(libBase, thread, -2, entry.name);
    }

    Client::Runtime::SetField(libBase, thread, executorEnvIndex, "debug");
}

}

}

namespace Stride::Bridge::Library {

void RegisterDebug(Execution::Environment& env)
{
    env.RegisterInitializer(&DebugDetail::InitializeDebugNamespace);
}

}
