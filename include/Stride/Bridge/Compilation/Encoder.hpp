#pragma once

#include <Stride/Client/Runtime/BuildProfile.hpp>

#include <string>
#include <vector>

namespace Stride::Bridge::Compilation {

bool EncodeForClient(std::vector<char>& bytecode, const Client::Runtime::BuildProfile& profile);
bool DecodeForClient(std::string& bytecode, const Client::Runtime::BuildProfile& profile);

}
