set(CMAKE_AUTOMOC OFF)
set(CMAKE_AUTORCC OFF)
set(CMAKE_AUTOUIC OFF)

set(SOURCES
    ConnectionFromClient.cpp
    ControlConnection.cpp
)

add_library(imagedecoderservice STATIC ${SOURCES})

if (NOT ANDROID)
    add_executable(ImageDecoder main.cpp)

    if (LINUX)
        target_sources(ImageDecoder PRIVATE SandboxLinux.cpp)
    elseif (APPLE)
        target_sources(ImageDecoder PRIVATE SandboxMacOS.cpp)
    endif()
endif()

target_include_directories(imagedecoderservice PRIVATE ${CMAKE_CURRENT_BINARY_DIR}/../..)
target_include_directories(imagedecoderservice PRIVATE ${LADYBIRD_SOURCE_DIR}/Services/)

if (NOT ANDROID)
    target_link_libraries(ImageDecoder PRIVATE imagedecoderservice LibCore LibMain LibSandbox LibThreading)
endif()
target_link_libraries(imagedecoderservice PRIVATE LibCore LibGfx LibImageDecoders LibIPC LibImageDecoderClient LibMain LibThreading)

if (WIN32)
    if (NOT ANDROID)
        ladybird_windows_bin(ImageDecoder CONSOLE)
    endif()
endif()

if (NOT ANDROID)
    set_target_properties(ImageDecoder PROPERTIES OUTPUT_NAME rustacean-image)
    ladybird_sign_helper_process(ImageDecoder)
endif()
