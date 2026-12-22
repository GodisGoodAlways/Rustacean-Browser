/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The C ABI through which LibWebCommon's PermissionsPolicy reaches the crate. C++ lends the serialized policy as
//! bytes, and the crate gives back each directive with ranges of those bytes for the URL parser.

use core::ffi::c_void;

use ak::Span;

use super::{PolicyControlledFeature, parse_policy_directive};
use crate::rust_panic::abort_on_panic;

/// A range of the bytes that C++ lent.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiPolicyExpressionSpan {
    pub offset: usize,
    pub length: usize,
}

/// One parsed directive whose expressions are ranges of the bytes that C++ lent.
#[repr(C)]
pub struct FfiPolicyDirectiveEntry<'a> {
    pub feature: u8,
    pub is_the_special_value_star: bool,
    pub self_origin: bool,
    pub src_origin: bool,
    pub expressions: Span<'a, FfiPolicyExpressionSpan>,
}

type OnPolicyDirectiveEntry = unsafe extern "C" fn(ctx: *mut c_void, entry: *const FfiPolicyDirectiveEntry<'_>);

/// The bytes of the token of a supported feature, of `length` bytes, and stores its length in `out_length`.
///
/// # Safety
///
/// `out_length` must be a valid pointer for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_common_policy_controlled_feature_token(feature: u8, out_length: *mut usize) -> *const u8 {
    abort_on_panic(|| {
        let feature = PolicyControlledFeature::from_u8(feature).expect("C++ passes a supported feature");
        let token = feature.token().as_bytes();
        // SAFETY: The caller lends a valid pointer for the call.
        unsafe { *out_length = token.len() };
        token.as_ptr()
    })
}

/// The feature that the token names, or -1 if no feature has that token.
#[unsafe(no_mangle)]
pub extern "C" fn web_common_policy_controlled_feature_from_token(token: Span<'_, u8>) -> i8 {
    abort_on_panic(|| match PolicyControlledFeature::from_token(token.as_slice()) {
        Some(feature) => feature as i8,
        None => -1,
    })
}

/// The default allowlist of a supported feature.
#[unsafe(no_mangle)]
pub extern "C" fn web_common_default_allowlist(feature: u8) -> u8 {
    abort_on_panic(|| {
        let feature = PolicyControlledFeature::from_u8(feature).expect("C++ passes a supported feature");
        feature.default_allowlist() as u8
    })
}

/// Parses a serialized Permissions Policy directive, and calls `on_entry` with each directive that it makes.
/// `has_target_origin` tells whether a target origin was given.
///
/// # Safety
///
/// `value` must lend its bytes for the call, and `on_entry` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_common_parse_policy_directive(
    value: Span<'_, u8>,
    has_target_origin: bool,
    ctx: *mut c_void,
    on_entry: OnPolicyDirectiveEntry,
) {
    abort_on_panic(|| {
        let entries = parse_policy_directive(value.as_slice(), has_target_origin);
        let mut expressions = Vec::new();
        let mut expression_ranges = Vec::with_capacity(entries.len());
        for entry in &entries {
            let start = expressions.len();
            expressions.extend(entry.expressions.iter().map(|range| FfiPolicyExpressionSpan {
                offset: range.start,
                length: range.end - range.start,
            }));
            expression_ranges.push((start, expressions.len() - start));
        }
        for (entry, (start, length)) in entries.iter().zip(expression_ranges) {
            let ffi_entry = FfiPolicyDirectiveEntry {
                feature: entry.feature as u8,
                is_the_special_value_star: entry.is_the_special_value_star,
                self_origin: entry.self_origin,
                src_origin: entry.src_origin,
                expressions: Span::new(&expressions[start..start + length]),
            };
            // SAFETY: The callback is safe to call with `ctx`, and the entry outlives the call.
            unsafe { on_entry(ctx, &raw const ffi_entry) };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permissions_policy::DefaultAllowlist;

    fn parse(value: &str, has_target_origin: bool) -> Vec<(u8, bool, bool, bool, Vec<String>)> {
        struct Context<'a> {
            value: &'a str,
            entries: Vec<(u8, bool, bool, bool, Vec<String>)>,
        }

        unsafe extern "C" fn on_entry(ctx: *mut c_void, entry: *const FfiPolicyDirectiveEntry<'_>) {
            // SAFETY: The caller passes a context for the callback, and lends the entry for the call.
            let ctx = unsafe { &mut *ctx.cast::<Context<'_>>() };
            // SAFETY: The entry is valid for the call.
            let entry = unsafe { &*entry };
            let expressions = entry
                .expressions
                .as_slice()
                .iter()
                .map(|span| ctx.value[span.offset..span.offset + span.length].to_owned())
                .collect();
            ctx.entries.push((
                entry.feature,
                entry.is_the_special_value_star,
                entry.self_origin,
                entry.src_origin,
                expressions,
            ));
        }

        let mut ctx = Context {
            value,
            entries: Vec::new(),
        };
        // SAFETY: The value and context outlive the call, and the callback is safe for the context.
        unsafe {
            web_common_parse_policy_directive(
                Span::new(value.as_bytes()),
                has_target_origin,
                (&raw mut ctx).cast(),
                on_entry,
            );
        }
        ctx.entries
    }

    #[test]
    fn feature_tables_reach_c_plus_plus() {
        let mut length = 0;
        // SAFETY: The pointer to the length is valid for the call.
        let token = unsafe {
            web_common_policy_controlled_feature_token(PolicyControlledFeature::Microphone as u8, &raw mut length)
        };
        // SAFETY: The token is static and has `length` bytes.
        let token = unsafe { core::slice::from_raw_parts(token, length) };
        assert_eq!(token, b"microphone");
        assert_eq!(
            web_common_policy_controlled_feature_from_token(Span::new(b"microphone")),
            PolicyControlledFeature::Microphone as i8
        );
        assert_eq!(web_common_policy_controlled_feature_from_token(Span::new(b"nope")), -1);
        assert_eq!(
            web_common_default_allowlist(PolicyControlledFeature::Camera as u8),
            DefaultAllowlist::Self_ as u8
        );
        assert_eq!(
            web_common_default_allowlist(PolicyControlledFeature::Gamepad as u8),
            DefaultAllowlist::Star as u8
        );
    }

    #[test]
    fn parsed_directives_reach_c_plus_plus() {
        let entries = parse("microphone https://child.example; camera 'self'", true);
        assert_eq!(
            entries,
            vec![
                (
                    PolicyControlledFeature::Microphone as u8,
                    false,
                    false,
                    false,
                    vec!["https://child.example".to_owned()]
                ),
                (PolicyControlledFeature::Camera as u8, false, true, false, vec![],),
            ]
        );
        assert_eq!(
            parse("fullscreen *", false),
            vec![(PolicyControlledFeature::Fullscreen as u8, true, false, false, vec![])]
        );
    }
}
