/*
 * Copyright (c) 2023, MacDue <macdue@dueutil.tech>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/SVG/SVGElement.h>

namespace Web::SVG {

// https://svgwg.org/svg2-draft/pservers.html#InterfaceSVGGradientElement
// NB: The members of the interface are implemented in Bindings/Rust/src/svg/svg_gradient_element.rs, and the paint
//     server that a gradient describes in Rust/src/svg/paint_servers.rs.
class SVGGradientElement : public SVGElement {
    WEB_WRAPPABLE(SVGGradientElement, SVGElement);
    friend struct DOM::RustElementObjectHooks;

protected:
    virtual ~SVGGradientElement() override = default;
    explicit SVGGradientElement(DOM::VtableProbe probe)
        : SVGElement(probe)
    {
    }
    explicit SVGGradientElement(DOM::RustMadePrefix prefix)
        : SVGElement(prefix)
    {
    }
};

}
