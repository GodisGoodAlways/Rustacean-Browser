/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use crate::css::css_tokenizer::TokenizerInput;
use crate::css::declaration_block::{DeclarationBlock, SharedDeclarationBlock};
use crate::css::selector_parser::{
    RustParsedSelectorList, SelectorParsingMode, SelectorType, StyleNestingParent, parse_selector_list,
};
use std::cell::RefCell;

pub struct StyleRule {
    selectors: RefCell<RustParsedSelectorList>,
    pub declarations: DeclarationBlock,
}

impl StyleRule {
    pub fn new(selectors: RustParsedSelectorList, declarations: SharedDeclarationBlock) -> Self {
        Self {
            selectors: RefCell::new(selectors),
            declarations: DeclarationBlock::new(declarations),
        }
    }

    pub fn selectors(&self) -> RustParsedSelectorList {
        self.selectors.borrow().clone()
    }

    /// The selectors, which live until they are next replaced.
    pub(crate) fn selectors_pointer(&self) -> *const RustParsedSelectorList {
        self.selectors.as_ptr()
    }

    pub fn replace_selectors(&self, selectors: RustParsedSelectorList) {
        *self.selectors.borrow_mut() = selectors;
    }

    pub fn set_selector_text(
        &self,
        input: TokenizerInput<'_>,
        namespaces: &[TokenizerInput<'_>],
        declarations: crate::css::selector_arena::NamespaceDeclarations,
        nesting_parent: StyleNestingParent,
    ) -> bool {
        let selector_type = if nesting_parent == StyleNestingParent::None {
            SelectorType::Standalone
        } else {
            SelectorType::Relative
        };
        let Ok(selectors) = parse_selector_list(input, namespaces, selector_type, SelectorParsingMode::Standard) else {
            return false;
        };
        *self.selectors.borrow_mut() = selectors
            .adapt_for_nesting(nesting_parent)
            .into_list_declaring(nesting_parent, declarations);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::parser::syntax_parser::parse_shared_stylesheet;
    use crate::css::parser::value_parser::ParseContext;
    use crate::css::rule::NativeRuleList;
    use std::rc::Rc;

    fn rules(source: &str) -> Rc<NativeRuleList> {
        let units: Vec<_> = source.encode_utf16().collect();
        let source = crate::css::css_tokenizer::TokenizerInput::Utf16(&units);
        // All context fields are booleans, integers, or nullable pointers.
        let context = ParseContext::default();
        let parsed = parse_shared_stylesheet(source, Some(&context));
        crate::css::rule::NativeRuleList::from_parsed(parsed)
    }

    #[test]
    fn retained_rules_share_mutation_without_changing_parsed_snapshots() {
        use crate::css::property_metadata::property_id;
        let rules = rules(".文字 { width: 13px; height: 19px; }");
        let rule = &rules.rule_at(0);
        let style = rule.style_rule();
        let snapshot = style.declarations.data();
        let fork = StyleRule::new(style.selectors(), style.declarations.data());
        assert!(style.declarations.is_immutable());
        assert!(fork.declarations.is_immutable());
        let retained_rule = Rc::clone(rule);
        let retained = retained_rule.style_rule();
        assert!(std::ptr::eq(style, retained));
        let declarations = retained.declarations.clone();
        assert!(declarations.remove(property_id::WIDTH));
        assert!(
            !style
                .declarations
                .data()
                .properties()
                .iter()
                .any(|property| property.property_id == property_id::WIDTH)
        );
        assert!(SharedDeclarationBlock::ptr_eq(&fork.declarations.data(), &snapshot));
        assert!(
            snapshot
                .properties()
                .iter()
                .any(|property| property.property_id == property_id::WIDTH)
        );
        let selectors: Vec<_> = ".編集".encode_utf16().collect();
        assert!(retained.set_selector_text(
            TokenizerInput::Utf16(&selectors),
            &[],
            Default::default(),
            StyleNestingParent::None
        ));
        assert!(style.selectors().is_same_list(&retained.selectors()));
        assert!(!style.selectors().is_same_list(&fork.selectors()));
    }
}
