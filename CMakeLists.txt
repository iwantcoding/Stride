cmake_minimum_required(VERSION 3.14)

set(APP_PRODUCT_NAME "Stride" CACHE STRING "Name of the built application") # if you do fork Stride, change this name to your actual's app name
project("${APP_PRODUCT_NAME}" LANGUAGES CXX)
enable_language(C)

file(COPY "${CMAKE_CURRENT_SOURCE_DIR}/resources/UI"
     DESTINATION "${CMAKE_CURRENT_BINARY_DIR}/resources")

find_package(Vulkan REQUIRED)

if(NOT CMAKE_BINARY_DIR STREQUAL "${CMAKE_SOURCE_DIR}/out/build/linux-debug"
   AND NOT CMAKE_BINARY_DIR STREQUAL "${CMAKE_SOURCE_DIR}/out/build/linux-release")
  message(FATAL_ERROR "Build Stride in the correct directory via CMakePresets.json")
endif()

if(POLICY CMP0135)
  cmake_policy(SET CMP0135 NEW)
endif()

include(FetchContent)

FetchContent_Declare(
  winux
  URL https://github.com/Past-Horizon/Winux/archive/refs/tags/v1.8.0.zip
)
FetchContent_MakeAvailable(winux)
set_target_properties(Winux minizip-ng Cudev PROPERTIES POSITION_INDEPENDENT_CODE ON)

FetchContent_Declare(
  gibf
  URL https://github.com/Past-Horizon/gibf/archive/refs/tags/v0.1.0.zip
)
FetchContent_MakeAvailable(gibf)

set(GLFW_BUILD_DOCS OFF CACHE BOOL "" FORCE)
set(GLFW_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(GLFW_BUILD_EXAMPLES OFF CACHE BOOL "" FORCE)
set(GLFW_INSTALL OFF CACHE BOOL "" FORCE)
FetchContent_Declare(
  glfw
  GIT_REPOSITORY https://github.com/glfw/glfw.git
  GIT_TAG 3.4
  GIT_SHALLOW TRUE
)
FetchContent_MakeAvailable(glfw)

set(cargoOut "${CMAKE_BINARY_DIR}/cargo")

find_library(ZSTD_LIBRARY NAMES zstd)
if(NOT ZSTD_LIBRARY)
  message(FATAL_ERROR "Zstandard library (libzstd) is required for script bytecode decoding")
endif()

add_custom_target(StrideRuntimeBuild
  COMMAND cargo build --release -p cordial-runtime --lib --bin cordial-run
          --target-dir "${cargoOut}"
  WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}/third_party/cordial"
  BYPRODUCTS
    "${cargoOut}/release/libcordial_runtime.so"
    "${cargoOut}/release/cordial-run"
  USES_TERMINAL
  VERBATIM
)

add_library(StrideRuntime SHARED IMPORTED)
set_target_properties(StrideRuntime PROPERTIES
  IMPORTED_LOCATION "${cargoOut}/release/libcordial_runtime.so"
  IMPORTED_NO_SONAME TRUE
)

