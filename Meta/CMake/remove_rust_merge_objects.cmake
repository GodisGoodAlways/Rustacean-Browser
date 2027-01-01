# Removes the Rust objects that merge_rust_crate_archive() extracted into RUST_MERGE_DIR. This runs while the
# directory is the working directory, so it removes the files instead of the directory.
file(GLOB rust_merge_objects "${RUST_MERGE_DIR}/*.o")
file(REMOVE ${rust_merge_objects})
