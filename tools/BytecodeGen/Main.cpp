#include <Luau/Compiler.h>

#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <iterator>
#include <string>
#include <string_view>

namespace {

struct Options
{
    std::filesystem::path input;
    std::filesystem::path output;
    std::string symbol = "kInitBytecode";
    std::string ns = "Stride::Bridge::Generated";
    std::size_t minSize = 512;
};

bool ParseArgs(int argc, char** argv, Options& out)
{
    for (int i = 1; i < argc; ++i)
    {
        const std::string_view arg = argv[i];
        auto next = [&](std::string_view& value) -> bool {
            if (i + 1 >= argc)
            {
                return false;
            }
            value = argv[++i];
            return true;
        };

        std::string_view value;
        if (arg == "--input" && next(value))
        {
            out.input = value;
        }
        else if (arg == "--output" && next(value))
        {
            out.output = value;
        }
        else if (arg == "--symbol" && next(value))
        {
            out.symbol = value;
        }
        else if (arg == "--namespace" && next(value))
        {
            out.ns = value;
        }
        else if (arg == "--min-size" && next(value))
        {
            out.minSize = static_cast<std::size_t>(std::strtoull(std::string(value).c_str(), nullptr, 10));
        }
        else
        {
            return false;
        }
    }

    return !out.input.empty() && !out.output.empty();
}

}

int main(int argc, char** argv)
{
    Options opts{};
    if (!ParseArgs(argc, argv, opts))
    {
        std::cerr << "Bad args";
        return 1;
    }

    std::ifstream inFile(opts.input, std::ios::binary);
    if (!inFile)
    {
        std::cerr << "Failed to open Luau input: " << opts.input << '\n';
        return 1;
    }

    std::string rawSource((std::istreambuf_iterator<char>(inFile)), std::istreambuf_iterator<char>());
    std::string source;
    if (opts.minSize > 0)
    {
        source = "local _pad = \"";
        source.append(opts.minSize + 8, 'A');
        source += "\"\n";
    }
    source += rawSource;

    Luau::CompileOptions compileOpts{};
    compileOpts.optimizationLevel = 0;
    compileOpts.debugLevel = 1;

    const std::string bytecode = Luau::compile(source, compileOpts);
    if (bytecode.empty() || static_cast<unsigned char>(bytecode[0]) == 0U)
    {
        const std::string error = bytecode.size() > 1 ? bytecode.substr(1) : "Luau compilation failed.";
        std::cerr << opts.input << ": " << error << '\n';
        return 1;
    }

    std::error_code ec;
    std::filesystem::create_directories(opts.output.parent_path(), ec);

    std::ofstream outFile(opts.output, std::ios::binary | std::ios::trunc);
    if (!outFile)
    {
        std::cerr << "Failed to open output header: " << opts.output << '\n';
        return 1;
    }

    outFile << "#pragma once\n\n"
            << "#include <array>\n\n"
            << "namespace " << opts.ns << " {\n\n"
            << "inline constexpr std::array<char, " << bytecode.size() << "> " << opts.symbol << " = {\n";

    outFile << std::hex << std::setfill('0');
    for (std::size_t i = 0; i < bytecode.size(); ++i)
    {
        if (i % 12 == 0)
        {
            outFile << "    ";
        }
        const unsigned int byte = static_cast<unsigned char>(bytecode[i]);
        outFile << "static_cast<char>(0x" << std::setw(2) << byte << ")";
        if (i + 1 < bytecode.size())
        {
            outFile << ",";
        }
        outFile << ((i % 12 == 11 || i + 1 == bytecode.size()) ? "\n" : " ");
    }

    outFile << "};\n\n}\n";
    return 0;
}
