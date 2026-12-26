/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Marking the layout and the painting of nodes as out of date, see DOM/Node.cpp.

use crate::dom::node_ref::NodeRef;
use crate::dom::node_ref::RawNodeRef;
use crate::stage::MainThread;

/// The reasons of C++'s SetNeedsLayoutReason that Rust uses.
#[repr(u8)]
#[derive(Clone, Copy)]
#[expect(clippy::enum_variant_names, reason = "the names follow those in C++")]
pub enum LayoutUpdateReason {
    CanvasWidthOrHeightChange,
    DefaultPreferredSizeAttributeChange,
    MathMLAttributeChange,
}

/// The reasons of C++'s SetNeedsLayoutTreeUpdateReason that Rust uses.
#[repr(u8)]
#[derive(Clone, Copy)]
#[allow(
    dead_code,
    reason = "C++ maps every reason, and the ports that use some of them come with later changes"
)]
pub enum LayoutTreeUpdateReason {
    CharacterDataReplaceData,
    NodeInsertBefore,
    NodeInsertBeforeWithDisplayContents,
    NodeRemove,
    StyleChange,
    TableCellSpanAttribute,
    WhitespaceTextBoxChange,
}

unsafe extern "C" {
    fn web_dom_set_needs_layout_update(node: RawNodeRef, reason: LayoutUpdateReason);
    fn web_dom_set_needs_layout_tree_update(node: RawNodeRef, reason: LayoutTreeUpdateReason);
    fn web_dom_set_needs_repaint(node: RawNodeRef);
    fn web_dom_document_set_needs_to_record_display_list_and_hit_test(document: RawNodeRef);
}

pub(crate) fn set_needs_layout_update(_: &mut MainThread<'_>, node: NodeRef, reason: LayoutUpdateReason) {
    // SAFETY: The node is live.
    unsafe { web_dom_set_needs_layout_update(node, reason) };
}

pub(crate) fn set_needs_layout_tree_update(_: &mut MainThread<'_>, node: NodeRef, reason: LayoutTreeUpdateReason) {
    // SAFETY: The node is live.
    unsafe { web_dom_set_needs_layout_tree_update(node, reason) };
}

pub(crate) fn set_needs_repaint(_: &mut MainThread<'_>, node: NodeRef) {
    // SAFETY: The node is live.
    unsafe { web_dom_set_needs_repaint(node) };
}

pub(super) fn set_needs_to_record_display_list_and_hit_test(_: &mut MainThread<'_>, document: NodeRef) {
    // SAFETY: The document is live.
    unsafe { web_dom_document_set_needs_to_record_display_list_and_hit_test(document) };
}
