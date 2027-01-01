#pragma once

#include <cstdint>
#include <filesystem>
#include <string>
#include <string_view>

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
bool InitializeScriptTabs(const std::filesystem::path& storageDirectory, std::string& error);
std::string AddTab(std::string title);
bool CloseTab(std::string_view guid);
void SetAppIconTexture(std::uint64_t textureId);
EditorActions DrawEditorPanel(
    bool canExecute,
    bool sessionRunning,
    const char* statusText,
    std::string& output,
    bool showLoadingAnimation,
    std::uint64_t loadingAnimationTexture);

void DrawScriptTabs();
void DrawActiveEditor();
bool DrawWindowChrome(
    EditorActions& actions,
    bool sessionRunning,
    bool sessionLoading,
    const char* statusText);
void ShowHomePage();

}
