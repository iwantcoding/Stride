#include <Stride/App/Platform/FileDialog.hpp>

#include <array>
#include <cstddef>
#include <string>
#include <utility>
#include <vector>
#include <sys/wait.h>
#include <unistd.h>
#include <spawn.h>

extern char** environ;

namespace Stride::App::Platform {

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

}
