/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for proxy parsing, configuration, and matching.

use core::ffi::c_void;

use ak::Span;

use crate::proxy::{Proxy, ProxyConfiguration, ProxyType};
use crate::rust_panic::abort_on_panic;

type OnBytes = unsafe extern "C" fn(ctx: *mut c_void, bytes: Span<'_, u8>);
type OnProxy = unsafe extern "C" fn(ctx: *mut c_void, kind: u8, host: Span<'_, u8>, port: u16, userinfo: Span<'_, u8>);
type OnInvalidProxy = unsafe extern "C" fn(ctx: *mut c_void, value: Span<'_, u8>);
type OnNoProxyEntry = unsafe extern "C" fn(ctx: *mut c_void, entry: Span<'_, u8>);

#[repr(C)]
pub struct FfiBorrowedBytes {
    pub data: *const u8,
    pub length: usize,
}

type LookupEnvironment =
    unsafe extern "C" fn(ctx: *mut c_void, name: Span<'_, u8>, out_value: *mut FfiBorrowedBytes) -> bool;

fn proxy_from_parts(has_proxy: bool, kind: u8, host: Span<'_, u8>, port: u16, userinfo: Span<'_, u8>) -> Option<Proxy> {
    if !has_proxy {
        return None;
    }
    Some(Proxy {
        kind: ProxyType::from_code(kind)?,
        host: host.as_slice().to_vec(),
        port,
        userinfo: userinfo.as_slice().to_vec(),
    })
}

fn no_proxy_from_spans(no_proxy: Span<'_, Span<'_, u8>>) -> Vec<Vec<u8>> {
    no_proxy
        .as_slice()
        .iter()
        .map(|entry| entry.as_slice().to_vec())
        .collect()
}

/// Parses a proxy string and calls `on_proxy` with the parsed fields if it is valid.
///
/// # Safety
///
/// `on_proxy` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_parse_proxy(input: Span<'_, u8>, ctx: *mut c_void, on_proxy: OnProxy) -> bool {
    abort_on_panic(|| match Proxy::parse(input.as_slice()) {
        Some(proxy) => {
            // SAFETY: The callback copies the bytes before returning, and the caller passes a callback for `ctx`.
            unsafe {
                on_proxy(
                    ctx,
                    proxy.kind as u8,
                    Span::new(&proxy.host),
                    proxy.port,
                    Span::new(&proxy.userinfo),
                )
            };
            true
        }
        None => false,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn http_proxy_resolves_hostnames(kind: u8) -> bool {
    abort_on_panic(|| {
        let Some(kind) = ProxyType::from_code(kind) else {
            return false;
        };
        Proxy {
            kind,
            host: Vec::new(),
            port: 0,
            userinfo: Vec::new(),
        }
        .resolves_hostnames()
    })
}

/// Calls `on_bytes` with the CURLOPT_PROXY form of the proxy.
///
/// # Safety
///
/// `on_bytes` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_proxy_to_curl_url(
    kind: u8,
    host: Span<'_, u8>,
    port: u16,
    userinfo: Span<'_, u8>,
    ctx: *mut c_void,
    on_bytes: OnBytes,
) -> bool {
    abort_on_panic(|| {
        let Some(kind) = ProxyType::from_code(kind) else {
            return false;
        };
        let proxy = Proxy {
            kind,
            host: host.as_slice().to_vec(),
            port,
            userinfo: userinfo.as_slice().to_vec(),
        };
        let url = proxy.to_curl_url();
        // SAFETY: The caller passes a callback for `ctx`.
        unsafe { on_bytes(ctx, Span::new(&url)) };
        true
    })
}

/// Reads the proxy environment variables through `lookup` and calls the result callbacks.
///
/// # Safety
///
/// `lookup`, `on_invalid_proxy`, `on_http_proxy`, `on_https_proxy`, and `on_no_proxy_entry` must be safe to call with
/// `ctx`. `lookup` must fill `out_value` with bytes that stay valid until it returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_proxy_configuration_from_environment(
    ctx: *mut c_void,
    lookup: LookupEnvironment,
    on_invalid_proxy: OnInvalidProxy,
    on_http_proxy: OnProxy,
    on_https_proxy: OnProxy,
    on_no_proxy_entry: OnNoProxyEntry,
) {
    abort_on_panic(|| {
        let mut lookup_value = |name: &[u8]| -> Option<Vec<u8>> {
            let mut out_value = FfiBorrowedBytes {
                data: core::ptr::null(),
                length: 0,
            };
            // SAFETY: The caller passes a callback for `ctx`, and the name lives for the call.
            let found = unsafe { lookup(ctx, Span::new(name), &mut out_value) };
            if !found || out_value.length == 0 || out_value.data.is_null() {
                return None;
            }
            // SAFETY: The callback promises that `out_value` holds `length` bytes valid until it returns.
            Some(unsafe { core::slice::from_raw_parts(out_value.data, out_value.length) }.to_vec())
        };
        let mut on_invalid = |value: &[u8]| {
            // SAFETY: The caller passes a callback for `ctx`, and the value lives for the call.
            unsafe { on_invalid_proxy(ctx, Span::new(value)) };
        };

        let configuration = ProxyConfiguration::from_environment(&mut lookup_value, &mut on_invalid);
        if let Some(proxy) = &configuration.http_proxy {
            // SAFETY: The caller passes callbacks for `ctx`.
            unsafe {
                on_http_proxy(
                    ctx,
                    proxy.kind as u8,
                    Span::new(&proxy.host),
                    proxy.port,
                    Span::new(&proxy.userinfo),
                )
            };
        }
        if let Some(proxy) = &configuration.https_proxy {
            // SAFETY: The caller passes callbacks for `ctx`.
            unsafe {
                on_https_proxy(
                    ctx,
                    proxy.kind as u8,
                    Span::new(&proxy.host),
                    proxy.port,
                    Span::new(&proxy.userinfo),
                )
            };
        }
        for entry in &configuration.no_proxy {
            // SAFETY: The caller passes a callback for `ctx`.
            unsafe { on_no_proxy_entry(ctx, Span::new(entry)) };
        }
    });
}

/// Returns 0 for no proxy, 1 for the HTTP proxy, or 2 for the HTTPS proxy.
#[allow(clippy::too_many_arguments)]
#[unsafe(no_mangle)]
pub extern "C" fn http_proxy_configuration_proxy_for(
    has_http_proxy: bool,
    http_kind: u8,
    http_host: Span<'_, u8>,
    http_port: u16,
    http_userinfo: Span<'_, u8>,
    has_https_proxy: bool,
    https_kind: u8,
    https_host: Span<'_, u8>,
    https_port: u16,
    https_userinfo: Span<'_, u8>,
    no_proxy: Span<'_, Span<'_, u8>>,
    scheme: Span<'_, u8>,
    has_host: bool,
    host: Span<'_, u8>,
) -> u8 {
    abort_on_panic(|| {
        let configuration = ProxyConfiguration {
            http_proxy: proxy_from_parts(has_http_proxy, http_kind, http_host, http_port, http_userinfo),
            https_proxy: proxy_from_parts(has_https_proxy, https_kind, https_host, https_port, https_userinfo),
            no_proxy: no_proxy_from_spans(no_proxy),
        };
        let (Ok(scheme), host) = (
            core::str::from_utf8(scheme.as_slice()),
            if has_host {
                core::str::from_utf8(host.as_slice()).ok()
            } else {
                None
            },
        ) else {
            return 0;
        };
        if has_host && host.is_none() {
            return 0;
        }
        if configuration.proxy_for(scheme, host).is_none() {
            return 0;
        }
        if matches!(scheme, "http" | "ws") { 1 } else { 2 }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn http_proxy_configuration_is_excluded(no_proxy: Span<'_, Span<'_, u8>>, host: Span<'_, u8>) -> bool {
    abort_on_panic(|| {
        let Ok(host) = core::str::from_utf8(host.as_slice()) else {
            return false;
        };
        ProxyConfiguration {
            http_proxy: None,
            https_proxy: None,
            no_proxy: no_proxy_from_spans(no_proxy),
        }
        .is_excluded(host)
    })
}
