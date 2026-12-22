/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Keyboard, https://w3c.github.io/keyboard-map/#keyboard-interface
//!
//! The layout map describes a standard US keyboard layout, as Chrome reports on Windows machines with that layout.

use ak::Utf16String;
use libjs_rust::api::{Trace, Vm};

use crate::bindings::WebIdlResult;
use crate::bindings::interface::{Ref, Wrappable, allocate};
use crate::bindings::world::{BrandedCallContext, StoredPromise};
use crate::keyboard::keyboard_layout_map::KeyboardLayoutMap;

// https://w3c.github.io/keyboard-map/#keyboard-interface
#[derive(Trace)]
pub(crate) struct Keyboard;

impl Wrappable for Keyboard {}

impl Keyboard {
    pub(crate) fn create(vm: &Vm) -> Ref<Keyboard> {
        allocate(vm, |_| Keyboard)
    }

    // https://w3c.github.io/keyboard-map/#dom-keyboard-getlayoutmap
    pub(crate) fn get_layout_map(&self, cx: &BrandedCallContext<'_>, promise: StoredPromise) -> WebIdlResult<()> {
        let map = KeyboardLayoutMap::create(cx.vm());
        promise.resolve(cx.vm(), map);
        Ok(())
    }

    // https://w3c.github.io/keyboard-lock/#dom-keyboard-lock
    pub(crate) fn lock(
        &self,
        cx: &BrandedCallContext<'_>,
        promise: StoredPromise,
        key_codes: Vec<Utf16String>,
    ) -> WebIdlResult<()> {
        let _ = key_codes;
        promise.resolve(cx.vm(), ());
        Ok(())
    }

    // https://w3c.github.io/keyboard-lock/#dom-keyboard-unlock
    pub(crate) fn unlock(&self, cx: &BrandedCallContext<'_>, promise: StoredPromise) -> WebIdlResult<()> {
        promise.resolve(cx.vm(), ());
        Ok(())
    }
}
