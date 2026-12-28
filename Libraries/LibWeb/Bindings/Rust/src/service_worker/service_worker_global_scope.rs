/*
 * Copyright (c) 2024-2025, Shannon Booth <shannon@serenityos.org>
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// The Rust bindings generator maps ServiceWorker/ServiceWorkerGlobalScope.idl to this module path. The implementation
// lives with the other HTML global scopes in crate::html::service_worker_global_scope.

pub(crate) use crate::html::service_worker_global_scope::*;
