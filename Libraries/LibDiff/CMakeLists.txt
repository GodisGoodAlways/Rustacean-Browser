set(SOURCES
    Format.cpp
    Generator.cpp
)

import_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libdiff_rust FEATURES allocator cpp FFI_HEADER RustFFI.h)

ladybird_lib(LibDiff diff)
target_link_libraries(LibDiff PRIVATE libdiff_rust)
if ((LINUX OR BSD) AND BUILD_SHARED_LIBS)
    target_link_options(LibDiff PRIVATE LINKER:--exclude-libs=liblibdiff_rust.a)
endif()
get_target_property(_libdiff_rust_lib libdiff_rust IMPORTED_LOCATION)
set_property(SOURCE Format.cpp Generator.cpp APPEND PROPERTY OBJECT_DEPENDS ${_libdiff_rust_lib})
test_rust_crate(MANIFEST_PATH Rust/Cargo.toml CRATE_NAME libdiff_rust)
