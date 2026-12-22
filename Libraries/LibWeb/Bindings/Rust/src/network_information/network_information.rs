/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! NetworkInformation, https://wicg.github.io/netinfo/#networkinformation-interface
//!
//! LibWeb has no network quality estimates yet, so the values describe a typical desktop connection.

use core::ffi::c_void;
use core::ptr::NonNull;

use libjs_rust::api::{Gc, Realm, Trace, Vm};

use crate::bindings::WebIdlResult;
use crate::bindings::event_target::{CppEventTarget, GetTheParent};
use crate::bindings::interface::{Ref, Wrappable, allocate};
use crate::bindings::world::BrandedCallContext;

// https://wicg.github.io/netinfo/#dom-connectiontype
#[allow(non_camel_case_types, reason = "the IDL values start with a digit")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectionType {
    #[expect(
        dead_code,
        reason = "the bindings convert the value to JS, which never constructs it"
    )]
    Slow2g,
    _2g,
    _3g,
    _4g,
}

// https://wicg.github.io/netinfo/#networkinformation-interface
#[derive(Trace)]
pub(crate) struct NetworkInformation {
    event_target: CppEventTarget,
    realm: Gc<Realm>,
}

impl Wrappable for NetworkInformation {
    fn relevant_realm(&self) -> Option<Gc<Realm>> {
        Some(self.realm)
    }

    fn cpp_parent(&self) -> Option<NonNull<c_void>> {
        self.event_target.as_cpp_parent()
    }
}

impl GetTheParent for NetworkInformation {
    fn get_the_parent(&self) -> Option<CppEventTarget> {
        None
    }
}

impl NetworkInformation {
    pub(crate) fn create(vm: &Vm, realm: Gc<Realm>) -> Ref<NetworkInformation> {
        let network_information = allocate(vm, |_| NetworkInformation {
            event_target: CppEventTarget::new(),
            realm,
        });
        network_information.event_target.set_owner(network_information);
        network_information
    }

    // https://wicg.github.io/netinfo/#dom-networkinformation-effectivetype
    pub(crate) fn effective_type(&self, _: &BrandedCallContext<'_>) -> WebIdlResult<ConnectionType> {
        Ok(ConnectionType::_4g)
    }

    // https://wicg.github.io/netinfo/#dom-networkinformation-rtt
    pub(crate) fn rtt(&self, _: &BrandedCallContext<'_>) -> WebIdlResult<u64> {
        Ok(150)
    }

    // https://wicg.github.io/netinfo/#dom-networkinformation-downlink
    pub(crate) fn downlink(&self, _: &BrandedCallContext<'_>) -> WebIdlResult<f64> {
        Ok(1.75)
    }

    // https://wicg.github.io/netinfo/#dom-networkinformation-savedata
    pub(crate) fn save_data(&self, _: &BrandedCallContext<'_>) -> WebIdlResult<bool> {
        Ok(false)
    }
}
