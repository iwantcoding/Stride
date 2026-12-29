#include <Stride/App/Core/Launcher.hpp>

#include <Winux/Winux.h>

#include <iostream>

int main()
{
    const auto initializeResult = Winux::Platform::Initialize();
    if (initializeResult.Failed())
    {
        std::cerr << "Could not initialize Winux: " << initializeResult.Message() << '\n';
        return 1;
    }
    return Stride::App::RunLauncher();
}
