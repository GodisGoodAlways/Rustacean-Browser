/*
 * Copyright (c) 2022, Andreas Kling <andreas@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/SVG/SVGGraphicsElement.h>

namespace Web::SVG {

// https://svgwg.org/svg2-draft/text.html#InterfaceSVGTextContentElement
class SVGTextContentElement : public SVGGraphicsElement {
    WEB_WRAPPABLE(SVGTextContentElement, SVGGraphicsElement);
    friend struct DOM::RustElementObjectHooks;

protected:
    virtual ~SVGTextContentElement() override = default;
    explicit SVGTextContentElement(DOM::VtableProbe);
    explicit SVGTextContentElement(DOM::RustMadePrefix);
};

}
