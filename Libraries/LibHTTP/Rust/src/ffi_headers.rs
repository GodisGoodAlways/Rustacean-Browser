/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for header and header-list rules.

use core::ffi::c_void;

use ak::Span;

use crate::ffi::FfiHeader;
use crate::header::build_content_range;
use crate::header_list::{
    HeaderListView, canonical_header_name, combined_header_value, for_each_header_removed_by_set,
    for_each_header_with_name, for_each_normalized_header, header_position,
};
use crate::rust_panic::abort_on_panic;

type OnBytes = unsafe extern "C" fn(ctx: *mut c_void, bytes: Span<'_, u8>);
type OnHeader = unsafe extern "C" fn(ctx: *mut c_void, name: Span<'_, u8>, value: Span<'_, u8>);
type OnIndex = unsafe extern "C" fn(ctx: *mut c_void, index: usize);

/// The position of a header in a header list, if one with the name exists.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiHeaderListPosition {
    pub found: bool,
    pub position: usize,
}

/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_build_content_range(
    range_start: u64,
    range_end: u64,
    full_length: u64,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) {
    abort_on_panic(|| {
        let content_range = build_content_range(range_start, range_end, full_length);
        // SAFETY: The caller passes a callback for `ctx`.
        unsafe { on_bytes(ctx, Span::new(&content_range)) };
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn http_header_list_contains(headers: Span<'_, FfiHeader<'_>>, name: Span<'_, u8>) -> bool {
    abort_on_panic(|| HeaderListView::contains(headers.as_slice(), name.as_slice()))
}

/// Calls `on_bytes` with the joined values of the headers whose name matches, if the list has any.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_header_list_get(
    headers: Span<'_, FfiHeader<'_>>,
    name: Span<'_, u8>,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) -> bool {
    abort_on_panic(|| {
        if let Some(value) = HeaderListView::get(headers.as_slice(), name.as_slice()) {
            // SAFETY: The caller passes a callback for `ctx`.
            unsafe { on_bytes(ctx, Span::new(&value)) };
            true
        } else {
            false
        }
    })
}

/// Calls `on_bytes` with each decoded and split value of the headers whose name matches, if the list has any.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_header_list_get_decode_and_split(
    headers: Span<'_, FfiHeader<'_>>,
    name: Span<'_, u8>,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) -> bool {
    abort_on_panic(|| {
        if let Some(values) = headers.as_slice().get_decode_and_split(name.as_slice()) {
            for value in &values {
                // SAFETY: The caller passes a callback for `ctx`.
                unsafe { on_bytes(ctx, Span::new(value.as_bytes())) };
            }
            true
        } else {
            false
        }
    })
}

/// Calls `on_bytes` with the first spelling of each unique header name.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_header_list_unique_names(
    headers: Span<'_, FfiHeader<'_>>,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) {
    abort_on_panic(|| {
        for name in &headers.as_slice().unique_names() {
            // SAFETY: The caller passes a callback for `ctx`.
            unsafe { on_bytes(ctx, Span::new(name)) };
        }
    });
}

/// Calls `on_bytes` with the first spelling of the matching header name, if one exists.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_header_list_append_name(
    headers: Span<'_, FfiHeader<'_>>,
    name: Span<'_, u8>,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) -> bool {
    abort_on_panic(|| {
        if let Some(canonical_name) = canonical_header_name(headers.as_slice(), name.as_slice()) {
            // SAFETY: The caller passes a callback for `ctx`.
            unsafe { on_bytes(ctx, Span::new(canonical_name)) };
            true
        } else {
            false
        }
    })
}

/// Calls `on_header` with every header after normalizing its value, and returns whether any value changed.
///
/// # Safety
///
/// `on_header` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_header_list_with_normalized_values(
    headers: Span<'_, FfiHeader<'_>>,
    ctx: *mut c_void,
    on_header: OnHeader,
) -> bool {
    abort_on_panic(|| {
        for_each_normalized_header(headers.as_slice(), |name, value| {
            // SAFETY: The caller passes a callback for `ctx`.
            unsafe { on_header(ctx, Span::new(name), Span::new(value)) };
        })
    })
}

/// Calls `on_remove` with the position of each header whose name matches `name` without ASCII case.
///
/// # Safety
///
/// `on_remove` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_header_list_delete(
    headers: Span<'_, FfiHeader<'_>>,
    name: Span<'_, u8>,
    ctx: *mut c_void,
    on_remove: OnIndex,
) {
    abort_on_panic(|| {
        for_each_header_with_name(headers.as_slice(), name.as_slice(), |index| {
            // SAFETY: The caller passes a callback for `ctx`.
            unsafe { on_remove(ctx, index) };
        });
    });
}

/// Returns the position of the first header whose name matches `name`, and calls `on_remove` with the position of each
/// later header with that name.
///
/// # Safety
///
/// `on_remove` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_header_list_set(
    headers: Span<'_, FfiHeader<'_>>,
    name: Span<'_, u8>,
    ctx: *mut c_void,
    on_remove: OnIndex,
) -> FfiHeaderListPosition {
    abort_on_panic(|| {
        let Some(position) = header_position(headers.as_slice(), name.as_slice()) else {
            return FfiHeaderListPosition {
                found: false,
                position: 0,
            };
        };
        for_each_header_removed_by_set(headers.as_slice(), name.as_slice(), position, |index| {
            // SAFETY: The caller passes a callback for `ctx`.
            unsafe { on_remove(ctx, index) };
        });
        FfiHeaderListPosition { found: true, position }
    })
}

/// Returns the position of the first header whose name matches `name`, and calls `on_bytes` with its value followed
/// by `, ` and `value`.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_header_list_combine(
    headers: Span<'_, FfiHeader<'_>>,
    name: Span<'_, u8>,
    value: Span<'_, u8>,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) -> FfiHeaderListPosition {
    abort_on_panic(|| {
        let Some((position, combined)) = combined_header_value(headers.as_slice(), name.as_slice(), value.as_slice())
        else {
            return FfiHeaderListPosition {
                found: false,
                position: 0,
            };
        };
        // SAFETY: The caller passes a callback for `ctx`.
        unsafe { on_bytes(ctx, Span::new(&combined)) };
        FfiHeaderListPosition { found: true, position }
    })
}
