#include <Stride/App/Gui/Editor/EditorPanel.hpp>
#include <Stride/App/Gui/Editor/TabStorage.hpp>
#include <Stride/App/Gui/Style/Palette.hpp>
#include <Stride/App/Gui/Style/Theme.hpp>
#include <Stride/App/Gui/Style/Widgets.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <imgui_bundle/external/ImGuiColorTextEdit/ImGuiColorTextEdit/TextEditor.h>
#include <UI/Icons/ImGuiFontAwesome6.h>
#include <imgui.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <filesystem>
#include <iomanip>
#include <iterator>
#include <memory>
#include <sstream>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace Stride::App::Gui {
namespace {

struct ScriptTab
{
    std::string guid;
    std::string title;
    std::unique_ptr<TextEditor> editor;
    std::string savedContents;
    std::string lastAttemptedContents;
};

std::filesystem::path gStorageDirectory;
std::string gRenamingTabGuid;
std::array<char, 512> gRenameTabTitle{};
bool gFocusRenameInput = false;

TextEditor CreateEditor()
{
    TextEditor editor;
    editor.SetLanguage(TextEditor::LookupLanguage("Lua"));
    editor.SetText("-- write your script here");
    editor.SetShowWhitespacesEnabled(false);
    editor.SetShowCurrentLineHighlightEnabled(false);
    auto palette = editor.GetPalette();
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
    editor.SetPalette(palette);
    return editor;
}

std::string GenerateGuid()
{
    static std::atomic<std::uint64_t> sequence{1};
    const auto time = static_cast<std::uint64_t>(
        std::chrono::steady_clock::now().time_since_epoch().count());
    const auto serial = sequence.fetch_add(1, std::memory_order_relaxed);
    std::ostringstream stream;
    stream << std::hex << std::setfill('0')
           << std::setw(8) << static_cast<std::uint32_t>(time >> 32U) << '-'
           << std::setw(4) << static_cast<std::uint16_t>(time >> 16U) << '-'
           << std::setw(4) << static_cast<std::uint16_t>(time) << '-'
           << std::setw(4) << static_cast<std::uint16_t>(serial >> 16U) << '-'
           << std::setw(12) << (serial & 0xFFFFFFFFFFFFULL);
    return stream.str();
}

std::vector<ScriptTab>& TabList()
{
    static std::vector<ScriptTab> tabs;
    return tabs;
}

ScriptTab CreateScriptTab(std::string guid, std::string title, std::string contents)
{
    ScriptTab tab;
    tab.guid = std::move(guid);
    tab.title = title.empty() ? "Untitled" : std::move(title);
    tab.editor = std::make_unique<TextEditor>(CreateEditor());
    tab.editor->SetText(contents);
    tab.savedContents = contents;
    tab.lastAttemptedContents = std::move(contents);
    return tab;
}

std::vector<ScriptTab>& Tabs()
{
    auto& tabs = TabList();
    if (tabs.empty())
        tabs.push_back(CreateScriptTab(GenerateGuid(), "Untitled", "-- write your script here"));
    return tabs;
}

std::size_t& ActiveTabIndex()
{
    static std::size_t active = 0;
    return active;
}

ScriptTab& ActiveTab()
{
    auto& tabs = Tabs();
    if (ActiveTabIndex() >= tabs.size())
        ActiveTabIndex() = 0;
    return tabs[ActiveTabIndex()];
}

Winux::Result<void> SaveManifest()
{
    const auto& tabs = TabList();
    if (tabs.empty() || gStorageDirectory.empty())
        return Winux::Result<void>::Success();

    TabStorage::Snapshot snapshot;
    snapshot.activeGuid = tabs[ActiveTabIndex()].guid;
    snapshot.tabs.reserve(tabs.size());
    for (const auto& tab : tabs)
        snapshot.tabs.push_back({.guid = tab.guid, .title = tab.title});
    return TabStorage::SaveManifest(gStorageDirectory, snapshot);
}

void ReportStorageError(const char* operation, const std::string& message)
{
    Diagnostics::Error("editor tabs: ", operation, ": ", message);
}

void PersistManifest()
{
    const auto result = SaveManifest();
    if (result.Failed())
        ReportStorageError("could not save tab list", result.Message());
}

void PersistContents(ScriptTab& tab)
{
    if (gStorageDirectory.empty())
        return;

    std::string contents = tab.editor->GetText();
    if (contents == tab.savedContents)
    {
        tab.lastAttemptedContents = std::move(contents);
        return;
    }
    if (contents == tab.lastAttemptedContents)
        return;

    tab.lastAttemptedContents = contents;
    const auto result = TabStorage::SaveContent(gStorageDirectory, tab.guid, contents);
    if (result.Failed())
    {
        ReportStorageError("could not save tab contents", result.Message());
        return;
    }
    tab.savedContents = std::move(contents);
}

void CommitTabRename()
{
    if (gRenamingTabGuid.empty() || gRenameTabTitle.front() == '\0')
        return;

    auto& tabs = TabList();
    const auto found = std::find_if(tabs.begin(), tabs.end(), [](const ScriptTab& tab) {
        return tab.guid == gRenamingTabGuid;
    });
    if (found != tabs.end() && found->title != gRenameTabTitle.data())
    {
        found->title = gRenameTabTitle.data();
        PersistManifest();
    }
    gRenamingTabGuid.clear();
}

}

