/*
 * Copyright (c) 2025, Miguel Sacristán Izcue <miguel_tete17@hotmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/SVG/SVGElement.h>

namespace Web::SVG {

class SVGAnimationElement : public SVGElement {
    WEB_WRAPPABLE(SVGAnimationElement, SVGElement);
    friend struct DOM::RustElementObjectHooks;

protected:
    virtual ~SVGAnimationElement() override = default;
    explicit SVGAnimationElement(DOM::VtableProbe probe)
        : SVGElement(probe)
    {
    }
    explicit SVGAnimationElement(DOM::RustMadePrefix prefix)
        : SVGElement(prefix)
    {
    }
};

}
