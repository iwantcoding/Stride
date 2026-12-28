#include <Stride/Bridge/Compilation/Compiler.hpp>

#include <Luau/Compiler.h>

#include <string>
#include <string_view>

namespace Stride::Bridge::Compilation {

CompileResult CompileSource(const ExecutionRequest& request)
{
    std::string source;
    if (request.options.minBytecodeSize > 0)
    {
        // pass >= 512 byte check
        source = "local _pad = \"";
        source.append(request.options.minBytecodeSize + 8, 'A');
        source += "\"\n";
    }
    source += request.source;

    Luau::CompileOptions opts{};
    opts.optimizationLevel = request.options.optimizationLevel;
    opts.debugLevel = request.options.debugLevel;

    const std::string compiled = Luau::compile(source, opts);
    if (compiled.empty() || static_cast<unsigned char>(compiled[0]) == 0U)
    {
        const std::string error = compiled.size() > 1 ? compiled.substr(1) : "Luau compilation failed.";
        return {.success = false, .bytecode = {}, .error = error};
    }

    return {
        .success = true,
        .bytecode = std::vector<char>(compiled.begin(), compiled.end()),
        .error = {},
    };
}

CompileResult CompileTaskWrapper()
{
    constexpr std::string_view kSource = R"(
local userChunk = ...

task.defer(function()
    local ok, err = xpcall(function()
        -- Stage 2A isolation: test without mutating TLS ThreadIdentityContext
        setthreadidentity(8)
        -- let's actually not do this, security nightmares
        --setthreadcapabilities()
        return userChunk()
    end, function(problem)
        return tostring(problem)
    end)

    if ok then
        __stride_task_complete_success()
    else
        __stride_task_complete_failure(err)
    end
end)

__stride_task_scheduled()
)";

    Luau::CompileOptions opts{};
    opts.optimizationLevel = 1;
    opts.debugLevel = 1;

    const std::string compiled = Luau::compile(std::string(kSource), opts);
    if (compiled.empty() || static_cast<unsigned char>(compiled[0]) == 0U)
    {
        const std::string error = compiled.size() > 1 ? compiled.substr(1) : "Luau task wrapper compilation failed.";
        return {.success = false, .bytecode = {}, .error = error};
    }

    return {
        .success = true,
        .bytecode = std::vector<char>(compiled.begin(), compiled.end()),
        .error = {},
    };
}

}
