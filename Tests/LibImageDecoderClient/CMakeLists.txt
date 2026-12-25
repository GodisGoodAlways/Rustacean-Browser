ladybird_test("TestImageDecoderClient.cpp" LibImageDecoderClient LIBS LibGfx LibImageDecoderClient LibIPC)
target_include_directories(TestImageDecoderClient PRIVATE "${LADYBIRD_SOURCE_DIR}/Services" "${CMAKE_BINARY_DIR}/Services")
