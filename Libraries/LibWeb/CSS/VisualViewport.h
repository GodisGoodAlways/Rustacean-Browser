/*
 * Copyright (c) 2023, Andreas Kling <andreas@ladybird.org>
 * Copyright (c) 2025, Aliaksandr Kalenik <kalenik.aliaksandr@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/Bindings/RustInterface.h>
#include <LibWeb/Bindings/VisualViewport.h>
#include <LibWeb/Export.h>

namespace Web::CSS {

// https://drafts.csswg.org/cssom-view/#visualviewport
// The state and the algorithms of the viewport are in Rust, in Rust/src/dom/visual_viewport.rs and
// Bindings/Rust/src/css/visual_viewport.rs. This class is only the interface cell that the bindings use.
class WEB_API VisualViewport final : public Bindings::RustInterfaceCell {
    WEB_RUST_INTERFACE(VisualViewport, visual_viewport)
};

}
