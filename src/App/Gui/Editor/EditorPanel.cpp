#include <Stride/App/Gui/Editor/EditorPanel.hpp>
#include <Stride/App/Gui/Style/Theme.hpp>
#include <Stride/Client/Offsets.hpp>

#include <UI/Icons/ImGuiFontAwesome6.h>
#include <imgui.h>
#include <Winux/Winux.h>

#include <array>
#include <cerrno>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <span>
#include <string>
#include <string_view>
#include <sys/wait.h>
#include <unistd.h>
#include <spawn.h>
#include <utility>
#include <vector>

extern char** environ;

namespace Stride::App::Gui {
namespace {

constexpr ImU32 kWindow = IM_COL32(21, 22, 24, 255);
constexpr ImU32 kCard = IM_COL32(26, 27, 30, 255);
constexpr ImU32 kButton = IM_COL32(32, 34, 37, 255);
constexpr ImU32 kSelected = IM_COL32(40, 46, 42, 255);
constexpr ImU32 kLine = IM_COL32(255, 255, 255, 28);
constexpr ImU32 kText = IM_COL32(232, 234, 237, 255);
constexpr ImU32 kMuted = IM_COL32(135, 140, 148, 255);
constexpr ImU32 kAccent = IM_COL32(163, 211, 156, 255);

ImU32 Color(ImU32 color)
{
    return ImGui::GetColorU32(color);
}

bool Surface(const char* id, ImVec2 position, ImVec2 size, ImU32 fill = kButton, ImU32 border = kLine)
{
    ImGui::SetCursorPos(position);
    const bool clicked = ImGui::InvisibleButton(id, size);
    const ImVec2 min = ImGui::GetItemRectMin();
    const ImVec2 max = ImGui::GetItemRectMax();
    auto* draw = ImGui::GetWindowDrawList();
    draw->AddRectFilled(min, max, Color(fill), 8.0f);
    if (ImGui::IsItemHovered())
        draw->AddRectFilled(min, max, IM_COL32(255, 255, 255, 14), 8.0f);
    draw->AddRect(min, max, Color(border), 8.0f);
    return clicked;
}

ImVec2 ItemCenter()
{
    const ImVec2 min = ImGui::GetItemRectMin();
    const ImVec2 max = ImGui::GetItemRectMax();
    return {(min.x + max.x) * 0.5f, (min.y + max.y) * 0.5f};
}

void CenterText(const char* text, ImU32 color = kText)
{
    const ImVec2 center = ItemCenter();
    const ImVec2 size = ImGui::CalcTextSize(text);
    ImGui::GetWindowDrawList()->AddText({center.x - size.x * 0.5f, center.y - size.y * 0.5f}, Color(color), text);
}

bool TextButton(const char* id, const char* label, ImVec2 position, ImVec2 size)
{
    const bool clicked = Surface(id, position, size);
    CenterText(label);
    return clicked;
}

void Line(ImVec2 a, ImVec2 b, ImU32 color = kLine, float thickness = 1.0f)
{
    ImGui::GetWindowDrawList()->AddLine(a, b, Color(color), thickness);
}

template <std::size_t N>
void Outline(ImVec2 center, const std::array<ImVec2, N>& points, ImU32 color = kText, float thickness = 1.5f)
{
    for (std::size_t i = 1; i < N; ++i)
        Line({center.x + points[i - 1].x, center.y + points[i - 1].y},
             {center.x + points[i].x, center.y + points[i].y}, color, thickness);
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

void BeginPanel(const char* id, ImVec2 size, ImU32 fill, ImVec2 padding = {}, bool border = false,
                ImGuiWindowFlags windowFlags = 0)
{
    ImGui::PushStyleColor(ImGuiCol_ChildBg, fill);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, padding);
    ImGui::BeginChild(id, size, border ? ImGuiChildFlags_Borders : ImGuiChildFlags_None, windowFlags);
}

void EndPanel()
{
    ImGui::EndChild();
    ImGui::PopStyleVar();
    ImGui::PopStyleColor();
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
        const int status = posix_spawnp(&process, argv.front(), &actions, nullptr, argv.data(), environ);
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

void OpenScript(std::string& output)
{
    const auto dialog = OpenFileDialog();
    if (!dialog.available)
        output += "Install zenity or kdialog to open a script file.\n";
    else if (!dialog.path.empty())
    {
        std::ifstream file(dialog.path, std::ios::binary);
        if (file)
        {
            const std::string contents(std::istreambuf_iterator<char>(file), {});
            AddTab(std::filesystem::path(dialog.path).filename().string());
            SetEditorText(contents);
        }
        else
            output += "Could not open file: " + dialog.path + "\n";
    }
}

void DrawScriptCard(EditorActions& actions, std::string& output, bool canExecute, ImVec2 size)
{
    BeginPanel("##script-card", size, kCard, {10.0f, 10.0f}, true);
    Heading("Execute Script", {12.0f, 16.0f});
    const float right = ImGui::GetWindowWidth() - 10.0f;
    constexpr float buttonHeight = 34.0f;
    constexpr float gap = 8.0f;
    constexpr float clearWidth = 34.0f;
    constexpr float executeGroupWidth = 92.0f;
    constexpr float openWidth = 34.0f;
    const float clearX = right - clearWidth;
    const float executeX = clearX - gap - executeGroupWidth;
    const float openX = executeX - gap - openWidth;

    if (Surface("##open", {openX, 10.0f}, {openWidth, buttonHeight}))
        OpenScript(output);
    constexpr std::array folder{ImVec2{-9.0f, -7.0f}, ImVec2{-3.0f, -7.0f}, ImVec2{0.0f, -4.0f}, ImVec2{9.0f, -4.0f},
                                ImVec2{9.0f, 7.0f}, ImVec2{-9.0f, 7.0f}, ImVec2{-9.0f, -7.0f}};
    Outline(ItemCenter(), folder);

    ImGui::BeginDisabled(!canExecute);
    if (Surface("##execute-group", {executeX, 10.0f}, {executeGroupWidth, buttonHeight}, kSelected, 0))
    {
        const float localX = ImGui::GetIO().MousePos.x - ImGui::GetItemRectMin().x;
        if (localX < executeGroupWidth - 36.0f)
            actions.execute = true;
        else
            ImGui::OpenPopup("execution-options");
    }
    const ImVec2 executeMin = ImGui::GetItemRectMin();
    const ImVec2 executeMax = ImGui::GetItemRectMax();
    auto* draw = ImGui::GetWindowDrawList();
    const ImVec2 playSize = ImGui::CalcTextSize(ICON_FA_PLAY);
    draw->AddText({executeMin.x + (executeGroupWidth - 36.0f - playSize.x) * 0.5f,
                   (executeMin.y + executeMax.y - playSize.y) * 0.5f}, Color(kAccent), ICON_FA_PLAY);
    const ImVec2 chevronSize = ImGui::CalcTextSize(ICON_FA_ANGLE_DOWN);
    draw->AddText({executeMax.x - 18.0f - chevronSize.x * 0.5f,
                   (executeMin.y + executeMax.y - chevronSize.y) * 0.5f}, Color(kAccent), ICON_FA_ANGLE_DOWN);
    ImGui::EndDisabled();
    if (ImGui::BeginPopup("execution-options"))
        ImGui::EndPopup();

    if (Surface("##clear-script", {clearX, 10.0f}, {clearWidth, buttonHeight}))
        SetEditorText("");
    CenterText(ICON_FA_TRASH_CAN, kMuted);
    if (ImGui::IsItemHovered())
        ImGui::SetTooltip("Clear script");

    ImGui::SetCursorPos({10.0f, 60.0f});
    DrawActiveEditor();
    EndPanel();
}

void DrawOutputCard(EditorActions& actions, const std::string& output, ImVec2 size)
{
    BeginPanel("##output-card", size, kCard, {10.0f, 10.0f}, true);
    Heading("Output", {12.0f, 16.0f});
    constexpr float clearWidth = 100.0f;
    constexpr float copyWidth = 34.0f;
    constexpr float buttonGap = 8.0f;
    const float clearX = ImGui::GetWindowWidth() - clearWidth - 10.0f;
    if (Surface("##copy-output", {clearX - buttonGap - copyWidth, 10.0f}, {copyWidth, 34.0f}))
    {
        if (!output.empty())
        {
            const std::span<const char> text{output.data(), output.size()};
            const auto result = Winux::Get<Winux::System>().SetClipboardData(
                "text/plain;charset=utf-8", std::as_bytes(text));
            if (result.Failed())
                ImGui::SetTooltip("%s", result.Message().c_str());
        }
    }
    CenterText(ICON_FA_COPY, kMuted);
    if (ImGui::IsItemHovered())
        ImGui::SetTooltip(output.empty() ? "Nothing to copy" : "Copy output");

    if (TextButton("##clear-output", "Clear output", {clearX, 10.0f},
                   {clearWidth, 34.0f}))
        actions.clearOutput = true;
    ImGui::SetCursorPos({10.0f, 60.0f});
    BeginPanel("##output-inset", {-10.0f, -10.0f}, IM_COL32(18, 19, 21, 255), {12.0f, 10.0f}, true,
               ImGuiWindowFlags_AlwaysVerticalScrollbar);
    ImGui::TextUnformatted(output.c_str());
    EndPanel();
    EndPanel();
}

void DrawLoadingOverlay(
    ImVec2 areaPosition,
    ImVec2 areaSize,
    ImVec2 centerPosition,
    ImVec2 centerSize,
    std::uint64_t textureId)
{
    auto* draw = ImGui::GetForegroundDrawList();
    const ImVec2 areaMax{areaPosition.x + areaSize.x, areaPosition.y + areaSize.y};
    draw->AddRectFilled(areaPosition, areaMax, IM_COL32(9, 10, 12, 170), 10.0f);

    constexpr ImVec2 cardSize{300.0f, 318.0f};
    const ImVec2 cardPosition{
        centerPosition.x + (centerSize.x - cardSize.x) * 0.5f,
        centerPosition.y + (centerSize.y - cardSize.y) * 0.5f};
    const ImVec2 cardMax{cardPosition.x + cardSize.x, cardPosition.y + cardSize.y};
    draw->AddRectFilled(cardPosition, cardMax, IM_COL32(26, 28, 31, 255), 14.0f);
    draw->AddRect(cardPosition, cardMax, Color(kLine), 14.0f);

    constexpr ImVec2 imageSize{128.0f, 163.0f};
    const ImVec2 imagePosition{
        cardPosition.x + (cardSize.x - imageSize.x) * 0.5f,
        cardPosition.y + 28.0f};
    if (textureId != 0)
    {
        const ImTextureID texture = static_cast<ImTextureID>(textureId);
        draw->AddImage(texture, imagePosition, {imagePosition.x + imageSize.x, imagePosition.y + imageSize.y});
    }

    constexpr const char* title = "Opening Roblox";
    const ImVec2 titleSize = ImGui::CalcTextSize(title);
    draw->AddText({cardPosition.x + (cardSize.x - titleSize.x) * 0.5f, cardPosition.y + 218.0f},
                  Color(kText), title);

    constexpr const char* message = "This may take a moment";
    const ImVec2 messageSize = ImGui::CalcTextSize(message);
    draw->AddText({cardPosition.x + (cardSize.x - messageSize.x) * 0.5f, cardPosition.y + 250.0f},
                  Color(kMuted), message);
}

}

EditorActions DrawEditorPanel(
    bool canExecute,
    bool sessionRunning,
    const char* statusText,
    std::string& output,
    bool showLoadingAnimation,
    std::uint64_t loadingAnimationTexture)
{
    EditorActions actions;
    const ImGuiViewport* viewport = ImGui::GetMainViewport();
    ImGui::SetNextWindowPos(viewport->WorkPos);
    ImGui::SetNextWindowSize(viewport->WorkSize);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowRounding, 12.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowBorderSize, 0.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(0.0f, 0.0f));
    ImGui::PushStyleVar(ImGuiStyleVar_ChildRounding, 10.0f);
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, ImVec2(0.0f, 0.0f));
    ImGui::Begin("##stride-root", nullptr,
                 ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoMove | ImGuiWindowFlags_NoSavedSettings |
                 ImGuiWindowFlags_NoBringToFrontOnFocus | ImGuiWindowFlags_NoNavFocus);

