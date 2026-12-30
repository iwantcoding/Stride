#include <Stride/Bridge/Library/Signals.hpp>

#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <cstdint>
#include <cstring>
#include <string_view>

namespace Stride::Bridge::Library::Signals {
namespace {

ConnectionHandle* GetConnectionHandleFromUpvalue(void* L)
{
    if (L == nullptr)
    {
        return nullptr;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(L);
    const auto ci = *reinterpret_cast<const std::uintptr_t*>(state + Client::Offsets::LuaState::Ci);
    if (!IsUserPointer(ci))
    {
        return nullptr;
    }

    const auto funcSlot = *reinterpret_cast<const std::uintptr_t*>(
        ci + Client::Offsets::CallInfo::Func);
    if (!IsUserPointer(funcSlot))
    {
        return nullptr;
    }

    const auto closure = *reinterpret_cast<const std::uintptr_t*>(funcSlot);
    if (!IsUserPointer(closure))
    {
        return nullptr;
    }

    const auto* upval = reinterpret_cast<const Client::Runtime::Luau::TValue*>(
        closure + Client::Offsets::CClosure::Upvalues);
    if (upval->tt != Client::Offsets::TValue::Userdata)
    {
        return nullptr;
    }

    const auto udata = static_cast<std::uintptr_t>(upval->value);
    if (!IsUserPointer(udata))
    {
        return nullptr;
    }

    return reinterpret_cast<ConnectionHandle*>(udata + Client::Offsets::LuauUserdata::Data);
}

int DispatchConnection(void* L, bool defer)
{
    const std::uintptr_t libBase = GetLibBase();
    auto* handle = GetConnectionHandleFromUpvalue(L);
    if (libBase == 0 || handle == nullptr)
    {
        return 0;
    }

    FireConnectionHandle(libBase, L, *handle, 2, defer);
    return 0;
}

int ConnectionFire(void* L)
{
    return DispatchConnection(L, false);
}

int ConnectionDefer(void* L)
{
    return DispatchConnection(L, true);
}

int ConnectionDisconnect(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    auto* handle = GetConnectionHandleFromUpvalue(L);
    if (libBase == 0 || handle == nullptr)
    {
        return 0;
    }

    DisconnectHandle(libBase, *handle);
    return 0;
}

int ConnectionDisable(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    auto* handle = GetConnectionHandleFromUpvalue(L);
    if (libBase == 0 || handle == nullptr)
    {
        return 0;
    }

    if (handle->kind != SlotKind::C)
    {
        DisableNodeCallback(handle->node);
        if (IsUserPointer(handle->slot))
        {
            *reinterpret_cast<std::uint8_t*>(
                handle->slot + Client::Offsets::Slot::Disabled) |= 1u;
        }
    }
    return 0;
}

int ConnectionEnable(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    auto* handle = GetConnectionHandleFromUpvalue(L);
    if (libBase == 0 || handle == nullptr)
    {
        return 0;
    }

    if (handle->kind != SlotKind::C)
    {
        RestoreNodeCallback(handle->node);
        if (IsUserPointer(handle->slot))
        {
            *reinterpret_cast<std::uint8_t*>(
                handle->slot + Client::Offsets::Slot::Disabled) &= static_cast<std::uint8_t>(~1u);
        }
    }
    return 0;
}

int ConnectionIndex(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    auto* handle = GetConnectionHandleFromUpvalue(L);
    if (libBase == 0 || Client::Runtime::GetTop(L) < 2)
    {
        return 0;
    }

    std::size_t keyLen = 0;
    const char* key = Client::Runtime::ToLString(libBase, L, 2, &keyLen);
    if (key != nullptr && std::string_view(key, keyLen) == "Enabled")
    {
        Client::Runtime::PushBoolean(L, handle != nullptr && IsConnectionEnabled(*handle));
        return 1;
    }

    Client::Runtime::PushNil(libBase, L);
    return 1;
}

void AttachConnectionMethod(
    std::uintptr_t libBase,
    void* L,
    int tableIdx,
    int handleIdx,
    const char* name,
    Client::Functions::LuaCFunction fn)
{
    Client::Runtime::PushValue(libBase, L, handleIdx);
    Client::Runtime::PushCClosure(libBase, L, fn, name, nullptr, 1);
    Client::Runtime::SetField(libBase, L, tableIdx, name);
}

void PushConnectionTable(
    std::uintptr_t libBase,
    void* L,
    const ConnectionHandle& handle)
{
    Client::Runtime::CreateTable(libBase, L, 0, 10);
    const int tableIdx = Client::Runtime::GetTop(L);

    auto* rawHandle = static_cast<ConnectionHandle*>(
        Client::Runtime::NewUserdataTagged(libBase, L, sizeof(ConnectionHandle), 0));
    if (rawHandle != nullptr)
    {
        std::memcpy(rawHandle, &handle, sizeof(ConnectionHandle));
    }
    const int handleIdx = Client::Runtime::GetTop(L);

    Client::Runtime::PushBoolean(L, handle.kind != SlotKind::C);
    Client::Runtime::SetField(libBase, L, tableIdx, "LuaConnection");

    std::uintptr_t connThread = 0;
    bool foreignState = false;
    if (TryGetSlotThread(handle, connThread))
    {
        const auto callerState = reinterpret_cast<std::uintptr_t>(L);
        const auto callerGlobal = *reinterpret_cast<const std::uintptr_t*>(
            callerState + Client::Offsets::LuaState::GlobalState);
        const auto connGlobal = *reinterpret_cast<const std::uintptr_t*>(
            connThread + Client::Offsets::LuaState::GlobalState);
        foreignState = callerGlobal != connGlobal;
    }
    Client::Runtime::PushBoolean(L, foreignState);
    Client::Runtime::SetField(libBase, L, tableIdx, "ForeignState");

    const bool sameVm = IsSameVm(L, connThread);
    if (handle.kind == SlotKind::Lua && sameVm)
    {
        const auto pushWeakRef =
            Client::Functions::Resolve<Client::Functions::PushWeakObjectRefFn>(
                libBase,
                Client::Functions::Luau::PushWeakObjectRef);
        pushWeakRef(
            reinterpret_cast<void*>(handle.slot + Client::Offsets::Slot::LuaWeakObjectRef),
            L);
        std::int32_t fnType = 0;
        if (!Client::Runtime::TryGetValueType(L, -1, fnType) ||
            fnType != Client::Offsets::TValue::Function)
        {
            Client::Runtime::Pop(L, 1);
            Client::Runtime::PushNil(libBase, L);
        }
    }
    else if (handle.kind == SlotKind::Wait)
    {
        Client::Runtime::PushCFunction(libBase, L, &NoopCallback, "wait_stub");
    }
    else
    {
        Client::Runtime::PushNil(libBase, L);
    }
    Client::Runtime::SetField(libBase, L, tableIdx, "Function");

    if (IsUserPointer(connThread) && sameVm)
    {
        Client::Runtime::PushGcObject(L, connThread, Client::Offsets::LuaState::ThreadGcType);
    }
    else
    {
        Client::Runtime::PushNil(libBase, L);
    }
    Client::Runtime::SetField(libBase, L, tableIdx, "Thread");

    AttachConnectionMethod(libBase, L, tableIdx, handleIdx, "Fire", &ConnectionFire);
    AttachConnectionMethod(libBase, L, tableIdx, handleIdx, "Defer", &ConnectionDefer);
    AttachConnectionMethod(libBase, L, tableIdx, handleIdx, "Disconnect", &ConnectionDisconnect);
    AttachConnectionMethod(libBase, L, tableIdx, handleIdx, "Disable", &ConnectionDisable);
    AttachConnectionMethod(libBase, L, tableIdx, handleIdx, "Enable", &ConnectionEnable);

    // query Enabled via __index so native disconnects (Wait/Once) stay reflected on existing tables
    Client::Runtime::CreateTable(libBase, L, 0, 1);
    const int mtIdx = Client::Runtime::GetTop(L);
    Client::Runtime::PushValue(libBase, L, handleIdx);
    Client::Runtime::PushCClosure(libBase, L, &ConnectionIndex, "__index", nullptr, 1);
    Client::Runtime::SetField(libBase, L, mtIdx, "__index");
    Client::Runtime::SetMetaTable(libBase, L, tableIdx);

    Client::Runtime::Pop(L, 1); // pop handle userdata, leaving connection table on top
}

}

int GetConnections(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    if (libBase == 0)
    {
        return 0;
    }

    if (Client::Runtime::GetTop(L) < 1 || !TryGetSignalUserdata(libBase, L, 1))
    {
        return ThrowSignalError(
            libBase,
            L,
            "bad argument #1 to 'getconnections' (RBXScriptSignal expected)");
    }

    std::uintptr_t signal = 0;
    if (!TryAcquireSignalHead(libBase, L, 1, signal))
    {
        Client::Runtime::CreateTable(libBase, L, 0, 0);
        return 1;
    }

    Client::Runtime::CreateTable(libBase, L, 0, 0);
    const int resultTableIdx = Client::Runtime::GetTop(L);

    int outIndex = 1;
    auto node = *reinterpret_cast<const std::uintptr_t*>(
        signal + Client::Offsets::Signal::Head);
    for (int walked = 0; walked < kMaxWalkNodes && IsUserPointer(node); ++walked)
    {
        const auto next = *reinterpret_cast<const std::uintptr_t*>(
            node + Client::Offsets::ConnectionNode::Next);
        const auto nodeSignal = *reinterpret_cast<const std::uintptr_t*>(
            node + Client::Offsets::ConnectionNode::Signal);

        if (nodeSignal == signal)
        {
            ConnectionHandle handle{};
            handle.node = node;
            handle.signal = signal;
            ResolveSlotFromNode(libBase, node, handle.slot, handle.kind);

            PushConnectionTable(libBase, L, handle);
            Client::Runtime::RawSetI(libBase, L, resultTableIdx, outIndex++);
        }

        node = next;
    }

    return 1;
}

}
