/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! MemoryInfo, the Chrome extension to Performance that reports JavaScript heap statistics.

use libjs_rust::api::{Trace, Vm};

use crate::bindings::WebIdlResult;
use crate::bindings::interface::{Ref, Wrappable, allocate};
use crate::bindings::world::BrandedCallContext;

// https://source.chromium.org/chromium/chromium/src/+/main:third_party/blink/renderer/core/timing/memory_info.idl
#[derive(Trace)]
pub(crate) struct MemoryInfo;

impl Wrappable for MemoryInfo {}

impl MemoryInfo {
    pub(crate) fn create(vm: &Vm) -> Ref<MemoryInfo> {
        allocate(vm, |_| MemoryInfo)
    }

    pub(crate) fn total_js_heap_size(&self, _: &BrandedCallContext<'_>) -> WebIdlResult<u64> {
        Ok(25_165_824)
    }

    pub(crate) fn used_js_heap_size(&self, _: &BrandedCallContext<'_>) -> WebIdlResult<u64> {
        Ok(20_971_520)
    }

    pub(crate) fn js_heap_size_limit(&self, _: &BrandedCallContext<'_>) -> WebIdlResult<u64> {
        Ok(4_294_705_152)
    }
}
