#include <Stride/Bridge/Input/Validation.hpp>

namespace Stride::Bridge::Input {

ValidationResult ValidateRequest(const ExecutionRequest& request)
{
    if (request.chunkName.empty())
    {
        return {.valid = false, .error = "Chunk name must not be empty."};
    }

    if (request.source.empty())
    {
        return {.valid = false, .error = "Source must not be empty."};
    }

    if (request.options.optimizationLevel < 0 || request.options.optimizationLevel > 2)
    {
        return {.valid = false, .error = "Optimization level must be between 0 and 2."};
    }

    if (request.options.debugLevel < 0 || request.options.debugLevel > 2)
    {
        return {.valid = false, .error = "Debug level must be between 0 and 2."};
    }

    return {.valid = true, .error = {}};
}

}
