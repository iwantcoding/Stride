#include <Stride/Bridge/Library/Debug.hpp>

#include <Stride/Bridge/Compilation/Compiler.hpp>
#include <Stride/Bridge/Compilation/Encoder.hpp>
#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Bridge/LuauExecution.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/BuildProfile.hpp>
#include <Stride/Client/Runtime/Capabilities.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Client/Runtime/Structs.hpp>

#include <cstdint>
#include <vector>

namespace Stride::Bridge::Library::DebugDetail {

namespace {

bool PushInactiveProtoWrapper(
    std::uintptr_t libBase,
    void* L,
    std::uintptr_t targetProto)
{
    static const std::vector<char> encodedBytecode = [libBase]() {
        ExecutionRequest request;
        request.chunkName = "inactive_proto";
        request.source = "return function() error('cannot call an inactive proto') end";
        request.options.minBytecodeSize = 0;
        request.options.optimizationLevel = 1;
        auto compiled = Compilation::CompileSource(request);
        if (!compiled.success)
        {
            return std::vector<char>{};
        }
        const auto profile = Client::Runtime::CreateBuildProfile(libBase);
        if (!Compilation::EncodeForClient(compiled.bytecode, profile))
        {
            return std::vector<char>{};
        }
        return compiled.bytecode;
    }();

    if (encodedBytecode.empty())
    {
        return false;
    }

    Client::Runtime::PushValue(libBase, L, Client::Runtime::kGlobalsIndex);
    const int envIndex = Client::Runtime::GetTop(L);
    const int loadStatus = Client::Runtime::LoadBytecode(
        libBase,
        L,
        "inactive_proto",
        encodedBytecode.data(),
        encodedBytecode.size(),
        envIndex);
    if (loadStatus != 0)
    {
        Client::Runtime::Pop(L, 2);
        return false;
    }

    Client::Runtime::Luau::TValue mainTv{};
    if (!Client::Runtime::TryReadTValue(L, -1, mainTv) ||
        !IsUserPointer(static_cast<std::uintptr_t>(mainTv.value)))
    {
        Client::Runtime::Pop(L, 2);
        return false;
    }

    const auto mainClosure = static_cast<std::uintptr_t>(mainTv.value);
    const auto mainProto = *reinterpret_cast<const std::uintptr_t*>(
        mainClosure + Client::Offsets::LuauClosure::Prototype);
    const auto childCount = *reinterpret_cast<const std::int32_t*>(
        mainProto + Client::Offsets::LuauPrototype::SizeChildPrototypes);
    const auto children = *reinterpret_cast<const std::uintptr_t*>(
        mainProto + Client::Offsets::LuauPrototype::ChildPrototypes);
    if (childCount < 1 || !IsUserPointer(children))
    {
        Client::Runtime::Pop(L, 2);
        return false;
    }

    const auto wrapperProto = *reinterpret_cast<const std::uintptr_t*>(children);
    if (!IsUserPointer(wrapperProto))
    {
        Client::Runtime::Pop(L, 2);
        return false;
    }

    *reinterpret_cast<std::uintptr_t*>(wrapperProto + Client::Offsets::LuauPrototype::Source) =
        *reinterpret_cast<const std::uintptr_t*>(targetProto + Client::Offsets::LuauPrototype::Source);
    *reinterpret_cast<std::uintptr_t*>(wrapperProto + Client::Offsets::LuauPrototype::DebugName) =
        *reinterpret_cast<const std::uintptr_t*>(targetProto + Client::Offsets::LuauPrototype::DebugName);
    *reinterpret_cast<std::int32_t*>(wrapperProto + Client::Offsets::LuauPrototype::LineDefined) =
        *reinterpret_cast<const std::int32_t*>(targetProto + Client::Offsets::LuauPrototype::LineDefined);
    *reinterpret_cast<std::uint8_t*>(wrapperProto + Client::Offsets::LuauPrototype::NumParams) =
        *reinterpret_cast<const std::uint8_t*>(targetProto + Client::Offsets::LuauPrototype::NumParams);
    *reinterpret_cast<std::uint8_t*>(wrapperProto + Client::Offsets::LuauPrototype::IsVararg) =
        *reinterpret_cast<const std::uint8_t*>(targetProto + Client::Offsets::LuauPrototype::IsVararg);
    *reinterpret_cast<std::uint8_t*>(wrapperProto + Client::Offsets::LuauPrototype::NuPs) =
        *reinterpret_cast<const std::uint8_t*>(targetProto + Client::Offsets::LuauPrototype::NuPs);

    *reinterpret_cast<const std::uint64_t**>(
        wrapperProto + Client::Offsets::LuauPrototype::Userdata) =
        &Client::Runtime::kInternalInitCapabilities;

    Client::Runtime::Call(libBase, L, 0, 1);
    Client::Runtime::Remove(L, -2);
    return true;
}

std::vector<std::uintptr_t> CollectActiveClosuresForProto(void* L, std::uintptr_t targetProto)
{
    std::vector<std::uintptr_t> matches;
    std::vector<GcObjectEntry> gcEntries;
    std::string error;
    if (!TryCollectGcObjects(L, false, gcEntries, error))
    {
        return matches;
    }

    for (const auto& entry : gcEntries)
    {
        if (entry.valueType != Client::Offsets::TValue::Function || !IsUserPointer(entry.object))
        {
            continue;
        }
        const auto isC = *reinterpret_cast<const std::uint8_t*>(
            entry.object + Client::Offsets::Closure::IsC);
        if (isC != 0)
        {
            continue;
        }
        const auto closureProto = *reinterpret_cast<const std::uintptr_t*>(
            entry.object + Client::Offsets::LuauClosure::Prototype);
        if (closureProto == targetProto)
        {
            matches.push_back(entry.object);
        }
    }

    return matches;
}

}

int DebugGetProto(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t proto = 0;
    std::string error;
    if (!TryResolveLuauPrototype(L, 1, "debug.getproto", proto, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    int index = 0;
    if (!TryParsePositiveInt32(L, 2, index))
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.getproto' (invalid proto index)");
    }

    bool activated = false;
    if (Client::Runtime::GetTop(L) >= 3)
    {
        std::int32_t arg3Type = 0;
        if (Client::Runtime::TryGetValueType(L, 3, arg3Type) &&
            arg3Type != Client::Runtime::kTypeNil)
        {
            if (!Client::Runtime::TryGetBoolean(L, 3, activated))
            {
                return ThrowDebugError(
                    libBase,
                    L,
                    "bad argument #3 to 'debug.getproto' (boolean expected)");
            }
        }
    }

    const auto sizeP = *reinterpret_cast<const std::int32_t*>(
        proto + Client::Offsets::LuauPrototype::SizeChildPrototypes);
    const auto children = *reinterpret_cast<const std::uintptr_t*>(
        proto + Client::Offsets::LuauPrototype::ChildPrototypes);
    if (sizeP <= 0 || !IsUserPointer(children) || index > sizeP)
    {
        return ThrowDebugError(
            libBase,
            L,
            "bad argument #2 to 'debug.getproto' (proto index out of range)");
    }

    const auto targetProto = *reinterpret_cast<const std::uintptr_t*>(
        children + static_cast<std::uintptr_t>(index - 1) * sizeof(std::uintptr_t));
    if (!IsUserPointer(targetProto))
    {
        return ThrowDebugError(libBase, L, "debug.getproto: invalid child prototype");
    }

    if (!activated)
    {
        if (!PushInactiveProtoWrapper(libBase, L, targetProto))
        {
            return ThrowDebugError(libBase, L, "debug.getproto: failed to create inactive proto");
        }
        return 1;
    }

    const auto activeClosures = CollectActiveClosuresForProto(L, targetProto);
    Client::Runtime::CreateTable(libBase, L, static_cast<int>(activeClosures.size()), 0);
    int arrayIndex = 1;
    for (const auto closure : activeClosures)
    {
        Client::Runtime::PushGcObject(L, closure, Client::Offsets::TValue::Function);
        Client::Runtime::RawSetI(libBase, L, -2, arrayIndex++);
    }
    return 1;
}

int DebugGetProtos(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::uintptr_t proto = 0;
    std::string error;
    if (!TryResolveLuauPrototype(L, 1, "debug.getprotos", proto, error))
    {
        return ThrowDebugError(libBase, L, error);
    }

    const auto sizeP = *reinterpret_cast<const std::int32_t*>(
        proto + Client::Offsets::LuauPrototype::SizeChildPrototypes);
    const auto children = *reinterpret_cast<const std::uintptr_t*>(
        proto + Client::Offsets::LuauPrototype::ChildPrototypes);
    if (sizeP < 0)
    {
        return ThrowDebugError(libBase, L, "debug.getprotos: invalid child prototype count");
    }

    Client::Runtime::CreateTable(libBase, L, sizeP, 0);
    if (sizeP > 0 && IsUserPointer(children))
    {
        for (int i = 0; i < sizeP; ++i)
        {
            const auto childProto = *reinterpret_cast<const std::uintptr_t*>(
                children + static_cast<std::uintptr_t>(i) * sizeof(std::uintptr_t));
            if (IsUserPointer(childProto) && PushInactiveProtoWrapper(libBase, L, childProto))
            {
                Client::Runtime::RawSetI(libBase, L, -2, i + 1);
            }
        }
    }

    return 1;
}

}
