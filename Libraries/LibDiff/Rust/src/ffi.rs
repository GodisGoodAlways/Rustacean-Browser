/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The C ABI through which LibDiff's C++ reaches the crate.

use core::ffi::c_void;

use crate::rust_panic::abort_on_panic;

type OnHunk = unsafe extern "C" fn(
    ctx: *mut c_void,
    old_start_line: usize,
    old_number_of_lines: usize,
    new_start_line: usize,
    new_number_of_lines: usize,
) -> bool;
type OnLine = unsafe extern "C" fn(ctx: *mut c_void, operation: u8, content: *const u8, content_length: usize) -> bool;
type OnBytes = unsafe extern "C" fn(ctx: *mut c_void, bytes: *const u8, length: usize) -> bool;

/// The location of a hunk, as the four values that its unified diff header shows.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiDiffHunkLocation {
    pub old_start_line: usize,
    pub old_number_of_lines: usize,
    pub new_start_line: usize,
    pub new_number_of_lines: usize,
}

/// A hunk line whose bytes the caller keeps alive for the call.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiDiffLine {
    pub operation: u8,
    pub content: *const u8,
    pub content_length: usize,
}

unsafe fn bytes_from_raw<'a>(bytes: *const u8, length: usize) -> Option<&'a [u8]> {
    if length == 0 {
        return Some(&[]);
    }
    if bytes.is_null() {
        return None;
    }
    // SAFETY: The caller promises a valid byte slice of this length.
    Some(unsafe { ak::slice_from_raw_parts(bytes, length) })
}

/// Generates hunks from the two byte strings and calls `on_hunk` and `on_line` for each one. Returns whether all
/// callbacks succeeded.
///
/// # Safety
///
/// `old_text` and `new_text` must be valid byte slices, and `on_hunk` and `on_line` must be safe to call with `ctx`.
/// The callbacks must not keep their borrowed pointers after they return.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diff_rust_from_text(
    old_text: *const u8,
    old_text_length: usize,
    new_text: *const u8,
    new_text_length: usize,
    context: usize,
    ctx: *mut c_void,
    on_hunk: OnHunk,
    on_line: OnLine,
) -> bool {
    abort_on_panic(|| {
        let Some(old_text) = (unsafe { bytes_from_raw(old_text, old_text_length) }) else {
            return false;
        };
        let Some(new_text) = (unsafe { bytes_from_raw(new_text, new_text_length) }) else {
            return false;
        };

        for hunk in crate::diff::from_text(old_text, new_text, context) {
            let old_range = hunk.location.old_range;
            let new_range = hunk.location.new_range;
            // SAFETY: The caller promises a callback that is safe to call with `ctx`.
            if !unsafe {
                on_hunk(
                    ctx,
                    old_range.start_line,
                    old_range.number_of_lines,
                    new_range.start_line,
                    new_range.number_of_lines,
                )
            } {
                return false;
            }
            for line in hunk.lines {
                // SAFETY: The callback copies the line content before it returns.
                if !unsafe { on_line(ctx, line.operation.as_byte(), line.content.as_ptr(), line.content.len()) } {
                    return false;
                }
            }
        }
        true
    })
}

/// Writes a unified diff header through `on_bytes`. Returns whether all callbacks succeeded.
///
/// # Safety
///
/// `old_path` and `new_path` must be valid byte slices, and `on_bytes` must be safe to call with `ctx`. The callback
/// must not keep its borrowed pointer after it returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diff_rust_write_unified_header(
    old_path: *const u8,
    old_path_length: usize,
    new_path: *const u8,
    new_path_length: usize,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) -> bool {
    abort_on_panic(|| {
        let Some(old_path) = (unsafe { bytes_from_raw(old_path, old_path_length) }) else {
            return false;
        };
        let Some(new_path) = (unsafe { bytes_from_raw(new_path, new_path_length) }) else {
            return false;
        };

        crate::format::write_unified_header(old_path, new_path, |bytes| {
            // SAFETY: The callback copies the bytes before it returns.
            unsafe { on_bytes(ctx, bytes.as_ptr(), bytes.len()) }
        })
    })
}

/// Writes a unified hunk through `on_bytes`. Returns whether all callbacks succeeded.
///
/// # Safety
///
/// `lines` must point to `lines_count` valid `FfiDiffLine` values, whose content pointers must be valid byte slices
/// for this call, and `on_bytes` must be safe to call with `ctx`. The callback must not keep its borrowed pointer
/// after it returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn diff_rust_write_unified(
    location: FfiDiffHunkLocation,
    lines: *const FfiDiffLine,
    lines_count: usize,
    color_output: bool,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) -> bool {
    abort_on_panic(|| {
        let lines = if lines_count == 0 {
            &[]
        } else {
            if lines.is_null() {
                return false;
            }
            // SAFETY: The caller promises a valid array of this length.
            unsafe { ak::slice_from_raw_parts(lines, lines_count) }
        };

        let location = crate::diff::HunkLocation {
            old_range: crate::diff::Range {
                start_line: location.old_start_line,
                number_of_lines: location.old_number_of_lines,
            },
            new_range: crate::diff::Range {
                start_line: location.new_start_line,
                number_of_lines: location.new_number_of_lines,
            },
        };

        for line in lines {
            if line.content_length != 0 && line.content.is_null() {
                return false;
            }
        }

        let formatted_lines = lines.iter().map(|line| {
            // SAFETY: The pointer and length were validated above and are valid for this call.
            let content = unsafe { bytes_from_raw(line.content, line.content_length) }.unwrap_or(&[]);
            (line.operation, content)
        });

        crate::format::write_unified_bytes(&location, formatted_lines, color_output, |bytes| {
            // SAFETY: The callback copies the bytes before it returns.
            unsafe { on_bytes(ctx, bytes.as_ptr(), bytes.len()) }
        })
    })
}