bool InitializeScriptTabs(const std::filesystem::path& storageDirectory, std::string& error)
{
    gStorageDirectory = storageDirectory;
    error.clear();
    auto& tabs = TabList();
    tabs.clear();
    ActiveTabIndex() = 0;

    auto loaded = TabStorage::Load(gStorageDirectory);
    if (loaded.Failed())
    {
        error = "Could not restore editor tabs: " + loaded.Message();
        tabs.push_back(CreateScriptTab(GenerateGuid(), "Untitled", "-- write your script here"));
        const auto contentResult = TabStorage::SaveContent(
            gStorageDirectory, tabs.front().guid, tabs.front().editor->GetText());
        if (contentResult.Failed())
        {
            tabs.front().savedContents.clear();
            tabs.front().lastAttemptedContents.clear();
            error += "\nCould not save the replacement tab contents: " + contentResult.Message();
        }
        const auto manifestResult = SaveManifest();
        if (manifestResult.Failed())
            error += "\nCould not save the replacement tab list: " + manifestResult.Message();
        return false;
    }

    auto snapshot = std::move(loaded).Value();
    if (snapshot)
    {
        tabs.reserve(snapshot->tabs.size());
        for (auto& storedTab : snapshot->tabs)
        {
            tabs.push_back(CreateScriptTab(
                std::move(storedTab.guid), std::move(storedTab.title), std::move(storedTab.contents)));
        }
        const auto activeTab = std::find_if(tabs.begin(), tabs.end(), [&snapshot](const ScriptTab& tab) {
            return tab.guid == snapshot->activeGuid;
        });
        ActiveTabIndex() = activeTab == tabs.end()
            ? 0
            : static_cast<std::size_t>(std::distance(tabs.begin(), activeTab));
        if (activeTab == tabs.end())
            PersistManifest();
        return true;
    }

    tabs.push_back(CreateScriptTab(GenerateGuid(), "Untitled", "-- write your script here"));
    const auto contentResult = TabStorage::SaveContent(
        gStorageDirectory, tabs.front().guid, tabs.front().editor->GetText());
    if (contentResult.Failed())
    {
        tabs.front().savedContents.clear();
        tabs.front().lastAttemptedContents.clear();
        error = "Could not save initial editor tab: " + contentResult.Message();
    }
    const auto manifestResult = SaveManifest();
    if (manifestResult.Failed())
    {
        if (!error.empty())
            error.push_back('\n');
        error += "Could not save initial editor tab list: " + manifestResult.Message();
    }
    return error.empty();
}

std::string AddTab(std::string title)
{
    Tabs().push_back(CreateScriptTab(GenerateGuid(), std::move(title), ""));
    ActiveTabIndex() = Tabs().size() - 1;
    PersistManifest();
    ShowHomePage();
    return Tabs().back().guid;
}

bool CloseTab(std::string_view guid)
{
    auto& tabs = Tabs();
    const auto found = std::find_if(tabs.begin(), tabs.end(), [guid](const ScriptTab& tab) {
        return tab.guid == guid;
    });
    if (found == tabs.end())
        return false;

    if (!gStorageDirectory.empty())
    {
        const auto result = TabStorage::RemoveContent(gStorageDirectory, found->guid);
        if (result.Failed())
            ReportStorageError("could not remove closed tab contents", result.Message());
    }

    const std::size_t closedIndex = static_cast<std::size_t>(std::distance(tabs.begin(), found));
    const std::size_t activeIndex = ActiveTabIndex();
    tabs.erase(found);
    if (tabs.empty())
    {
        tabs.push_back(CreateScriptTab(GenerateGuid(), "Untitled", ""));
        ActiveTabIndex() = 0;
    }
    else if (closedIndex < activeIndex)
        ActiveTabIndex() = activeIndex - 1;
    else if (closedIndex == activeIndex)
        ActiveTabIndex() = std::min(closedIndex, tabs.size() - 1);
    PersistManifest();
    return true;
}

