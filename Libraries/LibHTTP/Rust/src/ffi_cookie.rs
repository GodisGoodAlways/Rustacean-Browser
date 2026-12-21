/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for cookie rules converted in their own module.

use core::ffi::c_void;

use ak::Span;

use crate::cookie::{self, SameSite, canonicalize_domain};
use crate::rust_panic::abort_on_panic;

type OnBytes = unsafe extern "C" fn(ctx: *mut c_void, bytes: Span<'_, u8>);
type OnPublicSuffixCheck = unsafe extern "C" fn(ctx: *mut c_void, domain: Span<'_, u8>) -> bool;

/// A same-site context returned for non-HTTP requests.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiSameSiteContext {
    pub is_cross_site: bool,
    pub is_top_level_navigation: bool,
    pub is_safe_method: bool,
}

/// The cookie and request fields that `http_cookie_matches_url` checks.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiCookieMatchInput<'a> {
    pub cookie_domain: Span<'a, u8>,
    pub cookie_path: Span<'a, u8>,
    pub cookie_same_site: SameSite,
    pub cookie_host_only: bool,
    pub cookie_secure: bool,
    pub cookie_http_only: bool,
    pub url_scheme: Span<'a, u8>,
    pub url_path: Span<'a, u8>,
    pub url_host_is_loopback_or_localhost: bool,
    pub retrieval_host_canonical: Span<'a, u8>,
    pub is_http_source: bool,
    pub is_cross_site: bool,
    pub is_top_level_navigation: bool,
    pub is_safe_method: bool,
    pub ctx: *mut c_void,
    pub is_public_suffix: OnPublicSuffixCheck,
}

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

/// Calls `on_bytes` with the string form of `same_site`.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_same_site_to_string(same_site: SameSite, ctx: *mut c_void, on_bytes: OnBytes) {
    abort_on_panic(|| {
        let value = same_site.as_str();
        // SAFETY: The caller passes a callback for `ctx`.
        unsafe { on_bytes(ctx, Span::new(value.as_bytes())) };
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn http_cookie_denotes_secure_connection(
    url_scheme: Span<'_, u8>,
    url_host_is_loopback_or_localhost: bool,
) -> bool {
    abort_on_panic(|| {
        let Ok(url_scheme) = core::str::from_utf8(url_scheme.as_slice()) else {
            return false;
        };
        cookie::denotes_secure_connection(url_scheme, url_host_is_loopback_or_localhost)
    })
}

/// Returns whether the cookie in `input` matches the URL. Calls `input.is_public_suffix` only when the cookie is not
/// host-only and its domain matches the retrieval host.
#[unsafe(no_mangle)]
pub extern "C" fn http_cookie_matches_url(input: FfiCookieMatchInput<'_>) -> bool {
    abort_on_panic(|| {
        let (Ok(cookie_domain), Ok(cookie_path), Ok(url_scheme), Ok(url_path), Ok(retrieval_host_canonical)) = (
            core::str::from_utf8(input.cookie_domain.as_slice()),
            core::str::from_utf8(input.cookie_path.as_slice()),
            core::str::from_utf8(input.url_scheme.as_slice()),
            core::str::from_utf8(input.url_path.as_slice()),
            core::str::from_utf8(input.retrieval_host_canonical.as_slice()),
        ) else {
            return false;
        };
        let match_input = cookie::CookieMatchInput {
            cookie_domain,
            cookie_path,
            cookie_same_site: input.cookie_same_site,
            cookie_host_only: input.cookie_host_only,
            cookie_secure: input.cookie_secure,
            cookie_http_only: input.cookie_http_only,
            url_scheme,
            url_path,
            url_host_is_loopback_or_localhost: input.url_host_is_loopback_or_localhost,
            retrieval_host_canonical,
            is_http_source: input.is_http_source,
            is_cross_site: input.is_cross_site,
            is_top_level_navigation: input.is_top_level_navigation,
            is_safe_method: input.is_safe_method,
        };
        cookie::cookie_matches_url(&match_input, |domain| {
            // SAFETY: The caller passes a callback that is safe to call with `ctx`.
            unsafe { (input.is_public_suffix)(input.ctx, Span::new(domain.as_bytes())) }
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn http_cookie_non_http_same_site_context(has_cross_site_ancestor: bool) -> FfiSameSiteContext {
    abort_on_panic(|| {
        let context = cookie::non_http_same_site_context(has_cross_site_ancestor);
        FfiSameSiteContext {
            is_cross_site: context.is_cross_site,
            is_top_level_navigation: context.is_top_level_navigation,
            is_safe_method: context.is_safe_method,
        }
    })
}
