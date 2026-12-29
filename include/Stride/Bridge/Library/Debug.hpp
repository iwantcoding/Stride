#pragma once

#include <Stride/Bridge/Execution/Environment.hpp>

#include <cstdint>
#include <string>
#include <string_view>

namespace Stride::Bridge::Library::DebugDetail {

inline constexpr std::uintptr_t kMinUserAddress = 0x10000;
inline constexpr std::uintptr_t kMaxUserAddress = 0x00007FFFFFFFFFFFULL;

bool IsUserPointer(std::uintptr_t pointer) noexcept;
int ThrowDebugError(std::uintptr_t libBase, void* L, std::string_view message);
bool TryParsePositiveInt32(void* L, int argIndex, int& outValue);
bool TryResolveLuauPrototype(
    void* L,
    int argIndex,
    std::string_view callerName,
    std::uintptr_t& outProto,
    std::string& outError,
    std::uintptr_t* outClosure = nullptr);
bool TryResolveClosure(
    void* L,
    int argIndex,
    std::string_view callerName,
    std::uintptr_t& outClosure,
    bool& outIsC,
    std::string& outError);
bool TryResolveCallInfoFrame(
    void* L,
    int argIndex,
    std::string_view callerName,
    std::uintptr_t& outCallInfo,
    int& outLevel,
    std::string& outError);

int DebugGetConstant(void* L);
int DebugGetConstants(void* L);
int DebugSetConstant(void* L);

int DebugGetUpvalue(void* L);
int DebugGetUpvalues(void* L);
int DebugSetUpvalue(void* L);

int DebugGetProto(void* L);
int DebugGetProtos(void* L);

int DebugGetStack(void* L);
int DebugSetStack(void* L);

int DebugGetInfo(void* L);

}
