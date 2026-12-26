#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Bridge/Compilation/Compiler.hpp>
#include <Stride/Bridge/Compilation/Encoder.hpp>
#include <Stride/Bridge/LuauExecution.hpp>
#include <Stride/Client/Runtime/BuildProfile.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <Winux/Winux.h>

#include <algorithm>
#include <array>
#include <cctype>
#include <filesystem>
#include <ios>
#include <limits>
#include <string>
#include <string_view>
#include <system_error>
#include <vector>

namespace Stride::Bridge::Library {
namespace {

namespace fs = std::filesystem;

struct WorkspacePath
{
    fs::path root;
    fs::path path;
    fs::path relative;
};

bool IsMissingError(const std::error_code& error)
{
    return error == std::errc::no_such_file_or_directory ||
        error == std::errc::not_a_directory;
}

bool IsWithin(const fs::path& root, const fs::path& candidate)
{
    const fs::path relative = candidate.lexically_relative(root);
    if (relative.empty())
    {
        return candidate == root;
    }
    if (relative.is_absolute())
    {
        return false;
    }
    return *relative.begin() != "..";
}

bool RejectSymlinkComponents(const fs::path& root, const fs::path& relative, std::string& error)
{
    fs::path current = root;
    for (const auto& component : relative)
    {
        current /= component;
        std::error_code statusError;
        const auto status = fs::symlink_status(current, statusError);
        if (statusError)
        {
            if (IsMissingError(statusError))
            {
                continue;
            }
            error = "filesystem: cannot inspect path: " + statusError.message();
            return false;
        }
        if (fs::is_symlink(status))
        {
            error = "filesystem: symbolic links are not allowed";
            return false;
        }
    }
    return true;
}

bool GetWorkspaceRoot(fs::path& root, std::string& error)
{
    auto& fileSystem = Winux::Get<Winux::FileSystem>();
    const auto appData = fileSystem.AppData(Winux::AppDataScope::Local);
    if (appData.Failed())
    {
        error = "filesystem: could not resolve app data directory: " + appData.Message();
        return false;
    }

    const fs::path appDataPath = appData.Value();
    const fs::path strideDirectory = appDataPath / "Stride";
    const fs::path workspaceDirectory = strideDirectory / "workspace";

    for (const auto& directory : {strideDirectory, workspaceDirectory})
    {
        std::error_code statusError;
        const auto status = fs::symlink_status(directory, statusError);
        if (statusError && !IsMissingError(statusError))
        {
            error = "filesystem: cannot inspect workspace directory: " + statusError.message();
            return false;
        }
        if (!statusError && fs::is_symlink(status))
        {
            error = "filesystem: workspace directories cannot be symbolic links";
            return false;
        }
    }

    const auto created = fileSystem.CreateDirectories(workspaceDirectory);
    if (created.Failed())
    {
        error = "filesystem: could not create workspace directory: " + created.Message();
        return false;
    }

    std::error_code canonicalError;
    const fs::path canonicalAppData = fs::canonical(appDataPath, canonicalError);
    if (canonicalError)
    {
        error = "filesystem: could not resolve app data directory: " + canonicalError.message();
        return false;
    }

    root = fs::canonical(workspaceDirectory, canonicalError);
    if (canonicalError)
    {
        error = "filesystem: could not resolve workspace directory: " + canonicalError.message();
        return false;
    }
    if (!IsWithin(canonicalAppData, root))
    {
        error = "filesystem: workspace resolves outside the Stride data directory";
        return false;
    }
    return true;
}

bool ResolveWorkspacePath(
    std::string_view input,
    bool allowWorkspaceRoot,
    WorkspacePath& output,
    std::string& error)
{
    if (input.find('\0') != std::string_view::npos)
    {
        error = "filesystem: paths cannot contain NUL bytes";
        return false;
    }

    const fs::path requested{std::string(input)};
    if (requested.is_absolute() || requested.has_root_name() || requested.has_root_directory())
    {
        error = "filesystem: paths must be relative to the workspace";
        return false;
    }

    fs::path relative;
    for (const auto& component : requested)
    {
        if (component == "..")
        {
            if (relative.empty())
            {
                error = "filesystem: paths cannot escape the workspace";
                return false;
            }
            relative = relative.parent_path();
            continue;
        }
        if (component != "." && !component.empty())
        {
            relative /= component;
        }
    }
    if (relative.empty() && !allowWorkspaceRoot)
    {
        error = "filesystem: a non-empty path is required";
        return false;
    }

    fs::path root;
    if (!GetWorkspaceRoot(root, error))
    {
        return false;
    }
    if (!RejectSymlinkComponents(root, relative, error))
    {
        return false;
    }

    std::error_code canonicalError;
    const fs::path resolved = fs::weakly_canonical(root / relative, canonicalError);
    if (canonicalError)
    {
        error = "filesystem: cannot resolve path: " + canonicalError.message();
        return false;
    }
    if (!IsWithin(root, resolved))
    {
        error = "filesystem: paths cannot escape the workspace";
        return false;
    }

    output = WorkspacePath{
        .root = std::move(root),
        .path = resolved,
        .relative = std::move(relative),
    };
    return true;
}

bool InspectPath(const fs::path& path, fs::file_status& status, bool& exists, std::string& error)
{
    std::error_code statusError;
    status = fs::symlink_status(path, statusError);
    if (statusError)
    {
        if (IsMissingError(statusError))
        {
            exists = false;
            return true;
        }
        error = "filesystem: cannot inspect path: " + statusError.message();
        return false;
    }
    if (fs::is_symlink(status))
    {
        error = "filesystem: symbolic links are not allowed";
        return false;
    }
    exists = fs::exists(status);
    return true;
}

// Implementations must reject attempts to create or modify files with the following extensions
// https://docs.sunc.io/Filesystem/ 
bool HasBlockedExtension(const fs::path& path)
{
    static constexpr std::array<std::string_view, 31> blockedExtensions{
        ".exe", ".com", ".scr", ".pif", ".cpl", ".msc", ".bat", ".cmd",
        ".ps1", ".psd1", ".vbs", ".vbe", ".js", ".jse", ".wsf", ".wsh",
        ".hta", ".scf", ".lnk", ".zip", ".rar", ".7z", ".cab", ".iso",
        ".img", ".xml", ".msi", ".msp", ".reg", ".inf", ".url",
    };

    const std::string filename = path.filename().string();
    const std::size_t dot = filename.find_last_of('.');
    if (dot == std::string::npos)
    {
        return false;
    }

    std::string extension = filename.substr(dot);
    std::transform(extension.begin(), extension.end(), extension.begin(), [](unsigned char ch) {
        return static_cast<char>(std::tolower(ch));
    });
    return std::find(blockedExtensions.begin(), blockedExtensions.end(), extension) != blockedExtensions.end();
}

int ReturnFailure(std::uintptr_t libBase, void* L, const std::string& message)
{
    Diagnostics::Debug("filesystem: throwing error: ", message);
    if (libBase == 0)
    {
        Diagnostics::Error(message, "; cannot push error into Luau state");
        return 0;
    }
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return Client::Runtime::kThrowErrorSentinel;
}

int ReturnBoolean(void* L, bool value)
{
    Client::Runtime::PushBoolean(L, value);
    return 1;
}

bool ReadStringArgument(
    std::uintptr_t libBase,
    void* L,
    int index,
    std::string_view functionName,
    std::string& value,
    std::string& error)
{
    std::size_t length = 0;
    const char* text = Client::Runtime::ToLString(libBase, L, index, &length);
    if (text == nullptr)
    {
        error = "bad argument #" + std::to_string(index) + " to '" +
            std::string(functionName) + "' (string expected)";
        return false;
    }
    value.assign(text, length);
    return true;
}

bool EnsureParentDirectory(const fs::path& path, std::string& error)
{
    const fs::path parent = path.parent_path();
    fs::file_status status;
    bool exists = false;
    if (!InspectPath(parent, status, exists, error))
    {
        return false;
    }
    if (exists)
    {
        if (!fs::is_directory(status))
        {
            error = "filesystem: parent path is not a directory";
            return false;
        }
        return true;
    }

    const auto created = Winux::Get<Winux::FileSystem>().CreateDirectories(parent);
    if (created.Failed())
    {
        error = "filesystem: could not create parent directory: " + created.Message();
        return false;
    }
    return true;
}

bool CheckRegularFile(const fs::path& path, bool& exists, std::string& error)
{
    fs::file_status status;
    if (!InspectPath(path, status, exists, error))
    {
        return false;
    }
    if (exists && !fs::is_regular_file(status))
    {
        error = "filesystem: path is not a regular file";
        return false;
    }
    return true;
}

bool IsBlockedWritePath(const WorkspacePath& path, std::string& error)
{
    if (!HasBlockedExtension(path.path))
    {
        return false;
    }
    error = "filesystem: writing files with this extension is not allowed";
    return true;
}

int ReadFile(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string error;
    if (!ReadStringArgument(libBase, L, 1, "readfile", requested, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, false, path, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    bool exists = false;
    if (!CheckRegularFile(path.path, exists, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (!exists)
    {
        return ReturnFailure(libBase, L, "filesystem: file does not exist");
    }

    const auto contents = Winux::Get<Winux::FileSystem>().ReadFile(path.path);
    if (contents.Failed())
    {
        return ReturnFailure(libBase, L, "filesystem: could not read file: " + contents.Message());
    }
    Client::Runtime::PushLString(libBase, L, contents.Value().data(), contents.Value().size());
    return 1;
}

int WriteFile(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string contents;
    std::string error;
    if (!ReadStringArgument(libBase, L, 1, "writefile", requested, error) ||
        !ReadStringArgument(libBase, L, 2, "writefile", contents, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, false, path, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (IsBlockedWritePath(path, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (!EnsureParentDirectory(path.path, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    bool exists = false;
    if (!CheckRegularFile(path.path, exists, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    const auto result = Winux::Get<Winux::FileSystem>().WriteFile(path.path, contents);
    if (result.Failed())
    {
        return ReturnFailure(libBase, L, "filesystem: could not write file: " + result.Message());
    }
    return ReturnBoolean(L, true);
}

int AppendFile(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string contents;
    std::string error;
    if (!ReadStringArgument(libBase, L, 1, "appendfile", requested, error) ||
        !ReadStringArgument(libBase, L, 2, "appendfile", contents, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, false, path, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (IsBlockedWritePath(path, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (!EnsureParentDirectory(path.path, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    bool exists = false;
    if (!CheckRegularFile(path.path, exists, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    const auto result = Winux::Get<Winux::FileSystem>().WriteFile(
        path.path,
        contents,
        std::ios::out | std::ios::app | std::ios::binary);
    if (result.Failed())
    {
        return ReturnFailure(libBase, L, "filesystem: could not append to file: " + result.Message());
    }
    return ReturnBoolean(L, true);
}

int ListFiles(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string error;
    if (Client::Runtime::GetTop(L) >= 1 &&
        !ReadStringArgument(libBase, L, 1, "listfiles", requested, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, true, path, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    std::error_code statusError;
    if (!fs::is_directory(path.path, statusError))
    {
        error = statusError
            ? "filesystem: could not list directory: " + statusError.message()
            : "filesystem: path is not a directory";
        return ReturnFailure(libBase, L, error);
    }

    std::vector<std::string> entries;
    std::error_code iteratorError;
    for (fs::directory_iterator iterator(path.path, iteratorError), end;
         !iteratorError && iterator != end;
         iterator.increment(iteratorError))
    {
        const auto entryStatus = iterator->symlink_status(iteratorError);
        if (iteratorError)
        {
            break;
        }
        if (fs::is_symlink(entryStatus) ||
            (!fs::is_regular_file(entryStatus) && !fs::is_directory(entryStatus)))
        {
            continue;
        }

        entries.push_back(iterator->path().lexically_relative(path.root).generic_string());
    }
    if (iteratorError)
    {
        return ReturnFailure(libBase, L, "filesystem: could not list directory: " + iteratorError.message());
    }
    std::sort(entries.begin(), entries.end());
    if (entries.size() > static_cast<std::size_t>(std::numeric_limits<int>::max()))
    {
        return ReturnFailure(libBase, L, "filesystem: directory contains too many entries");
    }

    Client::Runtime::CreateTable(libBase, L, static_cast<int>(entries.size()), 0);
    for (std::size_t index = 0; index < entries.size(); ++index)
    {
        Client::Runtime::PushLString(libBase, L, entries[index].data(), entries[index].size());
        Client::Runtime::RawSetI(libBase, L, -2, static_cast<int>(index + 1));
    }
    return 1;
}

int DeleteFile(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string error;
    if (!ReadStringArgument(libBase, L, 1, "delfile", requested, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, false, path, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    bool exists = false;
    if (!CheckRegularFile(path.path, exists, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (!exists)
    {
        return ReturnFailure(libBase, L, "filesystem: file does not exist");
    }

    const auto removed = Winux::Get<Winux::FileSystem>().Remove(path.path);
    if (removed.Failed() || !removed.Value())
    {
        return ReturnFailure(
            libBase,
            L,
            "filesystem: could not delete file: " +
                (removed.Failed() ? removed.Message() : std::string("file was not removed")));
    }
    return ReturnBoolean(L, true);
}

int DeleteFolder(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string error;
    if (!ReadStringArgument(libBase, L, 1, "delfolder", requested, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, false, path, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    std::error_code statusError;
    if (!fs::is_directory(path.path, statusError))
    {
        error = statusError
            ? "filesystem: could not delete folder: " + statusError.message()
            : "filesystem: path is not a folder";
        return ReturnFailure(libBase, L, error);
    }

    std::error_code removeError;
    fs::remove_all(path.path, removeError);
    if (removeError)
    {
        return ReturnFailure(libBase, L, "filesystem: could not delete folder: " + removeError.message());
    }
    return ReturnBoolean(L, true);
}

int IsFile(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string error;
    if (!ReadStringArgument(libBase, L, 1, "isfile", requested, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, true, path, error))
    {
        return ReturnBoolean(L, false);
    }
    fs::file_status status;
    bool exists = false;
    if (!InspectPath(path.path, status, exists, error))
    {
        return ReturnBoolean(L, false);
    }
    return ReturnBoolean(L, exists && fs::is_regular_file(status));
}

int IsFolder(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string error;
    if (!ReadStringArgument(libBase, L, 1, "isfolder", requested, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, true, path, error))
    {
        return ReturnBoolean(L, false);
    }
    fs::file_status status;
    bool exists = false;
    if (!InspectPath(path.path, status, exists, error))
    {
        return ReturnBoolean(L, false);
    }
    return ReturnBoolean(L, exists && fs::is_directory(status));
}

int MakeFolder(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string error;
    if (!ReadStringArgument(libBase, L, 1, "makefolder", requested, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, false, path, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    fs::file_status status;
    bool exists = false;
    if (!InspectPath(path.path, status, exists, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (exists)
    {
        if (!fs::is_directory(status))
        {
            return ReturnFailure(libBase, L, "filesystem: a file already exists at that path");
        }
        return ReturnBoolean(L, true);
    }

    const auto created = Winux::Get<Winux::FileSystem>().CreateDirectories(path.path);
    if (created.Failed())
    {
        return ReturnFailure(libBase, L, "filesystem: could not create folder: " + created.Message());
    }
    return ReturnBoolean(L, true);
}

int LoadFile(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::string requested;
    std::string error;
    if (!ReadStringArgument(libBase, L, 1, "loadfile", requested, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    WorkspacePath path;
    if (!ResolveWorkspacePath(requested, false, path, error))
    {
        return ReturnFailure(libBase, L, error);
    }

    bool exists = false;
    if (!CheckRegularFile(path.path, exists, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (!exists)
    {
        return ReturnFailure(libBase, L, "filesystem: file does not exist");
    }

    const auto contents = Winux::Get<Winux::FileSystem>().ReadFile(path.path);
    if (contents.Failed())
    {
        return ReturnFailure(libBase, L, "filesystem: could not read file: " + contents.Message());
    }

    ExecutionRequest request;
    request.chunkName = requested;
    request.source = contents.Value();
    request.options.minBytecodeSize = 0;
    auto compiled = Compilation::CompileSource(request);
    if (!compiled.success)
    {
        return ReturnFailure(libBase, L, "[string \"" + requested + "\"]:" + compiled.error);
    }

    const auto profile = Client::Runtime::CreateBuildProfile(libBase);
    if (!Compilation::EncodeForClient(compiled.bytecode, profile))
    {
        return ReturnFailure(libBase, L, "loadfile: failed to encode bytecode for client VM");
    }

    const int environmentIndex = Client::Runtime::GetTop(L) + 1;
    if (!Client::Runtime::PushCallerEnvironment(L))
    {
        return ReturnFailure(libBase, L, "loadfile: could not read the calling closure environment");
    }

    const int loadStatus = Client::Runtime::LoadBytecode(
        libBase,
        L,
        requested.c_str(),
        compiled.bytecode.data(),
        compiled.bytecode.size(),
        environmentIndex);
    if (loadStatus != 0)
    {
        std::size_t messageLength = 0;
        const char* messageText = Client::Runtime::ToLString(libBase, L, -1, &messageLength);
        std::string message = messageText != nullptr
            ? std::string(messageText, messageLength)
            : std::string("loadfile: unknown load error");
        Client::Runtime::Pop(L, 1);
        return ReturnFailure(libBase, L, message);
    }

    const std::uint64_t* callerCapabilities = nullptr;
    if (!Client::Runtime::TryGetCallerCapabilities(L, callerCapabilities) ||
        !Client::Runtime::SetTopClosureCapabilities(L, -1, callerCapabilities))
    {
        Client::Runtime::Pop(L, 1);
        return ReturnFailure(libBase, L, "loadfile: could not inherit caller capabilities");
    }

    return 1;
}

}

void RegisterFileSystem(Execution::Environment& env)
{
    env.RegisterFunction("writefile", &WriteFile);
    env.RegisterFunction("readfile", &ReadFile);
    env.RegisterFunction("appendfile", &AppendFile);
    env.RegisterFunction("listfiles", &ListFiles);
    env.RegisterFunction("delfile", &DeleteFile);
    env.RegisterFunction("delfolder", &DeleteFolder);
    env.RegisterFunction("isfile", &IsFile);
    env.RegisterFunction("isfolder", &IsFolder);
    env.RegisterFunction("makefolder", &MakeFolder);
    env.RegisterFunction("loadfile", &LoadFile);
}

}
