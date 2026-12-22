/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The C ABI through which LibWebCommon's download filename functions reach the crate.

use core::ffi::c_void;

use ak::Span;

use super::{numbered_download_filename, sanitize_download_filename, truncate_filename_to_byte_length};
use crate::rust_panic::abort_on_panic;

type OnBytes = unsafe extern "C" fn(ctx: *mut c_void, bytes: Span<'_, u8>);

/// The length of the longest prefix of `filename`, of at most `maximum_byte_length` bytes, that does not split a
/// UTF-8 sequence.
#[unsafe(no_mangle)]
pub extern "C" fn web_common_truncate_filename_to_byte_length(
    filename: Span<'_, u8>,
    maximum_byte_length: usize,
) -> usize {
    abort_on_panic(|| truncate_filename_to_byte_length(filename.as_slice(), maximum_byte_length).len())
}

/// Calls `on_result` with the sanitized form of a basename.
///
/// # Safety
///
/// `on_result` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_common_sanitize_download_filename(
    basename: Span<'_, u8>,
    ctx: *mut c_void,
    on_result: OnBytes,
) {
    abort_on_panic(|| {
        let result = sanitize_download_filename(basename.as_slice());
        // SAFETY: The callback is safe to call with `ctx`, and the result outlives the call.
        unsafe { on_result(ctx, Span::new(&result)) };
    });
}

/// Calls `on_result` with the filename with " (index)" before its extension, shortened to fit the maximum length.
///
/// # Safety
///
/// `on_result` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_common_numbered_download_filename(
    title: Span<'_, u8>,
    extension: Span<'_, u8>,
    index: u64,
    ctx: *mut c_void,
    on_result: OnBytes,
) {
    abort_on_panic(|| {
        let result = numbered_download_filename(title.as_slice(), extension.as_slice(), index);
        // SAFETY: The callback is safe to call with `ctx`, and the result outlives the call.
        unsafe { on_result(ctx, Span::new(&result)) };
    });
}
