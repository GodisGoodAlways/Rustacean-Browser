/*
 * Copyright (c) 2020, the SerenityOS developers.
 * Copyright (c) 2022, Luke Wilde <lukew@serenityos.org>
 * Copyright (c) 2024, Bastiaan van der Plaat <bastiaan.v.d.plaat@gmail.com>
 * Copyright (c) 2024-2026, Jelle Raaijmakers <jelle@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/Export.h>
#include <LibWeb/HTML/FormAssociatedElement.h>
#include <LibWeb/HTML/HTMLElement.h>

namespace Web::HTML {

// NB: This C++ class is a thin adapter for the Rust implementation in Rust/src/html/html_text_area_element.rs.
//     The fork still keeps FormAssociatedTextControlElement as a second base with inline Rust state.
class WEB_API HTMLTextAreaElement final
    : public HTMLElement
    , public FormAssociatedTextControlElement {
    WEB_WRAPPABLE(HTMLTextAreaElement, HTMLElement);

public:
    virtual ~HTMLTextAreaElement() override;

    // ^EventTarget
    // https://html.spec.whatwg.org/multipage/interaction.html#the-tabindex-attribute:the-textarea-element
    // https://html.spec.whatwg.org/multipage/interaction.html#focusable-area
    // https://html.spec.whatwg.org/multipage/semantics-other.html#concept-element-disabled
    virtual bool is_focusable() const override;

    virtual void did_lose_focus() override;
    virtual void did_receive_focus() override;

    virtual void inserted() override;

    virtual void children_changed(ChildrenChangedMetadata const&) override;

    // ^FormAssociatedTextControlElement
    virtual HTMLElement& text_control_to_html_element() override { return *this; }
    virtual GC::Ptr<DOM::Element const> text_control_scroll_container() const override { return this; }

    // https://html.spec.whatwg.org/multipage/form-elements.html#the-textarea-element:concept-fe-mutable
    virtual bool is_mutable() const override;

private:
    explicit HTMLTextAreaElement(DOM::RustMadePrefix);

    virtual void visit_edges(Cell::Visitor&) override;

    // NB: libweb_rust finds this right after the bases of the element, see Rust/src/html/html_text_area_element.rs.
    DOM::RustFFI::TextAreaCore m_text_area_core {};
};

}