    const bool showingAbout = DrawWindowChrome(
        actions, sessionRunning, showLoadingAnimation, statusText);
    ImGui::SameLine();
    BeginPanel("##main", {0.0f, 0.0f}, kWindow);
    const ImVec2 mainPosition = ImGui::GetWindowPos();
    const ImVec2 mainSize = ImGui::GetWindowSize();
    if (!showingAbout)
    {
        DrawScriptTabs();
        const float width = ImGui::GetWindowWidth() - 32.0f;
        const float cardTop = 64.0f;
        const float usable = ImGui::GetWindowHeight() - cardTop - 28.0f;
        ImGui::SetCursorPos({16.0f, cardTop});
        DrawScriptCard(actions, output, canExecute, {width, usable * 0.63f});
        ImGui::SetCursorPos({16.0f, cardTop + usable * 0.63f + 14.0f});
        DrawOutputCard(actions, output, {width, usable * 0.37f});
    }
    else
    {
        Heading("About", {24.0f, 22.0f});
        ImGui::SetCursorPos({24.0f, 64.0f});
        ImGui::TextDisabled("Couldn't be bothered more to add a proper description, replace it with yours");

        std::array<char, sizeof("You are on version ") + Client::Offsets::EngineVersion.size()> versionText{};
        std::snprintf(versionText.data(), versionText.size(), "You are on version %.*s",
                      static_cast<int>(Client::Offsets::EngineVersion.size()),
                      Client::Offsets::EngineVersion.data());
        const ImVec2 textSize = ImGui::CalcTextSize(versionText.data());
        ImGui::SetCursorPos({ImGui::GetWindowWidth() - textSize.x - 24.0f,
                             ImGui::GetWindowHeight() - textSize.y - 20.0f});
        ImGui::TextDisabled("%s", versionText.data());
    }
    EndPanel();
    const ImVec2 rootPosition = ImGui::GetWindowPos();
    const ImVec2 rootSize = ImGui::GetWindowSize();
    if (showLoadingAnimation)
        DrawLoadingOverlay(mainPosition, mainSize, rootPosition, rootSize, loadingAnimationTexture);

    ImGui::GetWindowDrawList()->AddRect(rootPosition, {rootPosition.x + rootSize.x, rootPosition.y + rootSize.y},
                                        Color(kLine), 12.0f, 0, 1.0f);
    ImGui::End();
    ImGui::PopStyleVar(5);
    return actions;
}

}
