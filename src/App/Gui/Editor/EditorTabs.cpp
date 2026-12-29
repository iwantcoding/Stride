#include <Stride/App/Gui/Editor/EditorPanel.hpp>
#include <Stride/App/Gui/Style/Theme.hpp>

#include <imgui_bundle/external/ImGuiColorTextEdit/ImGuiColorTextEdit/TextEditor.h>
#include <UI/Icons/ImGuiFontAwesome6.h>
#include <imgui.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdint>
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

constexpr ImU32 kCard = IM_COL32(26, 27, 30, 255);
constexpr ImU32 kInset = IM_COL32(18, 19, 21, 255);
constexpr ImU32 kButton = IM_COL32(32, 34, 37, 255);
constexpr ImU32 kSelected = IM_COL32(40, 46, 42, 255);
constexpr ImU32 kLine = IM_COL32(255, 255, 255, 28);
constexpr ImU32 kText = IM_COL32(232, 234, 237, 255);
constexpr ImU32 kMuted = IM_COL32(135, 140, 148, 255);
constexpr ImU32 kAccent = IM_COL32(163, 211, 156, 255);

struct ScriptTab
{
    std::string guid;
    std::string title;
    std::unique_ptr<TextEditor> editor;
};

ImU32 Color(ImU32 color)
{
    return ImGui::GetColorU32(color);
}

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

std::vector<ScriptTab>& Tabs()
{
    static std::vector<ScriptTab> tabs;
    if (tabs.empty())
    {
        ScriptTab initial;
        initial.guid = GenerateGuid();
        initial.title = "Untitled";
        initial.editor = std::make_unique<TextEditor>(CreateEditor());
        tabs.push_back(std::move(initial));
    }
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

bool TabSurface(const char* id, ImVec2 position, ImVec2 size)
{
    ImGui::SetCursorPos(position);
    const bool clicked = ImGui::InvisibleButton(id, size);
    const ImVec2 min = ImGui::GetItemRectMin();
    const ImVec2 max = ImGui::GetItemRectMax();
    auto* draw = ImGui::GetWindowDrawList();
    draw->AddRectFilled(min, max, Color(kButton), 8.0f);
    if (ImGui::IsItemHovered())
        draw->AddRectFilled(min, max, IM_COL32(255, 255, 255, 14), 8.0f);
    draw->AddRect(min, max, Color(kLine), 8.0f);
    return clicked;
}

}

std::string AddTab(std::string title)
{
    ScriptTab tab;
    tab.guid = GenerateGuid();
    tab.title = title.empty() ? "Untitled" : std::move(title);
    tab.editor = std::make_unique<TextEditor>(CreateEditor());
    tab.editor->SetText("");
    Tabs().push_back(std::move(tab));
    ActiveTabIndex() = Tabs().size() - 1;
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

    const std::size_t closedIndex = static_cast<std::size_t>(std::distance(tabs.begin(), found));
    const std::size_t activeIndex = ActiveTabIndex();
    tabs.erase(found);
    if (tabs.empty())
    {
        ScriptTab replacement;
        replacement.guid = GenerateGuid();
        replacement.title = "Untitled";
        replacement.editor = std::make_unique<TextEditor>(CreateEditor());
        replacement.editor->SetText("");
        tabs.push_back(std::move(replacement));
        ActiveTabIndex() = 0;
    }
    else if (closedIndex < activeIndex)
        ActiveTabIndex() = activeIndex - 1;
    else if (closedIndex == activeIndex)
        ActiveTabIndex() = std::min(closedIndex, tabs.size() - 1);
    return true;
}

void SetEditorText(const std::string& text)
{
    ActiveTab().editor->SetText(text);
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
            const bool active = i == ActiveTabIndex();
            const ImVec2 tabStart = ImGui::GetCursorScreenPos();
            const std::string selectId = "##select-tab-" + tab.guid;
            const std::string closeId = "##close-tab-" + tab.guid;
            ImGui::InvisibleButton(selectId.c_str(), {112.0f, 34.0f});
            const bool selectPressed = ImGui::IsItemClicked();
            const bool selectHovered = ImGui::IsItemHovered();
            ImGui::SameLine(0.0f, 0.0f);
            ImGui::InvisibleButton(closeId.c_str(), {24.0f, 34.0f});
            const bool closePressed = ImGui::IsItemClicked();
            const bool hovered = selectHovered || ImGui::IsItemHovered();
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

            if (selectPressed)
                ActiveTabIndex() = i;
            if (closePressed)
            {
                const std::string guid = tab.guid;
                CloseTab(guid);
            }
            ImGui::SameLine(0.0f, 6.0f);
        }
    }
    ImGui::EndChild();

    const bool addTabPressed = TabSurface("##add-script-tab", {width - 38.0f, 6.0f}, {32.0f, 34.0f});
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
    if (CodeFont() != nullptr)
        ImGui::PopFont();
    ImGui::EndChild();
    ImGui::PopStyleVar();
    ImGui::PopStyleColor();
}

}
