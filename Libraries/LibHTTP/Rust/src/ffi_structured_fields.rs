/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! C ABI functions for Structured Field Values parsing.

use core::ffi::c_void;

use ak::Span;

use crate::rust_panic::abort_on_panic;
use crate::structured_fields::{self, BareItem, InnerList, Item, ItemOrInnerList, Parameters};

/// Which kind of structured field a byte string holds.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FfiStructuredFieldType {
    List = 0,
    Dictionary = 1,
    Item = 2,
}

/// The alternative of a bare item that its value holds.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FfiStructuredFieldBareItemKind {
    Integer = 0,
    Decimal = 1,
    String = 2,
    Token = 3,
    ByteSequence = 4,
    Boolean = 5,
    Date = 6,
    DisplayString = 7,
}

/// A bare item. Its bytes, which are ASCII but for a display string, are UTF-8. A boolean holds 1 for true and 0
/// for false in `integer`; a date holds its seconds in `integer`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiStructuredFieldBareItem<'a> {
    pub kind: FfiStructuredFieldBareItemKind,
    pub integer: i64,
    pub decimal: f64,
    pub bytes: Span<'a, u8>,
}

/// A parameter of an item or inner list.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiStructuredFieldParameter<'a> {
    pub key: Span<'a, u8>,
    pub value: FfiStructuredFieldBareItem<'a>,
}

/// An item whose parameters are a range of the parsed field's parameters.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiStructuredFieldItem<'a> {
    pub bare_item: FfiStructuredFieldBareItem<'a>,
    pub parameters_start: usize,
    pub parameters_length: usize,
}

/// An inner list whose items and parameters are ranges of the parsed field's items and parameters.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiStructuredFieldInnerList {
    pub items_start: usize,
    pub items_length: usize,
    pub parameters_start: usize,
    pub parameters_length: usize,
}

/// An item or inner list, which is the item or inner list at `index` of the parsed field's items or inner lists.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiStructuredFieldMember {
    pub is_inner_list: bool,
    pub index: usize,
}

/// A dictionary member with its key.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiStructuredFieldDictionaryEntry<'a> {
    pub key: Span<'a, u8>,
    pub member: FfiStructuredFieldMember,
}

/// A parsed structured field. A list holds its members in `members`, a dictionary holds its members in
/// `dictionary_entries`, and an item holds itself in `item`. All of it is borrowed for the call that gives it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FfiStructuredField<'a> {
    pub item: FfiStructuredFieldItem<'a>,
    pub members: Span<'a, FfiStructuredFieldMember>,
    pub dictionary_entries: Span<'a, FfiStructuredFieldDictionaryEntry<'a>>,
    pub items: Span<'a, FfiStructuredFieldItem<'a>>,
    pub inner_lists: Span<'a, FfiStructuredFieldInnerList>,
    pub parameters: Span<'a, FfiStructuredFieldParameter<'a>>,
}

type OnStructuredField = unsafe extern "C" fn(ctx: *mut c_void, field: *const FfiStructuredField<'_>);

#[derive(Default)]
struct FfiStructuredFieldPools<'a> {
    parameters: Vec<FfiStructuredFieldParameter<'a>>,
    items: Vec<FfiStructuredFieldItem<'a>>,
    inner_lists: Vec<FfiStructuredFieldInnerList>,
    members: Vec<FfiStructuredFieldMember>,
    dictionary_entries: Vec<FfiStructuredFieldDictionaryEntry<'a>>,
}

fn ffi_bare_item(bare_item: &BareItem) -> FfiStructuredFieldBareItem<'_> {
    let (kind, integer, decimal, bytes): (_, i64, f64, &[u8]) = match bare_item {
        BareItem::Integer(value) => (FfiStructuredFieldBareItemKind::Integer, *value, 0.0, &[]),
        BareItem::Decimal(value) => (FfiStructuredFieldBareItemKind::Decimal, 0, *value, &[]),
        BareItem::String(bytes) => (FfiStructuredFieldBareItemKind::String, 0, 0.0, bytes.as_slice()),
        BareItem::Token(bytes) => (FfiStructuredFieldBareItemKind::Token, 0, 0.0, bytes.as_slice()),
        BareItem::ByteSequence(bytes) => (FfiStructuredFieldBareItemKind::ByteSequence, 0, 0.0, bytes.as_slice()),
        BareItem::Boolean(value) => (FfiStructuredFieldBareItemKind::Boolean, i64::from(*value), 0.0, &[]),
        BareItem::Date(value) => (FfiStructuredFieldBareItemKind::Date, *value, 0.0, &[]),
        BareItem::DisplayString(string) => (FfiStructuredFieldBareItemKind::DisplayString, 0, 0.0, string.as_bytes()),
    };
    FfiStructuredFieldBareItem {
        kind,
        integer,
        decimal,
        bytes: Span::new(bytes),
    }
}

