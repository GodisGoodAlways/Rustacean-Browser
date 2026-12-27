/*
 * Copyright (c) 2020, Matthew Olsson <mattco@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/DOM/Element.h>
#include <LibWeb/Export.h>

namespace Web::SVG {

class WEB_API SVGElement : public DOM::Element {
    WEB_WRAPPABLE(SVGElement, DOM::Element);
    friend struct DOM::RustElementObjectHooks;

protected:
    explicit SVGElement(DOM::VtableProbe);
    explicit SVGElement(DOM::RustMadePrefix);
    virtual ~SVGElement() override = default;

    virtual void adopted_from(DOM::Document&) override;
    virtual void run_cxx_insertion_steps() override;
    virtual void run_cxx_removing_steps(IsSubtreeRoot, Node* old_ancestor, Node& old_root) override;
    virtual void run_cxx_moving_steps(IsSubtreeRoot, Node* old_ancestor) override;
};

}
