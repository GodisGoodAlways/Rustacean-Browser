ladybird_test_suite(LibHTTP)

set(TEST_SOURCES
    TestCacheUtilities.cpp
    TestContentDisposition.cpp
    TestHeaderList.cpp
    TestHSTSPolicy.cpp
    TestHSTSPreloadData.cpp
    TestHTTPUtils.cpp
    TestParsedCookie.cpp
    TestProxy.cpp
    TestRawRequest.cpp
    TestRequestMetadata.cpp
    TestStructuredFields.cpp
)

target_sources(TestLibHTTP PRIVATE ${TEST_SOURCES})
target_link_libraries(TestLibHTTP PRIVATE LibHTTP LibURL)
