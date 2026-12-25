/*
 * Copyright (c) 2020, the SerenityOS developers.
 * Copyright (c) 2023, Sam Atkins <atkinssj@serenityos.org>
 * Copyright (c) 2024, Bastiaan van der Plaat <bastiaan.v.d.plaat@gmail.com>
 * Copyright (c) 2024-2026, Jelle Raaijmakers <jelle@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibGC/Heap.h>
#include <LibWeb/CSS/Invalidation/FormControlInvalidator.h>
#include <LibWeb/DOM/Document.h>
#include <LibWeb/DOM/Text.h>
#include <LibWeb/HTML/EventNames.h>
#include <LibWeb/HTML/HTMLTextAreaElement.h>
#include <LibWeb/HTML/Scripting/Environments.h>
#include <LibWeb/HighResolutionTime/TimeOrigin.h>
#include <LibWeb/UIEvents/InputEvent.h>

namespace Web::HTML {

// NB: Keep the element from growing; its state moves to Rust over time.
static_assert(sizeof(HTMLTextAreaElement) == 256);

HTMLTextAreaElement::HTMLTextAreaElement(DOM::RustMadePrefix prefix)
    : HTMLElement(prefix)
{
    // NB: libweb_rust finds the TextControlCore of the element right after its HTMLElement base and the pointer to the
    //     table of virtual functions of its FormAssociatedTextControlElement base, see Rust/src/html/text_control.rs.
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Winvalid-offsetof"
    static_assert(offsetof(HTMLTextAreaElement, m_text_control_core) == sizeof(DOM::RustFFI::HTMLElementPrefix) + sizeof(void*));
    static_assert(offsetof(HTMLTextAreaElement, m_text_node) == sizeof(DOM::RustFFI::HTMLElementPrefix) + sizeof(void*) + sizeof(DOM::RustFFI::TextControlCore));
    static_assert(sizeof(FormAssociatedTextControlElement) == DOM::RustFFI::FORM_ASSOCIATED_TEXT_CONTROL_ELEMENT_SIZE);
    static_assert(offsetof(HTMLTextAreaElement, m_text_area_core) == sizeof(DOM::RustFFI::HTMLElementPrefix) + DOM::RustFFI::FORM_ASSOCIATED_TEXT_CONTROL_ELEMENT_SIZE);
#pragma GCC diagnostic pop
}

HTMLTextAreaElement::~HTMLTextAreaElement() = default;

void HTMLTextAreaElement::visit_edges(Cell::Visitor& visitor)
{
    Base::visit_edges(visitor);
    visitor.visit(m_text_area_core.inner_text_element);
    visitor.visit(m_text_area_core.placeholder_element);
    visitor.visit(m_text_area_core.placeholder_text_node);
    FormAssociatedTextControlElement::visit_edges(visitor);
}

bool HTMLTextAreaElement::is_focusable() const
{
    return DOM::RustFFI::rust_dom_is_class_focusable(this);
}

void HTMLTextAreaElement::did_receive_focus()
{
    DOM::RustFFI::rust_dom_run_class_focus_change_steps(this, true);
}

void HTMLTextAreaElement::did_lose_focus()
{
    DOM::RustFFI::rust_dom_run_class_focus_change_steps(this, false);
}

bool HTMLTextAreaElement::is_mutable() const
{
    return DOM::RustFFI::rust_dom_is_class_mutable(this);
}

void HTMLTextAreaElement::inserted()
{
    Base::inserted();
    DOM::RustFFI::rust_dom_run_class_insertion_steps(this);
}

void HTMLTextAreaElement::children_changed(ChildrenChangedMetadata const& metadata)
{
    Base::children_changed(metadata);
    DOM::RustFFI::rust_dom_run_class_children_changed_steps(this, static_cast<DOM::RustFFI::ChildrenChangeKind>(metadata.type), metadata.type == ChildrenChangedMetadata::Type::Removal ? metadata.node.ptr() : nullptr);
}

}

namespace Web::DOM {

void RustFFI::web_html_text_area_step(Node* text_area, TextAreaStep step)
{
    auto& element = as<HTML::HTMLTextAreaElement>(*text_area);
    switch (step) {
    case TextAreaStep::InvalidateStyleAfterPlaceholderShownChange:
        CSS::Invalidation::invalidate_style_after_placeholder_shown_change(element);
        return;
    case TextAreaStep::FireClearInputEvent: {
        UIEvents::InputEventOptions input_event_init;
        auto input_event = UIEvents::create_input_event_from_platform_event(HTML::EventNames::input, input_event_init, {}, HighResolutionTime::current_high_resolution_time(HTML::relevant_settings_object(element)));
        element.dispatch_event(input_event);
        return;
    }
    case TextAreaStep::UpdateLayoutForHardWrap:
        element.document().update_layout_if_needed_for_node(*element.form_associated_element_to_text_node(), UpdateLayoutReason::HTMLTextAreaElementHardWrap);
        return;
    }
    VERIFY_NOT_REACHED();
}

}
