/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#![allow(non_camel_case_types)]

pub use libimagedecoderclient_rust::ipc_types::*;

include!("generated/ImageDecoderControlEndpoint.rs");
include!("generated/ImageDecoderControlClientEndpoint.rs");
