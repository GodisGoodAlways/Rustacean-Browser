/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for HSTS preload data lookup.

use ak::Span;

use crate::hsts_preload;
use crate::rust_panic::abort_on_panic;

/// A found preload entry as a range of the preload table's names, or no entry.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiHstsPreloadEntry {
    pub found: bool,
    pub name_start: usize,
    pub name_length: usize,
    pub include_subdomains: bool,
}

#[unsafe(no_mangle)]
pub extern "C" fn http_hsts_preload_find_exact(
    names: Span<'_, u8>,
    offsets: Span<'_, u32>,
    needle: Span<'_, u8>,
) -> FfiHstsPreloadEntry {
    abort_on_panic(
        || match hsts_preload::find_exact(names.as_slice(), offsets.as_slice(), needle.as_slice()) {
            Some(entry) => FfiHstsPreloadEntry {
                found: true,
                name_start: entry.name_start,
                name_length: entry.name.len(),
                include_subdomains: entry.include_subdomains,
            },
            None => FfiHstsPreloadEntry {
                found: false,
                name_start: 0,
                name_length: 0,
                include_subdomains: false,
            },
        },
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn http_hsts_preload_is_known_host(
    names: Span<'_, u8>,
    offsets: Span<'_, u32>,
    domain: Span<'_, u8>,
) -> bool {
    abort_on_panic(|| {
        hsts_preload::is_known_preloaded_hsts_host(names.as_slice(), offsets.as_slice(), domain.as_slice())
    })
}
