#pragma once

#include <cstddef>
#include <cstdint>

namespace Stride::Client::Runtime::Luau {

struct TValue
{
    std::uint64_t value;
    std::uint32_t extra;
    std::int32_t tt;
};

struct Closure
{
    std::uint8_t marked;
    std::uint8_t tt;
    std::byte pad0;
    std::uint8_t isC;
    std::uint8_t nUpvalues;
    std::byte pad1;
    std::uint8_t stackSize;
    std::byte pad2[0x9];
    std::uintptr_t env;
};

struct CallInfo
{
    std::uintptr_t base;
    std::byte pad0[0x8];
    std::uintptr_t func;
    std::uintptr_t top;
    std::byte pad1[0x10];
};

struct Proto
{
    std::byte pad0[0x28];
    const std::uint64_t* userdata;
};

struct CClosure
{
    std::byte pad0[0x28];
    std::uintptr_t f;
};

struct LuaTable
{
    std::byte pad0[0x18];
    std::uintptr_t metatable;
    std::uintptr_t array;
};

struct LuaState
{
    std::byte pad0[0x20];
    std::uintptr_t base;
    std::uintptr_t stackLast;
    std::uintptr_t ci;
    std::uintptr_t top;
    std::uintptr_t stack;
};

struct RobloxExtraSpace
{
    std::byte pad0[0x18];
    std::uintptr_t sharedState;
};

struct ExtraSpaceSharedState
{
    std::byte pad0[0x28];
    std::uintptr_t scriptContext;
};

static_assert(offsetof(CallInfo, base) == 0x0);
static_assert(offsetof(CallInfo, func) == 0x10);
static_assert(offsetof(CallInfo, top) == 0x18);
static_assert(sizeof(CallInfo) == 0x30);
static_assert(offsetof(Proto, userdata) == 0x28);
static_assert(offsetof(RobloxExtraSpace, sharedState) == 0x18);
static_assert(offsetof(ExtraSpaceSharedState, scriptContext) == 0x28);

}
