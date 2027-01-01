#pragma once

#include <Stride/App/Gui/Editor/EditorPanel.hpp>

#include <imgui.h>

#include <string>

namespace Stride::App::Gui {

void DrawScriptCard(EditorActions& actions, std::string& output, bool canExecute, ImVec2 size);
void DrawOutputCard(EditorActions& actions, std::string& output, ImVec2 size);
void PollScriptFileDialog(std::string& output);

}
