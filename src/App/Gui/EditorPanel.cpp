#include <Stride/App/Gui/EditorPanel.hpp>
#include <Stride/App/Gui/Theme.hpp>

#include <imgui_bundle/external/ImGuiColorTextEdit/ImGuiColorTextEdit/TextEditor.h>
#include <UI/Icons/ImGuiFontAwesome6.h>
#include <imgui.h>

#include <array>
#include <cerrno>
#include <cstdio>
#include <fstream>
#include <string>
#include <sys/wait.h>
#include <unistd.h>
#include <spawn.h>
#include <utility>
#include <vector>

extern char** environ;

namespace Stride::App::Gui {
namespace {

constexpr ImU32 kWindow   = IM_COL32(21, 22, 24, 255);
constexpr ImU32 kCard     = IM_COL32(26, 27, 30, 255);
constexpr ImU32 kInset    = IM_COL32(18, 19, 21, 255);
constexpr ImU32 kButton   = IM_COL32(32, 34, 37, 255);
constexpr ImU32 kSelected = IM_COL32(40, 46, 42, 255);
constexpr ImU32 kLine     = IM_COL32(255, 255, 255, 20);
constexpr ImU32 kText     = IM_COL32(232, 234, 237, 255);
constexpr ImU32 kMuted    = IM_COL32(135, 140, 148, 255);
constexpr ImU32 kAccent   = IM_COL32(163, 211, 156, 255);
constexpr const char* kTitle = "Stride v1.0.0";
ImTextureID gLogoTexture{};

TextEditor& Editor()
{
    static TextEditor editor = [] {
        TextEditor value;
        value.SetLanguage(TextEditor::LookupLanguage("Lua"));
        value.SetText("-- write your script here");
        value.SetShowWhitespacesEnabled(false);
        value.SetShowCurrentLineHighlightEnabled(false);
        auto palette = value.GetPalette();
        const auto setColor = [&palette](TextEditor::Color index, ImU32 color) {
            palette[static_cast<std::size_t>(index)] = color;
        };
        setColor(TextEditor::Color::text, IM_COL32(220, 224, 229, 255));
        setColor(TextEditor::Color::background, kInset);
        setColor(TextEditor::Color::lineNumber, IM_COL32(105, 111, 119, 255));
        setColor(TextEditor::Color::declaration, IM_COL32(151, 196, 158, 255));
        setColor(TextEditor::Color::string, IM_COL32(212, 184, 137, 255));
        setColor(TextEditor::Color::comment, IM_COL32(145, 151, 160, 255));
        setColor(TextEditor::Color::number, IM_COL32(175, 190, 219, 255));
        value.SetPalette(palette);
        return value;
    }();
    return editor;
}

struct FileDialogResult
{
    bool available = false;
    std::string path;
};

FileDialogResult OpenFileDialog()
{
    int descriptors[2];
    if (pipe(descriptors) != 0)
        return {};

    const std::array<std::string, 4> zenity{
        "zenity", "--file-selection", "--title=Open Luau script", "--file-filter=Luau scripts | *.lua *.luau"};
    const std::array<std::string, 3> kdialog{"kdialog", "--getopenfilename", "."};
    std::string selected;

    for (const auto& command : {std::vector<std::string>(zenity.begin(), zenity.end()),
                                std::vector<std::string>(kdialog.begin(), kdialog.end())})
    {
        posix_spawn_file_actions_t actions;
        posix_spawn_file_actions_init(&actions);
        posix_spawn_file_actions_addclose(&actions, descriptors[0]);
        posix_spawn_file_actions_adddup2(&actions, descriptors[1], STDOUT_FILENO);
        posix_spawn_file_actions_addclose(&actions, descriptors[1]);
        std::vector<char*> argv;
        argv.reserve(command.size() + 1);
        for (const auto& argument : command)
            argv.push_back(const_cast<char*>(argument.c_str()));
        argv.push_back(nullptr);

        pid_t process = 0;
        const int status = posix_spawnp(
            &process, argv.front(), &actions, nullptr, argv.data(), environ);
        posix_spawn_file_actions_destroy(&actions);
        if (status != 0)
            continue;

        close(descriptors[1]);
        std::array<char, 4096> buffer{};
        ssize_t count = 0;
        while ((count = read(descriptors[0], buffer.data(), buffer.size())) > 0)
            selected.append(buffer.data(), static_cast<std::size_t>(count));
        close(descriptors[0]);
        int childStatus = 0;
        (void)waitpid(process, &childStatus, 0);
        if (WIFEXITED(childStatus) && WEXITSTATUS(childStatus) == 0)
        {
            while (!selected.empty() && (selected.back() == '\n' || selected.back() == '\r'))
                selected.pop_back();
            return {true, std::move(selected)};
        }
        return {true, {}};
    }
    close(descriptors[0]);
    close(descriptors[1]);
    return {};
}


ImU32 Color(ImU32 color) { return ImGui::GetColorU32(color); }

bool Surface(const char* id, ImVec2 position, ImVec2 size, ImU32 fill = kButton, ImU32 border = kLine)
{
    ImGui::SetCursorPos(position);
    const bool pressed = ImGui::InvisibleButton(id, size);
    const ImVec2 min = ImGui::GetItemRectMin(), max = ImGui::GetItemRectMax();
    auto* draw = ImGui::GetWindowDrawList();
    draw->AddRectFilled(min, max, Color(fill), 8.0f);
    if (ImGui::IsItemHovered())
        draw->AddRectFilled(min, max, IM_COL32(255, 255, 255, 14), 8.0f);
    draw->AddRect(min, max, Color(border), 8.0f);
    return pressed;
}

ImVec2 ItemCenter()
{
    const ImVec2 min = ImGui::GetItemRectMin(), max = ImGui::GetItemRectMax();
    return {(min.x + max.x) * 0.5f, (min.y + max.y) * 0.5f};
}

void CenterText(const char* text, ImU32 color = kText)
{
    const ImVec2 center = ItemCenter(), size = ImGui::CalcTextSize(text);
    ImGui::GetWindowDrawList()->AddText({center.x - size.x * 0.5f, center.y - size.y * 0.5f}, Color(color), text);
}

bool TextButton(const char* id, const char* label, ImVec2 position, ImVec2 size)
{
    const bool pressed = Surface(id, position, size);
    CenterText(label);
    return pressed;
}

void Line(ImVec2 a, ImVec2 b, ImU32 color = kLine, float thickness = 1.0f)
{
    ImGui::GetWindowDrawList()->AddLine(a, b, Color(color), thickness);
}

template <std::size_t N>
void Outline(ImVec2 c, const std::array<ImVec2, N>& points, ImU32 color = kText, float thickness = 1.5f)
{
    for (std::size_t i = 1; i < N; ++i)
        Line({c.x + points[i - 1].x, c.y + points[i - 1].y}, {c.x + points[i].x, c.y + points[i].y}, color, thickness);
}

void Heading(const char* text, ImVec2 position)
{
    ImGui::SetCursorPos(position);
    if (HeadingFont() != nullptr)
        ImGui::PushFont(HeadingFont());
    ImGui::TextUnformatted(text);
    if (HeadingFont() != nullptr)
        ImGui::PopFont();
}

void BeginPanel(const char* id, ImVec2 size, ImU32 fill, ImVec2 padding = {}, bool border = false)
{
    ImGui::PushStyleColor(ImGuiCol_ChildBg, fill);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, padding);
    ImGui::BeginChild(id, size, border);
}

void EndPanel()
{
    ImGui::EndChild();
    ImGui::PopStyleVar();
    ImGui::PopStyleColor();
}


void OpenScript(std::string& output)
{
    const auto dialog = OpenFileDialog();
    if (!dialog.available)
        output += "Install zenity or kdialog to open a script file.\n";
    else if (!dialog.path.empty())
    {
        std::ifstream file(dialog.path, std::ios::binary);
        if (file)
            SetEditorText(std::string(std::istreambuf_iterator<char>(file), {}));
        else
            output += "Could not open file: " + dialog.path + "\n";
    }
}

void DrawScriptCard(EditorActions& actions, std::string& output, bool canExecute, ImVec2 size)
{
    BeginPanel("##script-card", size, kCard, {10, 10}, true);
    Heading("Execute Script", {12, 16});
    const float right = ImGui::GetWindowWidth() - 10.0f;

    if (Surface("##open", {right - 250, 10}, {56, 40}))
        OpenScript(output);
    constexpr std::array folder{ImVec2{-9, -7}, ImVec2{-3, -7}, ImVec2{0, -4}, ImVec2{9, -4},
                                ImVec2{9, 7}, ImVec2{-9, 7}, ImVec2{-9, -7}};
    Outline(ItemCenter(), folder);
    const ImVec2 origin = ImGui::GetWindowPos();
    Line({origin.x + right - 179, origin.y + 17}, {origin.x + right - 179, origin.y + 43});

    ImGui::BeginDisabled(!canExecute);
    if (Surface("##run", {right - 164, 10}, {52, 40}, kSelected, 0))
        actions.execute = true;
    CenterText(ICON_FA_PLAY, kAccent);
    if (Surface("##options", {right - 112, 10}, {40, 40}, kSelected, 0))
        ImGui::OpenPopup("execution-options");
    CenterText(ICON_FA_ANGLE_DOWN, kAccent);
    ImGui::EndDisabled();
    if (ImGui::BeginPopup("execution-options"))
        ImGui::EndPopup();

    if (TextButton("##clear-script", "Clear", {right - 62, 10}, {62, 40}))
        SetEditorText("");

    ImGui::SetCursorPos({10, 60});
    BeginPanel("##editor-inset", {-10, -10}, kInset, {4, 10}, true);
    if (CodeFont() != nullptr)
        ImGui::PushFont(CodeFont());
    Editor().Render("##script-editor", ImVec2(-1.0f, -1.0f), false);
    if (CodeFont() != nullptr)
        ImGui::PopFont();
    EndPanel();
    EndPanel();
}

void DrawOutputCard(EditorActions& actions, const std::string& output, ImVec2 size)
{
    BeginPanel("##output-card", size, kCard, {10, 10}, true);
    Heading("Output", {12, 16});
    if (TextButton("##clear-output", "Clear", {ImGui::GetWindowWidth() - 72, 10}, {62, 40}))
        actions.clearOutput = true;
    ImGui::SetCursorPos({10, 60});
    BeginPanel("##output-inset", {-10, -10}, kInset, {12, 10}, true);
    ImGui::TextUnformatted(output.c_str());
    EndPanel();
    EndPanel();
}

enum class Page { Home, About };

void DrawNavItem(Page page, Page& active, const char* label, float y)
{
    const bool selected = page == active;
    if (Surface(label, {16, y}, {168, 46}, selected ? kSelected : 0, 0))
        active = page;
    const ImVec2 min = ImGui::GetItemRectMin();
    const ImVec2 icon{min.x + 25, min.y + 23};
    auto* draw = ImGui::GetWindowDrawList();
    if (page == Page::Home)
    {
        const ImVec2 size = ImGui::CalcTextSize(ICON_FA_HOUSE);
        draw->AddText({icon.x - size.x * 0.5f, icon.y - size.y * 0.5f}, selected ? kAccent : kText, ICON_FA_HOUSE);
    }
    else
    {
        const ImU32 color = selected ? kAccent : kText;
        draw->AddCircle(icon, 10.0f, color, 0, 1.5f);
        Line({icon.x, icon.y - 1}, {icon.x, icon.y + 5}, color, 2.0f);
        draw->AddCircleFilled({icon.x, icon.y - 5}, 1.5f, color);
    }
    draw->AddText({min.x + 52, icon.y - ImGui::GetTextLineHeight() * 0.5f}, kText, label);
}

void DrawHeader(EditorActions& actions)
{
    BeginPanel("##header", {0, 70}, kWindow);
    const ImVec2 origin = ImGui::GetWindowPos();
    const float width = ImGui::GetWindowWidth();
    if (gLogoTexture != ImTextureID{})
    {
        const ImVec2 min{origin.x + 16, origin.y + 15};
        ImGui::GetWindowDrawList()->AddImage(gLogoTexture, min, {min.x + 40, min.y + 40});
    }
    Heading(kTitle, {68, 20});

    constexpr std::array minimize{ImVec2{-8, 0}, ImVec2{8, 0}};
    constexpr std::array maximize{ImVec2{-7, -7}, ImVec2{7, -7}, ImVec2{7, 7}, ImVec2{-7, 7}, ImVec2{-7, -7}};
    if (Surface("##minimize", {width - 156, 15}, {40, 40}, 0, 0))
        actions.minimizeWindow = true;
    Outline(ItemCenter(), minimize);
    if (Surface("##maximize", {width - 104, 15}, {40, 40}, 0, 0))
        actions.toggleMaximizeWindow = true;
    Outline(ItemCenter(), maximize);
    if (Surface("##close", {width - 52, 15}, {40, 40}, 0, 0))
        actions.closeWindow = true;
    const ImVec2 c = ItemCenter();
    Line({c.x - 7, c.y - 7}, {c.x + 7, c.y + 7}, kText, 1.5f);
    Line({c.x - 7, c.y + 7}, {c.x + 7, c.y - 7}, kText, 1.5f);

    static bool draggingHeader = false;
    if (!draggingHeader && ImGui::IsWindowHovered() && !ImGui::IsAnyItemHovered() &&
        ImGui::IsMouseClicked(ImGuiMouseButton_Left))
    {
        draggingHeader = true;
        actions.beginWindowDrag = true;
    }
    if (draggingHeader && ImGui::IsMouseDown(ImGuiMouseButton_Left))
        actions.dragWindowToCursor = true;
    if (draggingHeader && ImGui::IsMouseReleased(ImGuiMouseButton_Left))
    {
        draggingHeader = false;
        actions.endWindowDrag = true;
    }
    Line({origin.x, origin.y + 69}, {origin.x + width, origin.y + 69});
    EndPanel();
}

void DrawSidebar(EditorActions& actions, Page& active, bool sessionRunning, const char* statusText)
{
    BeginPanel("##sidebar", {200, 0}, kWindow);
    DrawNavItem(Page::Home, active, "Home", 20);
    DrawNavItem(Page::About, active, "About", 72);

    const float height = ImGui::GetWindowHeight();
    const ImVec2 origin = ImGui::GetWindowPos();
    const char* label = sessionRunning ? ICON_FA_STOP "  Stop Roblox" : ICON_FA_ROCKET "  Launch Roblox";
    if (TextButton("##session", label, {16, height - 108}, {168, 40}))
        (sessionRunning ? actions.stopRoblox : actions.launchRoblox) = true;

    Line({origin.x, origin.y + height - 54}, {origin.x + 200, origin.y + height - 54});
    ImGui::GetWindowDrawList()->AddCircleFilled({origin.x + 38, origin.y + height - 27}, 6.0f,
                                                sessionRunning ? kAccent : kMuted);
    ImGui::SetCursorPos({54, height - 27 - ImGui::GetTextLineHeight() * 0.5f});
    ImGui::TextUnformatted(statusText);
    Line({origin.x + 199, origin.y}, {origin.x + 199, origin.y + height});
    EndPanel();
}

}

