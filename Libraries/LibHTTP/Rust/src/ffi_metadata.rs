/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for ports, network isolation keys, and disk cache settings.

use core::ffi::c_void;

use ak::Span;

use crate::disk_cache_settings::DiskCacheSettings;
use crate::network_isolation_key::{disk_cache_partition, validate_key};
use crate::port::is_bad_port;
use crate::rust_panic::abort_on_panic;

type OnUtf16 = unsafe extern "C" fn(ctx: *mut c_void, code_units: Span<'_, u16>);

#[unsafe(no_mangle)]
pub extern "C" fn http_is_bad_port(port: u16) -> bool {
    abort_on_panic(|| is_bad_port(port))
}

/// Calls `on_units` with the UTF-16 disk cache partition if the key has a frame site.
///
/// # Safety
///
/// `on_units` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_network_isolation_key_disk_cache_partition(
    top_level_site: Span<'_, u16>,
    has_frame_site: bool,
    frame_site: Span<'_, u16>,
    is_subframe_document: bool,
    is_cross_site_main_frame_navigation: bool,
    has_cross_site_ancestor: bool,
    ctx: *mut c_void,
    on_units: OnUtf16,
) {
    abort_on_panic(|| {
        let frame_site = has_frame_site.then(|| frame_site.as_slice());
        let Some(partition) = disk_cache_partition(
            top_level_site.as_slice(),
            frame_site,
            is_subframe_document,
            is_cross_site_main_frame_navigation,
            has_cross_site_ancestor,
        ) else {
            return;
        };
        // SAFETY: The caller passes a callback for `ctx`.
        unsafe { on_units(ctx, Span::new(&partition)) };
    });
}

/// Validates the sites and writes the corrected cross-site ancestor flag to `out_has_cross_site_ancestor`.
///
/// # Safety
///
/// `out_has_cross_site_ancestor` must be valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_network_isolation_key_validate(
    top_level_site: Span<'_, u16>,
    has_frame_site: bool,
    frame_site: Span<'_, u16>,
    has_cross_site_ancestor: bool,
    out_has_cross_site_ancestor: *mut bool,
) -> bool {
    abort_on_panic(|| {
        let frame_site = has_frame_site.then(|| frame_site.as_slice());
        match validate_key(top_level_site.as_slice(), frame_site, has_cross_site_ancestor) {
            Ok(has_cross_site_ancestor) => {
                // SAFETY: The caller passes a valid out pointer.
                unsafe { *out_has_cross_site_ancestor = has_cross_site_ancestor };
                true
            }
            Err(()) => false,
        }
    })
}

#[repr(C)]
pub struct FfiDiskCacheSettings {
    pub maximum_size: u64,
}

#[unsafe(no_mangle)]
pub extern "C" fn http_disk_cache_settings_from_maximum_size(maximum_size: u64) -> FfiDiskCacheSettings {
    abort_on_panic(|| {
        let settings = DiskCacheSettings::from_maximum_size(maximum_size);
        FfiDiskCacheSettings {
            maximum_size: settings.maximum_size,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn http_disk_cache_settings_default() -> FfiDiskCacheSettings {
    abort_on_panic(|| {
        let settings = DiskCacheSettings::default();
        FfiDiskCacheSettings {
            maximum_size: settings.maximum_size,
        }
    })
}
