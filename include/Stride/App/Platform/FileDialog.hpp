#pragma once

#include <string>

namespace Stride::App::Platform {

struct FileDialogResult
{
    bool available = false;
    std::string path;
};

FileDialogResult OpenFileDialog();

}
