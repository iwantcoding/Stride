find_package(Vulkan REQUIRED)

add_library(StrideImGui STATIC
  imgui.cpp
  imgui_draw.cpp
  imgui_tables.cpp
  imgui_widgets.cpp
  backends/imgui_impl_vulkan.cpp
)
add_library(ImGui::ImGui ALIAS StrideImGui)

target_compile_features(StrideImGui PUBLIC cxx_std_11)
target_compile_definitions(StrideImGui PUBLIC IMGUI_IMPL_VULKAN_NO_PROTOTYPES)
target_include_directories(StrideImGui PUBLIC
  "${CMAKE_CURRENT_SOURCE_DIR}"
  "${CMAKE_CURRENT_SOURCE_DIR}/backends"
  ${Vulkan_INCLUDE_DIRS}
)
set_target_properties(StrideImGui PROPERTIES
  POSITION_INDEPENDENT_CODE ON
)
