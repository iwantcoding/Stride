#include <Stride/Bridge/Compilation/Encoder.hpp>

#include <cstddef>
#include <cstdint>

namespace Stride::Bridge::Compilation {

namespace {

template <typename Buffer>
bool ReadVarInt(const Buffer& buf, std::size_t& offset, std::uint32_t& out)
{
    std::uint32_t result = 0;
    std::uint32_t shift = 0;
    while (offset < buf.size() && shift < 35)
    {
        const auto byte = static_cast<std::uint8_t>(buf[offset++]);
        result |= static_cast<std::uint32_t>(byte & 0x7FU) << shift;
        if ((byte & 0x80U) == 0U)
        {
            out = result;
            return true;
        }
        shift += 7;
    }
    return false;
}

template <typename Buffer>
bool TransformOpcodes(
    Buffer& bytecode,
    const std::array<std::uint8_t, 256>& opcodeMap,
    bool mapBeforeLength)
{
    if (bytecode.size() < 2)
    {
        return false;
    }

    const auto version = static_cast<std::uint8_t>(bytecode[0]);
    if (version < 12)
    {
        return false;
    }

    std::size_t off = 2; // version + typesversion

    std::uint32_t stringCount = 0;
    if (!ReadVarInt(bytecode, off, stringCount))
    {
        return false;
    }
    for (std::uint32_t i = 0; i < stringCount; ++i)
    {
        std::uint32_t len = 0;
        if (!ReadVarInt(bytecode, off, len) || len > bytecode.size() - off)
        {
            return false;
        }
        off += len;
    }

    while (off < bytecode.size())
    {
        const auto idx = static_cast<std::uint8_t>(bytecode[off++]);
        if (idx == 0)
        {
            break;
        }
        std::uint32_t nameRef = 0;
        if (!ReadVarInt(bytecode, off, nameRef))
        {
            return false;
        }
    }

    std::uint32_t protoCount = 0;
    if (!ReadVarInt(bytecode, off, protoCount))
    {
        return false;
    }

    for (std::uint32_t p = 0; p < protoCount; ++p)
    {
        std::uint32_t protoSize = 0;
        if (!ReadVarInt(bytecode, off, protoSize) || protoSize > bytecode.size() - off)
        {
            return false;
        }
        const std::size_t protoStart = off;

        if (bytecode.size() - off < 5)
        {
            return false;
        }
        off += 5;

        std::uint32_t typeInfoSize = 0;
        if (!ReadVarInt(bytecode, off, typeInfoSize) || typeInfoSize > bytecode.size() - off)
        {
            return false;
        }
        off += typeInfoSize;

        std::uint32_t insnCount = 0;
        if (!ReadVarInt(bytecode, off, insnCount) ||
            static_cast<std::size_t>(insnCount) * 4 > bytecode.size() - off)
        {
            return false;
        }

        for (std::uint32_t pc = 0; pc < insnCount;)
        {
            const std::size_t insnOff = off + static_cast<std::size_t>(pc) * 4;
            const auto currentOp = static_cast<std::uint8_t>(bytecode[insnOff]);
            const auto mappedOp = opcodeMap[currentOp];
            const int opLen = Client::Runtime::GetLuauOpLength(mapBeforeLength ? mappedOp : currentOp);
            bytecode[insnOff] = static_cast<char>(mappedOp);
            pc += static_cast<std::uint32_t>(opLen);
        }

        off = protoStart + protoSize;
    }

    return true;
}

}

bool EncodeForClient(std::vector<char>& bytecode, const Client::Runtime::BuildProfile& profile)
{
    if (!TransformOpcodes(bytecode, profile.stdToRawOpcodes, false))
    {
        return false;
    }

    bytecode.insert(bytecode.end(), profile.class1Footer.begin(), profile.class1Footer.end());
    return true;
}

bool DecodeForClient(std::string& bytecode, const Client::Runtime::BuildProfile& profile)
{
    return TransformOpcodes(bytecode, profile.rawToStdOpcodes, true);
}

}