impl<'a> FfiStructuredFieldPools<'a> {
    fn add_parameters(&mut self, parameters: &'a Parameters) -> (usize, usize) {
        let start = self.parameters.len();
        for (key, value) in &parameters.0 {
            self.parameters.push(FfiStructuredFieldParameter {
                key: Span::new(key.as_slice()),
                value: ffi_bare_item(value),
            });
        }
        (start, self.parameters.len() - start)
    }

    fn add_item(&mut self, item: &'a Item) -> usize {
        let bare_item = ffi_bare_item(&item.bare_item);
        let (parameters_start, parameters_length) = self.add_parameters(&item.parameters);
        let index = self.items.len();
        self.items.push(FfiStructuredFieldItem {
            bare_item,
            parameters_start,
            parameters_length,
        });
        index
    }

    fn add_inner_list(&mut self, inner_list: &'a InnerList) -> usize {
        let items_start = self.items.len();
        for item in &inner_list.items {
            self.add_item(item);
        }
        let items_length = self.items.len() - items_start;
        let (parameters_start, parameters_length) = self.add_parameters(&inner_list.parameters);
        let index = self.inner_lists.len();
        self.inner_lists.push(FfiStructuredFieldInnerList {
            items_start,
            items_length,
            parameters_start,
            parameters_length,
        });
        index
    }

    fn add_member(&mut self, member: &'a ItemOrInnerList) -> FfiStructuredFieldMember {
        match member {
            ItemOrInnerList::Item(item) => FfiStructuredFieldMember {
                is_inner_list: false,
                index: self.add_item(item),
            },
            ItemOrInnerList::InnerList(inner_list) => FfiStructuredFieldMember {
                is_inner_list: true,
                index: self.add_inner_list(inner_list),
            },
        }
    }

    fn with_ffi<R>(&self, root_item: Option<usize>, f: impl FnOnce(&FfiStructuredField<'_>) -> R) -> R {
        let item = match root_item.and_then(|index| self.items.get(index)) {
            Some(item) => *item,
            None => FfiStructuredFieldItem {
                bare_item: FfiStructuredFieldBareItem {
                    kind: FfiStructuredFieldBareItemKind::Integer,
                    integer: 0,
                    decimal: 0.0,
                    bytes: Span::new(b""),
                },
                parameters_start: 0,
                parameters_length: 0,
            },
        };
        let field = FfiStructuredField {
            item,
            members: Span::new(&self.members),
            dictionary_entries: Span::new(&self.dictionary_entries),
            items: Span::new(&self.items),
            inner_lists: Span::new(&self.inner_lists),
            parameters: Span::new(&self.parameters),
        };
        f(&field)
    }
}

/// # Safety
///
/// `on_parsed` must be safe to call with `ctx`.
unsafe fn call_on_parsed(ctx: *mut c_void, on_parsed: OnStructuredField, field: &FfiStructuredField<'_>) {
    // SAFETY: The caller of `http_parse_structured_field` passes a callback for `ctx`.
    unsafe { on_parsed(ctx, field) };
}

/// Parses `input` as a structured field of `field_type` and calls `on_parsed` with it if parsing succeeds. Returns
/// whether parsing succeeded.
///
/// # Safety
///
/// `on_parsed` must be safe to call with `ctx`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn http_parse_structured_field(
    input: Span<'_, u8>,
    field_type: FfiStructuredFieldType,
    ctx: *mut c_void,
    on_parsed: OnStructuredField,
) -> bool {
    abort_on_panic(|| {
        let input = input.as_slice();
        match field_type {
            FfiStructuredFieldType::List => {
                let Some(list) = structured_fields::parse_list(input) else {
                    return false;
                };
                let mut pools = FfiStructuredFieldPools::default();
                for member in &list {
                    let member = pools.add_member(member);
                    pools.members.push(member);
                }
                pools.with_ffi(None, |field| {
                    // SAFETY: `on_parsed` is safe to call with `ctx`, and the field outlives the call.
                    unsafe { call_on_parsed(ctx, on_parsed, field) };
                });
            }
            FfiStructuredFieldType::Dictionary => {
                let Some(dictionary) = structured_fields::parse_dictionary(input) else {
                    return false;
                };
                let mut pools = FfiStructuredFieldPools::default();
                for (key, member) in &dictionary.0 {
                    let member = pools.add_member(member);
                    pools.dictionary_entries.push(FfiStructuredFieldDictionaryEntry {
                        key: Span::new(key.as_slice()),
                        member,
                    });
                }
                pools.with_ffi(None, |field| {
                    // SAFETY: `on_parsed` is safe to call with `ctx`, and the field outlives the call.
                    unsafe { call_on_parsed(ctx, on_parsed, field) };
                });
            }
            FfiStructuredFieldType::Item => {
                let Some(item) = structured_fields::parse_item(input) else {
                    return false;
                };
                let mut pools = FfiStructuredFieldPools::default();
                let root_item = pools.add_item(&item);
                pools.with_ffi(Some(root_item), |field| {
                    // SAFETY: `on_parsed` is safe to call with `ctx`, and the field outlives the call.
                    unsafe { call_on_parsed(ctx, on_parsed, field) };
                });
            }
        }
        true
    })
}
