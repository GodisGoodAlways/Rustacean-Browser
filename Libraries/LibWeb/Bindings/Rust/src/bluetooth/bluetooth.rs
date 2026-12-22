/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Bluetooth, https://webbluetoothcg.github.io/web-bluetooth/#bluetooth
//!
//! Web Bluetooth is not implemented yet. getAvailability() resolves with false, as Chrome does when no Bluetooth
//! adapter is available.

use core::ffi::c_void;
use core::ptr::NonNull;

use libjs_rust::api::{Gc, Realm, Trace, Vm};

use crate::bindings::WebIdlResult;
use crate::bindings::event_target::{CppEventTarget, GetTheParent};
use crate::bindings::interface::{Ref, Wrappable, allocate};
use crate::bindings::world::{BrandedCallContext, StoredPromise};

// https://webbluetoothcg.github.io/web-bluetooth/#bluetooth
#[derive(Trace)]
pub(crate) struct Bluetooth {
    event_target: CppEventTarget,
    realm: Gc<Realm>,
}

impl Wrappable for Bluetooth {
    fn relevant_realm(&self) -> Option<Gc<Realm>> {
        Some(self.realm)
    }

    fn cpp_parent(&self) -> Option<NonNull<c_void>> {
        self.event_target.as_cpp_parent()
    }
}

impl GetTheParent for Bluetooth {
    fn get_the_parent(&self) -> Option<CppEventTarget> {
        None
    }
}

impl Bluetooth {
    pub(crate) fn create(vm: &Vm, realm: Gc<Realm>) -> Ref<Bluetooth> {
        let bluetooth = allocate(vm, |_| Bluetooth {
            event_target: CppEventTarget::new(),
            realm,
        });
        bluetooth.event_target.set_owner(bluetooth);
        bluetooth
    }

    // https://webbluetoothcg.github.io/web-bluetooth/#dom-bluetooth-getavailability
    pub(crate) fn get_availability(&self, cx: &BrandedCallContext<'_>, promise: StoredPromise) -> WebIdlResult<()> {
        promise.resolve(cx.vm(), false);
        Ok(())
    }
}
