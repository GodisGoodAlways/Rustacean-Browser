/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The C ABI through which LibWebCommon's site-compatibility rules reach the crate.

use core::ffi::c_void;

use ak::Span;

use super::{ParsedRule, apply_user_agent_transformations, parse_data_json, parse_rule_json, parse_site};
use crate::rust_panic::abort_on_panic;

type OnBytes = unsafe extern "C" fn(ctx: *mut c_void, bytes: Span<'_, u8>);

/// One parsed site-compatibility rule. Its strings are UTF-8 and borrowed for the callback.
#[repr(C)]
pub struct FfiSiteCompatibilityRule<'a> {
    pub sites: Span<'a, Span<'a, u8>>,
    pub origins: Span<'a, Span<'a, u8>>,
    pub transformations: Span<'a, u8>,
    pub exposed_interfaces: Span<'a, Span<'a, u8>>,
    pub hide_selectors: Span<'a, Span<'a, u8>>,
    pub has_max_chromium_major_version: bool,
    pub max_chromium_major_version: u32,
}

type OnRule = unsafe extern "C" fn(ctx: *mut c_void, rule: *const FfiSiteCompatibilityRule<'_>);

fn spans_of_strings(values: &[String]) -> Vec<Span<'_, u8>> {
    values.iter().map(|value| Span::new(value.as_bytes())).collect()
}

fn lend_rule(rule: &ParsedRule, ctx: *mut c_void, on_rule: OnRule) {
    let sites = spans_of_strings(&rule.sites);
    let origins = spans_of_strings(&rule.origins);
    let transformations: Vec<u8> = rule
        .transformations
        .iter()
        .map(|transformation| *transformation as u8)
        .collect();
    let exposed_interfaces = spans_of_strings(&rule.exposed_interfaces);
    let hide_selectors = spans_of_strings(&rule.hide_selectors);
    let ffi_rule = FfiSiteCompatibilityRule {
        sites: Span::new(&sites),
        origins: Span::new(&origins),
        transformations: Span::new(&transformations),
        exposed_interfaces: Span::new(&exposed_interfaces),
        hide_selectors: Span::new(&hide_selectors),
        has_max_chromium_major_version: rule.max_chromium_major_version.is_some(),
        max_chromium_major_version: rule.max_chromium_major_version.unwrap_or(0),
    };
    // SAFETY: The callback is safe to call with `ctx`, and the rule and its strings outlive the call.
    unsafe { on_rule(ctx, &raw const ffi_rule) };
}

/// Whether the bytes are a serialized site, such as "https://example.com".
#[unsafe(no_mangle)]
pub extern "C" fn web_common_validate_site_compatibility_site(serialized_site: Span<'_, u8>) -> bool {
    abort_on_panic(|| core::str::from_utf8(serialized_site.as_slice()).is_ok_and(|site| parse_site(site).is_ok()))
}

/// Parses a site-compatibility rule from JSON, and calls `on_rule` with it when it is valid. Returns whether it is
/// valid.
///
/// # Safety
///
/// `on_rule` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_common_site_compatibility_rule_from_json(
    json: Span<'_, u8>,
    ctx: *mut c_void,
    on_rule: OnRule,
) -> bool {
    abort_on_panic(|| {
        let Ok(rule) = parse_rule_json(json.as_slice()) else {
            return false;
        };
        lend_rule(&rule, ctx, on_rule);
        true
    })
}

/// Parses the JSON array of site-compatibility rules, and calls `on_rule` with each rule when all are valid. Returns
/// whether the data is valid.
///
/// # Safety
///
/// `on_rule` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_common_site_compatibility_data_from_json(
    json: Span<'_, u8>,
    ctx: *mut c_void,
    on_rule: OnRule,
) -> bool {
    abort_on_panic(|| {
        let Ok(rules) = parse_data_json(json.as_slice()) else {
            return false;
        };
        for rule in &rules {
            lend_rule(rule, ctx, on_rule);
        }
        true
    })
}

/// Calls `on_result` with the user agent after the transformations whose flag bits are set, and after capping the
/// Chromium major version when one is given.
///
/// # Safety
///
/// `user_agent` must be UTF-8, and `on_result` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_common_apply_user_agent_transformations(
    user_agent: Span<'_, u8>,
    flags: u8,
    has_max_chromium_major_version: bool,
    max_chromium_major_version: u32,
    ctx: *mut c_void,
    on_result: OnBytes,
) {
    abort_on_panic(|| {
        let user_agent = core::str::from_utf8(user_agent.as_slice()).expect("C++ lends UTF-8 user agent");
        let max_chromium_major_version = has_max_chromium_major_version.then_some(max_chromium_major_version);
        let result = apply_user_agent_transformations(user_agent, flags, max_chromium_major_version);
        // SAFETY: The callback is safe to call with `ctx`, and the result outlives the call.
        unsafe { on_result(ctx, Span::new(result.as_bytes())) };
    });
}
