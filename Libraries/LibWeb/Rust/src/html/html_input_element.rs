/*
 * Copyright (c) 2018-2025, Andreas Kling <andreas@ladybird.org>
 * Copyright (c) 2022, Adam Hodgen <ant1441@gmail.com>
 * Copyright (c) 2022, Andrew Kaster <akaster@serenityos.org>
 * Copyright (c) 2023-2026, Shannon Booth <shannon@serenityos.org>
 * Copyright (c) 2023, Bastiaan van der Plaat <bastiaan.v.d.plaat@gmail.com>
 * Copyright (c) 2024-2026, Jelle Raaijmakers <jelle@ladybird.org>
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The steps of an input element as it is made and moves through trees. The state of an input element lives in C++ and in
//! the TextControlCore and class state of its core, and the actions it asks of C++ go through hooks::input_step().

use crate::dom::element_core::INPUT_TYPE_STATE_TEXT;
use crate::dom::hooks;
use crate::dom::hooks::InputStep;
use crate::dom::hooks::IsSubtreeRoot;
use crate::dom::node_ref::NodeRef;
use crate::html::data_list_suggestions::close_data_list_suggestions;
use crate::html::input_state;
use crate::html::input_state::facts;
use crate::html::input_state::type_state;
use crate::html::radio_button_group::update_radio_button_group_registration_if_needed;
use crate::stage::MainThread;

/// The creation steps of input elements, which start out with their type attribute in the Text state.
pub(crate) fn creation_steps(_main_thread: &mut MainThread<'_>, input: NodeRef) {
    input
        .element_core()
        .expect("an input element is an element")
        .set_class_state(INPUT_TYPE_STATE_TEXT);
}

/// The insertion steps of input elements.
pub(crate) fn insertion_steps(main_thread: &mut MainThread<'_>, input: NodeRef) {
    // NB: The user-agent shadow tree is rendering state. It is created when a style update installs a style that gives
    //     the connected control a box, see html/input_shadow_tree.rs. Creating it in the insertion steps would also
    //     materialize controls in detached and short-lived trees, and in display:none ones.

    // https://html.spec.whatwg.org/multipage/input.html#radio-button-state-(type=radio)
    // When any of the following phenomena occur, if the element's checkedness state is true after the occurrence,
    // the checkedness state of all the other elements in the same radio button group must be set to false:
    // ...
    // - The element becomes connected.
    // NB: Registering the element with its radio button group sets the checkedness of the other elements in the
    //     group to false.
    update_radio_button_group_registration_if_needed(main_thread, input);

    // NB: Whether the placeholder shows can have changed while the element was inserted.
    hooks::input_step(
        main_thread,
        input,
        InputStep::InvalidateStyleAfterPlaceholderShownChange,
        false,
    );
}

/// The removing steps of input elements.
pub(crate) fn removing_steps(
    main_thread: &mut MainThread<'_>,
    input: NodeRef,
    _is_subtree_root: IsSubtreeRoot,
    _old_ancestor: NodeRef,
    _old_root: NodeRef,
) {
    close_data_list_suggestions(main_thread, input);
    update_radio_button_group_registration_if_needed(main_thread, input);
}

/// The moving steps of input elements.
pub(crate) fn moving_steps(
    main_thread: &mut MainThread<'_>,
    input: NodeRef,
    _is_subtree_root: IsSubtreeRoot,
    _old_ancestor: NodeRef,
) {
    update_radio_button_group_registration_if_needed(main_thread, input);
}

/// The focus change steps of input elements, which keep the C++ focus architecture of the fork.
pub(crate) fn focus_change_steps(main_thread: &mut MainThread<'_>, input: NodeRef, has_focus: bool) {
    input_state::focus_change_steps(main_thread, input, has_focus);
}

/// Whether `input`, an input element, is mutable.
pub(crate) fn is_mutable(main_thread: &MainThread<'_>, input: NodeRef) -> bool {
    input_state::is_mutable(main_thread, input, facts(type_state(input)))
}

#[cfg(test)]
mod tests {
    use super::InputStep;

    #[test]
    fn input_step_values_match_cpp() {
        assert_eq!(InputStep::CheckednessChanged as u8, 0);
        assert_eq!(InputStep::BeingActivatedChanged as u8, 2);
        assert_eq!(InputStep::EnsureTextInputParts as u8, 5);
        assert_eq!(InputStep::DropTextInputParts as u8, 19);
        assert_eq!(InputStep::IsInputMethodComposing as u8, 21);
    }
}