set(LUAU_BUILD_CLI OFF CACHE BOOL "" FORCE)
set(LUAU_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(LUAU_BUILD_WEB OFF CACHE BOOL "" FORCE)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
add_subdirectory(third_party/luau EXCLUDE_FROM_ALL)

set(IMGUI_BUNDLE_AUTO_CLONE_SUBMODULES OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_BUILD_PYTHON OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_BUILD_DEMOS OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_INSTALL_CPP OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_HELLO_IMGUI OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMMAPP OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMGUI_RICH_MD OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_MICROTEX OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_NANOVG OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMGUI_TEX_INSPECT OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMGUIZMO OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMFILEDIALOG OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMGUI_NODE_EDITOR OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMPLOT OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMPLOT3D OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMANIM OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMGUI_EXPLORER_LIB OFF CACHE BOOL "" FORCE)
set(IMGUI_BUNDLE_WITH_IMMVISION OFF CACHE BOOL "" FORCE)
add_subdirectory(third_party/imgui_bundle EXCLUDE_FROM_ALL)
add_library(ImGui::ImGui ALIAS imgui)

add_library(StrideImGuiVulkan STATIC
  third_party/imgui_bundle/external/imgui/imgui/backends/imgui_impl_vulkan.cpp
)
target_compile_features(StrideImGuiVulkan PRIVATE cxx_std_20)
target_compile_definitions(StrideImGuiVulkan PRIVATE IMGUI_IMPL_VULKAN_NO_PROTOTYPES)
target_link_libraries(StrideImGuiVulkan PUBLIC ImGui::ImGui Vulkan::Vulkan)

add_executable(StrideBytecodeGen
  tools/BytecodeGen/Main.cpp
)
target_compile_features(StrideBytecodeGen PRIVATE cxx_std_20)
target_link_libraries(StrideBytecodeGen PRIVATE Luau.Compiler)

set(STRIDE_GENERATED_INCLUDE_DIR "${CMAKE_CURRENT_BINARY_DIR}/generated")
set(STRIDE_INIT_BYTECODE_HEADER "${STRIDE_GENERATED_INCLUDE_DIR}/Stride/Bridge/Generated/InitBytecode.hpp")
set(STRIDE_INIT_LUAU_SOURCE "${CMAKE_CURRENT_SOURCE_DIR}/resources/Luau/init.luau")

add_custom_command(
  OUTPUT "${STRIDE_INIT_BYTECODE_HEADER}"
  COMMAND StrideBytecodeGen
          --input "${STRIDE_INIT_LUAU_SOURCE}"
          --output "${STRIDE_INIT_BYTECODE_HEADER}"
          --symbol kInitBytecode
          --namespace Stride::Bridge::Generated
          --min-size 512
  DEPENDS StrideBytecodeGen "${STRIDE_INIT_LUAU_SOURCE}"
  COMMENT "Compiling resources/Luau/init.luau into InitBytecode.hpp"
  VERBATIM
)

add_library(StridePreload SHARED
  "${STRIDE_INIT_BYTECODE_HEADER}"
  src/Bridge/somain.cpp
  src/Bridge/Bootstrap/Start.cpp
  src/Bridge/Bootstrap/Worker.cpp
  src/Bridge/Input/Queue.cpp
  src/Bridge/Input/Validation.cpp
  src/Bridge/Compilation/Compiler.cpp
  src/Bridge/Compilation/Encoder.cpp
  src/Bridge/Execution/Executor.cpp
  src/Bridge/Execution/Environment.cpp
  src/Bridge/Execution/Completion.cpp
  src/Bridge/Protocol/Messages.cpp
  src/Bridge/Protocol/WebSocketClient.cpp
  src/Bridge/Hooks/HookManager.cpp
  src/Bridge/Lifecycle/TeleportHandler.cpp
  src/Bridge/Library/Library.cpp
  src/Bridge/Library/Input.cpp
  src/Bridge/Library/Environment.cpp
  src/Bridge/Library/FileSystem.cpp
  src/Bridge/Library/Instances.cpp
  src/Bridge/Library/Signals/Connections.cpp
  src/Bridge/Library/Signals/FireSignal.cpp
  src/Bridge/Library/Signals/ReplicateSignal.cpp
  src/Bridge/Library/Signals/Signals.cpp
  src/Bridge/Library/Encoding.cpp
  src/Bridge/Library/Miscellaneous/Clipboard.cpp
  src/Bridge/Library/Miscellaneous/Executor.cpp
  src/Bridge/Library/Miscellaneous/Http.cpp
  src/Bridge/Library/Scripts/Scripts.cpp
  src/Bridge/Library/Reflection.cpp
  src/Bridge/Library/Metatable.cpp
  src/Bridge/Library/Drawing.cpp
  src/Bridge/Drawing/DrawingStore.cpp
  src/Bridge/Drawing/VulkanOverlay.cpp
  src/Bridge/Library/Closures/Closures.cpp
  src/Bridge/Library/Closures/HookFunction.cpp
  src/Bridge/Library/Closures/Loadstring.cpp
  src/Bridge/Library/Debug/Debug.cpp
  src/Bridge/Library/Debug/Constants.cpp
  src/Bridge/Library/Debug/Upvalues.cpp
  src/Bridge/Library/Debug/Protos.cpp
  src/Bridge/Library/Debug/Stack.cpp
  src/Bridge/Library/Debug/Info.cpp
  src/Client/Runtime/BuildProfile.cpp
  src/Client/Runtime/StateAccess.cpp
  src/Client/Scheduling/Registration.cpp
  src/Client/Scheduling/Dispatch.cpp
  src/Diagnostics/CrashHandler.cpp
  src/Diagnostics/Logger.cpp
)
target_compile_features(StridePreload PRIVATE cxx_std_20)
target_include_directories(StridePreload PRIVATE
  include
  third_party
  "${STRIDE_GENERATED_INCLUDE_DIR}"
  third_party/cordial/crates/cordial-runtime/include
  third_party/stb
)
target_link_libraries(StridePreload PRIVATE Luau.Compiler Winux::Winux "${ZSTD_LIBRARY}" ImGui::ImGui StrideImGuiVulkan)
set_target_properties(StridePreload PROPERTIES
  OUTPUT_NAME "stride_preload"
)

add_executable(Stride
  src/App/Core/Main.cpp
  src/App/Core/Launcher.cpp
  src/App/Core/Application.cpp
  src/App/Bridge/BridgeConnection.cpp
  src/App/Runtime/RobloxSession.cpp
  src/App/Gui/Editor/EditorPanel.cpp
  src/App/Gui/Editor/OutputCard.cpp
  src/App/Gui/Editor/ScriptCard.cpp
  src/App/Gui/Editor/TabStorage.cpp
  src/App/Gui/Editor/EditorTabs.cpp
  src/App/Gui/Window/AboutPage.cpp
  src/App/Gui/Window/LoadingOverlay.cpp
  src/App/Gui/Window/WindowChrome.cpp
  src/App/Gui/Style/Widgets.cpp
  src/App/Gui/Style/Theme.cpp
  src/App/Platform/FileDialog.cpp
  src/App/Platform/GlfwInput.cpp
  src/App/Platform/GifAnimation.cpp
  src/App/Platform/VulkanRenderer.cpp
  src/App/Platform/VulkanWindow.cpp
  src/Bridge/Protocol/Messages.cpp
  src/Diagnostics/Logger.cpp
  src/Deployment/Deployment.cpp
  src/Deployment/Download.cpp
  src/Deployment/Install.cpp
  src/Deployment/Manifest.cpp
  src/Storage/Paths.cpp
)
target_compile_features(Stride PRIVATE cxx_std_20)
target_include_directories(Stride PRIVATE
  include
  third_party
  third_party/cordial/crates/cordial-runtime/include
)
target_link_libraries(Stride PRIVATE
  Winux::Winux StrideRuntime glfw Vulkan::Vulkan ImGui::ImGui imgui_color_text_edit StrideImGuiVulkan
  gibf::gibf
)
target_include_directories(Stride PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/resources")
target_include_directories(Stride PRIVATE
  third_party/imgui_bundle/external/ImGuiColorTextEdit
)
add_custom_command(TARGET Stride POST_BUILD
  COMMAND ${CMAKE_COMMAND} -E make_directory "$<TARGET_FILE_DIR:Stride>/resources/UI"
  COMMAND ${CMAKE_COMMAND} -E copy_directory
          "${CMAKE_CURRENT_SOURCE_DIR}/resources/UI"
          "$<TARGET_FILE_DIR:Stride>/resources/UI"
  VERBATIM
)
add_dependencies(Stride StrideRuntimeBuild StridePreload)
set_target_properties(Stride PROPERTIES
  OUTPUT_NAME "${APP_PRODUCT_NAME}"
  BUILD_RPATH "$ORIGIN"
)

add_custom_command(TARGET Stride POST_BUILD
  COMMAND "${CMAKE_COMMAND}" -E copy_if_different
          "${cargoOut}/release/libcordial_runtime.so"
          "${cargoOut}/release/cordial-run"
          "$<TARGET_FILE_DIR:Stride>"
  COMMAND "${CMAKE_COMMAND}" -E copy_if_different
          "${CMAKE_SOURCE_DIR}/release.json"
          "$<TARGET_FILE_DIR:Stride>/release.json"
)

file(GENERATE
  OUTPUT "$<TARGET_FILE_DIR:Stride>/${APP_PRODUCT_NAME}.desktop"
  CONTENT "[Desktop Entry]\nType=Application\nName=${APP_PRODUCT_NAME}\nExec=\"$<TARGET_FILE:Stride>\"\nPath=$<TARGET_FILE_DIR:Stride>\nIcon=$<TARGET_FILE_DIR:Stride>/resources/UI/Icons/AppIcon.png\nTerminal=false\nCategories=Utility;\n"
)
