/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use core::ffi::c_void;

use ak::Span;

use crate::cache::for_each_stored_header_field;
use crate::ffi::FfiHeader;
use crate::rust_panic::abort_on_panic;

type OnHeader = unsafe extern "C" fn(ctx: *mut c_void, name: Span<'_, u8>, value: Span<'_, u8>);

/// Calls `on_header` with each header of the response that is not exempted from storage.
///
/// # Safety
///
/// `on_header` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_store_header_and_trailer_fields(
    headers: Span<'_, FfiHeader<'_>>,
    ctx: *mut c_void,
    on_header: OnHeader,
) {
    abort_on_panic(|| {
        for_each_stored_header_field(headers.as_slice(), |name, value| {
            // SAFETY: The caller passes a callback for `ctx`.
            unsafe { on_header(ctx, Span::new(name), Span::new(value)) }
        });
    });
}
