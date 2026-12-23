cmake_minimum_required(VERSION 3.14)

project(Stride LANGUAGES CXX)

if(POLICY CMP0135)
  cmake_policy(SET CMP0135 NEW)
endif()

include(FetchContent)

FetchContent_Declare(
  winux
  URL https://github.com/Past-Horizon/Winux/archive/refs/tags/v1.5.0.zip
)
FetchContent_MakeAvailable(winux)

set(cargoOut "${CMAKE_BINARY_DIR}/cargo")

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

add_library(StridePreload SHARED
  src/Preload/Entry.cpp
)
target_compile_features(StridePreload PRIVATE cxx_std_20)
target_include_directories(StridePreload PRIVATE include)
set_target_properties(StridePreload PROPERTIES
  OUTPUT_NAME "stride_preload"
)

add_executable(Stride
  src/App/Main.cpp
  src/App/Launcher.cpp
  src/Deployment/Deployment.cpp
  src/Deployment/Download.cpp
  src/Deployment/Install.cpp
  src/Deployment/Manifest.cpp
  src/Launch/Session/Session.cpp
  src/Storage/Paths.cpp
)
target_compile_features(Stride PRIVATE cxx_std_20)
target_include_directories(Stride PRIVATE
  include
  third_party
  third_party/cordial/crates/cordial-runtime/include
)
target_link_libraries(Stride PRIVATE Winux::Winux StrideRuntime)
add_dependencies(Stride StrideRuntimeBuild StridePreload)
set_target_properties(Stride PROPERTIES BUILD_RPATH "$ORIGIN")

add_custom_command(TARGET Stride POST_BUILD
  COMMAND "${CMAKE_COMMAND}" -E copy_if_different
          "${cargoOut}/release/libcordial_runtime.so"
          "${cargoOut}/release/cordial-run"
          "$<TARGET_FILE_DIR:Stride>"
  COMMAND "${CMAKE_COMMAND}" -E copy_if_different
          "${CMAKE_SOURCE_DIR}/release.json"
          "$<TARGET_FILE_DIR:Stride>/release.json"
)
