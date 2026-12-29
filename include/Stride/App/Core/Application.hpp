#pragma once

#include <Stride/Deployment/Deployment.hpp>
#include <Stride/Storage/Paths.hpp>
#include <Winux/Winux.h>

namespace Stride::App {

int RunApplication(
    const Storage::Paths& paths,
    Winux::Core::Threading::BackgroundExecutor& executor);

}
