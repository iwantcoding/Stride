#include <Stride/Bridge/Library/Signals.hpp>

#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Functions.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <cstdint>
#include <mutex>
#include <string_view>
#include <unordered_map>

namespace Stride::Bridge::Library::Signals {
namespace {

std::mutex g_disabledCallbacksMutex;
std::unordered_map<std::uintptr_t, std::uintptr_t> g_disabledCallbacks;

void NoOpConnectionCallback(std::uintptr_t, std::uintptr_t) noexcept
{
}

}

bool IsUserPointer(std::uintptr_t addr) noexcept
{
    return addr >= kMinUserAddress && addr <= kMaxUserAddress;
}

int ThrowSignalError(std::uintptr_t libBase, void* L, std::string_view message)
{
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return Client::Runtime::kThrowErrorSentinel;
}

int NoopCallback(void* L)
{
    (void)L;
    return 0;
}

void DisableNodeCallback(std::uintptr_t node)
{
    if (!IsUserPointer(node))
    {
        return;
    }

    auto* callbackPtr = reinterpret_cast<std::uintptr_t*>(
        node + Client::Offsets::ConnectionNode::Callback);
    const std::uintptr_t current = *callbackPtr;
    const auto noopAddr = reinterpret_cast<std::uintptr_t>(&NoOpConnectionCallback);
    if (current == 0 || current == noopAddr)
    {
        return;
    }

    // wait slots ignore Slot::Disabled when fired, so swap the node callback itself
    std::lock_guard<std::mutex> lock(g_disabledCallbacksMutex);
    g_disabledCallbacks.try_emplace(node, current);
    *callbackPtr = noopAddr;
}

void RestoreNodeCallback(std::uintptr_t node)
{
    if (!IsUserPointer(node))
    {
        return;
    }

    std::lock_guard<std::mutex> lock(g_disabledCallbacksMutex);
    const auto it = g_disabledCallbacks.find(node);
    if (it == g_disabledCallbacks.end())
    {
        return;
    }

    auto* callbackPtr = reinterpret_cast<std::uintptr_t*>(
        node + Client::Offsets::ConnectionNode::Callback);
    if (*callbackPtr == reinterpret_cast<std::uintptr_t>(&NoOpConnectionCallback))
    {
        *callbackPtr = it->second;
    }
    g_disabledCallbacks.erase(it);
}

bool TryGetSignalUserdata(std::uintptr_t libBase, void* L, int idx)
{
    if (libBase == 0 || L == nullptr)
    {
        return false;
    }

    const int top = Client::Runtime::GetTop(L);
    const int absIdx = idx > 0 ? idx : top + idx + 1;
    if (absIdx <= 0 || absIdx > top)
    {
        return false;
    }

    const auto state = reinterpret_cast<std::uintptr_t>(L);
    const auto base = *reinterpret_cast<const std::uintptr_t*>(
        state + Client::Offsets::LuaState::Base);
    if (!IsUserPointer(base))
    {
        return false;
    }

    const auto slot = base + static_cast<std::uintptr_t>(absIdx - 1) *
        sizeof(Client::Runtime::Luau::TValue);
    if (*reinterpret_cast<const std::int32_t*>(slot + Client::Offsets::TValue::Type) !=
        Client::Offsets::TValue::Userdata)
    {
        return false;
    }

    const auto udata = *reinterpret_cast<const std::uintptr_t*>(slot);
    if (!IsUserPointer(udata))
    {
        return false;
    }

    const auto expectedTag = *reinterpret_cast<const std::int32_t*>(
        libBase + Client::Offsets::RBXScriptSignal::UserdataTag);
    if (expectedTag < 0 || expectedTag > 255)
    {
        return false;
    }

    const auto actualTag = *reinterpret_cast<const std::uint8_t*>(
        udata + Client::Offsets::LuauUserdata::Tag);
    return actualTag == static_cast<std::uint8_t>(expectedTag);
}

bool TryAcquireSignalHead(std::uintptr_t libBase, void* L, int signalIdx, std::uintptr_t& outSignal)
{
    outSignal = 0;
    const int absSignalIdx = signalIdx > 0
        ? signalIdx
        : Client::Runtime::GetTop(L) + signalIdx + 1;

    // signals storage is lazily allocated on first connect, so shortly connect a probe
    const auto connectFn = Client::Functions::Resolve<Client::Functions::LuaCFunction>(
        libBase,
        Client::Functions::Luau::EventConnect);
    Client::Runtime::PushCFunction(libBase, L, connectFn, "stride_connect");
    Client::Runtime::PushValue(libBase, L, absSignalIdx);
    Client::Runtime::PushCFunction(libBase, L, &NoopCallback, "stride_probe");
    Client::Runtime::Call(libBase, L, 2, 1);

    std::int32_t connType = 0;
    if (!Client::Runtime::TryGetValueType(L, -1, connType) ||
        connType != Client::Runtime::kTypeUserdata)
    {
        Client::Runtime::Pop(L, 1);
        return false;
    }

    void* connData = Client::Runtime::ToUserdata(libBase, L, -1);
    if (connData == nullptr)
    {
        Client::Runtime::Pop(L, 1);
        return false;
    }

    const auto connAddr = reinterpret_cast<std::uintptr_t>(connData);
    const auto node = *reinterpret_cast<const std::uintptr_t*>(
        connAddr + Client::Offsets::RBXScriptConnection::Node);
    if (IsUserPointer(node))
    {
        outSignal = *reinterpret_cast<const std::uintptr_t*>(
            node + Client::Offsets::ConnectionNode::Signal);
    }

    const auto disconnectFn = Client::Functions::Resolve<Client::Functions::ConnectionDisconnectFn>(
        libBase,
        Client::Functions::Luau::ConnectionDisconnect);
    disconnectFn(connData);
    Client::Runtime::Pop(L, 1);

    return IsUserPointer(outSignal);
}

void ResolveSlotFromNode(
    std::uintptr_t libBase,
    std::uintptr_t node,
    std::uintptr_t& outSlot,
    SlotKind& outKind)
{
    outSlot = 0;
    outKind = SlotKind::C;

    // 56-byte ConnectionNodes set bit 2 on PrevAndFlags and place the slot at offset
    const auto prevAndFlags = *reinterpret_cast<const std::uintptr_t*>(
        node + Client::Offsets::ConnectionNode::PrevAndFlags);
    const auto slotOffset = (prevAndFlags & 4u) != 0
        ? Client::Offsets::ConnectionNode::ExtendedSlot
        : Client::Offsets::ConnectionNode::Slot;
    const auto rawSlot = *reinterpret_cast<const std::uintptr_t*>(node + slotOffset);
    if (!IsUserPointer(rawSlot))
    {
        return;
    }

    const auto luaVtable = libBase + Client::Offsets::Slot::LuaVtable;
    const auto waitVtable = libBase + Client::Offsets::Slot::WaitVtable;

    const auto directVtable = *reinterpret_cast<const std::uintptr_t*>(rawSlot);
    if (directVtable == luaVtable)
    {
        outSlot = rawSlot;
        outKind = SlotKind::Lua;
        return;
    }
    if (directVtable == waitVtable)
    {
        outSlot = rawSlot;
        outKind = SlotKind::Wait;
        return;
    }

    // Some nodes point to Slot + offset (embedded SlotNode) instead of the Slot base
    const auto shiftedSlot = rawSlot - sizeof(std::uintptr_t);
    if (IsUserPointer(shiftedSlot))
    {
        const auto shiftedVtable = *reinterpret_cast<const std::uintptr_t*>(shiftedSlot);
        if (shiftedVtable == luaVtable)
        {
            outSlot = shiftedSlot;
            outKind = SlotKind::Lua;
            return;
        }
        if (shiftedVtable == waitVtable)
        {
            outSlot = shiftedSlot;
            outKind = SlotKind::Wait;
            return;
        }
    }

    outSlot = rawSlot;
    outKind = SlotKind::C;
}

bool TryGetSlotThread(const ConnectionHandle& handle, std::uintptr_t& outThread)
{
    outThread = 0;
    if (!IsUserPointer(handle.slot) || handle.kind == SlotKind::C)
    {
        return false;
    }

    const auto refOffset = handle.kind == SlotKind::Wait
        ? Client::Offsets::Slot::WaitLiveThreadRef
        : Client::Offsets::Slot::LuaLiveThreadRef;
    const auto liveThreadRef = *reinterpret_cast<const std::uintptr_t*>(handle.slot + refOffset);
    if (!IsUserPointer(liveThreadRef))
    {
        return false;
    }

    const auto threadPtr = *reinterpret_cast<const std::uintptr_t*>(
        liveThreadRef + Client::Offsets::LiveThreadRef::Thread);
    if (!IsUserPointer(threadPtr))
    {
        return false;
    }

    outThread = threadPtr;
    return true;
}

bool IsSameVm(void* L, std::uintptr_t connThread)
{
    if (L == nullptr || !IsUserPointer(connThread))
    {
        return false;
    }

    const auto callerState = reinterpret_cast<std::uintptr_t>(L);
    const auto callerGlobal = *reinterpret_cast<const std::uintptr_t*>(
        callerState + Client::Offsets::LuaState::GlobalState);
    const auto connGlobal = *reinterpret_cast<const std::uintptr_t*>(
        connThread + Client::Offsets::LuaState::GlobalState);
    if (!IsUserPointer(callerGlobal) || !IsUserPointer(connGlobal))
    {
        return false;
    }

    if (callerGlobal == connGlobal)
    {
        return true;
    }

    // PushWeakObjectRef throws across VM boundaries even if GlobalState differs
    const auto callerVm = *reinterpret_cast<const std::uintptr_t*>(
        callerGlobal + Client::Offsets::GlobalState::VmBoundary);
    const auto connVm = *reinterpret_cast<const std::uintptr_t*>(
        connGlobal + Client::Offsets::GlobalState::VmBoundary);
    return callerVm == connVm;
}

bool IsConnectionEnabled(const ConnectionHandle& handle)
{
    if (!IsUserPointer(handle.node) || !IsUserPointer(handle.signal))
    {
        return false;
    }

    const auto currentSignal = *reinterpret_cast<const std::uintptr_t*>(
        handle.node + Client::Offsets::ConnectionNode::Signal);
    if (currentSignal != handle.signal)
    {
        return false;
    }

    if (handle.kind != SlotKind::C && IsUserPointer(handle.slot))
    {
        const auto disabled = *reinterpret_cast<const std::uint8_t*>(
            handle.slot + Client::Offsets::Slot::Disabled);
        return (disabled & 1u) == 0;
    }

    return true;
}

void DisconnectHandle(std::uintptr_t libBase, ConnectionHandle& handle)
{
    if (handle.kind != SlotKind::C)
    {
        // Restore callback before disconnecting so the map does not retain stale nodes
        RestoreNodeCallback(handle.node);
        if (IsUserPointer(handle.slot))
        {
            *reinterpret_cast<std::uint8_t*>(
                handle.slot + Client::Offsets::Slot::Disabled) |= 1u;
        }
    }

    if (IsUserPointer(handle.node))
    {
        std::uintptr_t rawConn[3] = {handle.node, 0, 0};
        const auto disconnectFn =
            Client::Functions::Resolve<Client::Functions::ConnectionDisconnectFn>(
                libBase,
                Client::Functions::Luau::ConnectionDisconnect);
        disconnectFn(rawConn);
    }
}

void FireConnectionHandle(
    std::uintptr_t libBase,
    void* L,
    ConnectionHandle& handle,
    int firstArgIdx,
    bool defer)
{
    if (libBase == 0 || L == nullptr || !IsConnectionEnabled(handle) || handle.kind == SlotKind::C)
    {
        return;
    }

    const int top = Client::Runtime::GetTop(L);
    const int argCount = top >= firstArgIdx ? top - firstArgIdx + 1 : 0;

    if (handle.kind == SlotKind::Wait)
    {
        // Wait connections have no closure, so we disconnect and resume the yielded thread directly
        std::uintptr_t waitThreadAddr = 0;
        if (!TryGetSlotThread(handle, waitThreadAddr))
        {
            return;
        }

        DisconnectHandle(libBase, handle);

        void* waitThread = reinterpret_cast<void*>(waitThreadAddr);
        for (int i = firstArgIdx; i <= top; ++i)
        {
            Client::Runtime::Luau::TValue argVal{};
            if (Client::Runtime::TryReadTValue(L, i, argVal))
            {
                Client::Runtime::PushTValue(libBase, waitThread, argVal);
            }
        }

        if (defer)
        {
            std::uintptr_t scriptContext = 0;
            if (!Client::Runtime::TryGetThreadScriptContext(L, scriptContext))
            {
                scriptContext = *reinterpret_cast<const std::uintptr_t*>(
                    handle.slot + Client::Offsets::Slot::ScriptContext);
            }
            Client::Runtime::ResumeThroughScriptContext(
                libBase,
                scriptContext,
                waitThread,
                static_cast<std::uint32_t>(argCount),
                true);
        }
        else
        {
            Client::Runtime::ResumeThread(libBase, waitThread, nullptr, argCount);
        }
        return;
    }

    std::uintptr_t connThread = 0;
    if (!TryGetSlotThread(handle, connThread) || !IsSameVm(L, connThread))
    {
        return;
    }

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
        return;
    }

