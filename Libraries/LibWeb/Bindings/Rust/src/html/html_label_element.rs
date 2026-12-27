/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The members of HTMLLabelElement that are implemented in Rust,
//! https://html.spec.whatwg.org/multipage/forms.html#htmllabelelement

use core::ffi::c_void;

use libweb_rust::dom::bindings as dom_bindings;
use libweb_rust::dom::bindings::OnMainThreadByContract;
use libweb_rust::dom::node::NodeCell;

use crate::bindings::WebIdlResult;
use crate::bindings::dom_node::DomNode;
use crate::bindings::interface::{Ref, cell_from_abi};
use crate::bindings::world::BrandedCallContext;
use crate::dom::collection::new_collection;
use crate::dom::node::node_of;
use crate::dom::node_list::NodeList;

/// https://html.spec.whatwg.org/multipage/forms.html#dom-label-control
pub(crate) fn control(this: &DomNode, cx: &BrandedCallContext<'_>) -> WebIdlResult<Option<DomNode>> {
    // SAFETY: The node is wrapped before anything calls into C++.
    Ok(unsafe { dom_bindings::label_element_control(cx, this.cell()) }.map(node_of))
}

/// https://html.spec.whatwg.org/multipage/forms.html#dom-label-form
pub(crate) fn form(this: &DomNode, cx: &BrandedCallContext<'_>) -> WebIdlResult<Option<DomNode>> {
    // SAFETY: The node is wrapped before anything calls into C++.
    Ok(unsafe { dom_bindings::label_element_form(cx, this.cell()) }.map(node_of))
}

pub(crate) fn labels_of(this: &DomNode, cx: &BrandedCallContext<'_>) -> Option<Ref<NodeList>> {
    // SAFETY: The element is live, and this runs on the main thread.
    let labels = dom_bindings::labels(cx, this.cell(), |recipe| unsafe { new_collection(this.cell(), recipe) })?;
    // SAFETY: The element keeps the cell of the list alive.
    Some(unsafe { cell_from_abi(labels.as_ptr()) })
}

/// The cached NodeList of labels of `element`, for C++ HTMLElement::labels().
///
/// # Safety
///
/// The element must be live, and the call must be made on the main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_html_element_labels(element: &NodeCell) -> *mut c_void {
    // SAFETY: The caller guarantees that this runs on the main thread.
    let cx = unsafe { OnMainThreadByContract::new() };
    // SAFETY: Similarly, the element is live and the closure makes a collection for it.
    unsafe { dom_bindings::labels(cx, element, |recipe| new_collection(element, recipe)) }
        .map_or(core::ptr::null_mut(), |labels| labels.as_ptr())
}