void SetEditorText(const std::string& text)
{
    ScriptTab& tab = ActiveTab();
    tab.editor->SetText(text);
    PersistContents(tab);
}

std::string GetEditorText()
{
    return ActiveTab().editor->GetText();
}

void DrawScriptTabs()
{
    const float width = ImGui::GetWindowWidth();
    ImGui::SetCursorPos({16.0f, 6.0f});
    if (ImGui::BeginChild("##script-tab-list", {width - 58.0f, 50.0f}, ImGuiChildFlags_None,
                          ImGuiWindowFlags_HorizontalScrollbar | ImGuiWindowFlags_NoBackground))
    {
        auto& tabs = Tabs();
        for (std::size_t i = 0; i < tabs.size(); ++i)
        {
            auto& tab = tabs[i];
            const std::string tabGuid = tab.guid;
            const bool active = i == ActiveTabIndex();
            const ImVec2 tabStart = ImGui::GetCursorScreenPos();
            const std::string selectId = "##select-tab-" + tabGuid;
            const std::string closeId = "##close-tab-" + tabGuid;
            const std::string contextId = "##tab-context-" + tabGuid;
            ImGui::InvisibleButton(selectId.c_str(), {112.0f, 34.0f});
            const bool selectPressed = ImGui::IsItemClicked();
            const bool selectHovered = ImGui::IsItemHovered();
            const bool selectRightClicked = ImGui::IsItemClicked(ImGuiMouseButton_Right);
            ImGui::SameLine(0.0f, 0.0f);
            ImGui::InvisibleButton(closeId.c_str(), {24.0f, 34.0f});
            const bool closePressed = ImGui::IsItemClicked();
            const bool closeRightClicked = ImGui::IsItemClicked(ImGuiMouseButton_Right);
            const bool hovered = selectHovered || ImGui::IsItemHovered();
            if (selectRightClicked || closeRightClicked)
            {
                gRenamingTabGuid.clear();
                gRenameTabTitle.fill('\0');
                ImGui::OpenPopup(contextId.c_str());
            }
            const ImVec2 tabEnd{tabStart.x + 136.0f, tabStart.y + 34.0f};
            auto* draw = ImGui::GetWindowDrawList();
            draw->AddRectFilled(tabStart, tabEnd, Color(active ? kSelected : kButton), 8.0f);
            if (hovered)
                draw->AddRectFilled(tabStart, tabEnd, IM_COL32(255, 255, 255, 12), 8.0f);
            draw->AddRect(tabStart, tabEnd, Color(active ? kAccent : kLine), 8.0f, 0, active ? 1.0f : 0.75f);

            const ImVec2 labelMin{tabStart.x + 10.0f, tabStart.y + 8.0f};
            const ImVec2 labelMax{tabStart.x + 103.0f, tabStart.y + 26.0f};
            draw->PushClipRect(labelMin, labelMax, true);
            draw->AddText(labelMin, Color(active ? kText : kMuted), tab.title.c_str());
            draw->PopClipRect();
            const ImVec2 closeSize = ImGui::CalcTextSize(ICON_FA_XMARK);
            draw->AddText({tabEnd.x - 22.0f, tabStart.y + (34.0f - closeSize.y) * 0.5f},
                          Color(hovered ? kText : kMuted), ICON_FA_XMARK);

            if (selectPressed && ActiveTabIndex() != i)
            {
                ActiveTabIndex() = i;
                PersistManifest();
            }
            if (closePressed)
            {
                CloseTab(tabGuid);
            }

            ImGui::PushStyleColor(ImGuiCol_PopupBg, Color(kCard));
            ImGui::PushStyleColor(ImGuiCol_Border, Color(kLine));
            ImGui::PushStyleColor(ImGuiCol_Text, Color(kText));
            ImGui::PushStyleColor(ImGuiCol_FrameBg, Color(kInset));
            ImGui::PushStyleColor(ImGuiCol_FrameBgHovered, Color(kButton));
            ImGui::PushStyleColor(ImGuiCol_FrameBgActive, Color(kSelected));
            ImGui::PushStyleColor(ImGuiCol_NavHighlight, Color(kAccent));
            ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, {10.0f, 8.0f});
            ImGui::PushStyleVar(ImGuiStyleVar_WindowRounding, 8.0f);
            ImGui::PushStyleVar(ImGuiStyleVar_FrameRounding, 6.0f);
            ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing, {8.0f, 7.0f});
            if (ImGui::BeginPopup(contextId.c_str()))
            {
                if (gRenamingTabGuid != tabGuid)
                {
                    const ImVec2 buttonPosition = ImGui::GetCursorPos();
                    if (TextButton("##rename-tab-action", "Rename", buttonPosition, {96.0f, 30.0f}))
                    {
                        gRenamingTabGuid = tabGuid;
                        gRenameTabTitle.fill('\0');
                        const std::size_t copySize = std::min(tab.title.size(), gRenameTabTitle.size() - 1);
                        std::copy_n(tab.title.begin(), copySize, gRenameTabTitle.begin());
                        gFocusRenameInput = true;
                    }
                }
                if (gRenamingTabGuid == tabGuid)
                {
                    ImGui::TextUnformatted("Rename tab");
                    if (gFocusRenameInput)
                    {
                        ImGui::SetKeyboardFocusHere();
                        gFocusRenameInput = false;
                    }
                    ImGui::SetNextItemWidth(190.0f);
                    const bool enterPressed = ImGui::InputText(
                        "##rename-tab-title", gRenameTabTitle.data(), gRenameTabTitle.size(),
                        ImGuiInputTextFlags_EnterReturnsTrue);
                    if (enterPressed && gRenameTabTitle.front() != '\0')
                    {
                        CommitTabRename();
                        ImGui::CloseCurrentPopup();
                    }
                    else
                    {
                        const ImVec2 savePosition = ImGui::GetCursorPos();
                        if (gRenameTabTitle.front() != '\0' &&
                            TextButton("##save-tab-title", "Save", savePosition, {72.0f, 28.0f}))
                        {
                            CommitTabRename();
                            ImGui::CloseCurrentPopup();
                        }
                        ImGui::SameLine();
                        const ImVec2 cancelPosition = ImGui::GetCursorPos();
                        if (TextButton("##cancel-tab-title", "Cancel", cancelPosition, {72.0f, 28.0f}))
                        {
                            gRenamingTabGuid.clear();
                            ImGui::CloseCurrentPopup();
                        }
                    }
                }
                ImGui::EndPopup();
            }
            else if (gRenamingTabGuid == tabGuid)
                gRenamingTabGuid.clear();
            ImGui::PopStyleVar(4);
            ImGui::PopStyleColor(7);
            ImGui::SameLine(0.0f, 6.0f);
        }
    }
    ImGui::EndChild();

    const bool addTabPressed = Surface("##add-script-tab", {width - 38.0f, 6.0f}, {32.0f, 34.0f});
    const ImVec2 min = ImGui::GetItemRectMin();
    const ImVec2 max = ImGui::GetItemRectMax();
    const ImVec2 center{(min.x + max.x) * 0.5f, (min.y + max.y) * 0.5f};
    ImGui::GetWindowDrawList()->AddLine({center.x - 7.0f, center.y}, {center.x + 7.0f, center.y}, Color(kText), 2.0f);
    ImGui::GetWindowDrawList()->AddLine({center.x, center.y - 7.0f}, {center.x, center.y + 7.0f}, Color(kText), 2.0f);
    if (addTabPressed)
        (void)AddTab("Untitled");
}

void DrawActiveEditor()
{
    ImGui::PushStyleColor(ImGuiCol_ChildBg, kInset);
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding, ImVec2(4.0f, 10.0f));
    ImGui::BeginChild("##editor-inset", {-10.0f, -10.0f}, ImGuiChildFlags_Borders);
    if (CodeFont() != nullptr)
        ImGui::PushFont(CodeFont());
    ActiveTab().editor->Render("##script-editor", ImVec2(-1.0f, -1.0f), false);
    PersistContents(ActiveTab());
    if (CodeFont() != nullptr)
        ImGui::PopFont();
    ImGui::EndChild();
    ImGui::PopStyleVar();
    ImGui::PopStyleColor();
}

}
