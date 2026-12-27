/*
 * Copyright (c) 2020, Matthew Olsson <mattco@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWeb/DOM/Document.h>
#include <LibWeb/DOM/Node.h>
#include <LibWeb/DOM/RustFFI.h>
#include <LibWeb/SVG/SVGElement.h>
#include <LibWeb/SVG/SVGUseElement.h>

namespace Web::SVG {

SVGElement::SVGElement(DOM::VtableProbe probe)
    : Element(probe)
{
}

SVGElement::SVGElement(DOM::RustMadePrefix prefix)
    : Element(prefix)
{
}

void SVGElement::adopted_from(DOM::Document& old_document)
{
    Base::adopted_from(old_document);
    DOM::RustFFI::rust_dom_run_class_adopting_steps(this, &old_document);
}

void SVGElement::run_cxx_insertion_steps()
{
    DOM::RustFFI::rust_svg_element_insertion_steps(this);
}

void SVGElement::run_cxx_removing_steps(IsSubtreeRoot is_subtree_root, Node* old_ancestor, Node& old_root)
{
    DOM::RustFFI::rust_svg_element_removing_steps(this, is_subtree_root == IsSubtreeRoot::Yes, old_ancestor, &old_root);
}

void SVGElement::run_cxx_moving_steps(IsSubtreeRoot is_subtree_root, Node* old_ancestor)
{
    DOM::RustFFI::rust_svg_element_moving_steps(this, is_subtree_root == IsSubtreeRoot::Yes, old_ancestor);
}

}
