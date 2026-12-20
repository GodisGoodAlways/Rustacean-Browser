/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for raw HTTP requests, methods, and quoted strings.

use core::ffi::c_void;

use ak::Span;

use crate::http_request::{
    method_is_cors_safelisted, method_is_forbidden, method_is_valid, method_normalize, parse_raw_request, quoted_string,
};
use crate::rust_panic::abort_on_panic;

type OnBytes = unsafe extern "C" fn(ctx: *mut c_void, bytes: Span<'_, u8>);
type OnHeader = unsafe extern "C" fn(ctx: *mut c_void, name: Span<'_, u8>, value: Span<'_, u8>);
type OnParsedRequest = unsafe extern "C" fn(ctx: *mut c_void, method: u8, resource: Span<'_, u8>, body: Span<'_, u8>);

#[repr(C)]
pub struct FfiRawRequestStatus {
    pub success: bool,
    pub error: u8,
}

/// Parses a raw request and calls `on_header` for each header and then `on_result` on success.
///
/// # Safety
///
/// `on_header` and `on_result` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_parse_raw_request(
    raw_request: Span<'_, u8>,
    ctx: *mut c_void,
    on_header: OnHeader,
    on_result: OnParsedRequest,
) -> FfiRawRequestStatus {
    abort_on_panic(|| match parse_raw_request(raw_request.as_slice()) {
        Ok(parsed) => {
            for header in &parsed.headers {
                // SAFETY: The caller passes callbacks for `ctx`.
                unsafe { on_header(ctx, Span::new(&header.name), Span::new(&header.value)) };
            }
            // SAFETY: The caller passes callbacks for `ctx`.
            unsafe { on_result(ctx, parsed.method, Span::new(&parsed.resource), Span::new(&parsed.body)) };
            FfiRawRequestStatus {
                success: true,
                error: 0,
            }
        }
        Err(error) => FfiRawRequestStatus {
            success: false,
            error: error as u8,
        },
    })
}

/// Calls `on_bytes` with the collected quoted string and stores the position after it in `out_end`.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`, and `out_end` must be valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_collect_an_http_quoted_string(
    input: Span<'_, u8>,
    position_start: usize,
    extract_value: bool,
    ctx: *mut c_void,
    on_bytes: OnBytes,
    out_end: *mut usize,
) {
    abort_on_panic(|| {
        let (value, end) = quoted_string(input.as_slice(), position_start, extract_value);
        // SAFETY: The caller passes a valid out pointer.
        unsafe { *out_end = end };
        // SAFETY: The caller passes a callback for `ctx`.
        unsafe { on_bytes(ctx, Span::new(&value)) };
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn http_is_method(method: Span<'_, u8>) -> bool {
    abort_on_panic(|| method_is_valid(method.as_slice()))
}

#[unsafe(no_mangle)]
pub extern "C" fn http_is_cors_safelisted_method(method: Span<'_, u8>) -> bool {
    abort_on_panic(|| method_is_cors_safelisted(method.as_slice()))
}

#[unsafe(no_mangle)]
pub extern "C" fn http_is_forbidden_method(method: Span<'_, u8>) -> bool {
    abort_on_panic(|| method_is_forbidden(method.as_slice()))
}

/// Calls `on_bytes` with the normalized method.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_normalize_method(method: Span<'_, u8>, ctx: *mut c_void, on_bytes: OnBytes) {
    abort_on_panic(|| {
        let normalized = method_normalize(method.as_slice());
        // SAFETY: The caller passes a callback for `ctx`.
        unsafe { on_bytes(ctx, Span::new(&normalized)) };
    });
}
