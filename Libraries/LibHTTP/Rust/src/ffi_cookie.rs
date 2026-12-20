/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for cookie rules converted in their own module.

use core::ffi::c_void;

use ak::Span;

use crate::cookie::canonicalize_domain;
use crate::rust_panic::abort_on_panic;

type OnBytes = unsafe extern "C" fn(ctx: *mut c_void, bytes: Span<'_, u8>);

/// Calls `on_bytes` with the canonicalized domain of `serialized_host`, and returns whether the host was UTF-8.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_cookie_canonicalize_domain(
    serialized_host: Span<'_, u8>,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) -> bool {
    abort_on_panic(|| {
        let Ok(serialized_host) = core::str::from_utf8(serialized_host.as_slice()) else {
            return false;
        };
        let domain = canonicalize_domain(serialized_host);
        // SAFETY: The caller passes a callback for `ctx`.
        unsafe { on_bytes(ctx, Span::new(domain.as_bytes())) };
        true
    })
}
