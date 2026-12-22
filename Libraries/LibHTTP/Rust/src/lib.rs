/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[cfg(feature = "cpp")]
#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[cfg(feature = "cpp")]
#[path = "../../../RustPanic.rs"]
mod rust_panic;

pub mod authentication;
pub mod cache;
pub mod content_disposition;
pub mod cookie;
pub mod disk_cache_settings;
#[cfg(feature = "disk-cache")]
pub mod disk_cache;
#[cfg(feature = "cpp")]
pub mod ffi;
#[cfg(feature = "cpp")]
pub mod ffi_cache;
#[cfg(feature = "cpp")]
pub mod ffi_content_disposition;
#[cfg(feature = "cpp")]
pub mod ffi_cookie;
#[cfg(feature = "cpp")]
pub mod ffi_headers;
#[cfg(feature = "cpp")]
pub mod ffi_hsts;
#[cfg(feature = "cpp")]
pub mod ffi_hsts_preload;
#[cfg(feature = "cpp")]
pub mod ffi_http_request;
#[cfg(feature = "cpp")]
pub mod ffi_metadata;
#[cfg(feature = "cpp")]
pub mod ffi_proxy;
#[cfg(feature = "cpp")]
pub mod ffi_structured_fields;
pub mod header;
pub mod header_list;
pub mod hsts;
pub mod hsts_preload;
pub mod http;
pub mod http_request;
pub mod network_isolation_key;
#[cfg(feature = "link-header")]
pub mod link_header;
pub mod port;
pub mod proxy;
pub mod status;
pub mod structured_fields;
