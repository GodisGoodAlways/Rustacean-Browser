/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The C ABI through which LibWebCommon's ContentSecurityPolicy::Directives reaches the crate. C++ lends its string
//! as UTF-16 code units, as ASCII or Latin-1 bytes, and the crate gives back code unit ranges of it. The crate reads
//! the bytes in place and does not copy them.

use std::ops::Range;

use crate::content_security_policy::directives::source_expression::{
    Input, Production, SourceExpressionParseResult, parse_source_expression,
};
use crate::rust_panic::abort_on_panic;

/// A string that C++ lends as ASCII or Latin-1 bytes, or as UTF-16 code units, of `length` code units.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiSourceExpressionInput {
    pub ascii: *const u8,
    pub latin1: *const u8,
    pub utf16: *const u16,
    pub length: usize,
}

/// A range of the code units that C++ lent, or nothing.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FfiOptionalSpan {
    pub has_value: bool,
    pub offset: usize,
    pub length: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FfiSourceExpressionParseResult {
    pub is_valid: bool,
    pub scheme_part: FfiOptionalSpan,
    pub host_part: FfiOptionalSpan,
    pub port_part: FfiOptionalSpan,
    pub path_part: FfiOptionalSpan,
    pub keyword_source: FfiOptionalSpan,
    pub base64_value: FfiOptionalSpan,
    pub hash_algorithm: FfiOptionalSpan,
}

fn optional_span(span: Option<Range<usize>>) -> FfiOptionalSpan {
    match span {
        Some(range) => FfiOptionalSpan {
            has_value: true,
            offset: range.start,
            length: range.end - range.start,
        },
        None => FfiOptionalSpan {
            has_value: false,
            offset: 0,
            length: 0,
        },
    }
}

impl FfiSourceExpressionInput {
    /// The input as borrowed code units.
    ///
    /// # Safety
    ///
    /// The pointer that is not null must lend `length` code units.
    unsafe fn input(self) -> Input<'static> {
        if self.length == 0 {
            return Input::Ascii(&[]);
        }
        if !self.utf16.is_null() {
            // SAFETY: The caller lends `length` UTF-16 code units.
            return Input::Utf16(unsafe { ak::slice_from_raw_parts(self.utf16, self.length) });
        }
        if !self.latin1.is_null() {
            // SAFETY: The caller lends `length` Latin-1 code units.
            return Input::Latin1(unsafe { ak::slice_from_raw_parts(self.latin1, self.length) });
        }
        // SAFETY: The caller lends `length` ASCII code units.
        Input::Ascii(unsafe { ak::slice_from_raw_parts(self.ascii, self.length) })
    }
}

/// Parses a Content Security Policy source expression of `production` from `input`.
///
/// # Safety
///
/// The pointer of `input` that is not null must lend `length` code units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_common_parse_source_expression(
    production: Production,
    input: FfiSourceExpressionInput,
) -> FfiSourceExpressionParseResult {
    abort_on_panic(|| {
        // SAFETY: The caller lends the code units of the input.
        let Some(result): Option<SourceExpressionParseResult> =
            parse_source_expression(production, unsafe { input.input() })
        else {
            return FfiSourceExpressionParseResult::default();
        };

        FfiSourceExpressionParseResult {
            is_valid: true,
            scheme_part: optional_span(result.scheme_part),
            host_part: optional_span(result.host_part),
            port_part: optional_span(result.port_part),
            path_part: optional_span(result.path_part),
            keyword_source: optional_span(result.keyword_source),
            base64_value: optional_span(result.base64_value),
            hash_algorithm: optional_span(result.hash_algorithm),
        }
    })
}