    if (*reinterpret_cast<const std::uint8_t*>(handle.slot + Client::Offsets::Slot::IsOnce) != 0)
    {
        DisconnectHandle(libBase, handle);
    }

    // Run inside a fresh child thread so getfenv(3) does not see the caller frame
    void* childThread = Client::Runtime::NewThread(libBase, L);
    if (childThread == nullptr)
    {
        Client::Runtime::Pop(L, 1);
        return;
    }

    Client::Runtime::Luau::TValue fnVal{};
    if (!Client::Runtime::TryReadTValue(L, -2, fnVal) ||
        !Client::Runtime::PushTValue(libBase, childThread, fnVal))
    {
        Client::Runtime::PopThread(L);
        Client::Runtime::Pop(L, 1);
        return;
    }

    for (int i = firstArgIdx; i <= top; ++i)
    {
        Client::Runtime::Luau::TValue argVal{};
        if (Client::Runtime::TryReadTValue(L, i, argVal))
        {
            Client::Runtime::PushTValue(libBase, childThread, argVal);
        }
    }

    if (defer)
    {
        std::uintptr_t scriptContext = 0;
        if (!Client::Runtime::TryGetThreadScriptContext(L, scriptContext))
        {
            scriptContext = *reinterpret_cast<const std::uintptr_t*>(
                handle.slot + Client::Offsets::Slot::ScriptContext);
        }
        Client::Runtime::ResumeThroughScriptContext(
            libBase,
            scriptContext,
            childThread,
            static_cast<std::uint32_t>(argCount),
            true);
    }
    else
    {
        Client::Runtime::ResumeThread(libBase, childThread, nullptr, argCount);
    }

    Client::Runtime::PopThread(L);
    Client::Runtime::Pop(L, 1);
}

}

namespace Stride::Bridge::Library {

void RegisterSignals(Execution::Environment& env)
{
    env.RegisterFunction("getconnections", &Signals::GetConnections);
    env.RegisterFunction("firesignal", &Signals::FireSignal);
    env.RegisterFunction("replicatesignal", &Signals::ReplicateSignal);
}

}