void SetEditorText(const std::string& text) { Editor().SetText(text); }

std::string GetEditorText() { return Editor().GetText(); }

void SetAppIconTexture(std::uint64_t textureId)
{
    gLogoTexture = static_cast<ImTextureID>(textureId);
}

EditorActions DrawEditorPanel(bool canExecute, bool sessionRunning, const char* statusText, std::string& output)
{
    EditorActions actions;
    static Page activePage = Page::Home;
    const ImGuiViewport* viewport = ImGui::GetMainViewport();
    ImGui::SetNextWindowPos(viewport->WorkPos);
    ImGui::SetNextWindowSize(viewport->WorkSize);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowRounding, 0.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowBorderSize, 0.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(0.0f, 0.0f));
    ImGui::PushStyleVar(ImGuiStyleVar_ChildRounding, 10.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, ImVec2(0.0f, 0.0f));
    ImGui::Begin("##stride-root", nullptr,
                 ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoMove | ImGuiWindowFlags_NoSavedSettings |
                 ImGuiWindowFlags_NoBringToFrontOnFocus | ImGuiWindowFlags_NoNavFocus);

    DrawHeader(actions);
    DrawSidebar(actions, activePage, sessionRunning, statusText);
    ImGui::SameLine();
    BeginPanel("##main", {0, 0}, kWindow);
    if (activePage == Page::Home)
    {
        const ImVec2 area = ImGui::GetContentRegionAvail();
        const float width = area.x - 32.0f;
        const float usable = area.y - 44.0f; // 14 top, 14 gap, 16 bottom
        ImGui::SetCursorPos({16, 14});
        DrawScriptCard(actions, output, canExecute, {width, usable * 0.63f});
        ImGui::SetCursorPos({16, 28 + usable * 0.63f});
        DrawOutputCard(actions, output, {width, usable * 0.37f});
    }
    else
    {
        Heading("About", {24, 22});
        ImGui::SetCursorPos({24, 64});
        ImGui::TextDisabled("Couldn't be bothered more to add a proper description, replace it with yours");
    }
    EndPanel();

    ImGui::End();
    ImGui::PopStyleVar(5);
    return actions;
}

}
