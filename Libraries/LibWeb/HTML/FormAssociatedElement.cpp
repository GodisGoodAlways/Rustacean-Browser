/*
 * Copyright (c) 2021, Andreas Kling <andreas@ladybird.org>
 * Copyright (c) 2024-2026, Jelle Raaijmakers <jelle@ladybird.org>
 * Copyright (c) 2024, Tim Ledbetter <tim.ledbetter@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Utf16StringBuilder.h>
#include <LibWeb/Bindings/CSS.h>
#include <LibWeb/CSS/Invalidation/FormControlInvalidator.h>
#include <LibWeb/CSS/StyleEngineInput.h>
#include <LibWeb/DOM/Document.h>
#include <LibWeb/DOM/Event.h>
#include <LibWeb/DOM/Position.h>
#include <LibWeb/DOM/StaticRange.h>
#include <LibWeb/Editing/EditingHistory.h>
#include <LibWeb/HTML/EventNames.h>
#include <LibWeb/HTML/FormAssociatedElement.h>
#include <LibWeb/HTML/HTMLFormElement.h>
#include <LibWeb/HTML/HTMLInputElement.h>
#include <LibWeb/HTML/HTMLTextAreaElement.h>
#include <LibWeb/HTML/LocalNavigable.h>
#include <LibWeb/HTML/Parser/HTMLParser.h>
#include <LibWeb/HTML/Scripting/Environments.h>
#include <LibWeb/HighResolutionTime/TimeOrigin.h>
#include <LibWeb/Layout/Node.h>
#include <LibWeb/Page/EventHandler.h>
#include <LibWeb/Page/Page.h>
#include <LibWeb/Painting/BoxViews.h>
#include <LibWeb/Painting/Scrolling.h>
#include <LibWeb/TextAffinity.h>
#include <LibWebCommon/Infra/Strings.h>

namespace Web::HTML {

// NB: libweb_rust keeps the form owner, see Rust/src/html/form_owner.rs.
HTMLFormElement* FormAssociatedElement::form()
{
    return static_cast<HTMLFormElement*>(const_cast<DOM::Node*>(DOM::RustFFI::rust_html_form_owner(&form_associated_element_to_html_element())));
}

HTMLFormElement const* FormAssociatedElement::form() const
{
    return static_cast<HTMLFormElement const*>(DOM::RustFFI::rust_html_form_owner(&form_associated_element_to_html_element()));
}

// https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#concept-fe-disabled
// NB: libweb_rust works out whether a form control is disabled, see Rust/src/html/form_controls.rs.
bool FormAssociatedElement::is_button() const
{
    return DOM::RustFFI::rust_html_is_button(&form_associated_element_to_html_element());
}

Optional<Utf16String> FormAssociatedElement::optional_value_from_rust() const
{
    if (auto raw = DOM::RustFFI::rust_html_optional_value(&form_associated_element_to_html_element()))
        return Utf16String::adopt_raw(raw);
    return {};
}

bool FormAssociatedElement::enabled() const
{
    return !DOM::RustFFI::rust_html_is_disabled_form_control(&form_associated_element_to_html_element());
}

void FormAssociatedElement::reposition_associated_elements_after_move(Badge<DOM::Element>, DOM::Node& moved_subtree_root)
{
    DOM::RustFFI::rust_html_reposition_associated_elements_after_move(&moved_subtree_root);
}

HTMLElement& FormAssociatedElement::form_associated_element_to_html_element()
{
    return static_cast<HTMLElement&>(*this);
}

Utf16String FormAssociatedElement::form_value() const
{
    return form_associated_element_to_html_element().form_value();
}

void FormAssociatedElement::clear_algorithm()
{
    form_associated_element_to_html_element().clear_algorithm();
}

bool FormAssociatedElement::is_mutable() const
{
    return form_associated_element_to_html_element().is_mutable();
}

// NB: Reports the problems with the constraints of this element to the user, as the report validity steps and the
//     interactive validation of the constraints of a form do.
bool FormAssociatedElement::show_validation_message()
{
    auto& element = form_associated_element_to_html_element();
    auto* validation_anchor = const_cast<DOM::Node*>(DOM::RustFFI::rust_html_face_validation_anchor(&element));
    auto& anchor = validation_anchor ? as<HTMLElement>(*validation_anchor) : element;
    if (!DOM::RustFFI::rust_dom_check_visibility(&anchor))
        return false;
    DOM::RustFFI::rust_html_run_focusing_steps(&anchor, nullptr, DOM::RustFFI::FocusTrigger::Other, DOM::RustFFI::ScrollIntoViewOnFocus::Yes, DOM::RustFFI::RequestedFocusVisibility::Unspecified);
    // A focus handler can hide the anchor. Keep the focus decision, and omit the prompt for the hidden field.
    if (!DOM::RustFFI::rust_dom_check_visibility(&anchor))
        return true;
    DOM::web_dom_scroll_into_view(&anchor, nullptr, Bindings::ScrollBehavior::Instant, Bindings::ScrollLogicalPosition::Nearest, Bindings::ScrollLogicalPosition::Nearest);

    auto& document = anchor.document();
    auto navigable = document.navigable();
    if (!navigable || !document.is_fully_active() || !anchor.is_connected())
        return false;
    auto message = Utf16String::adopt_raw(DOM::RustFFI::rust_html_validation_message_to_show(&element));
    if (message.is_empty())
        return false;
    CSSPixelRect rect;
    DOM::RustFFI::rust_dom_element_bounding_client_rect(&anchor, &rect);
    auto position = navigable->to_page_position(CSSPixelPoint { rect.left(), rect.bottom() });
    document.page().client().page_did_show_validation_message(navigable->local_root()->id(), position, move(message));
    return true;
}

// NB: libweb_rust keeps the selection and runs the APIs of the selection, see Rust/src/html/text_control.rs.
static_assert(to_underlying(SelectionDirection::Forward) == DOM::RustFFI::SELECTION_DIRECTION_FORWARD);
static_assert(to_underlying(SelectionDirection::Backward) == DOM::RustFFI::SELECTION_DIRECTION_BACKWARD);
static_assert(to_underlying(SelectionDirection::None) == DOM::RustFFI::SELECTION_DIRECTION_NONE);
static_assert(to_underlying(TextAffinity::Downstream) == DOM::RustFFI::TEXT_AFFINITY_DOWNSTREAM);
static_assert(to_underlying(SelectionSource::UI) == to_underlying(DOM::RustFFI::SelectionSource::Ui));
static_assert(to_underlying(SelectionSource::DOM) == to_underlying(DOM::RustFFI::SelectionSource::Dom));
static_assert(to_underlying(SelectionSource::ValueChange) == to_underlying(DOM::RustFFI::SelectionSource::ValueChange));

DOM::RustFFI::TextControlCore& text_control_core(FormAssociatedTextControlElement const& text_control)
{
    return const_cast<FormAssociatedTextControlElement&>(text_control).text_control_core();
}

// https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#concept-textarea/input-relevant-value
Utf16String text_control_relevant_value(FormAssociatedTextControlElement const& text_control)
{
    return Utf16String::adopt_raw(DOM::RustFFI::rust_html_text_control_relevant_value(&text_control.text_control_to_html_element()));
}

GC::Ptr<DOM::Text> text_control_text_node(FormAssociatedTextControlElement const& text_control)
{
    return const_cast<FormAssociatedTextControlElement&>(text_control).form_associated_element_to_text_node();
}

TextControlSelection text_control_selection(FormAssociatedTextControlElement const& text_control)
{
    auto const& core = text_control_core(text_control);
    return {
        .start = min(core.selection_start, core.selection_end),
        .end = max(core.selection_start, core.selection_end),
        .direction = static_cast<SelectionDirection>(core.selection_direction),
    };
}

bool text_control_selection_applies(FormAssociatedTextControlElement const& text_control)
{
    auto const* input = as_if<HTMLInputElement>(text_control.text_control_to_html_element());
    return !input || input_has_type_fact(*input, DOM::RustFFI::INPUT_FACT_SELECTION_APPLIES);
}

void text_control_set_the_selection_range(FormAssociatedTextControlElement& text_control, Optional<WebIDL::UnsignedLong> start, Optional<WebIDL::UnsignedLong> end, SelectionDirection direction, DOM::RustFFI::SelectionSource source)
{
    DOM::RustFFI::rust_html_text_control_set_the_selection_range(&text_control.text_control_to_html_element(), start.has_value(), start.value_or(0), end.has_value(), end.value_or(0), to_underlying(direction), source);
}

GC::Ptr<DOM::Position> text_control_cursor_position(FormAssociatedTextControlElement const& text_control)
{
    auto text_node = text_control_text_node(text_control);
    if (!text_node)
        return nullptr;
    auto const& core = text_control_core(text_control);
    if (core.selection_start != core.selection_end)
        return nullptr;
    return DOM::Position::create(*text_node, core.selection_start, static_cast<TextAffinity>(core.selection_end_affinity));
}

static bool supports_accessible_text_ranges(FormAssociatedTextControlElement const& text_control)
{
    auto const* input = as_if<HTMLInputElement>(text_control.text_control_to_html_element());
    if (!input || input_type_state(*input) == InputTypeState::Email)
        return true;
    return text_control_selection_applies(text_control) && input_type_state(*input) != InputTypeState::Password;
}

bool can_select_accessible_text(FormAssociatedTextControlElement const& text_control, Page const& page)
{
    auto const& element = text_control.text_control_to_html_element();
    auto const& document = element.document();
    return &document.page() == &page && document.is_fully_active() && element.is_connected()
        && supports_accessible_text_ranges(text_control) && !element.is_actually_disabled()
        && element.get_attribute("aria-disabled"_utf16_fly_string).value_or({}) != "true"sv;
}

bool can_edit_accessible_text(FormAssociatedTextControlElement const& text_control, Page const& page)
{
    auto const& element = text_control.text_control_to_html_element();
    return can_select_accessible_text(text_control, page) && element.is_mutable()
        && element.get_attribute("aria-readonly"_utf16_fly_string).value_or({}) != "true"sv;
}

static void scroll_cursor_into_view(FormAssociatedTextControlElement& text_control)
{
    auto& element = text_control.text_control_to_html_element();
    Layout::ForcedReadScope read { element.document() };
    element.document().update_layout(DOM::UpdateLayoutReason::ScrollCursorIntoView);

    auto text_node = text_control_text_node(text_control);
    if (!text_node)
        return;

    // https://drafts.csswg.org/css-ui-4/#input-rules
    // * The content is clipped in the block direction to the padding edge
    auto scroll_block_direction = is<HTMLInputElement>(element)
        ? Painting::ScrollBlockDirection::No
        : Painting::ScrollBlockDirection::Yes;
    auto const& core = text_control_core(text_control);
    Painting::scroll_text_offset_into_view(read, *text_node, core.selection_end, static_cast<TextAffinity>(core.selection_end_affinity), scroll_block_direction);
}

static void scroll_cursor_into_view_in_scrolling_boxes(DOM::Text& text_node, WebIDL::UnsignedLong selection_end)
{
    auto offset = min<WebIDL::UnsignedLong>(selection_end, text_node.length());
    // OPTIMIZATION: A live range would stay registered with the document until it is garbage collected, and every change
    //               to the DOM would have to adjust it until then.
    auto cursor = DOM::StaticRange::create(text_node, offset, text_node, offset);
    // NB: A cursor on an empty line has no client rect to bring into view, and the text control already shows it.
    bool cursor_has_rect = false;
    DOM::RustFFI::rust_dom_range_client_rects(cursor.ptr(), &cursor_has_rect, [](void* has_rect, DOM::RustFFI::ClientRect) {
        *static_cast<bool*>(has_rect) = true;
    });
    if (!cursor_has_rect)
        return;
    DOM::web_dom_scroll_into_view(nullptr, cursor.ptr(), Bindings::ScrollBehavior::Instant, Bindings::ScrollLogicalPosition::Nearest, Bindings::ScrollLogicalPosition::Nearest);
}

bool run_text_control_step(FormAssociatedTextControlElement& text_control, DOM::RustFFI::TextControlStep step)
{
    auto& element = text_control.text_control_to_html_element();
    auto& document = element.document();
    switch (step) {
    case DOM::RustFFI::TextControlStep::ScrollCursorIntoView:
        scroll_cursor_into_view(text_control);
        return false;
    case DOM::RustFFI::TextControlStep::ScrollCursorIntoViewInScrollingBoxes: {
        auto text_node = text_control_text_node(text_control);
        if (!text_node)
            return false;
        scroll_cursor_into_view_in_scrolling_boxes(*text_node, text_control_core(text_control).selection_end);
        return false;
    }
    case DOM::RustFFI::TextControlStep::UserSelectionScrollsCursorIntoView: {
        auto navigable = document.navigable();
        return navigable && !navigable->event_handler().is_handling_mouse_selection();
    }
    case DOM::RustFFI::TextControlStep::DidFocusWebAuthenticationField:
        document.page().client().page_did_focus_web_authentication_field(document.id());
        return false;
    }
    VERIFY_NOT_REACHED();
}

void FormAssociatedTextControlElement::visit_edges(GC::Cell::Visitor& visitor)
{
    visitor.visit(m_text_node);
}

// https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#set-the-selection-range
void FormAssociatedTextControlElement::set_the_selection_range(Optional<WebIDL::UnsignedLong> start, Optional<WebIDL::UnsignedLong> end, SelectionDirection direction, SelectionSource source)
{
    text_control_set_the_selection_range(*this, start, end, direction, static_cast<DOM::RustFFI::SelectionSource>(source));
}

void FormAssociatedTextControlElement::reveal_cursor_if_pending()
{
    DOM::RustFFI::rust_html_text_control_reveal_cursor_if_pending(&text_control_to_html_element());
}

void FormAssociatedTextControlElement::reveal_cursor_in_control_if_pending()
{
    DOM::RustFFI::rust_html_text_control_reveal_cursor_in_control_if_pending(&text_control_to_html_element());
}

}

namespace Web::DOM {

template<>
HTML::FormAssociatedTextControlElement* Node::fast_as<HTML::FormAssociatedTextControlElement>()
{
    if (auto* input = as_if<HTML::HTMLInputElement>(*this))
        return input;
    if (auto* textarea = as_if<HTML::HTMLTextAreaElement>(*this))
        return textarea;
    return nullptr;
}

template<>
HTML::FormAssociatedTextControlElement const* Node::fast_as<HTML::FormAssociatedTextControlElement>() const
{
    return const_cast<Node&>(*this).fast_as<HTML::FormAssociatedTextControlElement>();
}

}
