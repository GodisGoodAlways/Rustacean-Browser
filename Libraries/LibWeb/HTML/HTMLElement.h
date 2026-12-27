/*
 * Copyright (c) 2018-2022, Andreas Kling <andreas@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Array.h>
#include <AK/Optional.h>
#include <AK/Utf16FlyString.h>
#include <AK/Utf16View.h>
#include <LibWeb/Bindings/HTMLElement.h>
#include <LibWeb/DOM/Element.h>
#include <LibWeb/Export.h>
#include <LibWeb/HTML/EventNames.h>
#include <LibWeb/HTML/FormAssociatedElement.h>
#include <LibWeb/HTML/GlobalEventHandlers.h>
#include <LibWeb/HTML/TokenizedFeatures.h>

namespace Web::HTML {

// The categories of HTML elements that each class of nodes puts its elements in, by class id, a
// DOM::RustFFI::HTML_ELEMENT_* bit each. See Rust/src/dom/element_kind_facts.rs.
extern "C" WEB_API Array<u8, DOM::node_class_id_count> const ladybird_html_element_categories;

// NB: libweb_rust defines, allocates and destroys every element whose class is HTMLElement, see
//     Rust/src/dom/element_objects.rs. Its subclasses with members of their own C++ allocates.
class WEB_API AK_COMPACT_EMPTY_BASES HTMLElement
    : public DOM::Element
    , public FormAssociatedElement {
    WEB_WRAPPABLE(HTMLElement, DOM::Element);

public:
    Optional<Utf16String> title() const { return attribute(HTML::AttributeNames::title); }

    // https://html.spec.whatwg.org/multipage/interaction.html#dom-iscontenteditable
    bool is_content_editable() const { return is_editable_or_editing_host(); }

    Utf16String inner_text();

    GC::Ptr<Element> scroll_parent() const;

    // https://html.spec.whatwg.org/multipage/interaction.html#dom-click
    // NB: libweb_rust runs the steps, see Rust/src/html/html_element.rs.
    void click();

    // NB: libweb_rust implements these and the IDL attributes that read and write the content attributes they are
    //     built on, see Rust/src/html/html_element.rs.
    // https://html.spec.whatwg.org/multipage/interaction.html#dom-spellcheck
    bool spellcheck() const;

    using AutocorrectionState = DOM::RustFFI::AutocorrectionState;
    // https://html.spec.whatwg.org/multipage/interaction.html#used-autocorrection-state
    AutocorrectionState used_autocorrection_state() const;

    // NB: A form-associated custom element is in the categories of form-associated elements but for that of
    //     autocapitalize-and-autocorrect inheriting elements, and its class is in none of them.
    // https://html.spec.whatwg.org/multipage/forms.html#form-associated-element
    bool is_form_associated_element() const { return has_class_category(DOM::RustFFI::HTML_ELEMENT_IS_FORM_ASSOCIATED) || is_form_associated_custom_element(); }

    // https://html.spec.whatwg.org/multipage/forms.html#category-listed
    bool is_listed() const { return has_class_category(DOM::RustFFI::HTML_ELEMENT_IS_LISTED) || is_form_associated_custom_element(); }

    // https://html.spec.whatwg.org/multipage/forms.html#category-submit
    bool is_submittable() const { return has_class_category(DOM::RustFFI::HTML_ELEMENT_IS_SUBMITTABLE) || is_form_associated_custom_element(); }

    // https://html.spec.whatwg.org/multipage/forms.html#category-label
    bool is_labelable() const
    {
        if (has_class_category(DOM::RustFFI::HTML_ELEMENT_IS_LABELABLE))
            return true;
        if (has_class_category(DOM::RustFFI::HTML_ELEMENT_CATEGORIES_DEPEND_ON_INPUT_TYPE))
            return input_element_is_labelable();
        return is_form_associated_custom_element();
    }

    // https://html.spec.whatwg.org/multipage/forms.html#dom-lfe-labels
    // NB: libweb_rust keeps the cached NodeList in the rare data of the element, see Rust/src/html/label.rs.
    GC::Ptr<DOM::NodeList> labels();

    // https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#concept-fe-value
    // https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#concept-fe-optional-value
    // NB: libweb_rust works out the value of the elements of a class whose C++ class does not override these, see
    //     form_value in Rust/src/dom/element_steps.rs.
    virtual Utf16String form_value() const { return optional_value_from_rust().value_or({}); }

    virtual void clear_algorithm();

    // https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#mutability
    virtual bool is_mutable() const { return true; }

    enum class PopoverVisibilityState : u8 {
        Hidden,
        Showing,
    };
    // NB: libweb_rust writes the popover visibility state, see Rust/src/html/popover.rs.
    PopoverVisibilityState popover_visibility_state() const { return (html_element_state() & DOM::RustFFI::HTML_ELEMENT_STATE_POPOVER_SHOWING) ? PopoverVisibilityState::Showing : PopoverVisibilityState::Hidden; }

    bool is_inert() const { return has_element_core_flag(DOM::RustFFI::ELEMENT_IS_INERT); }

    // An autonomous custom element is called a form-associated custom element if the element is associated with a
    // custom element definition whose form-associated field is set to true.
    bool is_form_associated_custom_element() const { return has_element_core_flag(DOM::RustFFI::ELEMENT_IS_FORM_ASSOCIATED_CUSTOM); }

    // https://html.spec.whatwg.org/multipage/rendering.html#button-layout
    // https://html.spec.whatwg.org/multipage/rendering.html#the-button-element-2:button-layout-2
    virtual bool uses_button_layout() const { return is_html_button_element(); }

    // https://html.spec.whatwg.org/multipage/sections.html#get-an-element's-computed-heading-level
    // NB: libweb_rust works this out, see Rust/src/html/html_element.rs.
    WebIDL::UnsignedLong computed_heading_level() const;

protected:
    explicit HTMLElement(DOM::VtableProbe);
    explicit HTMLElement(DOM::RustMadePrefix);
    virtual ~HTMLElement() override;

private:
    friend struct DOM::RustElementObjectHooks;

    bool has_class_category(u8 category) const { return ladybird_html_element_categories.data()[to_underlying(node_class_id())] & category; }
    bool input_element_is_labelable() const;
};

}

#include <LibWeb/HTML/HTMLElementInlines.h>
