#pragma once

#include <cstddef>
#include <cstdint>

namespace Stride::Client::Functions {

using LuaCFunction = int (*)(void* L);
using LuaContinuation = int (*)(void* L, int status);

using LuaNewThreadFn = void* (*)(void* L);
using LuauLoadFn = int (*)(void* L, const char* chunkname, const char* data, std::size_t size, int env);
using LuaResumeFn = int (*)(void* L, void* from, int nargs);
using ScriptContextResumeFn = void* (*)(
    void* result,
    void* contextFace,
    void* const* liveThreadRef,
    std::uint32_t nargs,
    std::uint8_t flag,
    void* callback);
using LuaPushCClosureKFn = void (*)(void* L, LuaCFunction fn, const char* debugname, int nup, LuaContinuation cont);
using LuaCallYieldableFn = int (*)(void* L, int nargs, int nresults);
using LuaSetFieldFn = void (*)(void* L, int idx, const char* k);
using LuaGetFieldFn = int (*)(void* L, int idx, const char* k);
using LuaRawSetIFn = void (*)(void* L, int idx, int n);
using LuaPushLStringFn = void (*)(void* L, const char* s, std::size_t len);
using LuaPushNilFn = void (*)(void* L);
using LuaToLStringFn = const char* (*)(void* L, int idx, std::size_t* len);
using LuaPushValueFn = void (*)(void* L, int idx);
using LuaCreateTableFn = void (*)(void* L, int narr, int nrec);
using LuaSetMetaTableFn = int (*)(void* L, int objindex);
using LuaReplaceFn = void (*)(void* L, int idx);
using JobStepFn = std::uintptr_t (*)(void* job, void* stats);

namespace Luau {
inline constexpr std::uintptr_t lua_newthread = 0x2452F1C;
inline constexpr std::uintptr_t luau_load = 0x245547A;
inline constexpr std::uintptr_t lua_resume = 0x245B857;
inline constexpr std::uintptr_t ScriptContextResume = 0x24587A4;
inline constexpr std::uintptr_t lua_pushcclosurek = 0x236554F;
inline constexpr std::uintptr_t lua_callyieldable = 0x352F5AF;
inline constexpr std::uintptr_t lua_setfield = 0x2364694;
inline constexpr std::uintptr_t lua_getfield = 0x2365239;
inline constexpr std::uintptr_t lua_pushlstring = 0x2364F3D;
inline constexpr std::uintptr_t lua_pushnil = 0x23666D2;
inline constexpr std::uintptr_t lua_tolstring = 0x245BC50;
inline constexpr std::uintptr_t lua_pushvalue = 0x23645CC;
inline constexpr std::uintptr_t lua_createtable = 0x2365184;
inline constexpr std::uintptr_t lua_setmetatable = 0x2365E24;
inline constexpr std::uintptr_t lua_rawseti = 0x24D933A;
inline constexpr std::uintptr_t lua_replace = 0x2453600;
}

template <typename Fn>
[[nodiscard]] inline Fn Resolve(std::uintptr_t libBase, std::uintptr_t rva) noexcept
{
    return reinterpret_cast<Fn>(libBase + rva);
}

}
