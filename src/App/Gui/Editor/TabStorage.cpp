#include <Stride/App/Gui/Editor/TabStorage.hpp>

#include <Nlohmann/Json.h>

#include <algorithm>
#include <cctype>
#include <string>
#include <string_view>
#include <unordered_set>
#include <utility>

namespace Stride::App::Gui::TabStorage {
namespace {

constexpr int kFormatVersion = 1;

bool IsValidGuid(const std::string& guid)
{
    if (guid.size() != 36)
        return false;

    for (std::size_t index = 0; index < guid.size(); ++index)
    {
        if (index == 8 || index == 13 || index == 18 || index == 23)
        {
            if (guid[index] != '-')
                return false;
        }
        else if (!std::isxdigit(static_cast<unsigned char>(guid[index])))
            return false;
    }
    return true;
}

std::filesystem::path ContentPath(const std::filesystem::path& directory, const std::string& guid)
{
    return directory / (guid + ".luau");
}

Winux::Result<void> EnsureDirectory(const std::filesystem::path& directory)
{
    const auto result = Winux::Get<Winux::FileSystem>().CreateDirectories(directory);
    if (result.Failed())
        return Winux::Result<void>::Failure(
            "Could not create editor tab storage directory: " + result.Message());
    return Winux::Result<void>::Success();
}

Winux::Result<void> WriteAtomically(
    const std::filesystem::path& file,
    std::string_view contents,
    const char* description)
{
    auto& fileSystem = Winux::Get<Winux::FileSystem>();
    auto temporaryFile = file;
    temporaryFile += ".tmp";
    const auto writeResult = fileSystem.WriteFile(temporaryFile, contents);
    if (writeResult.Failed())
        return Winux::Result<void>::Failure(
            std::string("Could not write ") + description + ": " + writeResult.Message());

    const auto moveResult = fileSystem.MoveFile(temporaryFile, file);
    if (moveResult.Failed())
    {
        std::string message = std::string("Could not replace ") + description + ": " + moveResult.Message();
        const auto removeResult = fileSystem.Remove(temporaryFile);
        if (removeResult.Failed() || !removeResult.Value())
            message += "; could not clean up temporary file";
        return Winux::Result<void>::Failure(std::move(message));
    }
    return Winux::Result<void>::Success();
}

}

Winux::Result<std::optional<Snapshot>> Load(const std::filesystem::path& directory)
{
    const auto createResult = EnsureDirectory(directory);
    if (createResult.Failed())
        return Winux::Result<std::optional<Snapshot>>::Failure(createResult.Message());

    auto& fileSystem = Winux::Get<Winux::FileSystem>();
    const auto manifestPath = directory / "tabs.json";
    const auto manifestExists = fileSystem.Exists(manifestPath);
    if (manifestExists.Failed())
        return Winux::Result<std::optional<Snapshot>>::Failure(
            "Could not check editor tab manifest: " + manifestExists.Message());
    if (!manifestExists.Value())
        return Winux::Result<std::optional<Snapshot>>::Success(std::nullopt);

    const auto file = fileSystem.ReadFile(manifestPath);
    if (file.Failed())
        return Winux::Result<std::optional<Snapshot>>::Failure(
            "Could not read editor tab manifest: " + file.Message());

    try
    {
        const auto json = nlohmann::json::parse(file.Value());
        if (!json.is_object() || json.at("version").get<int>() != kFormatVersion)
            return Winux::Result<std::optional<Snapshot>>::Failure(
                "Editor tab manifest has an unsupported format.");

        const auto& entries = json.at("tabs");
        if (!entries.is_array() || entries.empty())
            return Winux::Result<std::optional<Snapshot>>::Failure(
                "Editor tab manifest does not contain any tabs.");

        Snapshot snapshot;
        snapshot.activeGuid = json.at("active_guid").get<std::string>();
        std::unordered_set<std::string> seenGuids;
        snapshot.tabs.reserve(entries.size());
        for (const auto& entry : entries)
        {
            Tab tab{
                .guid = entry.at("guid").get<std::string>(),
                .title = entry.at("title").get<std::string>(),
            };
            if (!IsValidGuid(tab.guid) || tab.title.empty() || !seenGuids.insert(tab.guid).second)
                return Winux::Result<std::optional<Snapshot>>::Failure(
                    "Editor tab manifest contains an invalid or duplicate tab.");

            const auto contentPath = ContentPath(directory, tab.guid);
            const auto contentExists = fileSystem.Exists(contentPath);
            if (contentExists.Failed())
                return Winux::Result<std::optional<Snapshot>>::Failure(
                    "Could not check editor tab content: " + contentExists.Message());
            if (contentExists.Value())
            {
                const auto contents = fileSystem.ReadFile(contentPath);
                if (contents.Failed())
                    return Winux::Result<std::optional<Snapshot>>::Failure(
                        "Could not read editor tab content: " + contents.Message());
                tab.contents = contents.Value();
            }
            snapshot.tabs.push_back(std::move(tab));
        }

        return Winux::Result<std::optional<Snapshot>>::Success(std::move(snapshot));
    }
    catch (const nlohmann::json::exception& error)
    {
        return Winux::Result<std::optional<Snapshot>>::Failure(
            "Could not parse editor tab manifest: " + std::string(error.what()));
    }
}

Winux::Result<void> SaveManifest(const std::filesystem::path& directory, const Snapshot& snapshot)
{
    if (snapshot.tabs.empty())
        return Winux::Result<void>::Failure("Cannot save an empty editor tab manifest.");

    std::unordered_set<std::string> seenGuids;
    nlohmann::json json{
        {"version", kFormatVersion},
        {"active_guid", snapshot.activeGuid},
        {"tabs", nlohmann::json::array()},
    };
    bool activeGuidFound = false;
    for (const auto& tab : snapshot.tabs)
    {
        if (!IsValidGuid(tab.guid) || tab.title.empty() || !seenGuids.insert(tab.guid).second)
            return Winux::Result<void>::Failure("Cannot save invalid editor tab metadata.");
        activeGuidFound = activeGuidFound || tab.guid == snapshot.activeGuid;
        json["tabs"].push_back({{"guid", tab.guid}, {"title", tab.title}});
    }
    if (!activeGuidFound)
        return Winux::Result<void>::Failure("Cannot save editor tabs without a valid active tab.");

    const auto createResult = EnsureDirectory(directory);
    if (createResult.Failed())
        return createResult;
    return WriteAtomically(directory / "tabs.json", json.dump(2), "editor tab manifest");
}

Winux::Result<void> SaveContent(
    const std::filesystem::path& directory,
    const std::string& guid,
    const std::string& contents)
{
    if (!IsValidGuid(guid))
        return Winux::Result<void>::Failure("Cannot save editor content for an invalid tab GUID.");
    if (contents.empty())
        return RemoveContent(directory, guid);

    const auto createResult = EnsureDirectory(directory);
    if (createResult.Failed())
        return createResult;
    return WriteAtomically(ContentPath(directory, guid), contents, "editor tab content");
}

Winux::Result<void> RemoveContent(const std::filesystem::path& directory, const std::string& guid)
{
    if (!IsValidGuid(guid))
        return Winux::Result<void>::Failure("Cannot remove editor content for an invalid tab GUID.");

    auto& fileSystem = Winux::Get<Winux::FileSystem>();
    const auto contentPath = ContentPath(directory, guid);
    const auto exists = fileSystem.Exists(contentPath);
    if (exists.Failed())
        return Winux::Result<void>::Failure("Could not check editor tab content: " + exists.Message());
    if (!exists.Value())
        return Winux::Result<void>::Success();

    const auto result = fileSystem.Remove(contentPath);
    if (result.Failed())
        return Winux::Result<void>::Failure("Could not remove editor tab content: " + result.Message());
    if (!result.Value())
        return Winux::Result<void>::Failure("Could not remove editor tab content file.");
    return Winux::Result<void>::Success();
}

}
