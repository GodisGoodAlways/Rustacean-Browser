/*
 * Copyright (c) 2022, Andreas Kling <andreas@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWeb/SVG/SVGTextContentElement.h>

namespace Web::SVG {

SVGTextContentElement::SVGTextContentElement(DOM::VtableProbe probe)
    : SVGGraphicsElement(probe)
{
}

SVGTextContentElement::SVGTextContentElement(DOM::RustMadePrefix prefix)
    : SVGGraphicsElement(prefix)
{
}

}
