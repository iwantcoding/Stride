#include <Stride/Bridge/Library/Signals.hpp>

#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <cstdint>
#include <vector>

namespace Stride::Bridge::Library::Signals {

int FireSignal(void* L)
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
            "bad argument #1 to 'firesignal' (RBXScriptSignal expected)");
    }

    std::uintptr_t signal = 0;
    if (!TryAcquireSignalHead(libBase, L, 1, signal))
    {
        return 0;
    }

    // Snapshot nodes first so Once/Wait disconnects during firing do not break traversal
    std::vector<ConnectionHandle> handles;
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

            if (handle.kind != SlotKind::C && IsConnectionEnabled(handle))
            {
                handles.push_back(handle);
            }
        }

        node = next;
    }

    for (auto& handle : handles)
    {
        FireConnectionHandle(libBase, L, handle, 2, false);
    }

    return 0;
}

}
