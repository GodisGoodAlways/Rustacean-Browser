/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/Bindings/HighlightRegistry.h>
#include <LibWeb/Bindings/RustInterface.h>
#include <LibWeb/Export.h>

namespace Web::CSS {

// https://drafts.csswg.org/css-highlight-api-1/#highlightregistry
// The state and the algorithms of the registry are in Rust, in Rust/src/dom/document_highlights.rs and
// Bindings/Rust/src/css/highlight_registry.rs. This class is only the interface cell that the bindings use.
class WEB_API HighlightRegistry final : public Bindings::RustInterfaceCell {
    WEB_RUST_INTERFACE(HighlightRegistry, highlight_registry)
};

}
