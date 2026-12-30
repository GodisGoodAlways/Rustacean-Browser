/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The state of a Page that outlives a call and is made by the Rust bindings.

use core::ffi::c_void;
use core::ptr::NonNull;

use libjs_rust::api::{EmbedderClass, EmbedderValue, Trace};

use super::page_client::CppPageClient;
use crate::bindings::cpp_cell::{CppCell, LentCppCell, cpp_class};

#[derive(Trace)]
pub(crate) struct PageState {
    page: CppCell,
    client: CppPageClient,
}

static PAGE_STATE_CLASS: EmbedderClass<PageState> = EmbedderClass::new("PageState");

impl EmbedderValue for PageState {
    const CLASS: &'static EmbedderClass<Self> = &PAGE_STATE_CLASS;
}

impl PageState {
    #[expect(dead_code, reason = "The page services use it when they move to Rust.")]
    pub(crate) fn page(&self) -> *mut c_void {
        self.page.as_ptr()
    }

    #[expect(dead_code, reason = "The page services use it when they move to Rust.")]
    pub(crate) fn client(&self) -> &CppPageClient {
        &self.client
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
        })
        .as_non_null()
        .cast()
}
