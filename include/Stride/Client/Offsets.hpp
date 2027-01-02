#pragma once

#include <cstdint>
#include <string_view>

namespace Stride::Client::Offsets {

inline constexpr std::string_view BinaryHash = "606787840e852fcaf8d5707cb1c882246d66036a776ed616841c75f75233343d";
inline constexpr std::string_view EngineVersion = "2.750.0.2046";

namespace Children {
inline constexpr std::uintptr_t End = 0x8;
}

namespace ClassDescriptor {
inline constexpr std::uintptr_t Name = 0x8;
}

namespace ByteCode {
inline constexpr std::uintptr_t Owner = 0x8;
inline constexpr std::uintptr_t IsExternal = 0x10;
inline constexpr std::uintptr_t String = 0x18;
inline constexpr std::uintptr_t ExternalData = 0x10;
inline constexpr std::uintptr_t ExternalSize = 0x18;
}

namespace Closure {
inline constexpr std::uintptr_t Tt = 0x1;
inline constexpr std::uintptr_t IsC = 0x3;
inline constexpr std::uintptr_t StackSize = 0x4;
inline constexpr std::uintptr_t NUpvalues = 0x5;
inline constexpr std::uintptr_t Env = 0x10;
inline constexpr std::uint8_t GcType = 7;
}

namespace CClosure {
inline constexpr std::uintptr_t DebugName = 0x18;
inline constexpr std::uintptr_t Continuation = 0x20;
inline constexpr std::uintptr_t F = 0x28;
inline constexpr std::uintptr_t Upvalues = 0x30;
}

namespace CallInfo {
inline constexpr std::uintptr_t Base = 0x0;
inline constexpr std::uintptr_t Func = 0x10;
inline constexpr std::uintptr_t Top = 0x18;
inline constexpr std::uintptr_t Stride = 0x30;
}

namespace DataModel {
inline constexpr std::uintptr_t Singleton = 0x77698C8;
inline constexpr std::uintptr_t Instance = 0x1F0;
inline constexpr std::uintptr_t PlaceId = 0x380;
inline constexpr std::uintptr_t GameLoaded = 0x618;
inline constexpr std::uintptr_t WriteLockOwner = 0x6D8;
inline constexpr std::uintptr_t ParallelStepFlag = 0x740;
}

namespace Instance {
inline constexpr std::uintptr_t This = 0x8;
inline constexpr std::uintptr_t ClassDescriptor = 0x18;
inline constexpr std::uintptr_t Parent = 0x60;
inline constexpr std::uintptr_t Name = 0x68;
inline constexpr std::uintptr_t Children = 0x70;
inline constexpr std::uintptr_t UserdataTag = 0x758A2E8;
inline constexpr std::uintptr_t BridgeCacheKey = 0x236C332;
}

namespace LuaTable {
inline constexpr std::uintptr_t ReadonlyFlags = 0x6;
}

namespace Script {
inline constexpr std::uintptr_t Source = 0x160;
inline constexpr std::uintptr_t State = 0x140;
}

namespace LocalScript {
inline constexpr std::uintptr_t Source = 0x160;
inline constexpr std::uintptr_t State = 0x140;
}

namespace ScriptState {
inline constexpr std::uintptr_t Disabled = 0x4;
inline constexpr std::uintptr_t SlotsBegin = 0x8;
inline constexpr std::uintptr_t SlotsEnd = 0x10;
}

namespace ModuleScript {
inline constexpr std::uintptr_t Source = 0x108;
inline constexpr std::uintptr_t InlineVm = 0x120;
inline constexpr std::uintptr_t InlineState = 0x128;
inline constexpr std::uintptr_t VmStateMap = 0x150;
inline constexpr std::uint8_t StateLoaded = 3;
}

namespace LuaState {
inline constexpr std::uintptr_t Tt = 0x1;
inline constexpr std::uintptr_t Marked = 0x2;
inline constexpr std::uintptr_t Status = 0x3;
inline constexpr std::uintptr_t Namecall = 0x8;
inline constexpr std::uintptr_t GlobalState = 0x18;
inline constexpr std::uintptr_t Base = 0x20;
inline constexpr std::uintptr_t Ci = 0x30;
inline constexpr std::uintptr_t BaseCi = 0x50;
inline constexpr std::uintptr_t Top = 0x38;
inline constexpr std::uintptr_t Stack = 0x40;
inline constexpr std::uintptr_t Userdata = 0x60;
inline constexpr std::uintptr_t GlobalTable = 0x68;
inline constexpr std::uint8_t ThreadGcType = 9;
inline constexpr std::int32_t MinBlockSize = 136;
inline constexpr std::uint8_t StatusOk = 0;
inline constexpr std::uint8_t StatusYield = 1;
inline constexpr std::uint8_t StatusBreak = 6;
}

namespace LibcxxUnorderedMap {
inline constexpr std::uintptr_t FirstNode = 0x10;
inline constexpr std::uintptr_t NodeKey = 0x10;
inline constexpr std::uintptr_t NodeValue = 0x18;
}

namespace GlobalState {
inline constexpr std::uintptr_t CurrentWhite = 0x2A;
inline constexpr std::uintptr_t VmBoundary = 0xA8;
inline constexpr std::uintptr_t AllGcPages = 0x330;
inline constexpr std::uintptr_t UdataDirect = 0x930;
inline constexpr std::uintptr_t UdataDirectStride = 0x48;
inline constexpr std::uintptr_t UdataDirectFields = 0x5068;
}

namespace UdataDirect {
inline constexpr std::uintptr_t IndexTm = 0x00;
inline constexpr std::uintptr_t NewIndexTm = 0x10;
inline constexpr std::uintptr_t NamecallTm = 0x20;
inline constexpr std::uintptr_t IndexCallback = 0x30;
inline constexpr std::uintptr_t NewIndexCallback = 0x38;
inline constexpr std::uintptr_t NamecallCallback = 0x40;
}

namespace LuaPage {
inline constexpr std::uintptr_t ListNext = 0x8;
inline constexpr std::uintptr_t PageSize = 0x20;
inline constexpr std::uintptr_t BlockSize = 0x24;
inline constexpr std::uintptr_t FreeNext = 0x30;
inline constexpr std::uintptr_t BusyBlocks = 0x34;
inline constexpr std::uintptr_t DataExternal = 0x38;
inline constexpr std::uintptr_t Data = 0x40;
}

namespace TValue {
inline constexpr std::uintptr_t Type = 0xC;
inline constexpr std::int32_t Table = 6;
inline constexpr std::int32_t String = Table - 1;
inline constexpr std::int32_t Function = 7;
inline constexpr std::int32_t Userdata = 8;
inline constexpr std::int32_t Object = 12;
inline constexpr std::int32_t Upval = 15;
}

namespace LuauUserdata {
inline constexpr std::uintptr_t Tag = 0x3;
inline constexpr std::uintptr_t Data = 0x10;
inline constexpr std::size_t SharedInstanceSize = 0x10;
inline constexpr std::uintptr_t SharedPtrStrongRefCount = 0x8;
}

namespace LuauString {
inline constexpr std::uintptr_t Length = 0x14;
inline constexpr std::uintptr_t Content = 0x18;
}

namespace LuauClosure {
inline constexpr std::uintptr_t Prototype = 0x18;
inline constexpr std::uintptr_t Uprefs = 0x20;
}

namespace LuauPrototype {
inline constexpr std::uintptr_t MaxStackSize = 0x3;
inline constexpr std::uintptr_t NumParams = 0x4;
inline constexpr std::uintptr_t IsVararg = 0x5;
inline constexpr std::uintptr_t NuPs = 0x6;
inline constexpr std::uintptr_t Source = 0x8;
inline constexpr std::uintptr_t Userdata = 0x28;
inline constexpr std::uintptr_t DebugName = 0x48;
inline constexpr std::uintptr_t Constants = 0x60;
inline constexpr std::uintptr_t ChildPrototypes = 0x90;
inline constexpr std::uintptr_t SizeChildPrototypes = 0x9C;
inline constexpr std::uintptr_t SizeConstants = 0xA8;
inline constexpr std::uintptr_t LineDefined = 0xB0;
}

namespace UpVal {
inline constexpr std::uintptr_t V = 0x8;
}

namespace LuaDebug {
inline constexpr std::uintptr_t Name = 0x00;
inline constexpr std::uintptr_t ShortSrc = 0x08;
inline constexpr std::uintptr_t Source = 0x10;
inline constexpr std::uintptr_t What = 0x18;
inline constexpr std::uintptr_t LineDefined = 0x28;
inline constexpr std::uintptr_t CurrentLine = 0x34;
inline constexpr std::uintptr_t IsVararg = 0x38;
inline constexpr std::uintptr_t NParams = 0x39;
inline constexpr std::uintptr_t NUpvals = 0x3A;
inline constexpr std::uintptr_t ShortSrcBuf = 0x3B;
inline constexpr std::size_t StructSize = 320;
}

namespace RobloxExtraSpace {
inline constexpr std::uintptr_t SharedState = 0x18;
inline constexpr std::uintptr_t Capabilities = 0x40;
inline constexpr std::uintptr_t Script = 0x68;
inline constexpr std::uintptr_t Identity = 0x78;
}

namespace ExtraSpaceSharedState {
inline constexpr std::uintptr_t ScriptContext = 0x28;
inline constexpr std::uintptr_t GlobalScriptState = 0x30;
}

namespace GlobalScriptState {
inline constexpr std::uintptr_t GlobalTable = 0x238;
inline constexpr std::uintptr_t SharedTable = 0x2A8;
}

namespace ScriptContext {
inline constexpr std::uintptr_t GlobalState = 0x470;
inline constexpr std::uintptr_t VmStride = 0x320;
inline constexpr std::uintptr_t RequireBypass = 0xB60;
inline constexpr std::uintptr_t ResumeContext = 0xC38;
}

namespace LiveThreadRef {
inline constexpr std::uintptr_t Thread = 0x28;
inline constexpr std::uintptr_t RefId = 0x34;
inline constexpr std::uintptr_t Size = 0x30;
}

namespace RBXScriptSignal {
inline constexpr std::uintptr_t UserdataTag = 0x7588BA0;
inline constexpr std::uintptr_t SignalBridge = 0x00;
inline constexpr std::uintptr_t BridgeEventDescriptor = 0x00;
inline constexpr std::uintptr_t BridgeEventSource = 0x18;
inline constexpr std::uintptr_t BridgeWeakControl = 0x20;
}

namespace EventDescriptor {
inline constexpr std::uintptr_t SignatureBegin = 0x60;
inline constexpr std::uintptr_t SignatureEnd = 0x68;
}

namespace ParameterDescriptor {
inline constexpr std::size_t Stride = 0x70;
inline constexpr std::uintptr_t Type = 0x08;
inline constexpr std::uintptr_t ClassDescriptor = 0x18;
inline constexpr std::uintptr_t DefaultValue = 0x20;
}

namespace ReflectionType {
inline constexpr std::uintptr_t TypeId = 0x30;
inline constexpr std::uint32_t IdNull = 0;
inline constexpr std::uint32_t IdInt = 2;
inline constexpr std::uint32_t IdInt64 = 3;
inline constexpr std::uint32_t IdFloat = 4;
inline constexpr std::uint32_t IdDouble = 5;
inline constexpr std::uint32_t IdInstance = 8;
inline constexpr std::uint32_t IdBinaryString = 30;
inline constexpr std::uint32_t IdToken = 33;
inline constexpr std::uint32_t IdSharedString = 63;
}

namespace ReflectionVariant {
inline constexpr std::size_t Size = 0x50;
inline constexpr std::uintptr_t Type = 0x00;
inline constexpr std::uintptr_t Storage = 0x08;
inline constexpr std::uintptr_t Value = 0x10;
inline constexpr std::uintptr_t StorageDestroySlot = 0x10;
}

namespace ClassDescriptor {
inline constexpr std::uintptr_t TypeIndex = 0x1C0;
inline constexpr std::uintptr_t MaxSubclassOffset = 0x1C2;
inline constexpr std::uintptr_t MemberMap = 0x1E0;
}

namespace MemberMap {
inline constexpr std::uintptr_t Count = 0x00;
inline constexpr std::uintptr_t Entries = 0x20;
inline constexpr std::size_t EntryStride = 0x10;
inline constexpr std::uintptr_t EntryDescriptor = 0x00;
inline constexpr std::uintptr_t EntryKind = 0x08;
inline constexpr std::uint32_t KindProperty = 0;
}

namespace PropertyDescriptor {
inline constexpr std::uintptr_t Name = 0x08;
inline constexpr std::uintptr_t Type = 0x70;
inline constexpr std::uintptr_t Flags = 0xB2;
inline constexpr std::uintptr_t GetSetImpl = 0xB8;
inline constexpr std::uint8_t ScriptableBit = 0x10;
}

namespace GetSetImpl {
inline constexpr std::uintptr_t VtableGet = 0x20;
inline constexpr std::uintptr_t VtableSet = 0x28;
}

namespace SharedString {
inline constexpr std::uintptr_t ImplVariantIndex = 0x10;
inline constexpr std::uintptr_t ImplString = 0x18;
inline constexpr std::uintptr_t ImplRefCount = 0x38;
}

namespace Instance {
inline constexpr std::uintptr_t FireEventInvocationSlot = 0x20;
}

namespace RBXScriptConnection {
inline constexpr std::uintptr_t UserdataTag = 0x7502EC0;
inline constexpr std::uintptr_t Node = 0x00;
inline constexpr std::uintptr_t SlotNode = 0x08;
inline constexpr std::size_t StructSize = 0x18;
}

namespace Signal {
inline constexpr std::uintptr_t Head = 0x08;
}

namespace ConnectionNode {
inline constexpr std::uintptr_t Callback = 0x08;
inline constexpr std::uintptr_t Next = 0x10;
inline constexpr std::uintptr_t PrevAndFlags = 0x18;
inline constexpr std::uintptr_t Signal = 0x20;
inline constexpr std::uintptr_t Slot = 0x28;
inline constexpr std::uintptr_t ExtendedSlot = 0x30;
}

namespace Slot {
inline constexpr std::uintptr_t LuaVtable = 0x7040D60;
inline constexpr std::uintptr_t WaitVtable = 0x7040C08;
inline constexpr std::uintptr_t Node = 0x08;
inline constexpr std::uintptr_t Disabled = 0x20;
inline constexpr std::uintptr_t ScriptContext = 0x48;
inline constexpr std::uintptr_t WaitWeakObjectRef = 0x50;
inline constexpr std::uintptr_t LuaWeakObjectRef = 0x58;
inline constexpr std::uintptr_t WaitLiveThreadRef = 0x38;
inline constexpr std::uintptr_t LuaLiveThreadRef = 0x68;
inline constexpr std::uintptr_t IsOnce = 0xB5;
}

namespace ScriptResumeResult {
inline constexpr std::uintptr_t Status = 0x00;
inline constexpr std::uintptr_t Size = 0x18;
}

namespace Opcode {
inline constexpr std::uintptr_t DecodeTable = 0x7A6228;
inline constexpr std::uintptr_t StdTable = 0x7A6328;
}

namespace Scheduler {
inline constexpr std::uintptr_t WaitingHybridScriptsJobStepSlot = 0x7045918;
}

namespace Codegen {
[[nodiscard]] inline std::uintptr_t DecryptSelfAdd(std::uintptr_t addr) noexcept
{
    const auto low = *reinterpret_cast<const std::uint32_t*>(addr);
    const auto high = *reinterpret_cast<const std::uint32_t*>(addr + sizeof(std::uint32_t));
    const auto key = static_cast<std::uint32_t>(addr);
    return (static_cast<std::uintptr_t>(high - key) << 32) |
           static_cast<std::uintptr_t>(low - key);
}
}

}
