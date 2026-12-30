/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The cross-process ID of a navigable, as page services use it.

/// Laid out as HTML::CrossProcessId.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CrossProcessId {
    pub(crate) namespace_id: u64,
    pub(crate) local_id: u64,
}
