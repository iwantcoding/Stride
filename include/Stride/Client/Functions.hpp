#pragma once

#include <cstddef>
#include <cstdint>

namespace Stride::Client::Functions {

using LuaCFunction = int (*)(void* L);
using LuaContinuation = int (*)(void* L, int status);

using LuaNewThreadFn = void* (*)(void* L);
using LiveThreadRefAllocatorInitFn = std::uint8_t (*)();
using LiveThreadRefCreateFn = void* (*)(
    void* output,
    void* const* allocator,
    void* const* thread);
using SharedPtrMoveAssignFn = void* (*)(void* destination, void* source);
using LuauLoadFn = int (*)(void* L, const char* chunkname, const char* data, std::size_t size, int env);
using LuaResumeFn = int (*)(void* L, void* from, int nargs);
using ScriptContextResumeFn = void* (*)(
    void* result,
    void* contextFace,
    void* const* liveThreadRef,
    std::uint32_t nargs,
    std::uint8_t flag);
using LuaPushCClosureKFn = void (*)(void* L, LuaCFunction fn, const char* debugname, int nup, LuaContinuation cont);
using LuaNewCClosureFn = std::uintptr_t (*)(void* L, int nelems, std::uintptr_t env);
using LuaNewLClosureFn = std::uintptr_t (*)(void* L, int nelems, std::uintptr_t env, std::uintptr_t proto);
using LuaCallFn = void (*)(void* L, int nargs, int nresults);
using LuaFCallFn = void (*)(void* L, void* ud);
using LuaDPcallFn = int (*)(void* L, LuaFCallFn func, void* ud, std::ptrdiff_t oldTop, std::ptrdiff_t errFunc);
using LuaCallYieldableFn = int (*)(void* L, int nargs, int nresults);
using LuaSetFieldFn = void (*)(void* L, int idx, const char* k);
using LuaGetFieldFn = int (*)(void* L, int idx, const char* k);
using LuaRawGetPTaggedFn = int (*)(void* L, int idx, const void* p, int tag);
using LuaRawSetIFn = void (*)(void* L, int idx, int n);
using LuaPushLStringFn = void (*)(void* L, const char* s, std::size_t len);
using LuaPushNilFn = void (*)(void* L);
using LuaToLStringFn = const char* (*)(void* L, int idx, std::size_t* len);
using LuaPushValueFn = void (*)(void* L, int idx);
using LuaNextFn = int (*)(void* L, int idx);
using LuaPushThreadFn = int (*)(void* L);
using LuaYieldFn = int (*)(void* L, int nresults);
using LuaCreateTableFn = void (*)(void* L, int narr, int nrec);
using LuaNewUserdataTaggedFn = void* (*)(void* L, std::size_t sz, int tag);
using LuaNewUserdataTaggedWithMetatableFn = void* (*)(void* L, std::size_t sz, int tag);
using LuaToUserdataFn = void* (*)(void* L, int idx);
using LuaGetMetaTableFn = int (*)(void* L, int objindex);
using LuaSetMetaTableFn = int (*)(void* L, int objindex);
using LuaSetReadOnlyFn = void (*)(void* L, int objindex, int enabled);
using LuaReplaceFn = void (*)(void* L, int idx);
using LuaGetInfoFn = int (*)(void* L, int level, const char* what, void* ar);
using PushWeakObjectRefFn = void (*)(void* weakRef, void* L);
using PushInstanceFn = void (*)(void* L, const void* sharedInstance);
using GetThreadIdentityContextFn = std::uintptr_t (*)(void* key, int flag);
using IdentityToBasicCapabilitiesFn = std::uint64_t (*)(const std::int32_t* identity);
using GetLockThreadIdFn = std::uintptr_t (*)();
using JobStepFn = std::uintptr_t (*)(void* job, void* stats);
using EventConnectFn = int (*)(void* L);
using ConnectionDisconnectFn = void (*)(void* connectionData);
using LuaToVariantFn = std::uint8_t (*)(void* L, int idx, void* outVariant, std::uint8_t ignoreNil);
using GetNullTypeFn = void* (*)();
using GetPropertyFn = std::uintptr_t (*)(const void* propertyPair, void* L, void* identityContext);
using SetPropertyFn = std::uintptr_t (*)(const void* propertyPair, void* L, void* identityContext);
using RbxFreeFn = void (*)(void* ptr);
using SharedStringReleaseFn = void (*)(void* sharedStringPtr);
using TryAddStrongRefFn = std::uintptr_t (*)(std::uintptr_t controlBlock);
using ReleaseWeakRefFn = void (*)(std::uintptr_t controlBlock);
using DynamicCastFn = std::uintptr_t (*)(std::uintptr_t ptr, std::uintptr_t srcTypeInfo, std::uintptr_t dstTypeInfo, std::uintptr_t src2DstOffset);

namespace Luau {
inline constexpr std::uintptr_t lua_newthread = 0x2452F1C;
inline constexpr std::uintptr_t LiveThreadRefAllocatorInit = 0x47121F4;
inline constexpr std::uintptr_t LiveThreadRefCreate = 0x245429F;
inline constexpr std::uintptr_t LiveThreadRefAllocator = 0x758DC20;
inline constexpr std::uintptr_t SharedPtrMoveAssign = 0x1BB08BC;
inline constexpr std::uintptr_t luau_load = 0x245547A;
inline constexpr std::uintptr_t lua_resume = 0x245B857;
inline constexpr std::uintptr_t ScriptContextResume = 0x245865C;
inline constexpr std::uintptr_t lua_pushcclosurek = 0x236554F;
inline constexpr std::uintptr_t luaF_newCclosure = 0x23656AA;
inline constexpr std::uintptr_t luaF_newLclosure = 0x2456960;
inline constexpr std::uintptr_t lua_call = 0x2503533;
inline constexpr std::uintptr_t luaD_pcall = 0x24566CD;
inline constexpr std::uintptr_t f_call = 0x352F5F6;
inline constexpr std::uintptr_t lua_callyieldable = 0x352F5AF;
inline constexpr std::uintptr_t lua_setfield = 0x2364694;
inline constexpr std::uintptr_t lua_getfield = 0x2365239;
inline constexpr std::uintptr_t lua_rawgetptagged = 0x236C618;
inline constexpr std::uintptr_t lua_pushlstring = 0x2364F3D;
inline constexpr std::uintptr_t lua_pushnil = 0x23666D2;
inline constexpr std::uintptr_t lua_tolstring = 0x245BC50;
inline constexpr std::uintptr_t lua_pushvalue = 0x23645CC;
inline constexpr std::uintptr_t lua_next = 0x24CA28D;
inline constexpr std::uintptr_t lua_pushthread = 0x236CDF2;
inline constexpr std::uintptr_t lua_yield = 0x250825D;
inline constexpr std::uintptr_t lua_createtable = 0x2365184;
inline constexpr std::uintptr_t lua_newuserdatatagged = 0x24C78AB;
inline constexpr std::uintptr_t lua_newuserdatataggedwithmetatable = 0x236B0B4;
inline constexpr std::uintptr_t lua_touserdata = 0x24C8BD9;
inline constexpr std::uintptr_t lua_getmetatable = 0x2365EF0;
inline constexpr std::uintptr_t lua_setmetatable = 0x2365E24;
inline constexpr std::uintptr_t lua_setreadonly = 0x2365B25;
inline constexpr std::uintptr_t lua_rawseti = 0x24D933A;
inline constexpr std::uintptr_t lua_replace = 0x2453600;
inline constexpr std::uintptr_t lua_getinfo = 0x245BD79;
inline constexpr std::uintptr_t lua_error = 0x352F119;
inline constexpr std::uintptr_t PushWeakObjectRef = 0x245821A;
inline constexpr std::uintptr_t PushInstance = 0x236C332;
inline constexpr std::uintptr_t GetThreadIdentityContext = 0x2C88C00;
inline constexpr std::uintptr_t ThreadIdentityContextKey = 0x74B72A8;
inline constexpr std::uintptr_t IdentityToBasicCapabilities = 0x219A6EC;
inline constexpr std::uintptr_t GetLockThreadId = 0x2C88EC0;
inline constexpr std::uintptr_t EventConnect = 0x24CE966;
inline constexpr std::uintptr_t ConnectionDisconnect = 0x25CE282;
inline constexpr std::uintptr_t LuaToVariant = 0x245EAAA;
inline constexpr std::uintptr_t GetNullType = 0x1BBEEF8;
inline constexpr std::uintptr_t GetProperty = 0x24C65DB;
inline constexpr std::uintptr_t SetProperty = 0x24D3B37;
inline constexpr std::uintptr_t RbxFree = 0x1B9DD5E;
inline constexpr std::uintptr_t SharedStringRelease = 0x228C714;
inline constexpr std::uintptr_t TryAddStrongRef = 0x2C9EE50;
inline constexpr std::uintptr_t ReleaseWeakRef = 0x2C9EE20;
inline constexpr std::uintptr_t DynamicCast = 0x2CD3A70;
inline constexpr std::uintptr_t RttiEventSource = 0x6F086C8;
inline constexpr std::uintptr_t RttiInstance = 0x6F05528;
}

template <typename Fn>
[[nodiscard]] inline Fn Resolve(std::uintptr_t libBase, std::uintptr_t rva) noexcept
{
    return reinterpret_cast<Fn>(libBase + rva);
}

}
