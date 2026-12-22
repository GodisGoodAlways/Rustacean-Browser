/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! GPU, https://gpuweb.github.io/gpuweb/#gpu-interface
//!
//! WebGPU is not implemented yet. requestAdapter() resolves with null, as Chrome does when no GPU adapter is
//! available.

use libjs_rust::api::{Trace, Value, Vm};

use crate::bindings::WebIdlResult;
use crate::bindings::interface::{Ref, Wrappable, allocate};
use crate::bindings::world::{BrandedCallContext, StoredPromise};

// https://gpuweb.github.io/gpuweb/#enumdef-gpupowerpreference
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum GPUPowerPreference {
    LowPower,
    HighPerformance,
}

// https://gpuweb.github.io/gpuweb/#dictdef-gpurequestadapteroptions
#[derive(Default)]
pub(crate) struct GPURequestAdapterOptions {
    pub(crate) power_preference: Option<GPUPowerPreference>,
    pub(crate) force_fallback_adapter: bool,
    pub(crate) xr_compatible: bool,
}

// https://gpuweb.github.io/gpuweb/#gpu-interface
#[derive(Trace)]
pub(crate) struct GPU;

impl Wrappable for GPU {}

impl GPU {
    pub(crate) fn create(vm: &Vm) -> Ref<GPU> {
        allocate(vm, |_| GPU)
    }

    // https://gpuweb.github.io/gpuweb/#dom-gpu-requestadapter
    pub(crate) fn request_adapter(
        &self,
        cx: &BrandedCallContext<'_>,
        promise: StoredPromise,
        options: GPURequestAdapterOptions,
    ) -> WebIdlResult<()> {
        let _ = (
            options.power_preference,
            options.force_fallback_adapter,
            options.xr_compatible,
        );
        promise.resolve(cx.vm(), Value::NULL);
        Ok(())
    }
}
