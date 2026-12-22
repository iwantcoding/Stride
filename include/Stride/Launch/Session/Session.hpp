#pragma once

#include <Stride/Deployment/Deployment.hpp>
#include <Stride/Storage/Paths.hpp>

namespace Stride::Launch::Session {

int RunRoblox(
    const Storage::Paths& paths,
    const Deployment::InstalledVersion& installedVersion);

}
