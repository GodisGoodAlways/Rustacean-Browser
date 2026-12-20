/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for Content-Disposition parsing.

use core::ffi::c_void;

use ak::Span;

use crate::content_disposition::parse_content_disposition;
use crate::rust_panic::abort_on_panic;

type OnContentDisposition =
    unsafe extern "C" fn(ctx: *mut c_void, is_attachment: bool, has_filename: bool, filename: Span<'_, u8>);

/// Parses a Content-Disposition header value and calls `on_result` with owned data that lives for the call.
///
/// # Safety
///
/// `on_result` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_parse_content_disposition(
    header_value: Span<'_, u8>,
    ctx: *mut c_void,
    on_result: OnContentDisposition,
) {
    abort_on_panic(|| {
        let disposition = parse_content_disposition(header_value.as_slice());
        let (has_filename, filename) = match &disposition.filename {
            Some(filename) => (true, Span::new(filename)),
            None => (false, Span::new(&[])),
        };
        // SAFETY: The callback copies the bytes before returning, and the caller passes a callback for `ctx`.
        unsafe { on_result(ctx, disposition.is_attachment, has_filename, filename) };
    });
}
