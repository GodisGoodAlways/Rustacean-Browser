/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use std::env;
use std::error::Error;
use std::path::{Path, PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");

    let out_dir = PathBuf::from(env::var("OUT_DIR")?);

    // NB: Only LibDiff's copy of the crate, which C++ calls, has the C++ interface.
    if env::var_os("CARGO_FEATURE_CPP").is_none() {
        return Ok(());
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    println!("cargo:rerun-if-changed=cbindgen.toml");

    let ffi_sources = ["src/ffi.rs"];
    let ffi_paths = ffi_sources
        .iter()
        .map(|source| manifest_dir.join(source))
        .collect::<Vec<_>>();
    for source in ffi_sources {
        println!("cargo:rerun-if-changed={source}");
    }

    let config = cbindgen::Config::from_file(manifest_dir.join("cbindgen.toml"))?;
    ladybird_build_support::generate_ffi_header_strict(config, &ffi_paths, &out_dir, Path::new("RustFFI.h"));
    Ok(())
}
