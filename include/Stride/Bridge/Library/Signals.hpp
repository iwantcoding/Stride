#pragma once

#include <Stride/Bridge/Execution/Environment.hpp>

#include <cstdint>
#include <string_view>

namespace Stride::Bridge::Library::Signals {

inline constexpr std::uintptr_t kMinUserAddress = 0x10000;
inline constexpr std::uintptr_t kMaxUserAddress = 0x00007FFFFFFFFFFFULL;
inline constexpr int kMaxWalkNodes = 4096;

enum class SlotKind : std::uint8_t
{
    C = 0,
    Lua = 1,
    Wait = 2,
};

struct ConnectionHandle
{
    std::uintptr_t node = 0;
    std::uintptr_t signal = 0;
    std::uintptr_t slot = 0;
    SlotKind kind = SlotKind::C;
};

bool IsUserPointer(std::uintptr_t addr) noexcept;
int ThrowSignalError(std::uintptr_t libBase, void* L, std::string_view message);
int NoopCallback(void* L);

bool TryGetSignalUserdata(std::uintptr_t libBase, void* L, int idx);
bool TryAcquireSignalHead(std::uintptr_t libBase, void* L, int signalIdx, std::uintptr_t& outSignal);
void ResolveSlotFromNode(
    std::uintptr_t libBase,
    std::uintptr_t node,
    std::uintptr_t& outSlot,
    SlotKind& outKind);
bool TryGetSlotThread(const ConnectionHandle& handle, std::uintptr_t& outThread);
bool IsSameVm(void* L, std::uintptr_t connThread);
bool IsConnectionEnabled(const ConnectionHandle& handle);

void DisableNodeCallback(std::uintptr_t node);
void RestoreNodeCallback(std::uintptr_t node);
void DisconnectHandle(std::uintptr_t libBase, ConnectionHandle& handle);
void FireConnectionHandle(
    std::uintptr_t libBase,
    void* L,
    ConnectionHandle& handle,
    int firstArgIdx,
    bool defer);

int GetConnections(void* L);
int FireSignal(void* L);
int ReplicateSignal(void* L);

}
