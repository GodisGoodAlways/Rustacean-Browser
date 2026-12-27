/*
 * Copyright (c) 2020, Matthew Olsson <mattco@serenityos.org>
 * Copyright (c) 2021-2022, Sam Atkins <atkinssj@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWeb/SVG/SVGGraphicsElement.h>

namespace Web::SVG {

SVGGraphicsElement::SVGGraphicsElement(DOM::VtableProbe probe)
    : SVGElement(probe)
{
}

SVGGraphicsElement::SVGGraphicsElement(DOM::RustMadePrefix prefix)
    : SVGElement(prefix)
{
}

}
