/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The state of a Page that outlives a call and is made by the Rust bindings.

use core::ffi::c_void;
use core::ptr::NonNull;

use libjs_rust::api::{EmbedderCell, EmbedderClass, EmbedderValue, Gc, MarkedVec, Trace, Vm};
use libweb_rust::dom::bindings as dom_bindings;
use libweb_rust::dom::node::NodeCell;

use super::page_client::CppPageClient;
use crate::bindings::cpp_cell::{CppCell, LentCppCell, cpp_class};
use crate::bindings::world::on_main_thread;
use crate::dom::document::CppDocument;
use crate::webdriver::input_commands::WebDriverInput;

unsafe extern "C" {
    fn web_page_state_of_document(document: *mut c_void) -> NonNull<c_void>;
    /// Calls back with the active document of each navigable of the page that this process hosts.
    fn web_page_for_each_hosted_document(
        page: *mut c_void,
        context: *mut c_void,
        append: unsafe extern "C" fn(*mut c_void, NonNull<c_void>),
    );
}

#[derive(Trace)]
pub(crate) struct PageState {
    page: CppCell,
    client: CppPageClient,
    pub(crate) webdriver_input: WebDriverInput,
}

pub(crate) type PageStateRef = Gc<EmbedderCell<PageState>>;

static PAGE_STATE_CLASS: EmbedderClass<PageState> = EmbedderClass::new("PageState");

impl EmbedderValue for PageState {
    const CLASS: &'static EmbedderClass<Self> = &PAGE_STATE_CLASS;
}

/// The node document of the node.
pub(crate) fn document_of(vm: &Vm, node: &NodeCell) -> CppDocument {
    // SAFETY: The node is live.
    let document = unsafe { dom_bindings::node_document(on_main_thread(vm), node) };
    document_from(document)
}

/// The document, a node that is one.
pub(super) fn document_from(document: &NodeCell) -> CppDocument {
    // SAFETY: The node is live, and the handle keeps the document alive.
    unsafe { CppDocument::from_raw(core::ptr::from_ref(document).cast_mut().cast()) }
}

impl PageState {
    pub(crate) fn of_document(document: &CppDocument) -> PageStateRef {
        // SAFETY: The document is live, and its page has its state for as long as it lives.
        unsafe { Gc::from_non_null(web_page_state_of_document(document.as_ptr()).cast()) }
    }

    #[expect(dead_code, reason = "The page services use it when they move to Rust.")]
    pub(crate) fn page(&self) -> *mut c_void {
        self.page.as_ptr()
    }

    #[expect(dead_code, reason = "The page services use it when they move to Rust.")]
    pub(crate) fn client(&self) -> &CppPageClient {
        &self.client
    }

    pub(crate) fn hosted_documents<'vm>(&self, vm: &'vm Vm) -> MarkedVec<'vm, CppDocument> {
        unsafe extern "C" fn append(documents: *mut c_void, document: NonNull<c_void>) {
            // SAFETY: LibWeb passes the list below on, along with a live document.
            unsafe {
                (*documents.cast::<MarkedVec<'_, CppDocument>>()).push(CppDocument::from_raw(document.as_ptr()));
            }
        }
        let mut documents = MarkedVec::new(vm);
        // SAFETY: The page is live, and the list outlives the call.
        unsafe { web_page_for_each_hosted_document(self.page.as_ptr(), (&raw mut documents).cast(), append) };
        documents
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn web_page_state_create(
    page: &LentCppCell<cpp_class::Cell>,
    client: &LentCppCell<cpp_class::PageClient>,
) -> NonNull<c_void> {
    PAGE_STATE_CLASS
        .allocate(page.vm(), |_| PageState {
            page: CppCell::from_lent(page),
            client: CppPageClient::from_lent(client),
            webdriver_input: WebDriverInput::default(),
        })
        .as_non_null()
        .cast()
}
