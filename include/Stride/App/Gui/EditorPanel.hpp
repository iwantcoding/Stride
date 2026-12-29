#pragma once

#include <cstdint>
#include <string>

namespace Stride::App::Gui {

struct EditorActions
{
    bool launchRoblox = false;
    bool stopRoblox = false;
    bool execute = false;
    bool clearOutput = false;
    bool minimizeWindow = false;
    bool toggleMaximizeWindow = false;
    bool closeWindow = false;
    bool beginWindowDrag = false;
    bool dragWindowToCursor = false;
    bool endWindowDrag = false;
};

void SetEditorText(const std::string& text);
std::string GetEditorText();
void SetAppIconTexture(std::uint64_t textureId);
EditorActions DrawEditorPanel(
    bool canExecute,
    bool sessionRunning,
    const char* statusText,
    std::string& output);

}
