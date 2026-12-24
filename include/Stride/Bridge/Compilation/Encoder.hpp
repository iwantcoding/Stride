#pragma once

#include <Stride/Client/Runtime/BuildProfile.hpp>

#include <vector>

namespace Stride::Bridge::Compilation {

bool EncodeForClient(std::vector<char>& bytecode, const Client::Runtime::BuildProfile& profile);

}
