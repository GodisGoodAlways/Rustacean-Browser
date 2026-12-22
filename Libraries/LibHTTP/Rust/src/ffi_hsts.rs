/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for Strict-Transport-Security header parsing.

use ak::Span;

use crate::hsts;
use crate::rust_panic::abort_on_panic;

/// A parsed Strict-Transport-Security header, or no policy if the header is malformed.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiOptionalHstsPolicy {
    pub has_value: bool,
    pub max_age_seconds: i64,
    pub include_sub_domains: bool,
}

#[unsafe(no_mangle)]
pub extern "C" fn http_parse_hsts_header(header_value: Span<'_, u8>) -> FfiOptionalHstsPolicy {
    abort_on_panic(|| match hsts::parse_header(header_value.as_slice()) {
        Some(policy) => FfiOptionalHstsPolicy {
            has_value: true,
            max_age_seconds: policy.max_age.to_seconds(),
            include_sub_domains: policy.include_sub_domains,
        },
        None => FfiOptionalHstsPolicy {
            has_value: false,
            max_age_seconds: 0,
            include_sub_domains: false,
        },
    })
}
