/*
 * Copyright (c) 2020, the SerenityOS developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibGC/Heap.h>
#include <LibWeb/CSS/StyleComputer.h>
#include <LibWeb/CSS/StyleEngineInput.h>
#include <LibWeb/CSS/StyleSheetState.h>
#include <LibWeb/DOM/Document.h>
#include <LibWeb/DOM/DocumentOrShadowRoot.h>
#include <LibWeb/DOM/Event.h>
#include <LibWeb/DOM/ShadowRoot.h>
#include <LibWeb/DOM/Utils.h>
#include <LibWeb/HTML/AttributeNames.h>
#include <LibWeb/HTML/CustomElements/CustomElementRegistry.h>
#include <LibWeb/HTML/HTMLSlotElement.h>
#include <LibWeb/HTML/HTMLTemplateElement.h>
#include <LibWeb/Layout/LayoutRustFFI.h>
#include <LibWeb/Layout/NodeArena.h>
#include <LibWeb/TrustedTypes/RequireTrustedTypesForDirective.h>

namespace Web::DOM {

GC::Ref<ShadowRoot> ShadowRoot::create(Document& document, Element& host, ShadowRootMode mode)
{
    auto& shadow_root = *RustFFI::rust_dom_create_shadow_root(&document, &host, mode == ShadowRootMode::Closed);
    return GC::CellConstructionHook<ShadowRoot>::construct_payload(shadow_root);
}

// NB: libweb_rust made the prefix of the shadow root, with its node document, its host and whether it is closed.
ShadowRoot::ShadowRoot(RustMadePrefix prefix)
    : DocumentFragment(prefix)
{
    // NB: libweb_rust reads a shadow root as the ShadowRootPrefix it starts with.
    static_assert(offsetof(ShadowRoot, m_shadow_root_core) == offsetof(RustFFI::ShadowRootPrefix, core));

    // NB: The fields libweb_rust reads start after all of the base class, where every C++ ABI places them, and not in
    //     its tail padding, where only the Itanium ABI could.
    static_assert(offsetof(ShadowRoot, m_shadow_root_core) >= sizeof(DocumentFragment));
    static_assert(alignof(ShadowRoot) == alignof(RustFFI::ShadowRootObject));
}

ShadowRoot::~ShadowRoot() = default;

void ShadowRoot::finalize()
{
    Base::finalize();
    RustFFI::rust_dom_shadow_root_finalize(this);
}

GC::Ptr<Element> ShadowRoot::active_element()
{
    return calculate_active_element(*this);
}

void ShadowRoot::visit_edges(Visitor& visitor)
{
    Base::visit_edges(visitor);
    m_anchor_name_map.visit_edges(visitor);
    for (auto const& [key, elements] : m_part_element_map) {
        for (auto const& element : elements)
            element.visit(visitor);
    }
}

// https://drafts.csswg.org/css-shadow-1/#shadow-root-part-element-map
ShadowRoot::PartElementMap const& ShadowRoot::part_element_map() const
{
    // FIXME: dom_tree_version() is crude and invalidates more than necessary.
    //        Come up with a smarter way of invalidating this if it turns out to be slow.
    if (m_dom_tree_version_when_calculated_part_element_map != dom_tree_version()) {
        const_cast<ShadowRoot*>(this)->calculate_part_element_map();
        m_dom_tree_version_when_calculated_part_element_map = dom_tree_version();
    }
    return m_part_element_map;
}

// https://drafts.csswg.org/css-shadow-1/#calculate-the-part-element-map
void ShadowRoot::calculate_part_element_map()
{
    // To calculate the part element map of a shadow root, outerRoot:

    m_part_element_map.clear();

    // 1. For each descendant el within outerRoot:
    for_each_in_subtree_of_type<Element>([this](Element const& element) {
        // 1. For each name in el’s part name list, append el to outerRoot’s part element map[name].
        size_t part_count = 0;
        auto const* parts = CSS::StyleEngineFFI::style_engine_element_part_names(&element, &part_count);
        static_assert(sizeof(Utf16FlyString) == sizeof(size_t));
        for (auto const& name : ReadonlySpan<Utf16FlyString> { reinterpret_cast<Utf16FlyString const*>(parts), part_count })
            m_part_element_map.ensure(name).set({ const_cast<Element&>(element), {} });

        // 2. If el is a shadow host itself then let innerRoot be its shadow root.
        if (element.is_shadow_host()) {
            auto inner_root = element.shadow_root();

            // 3. Calculate innerRoot’s part element map.
            auto const& inner_map = inner_root->part_element_map();

            // 4. For each innerName/outerName in el’s forwarded part name list:
            element.for_each_exported_part([&](Utf16View inner_name_view, Utf16View outer_name_view) {
                // 1. If innerName is an ident:
                if (auto it = inner_map.find(inner_name_view); it != inner_map.end()) {
                    // 1. Let innerParts be innerRoot’s part element map[innerName]
                    // 2. Append the elements in innerParts to outerRoot’s part element map[outerName]
                    if (inner_name_view == outer_name_view) {
                        for (auto const& abstract_el : it->value)
                            m_part_element_map.ensure(it->key).set(abstract_el);
                    } else {
                        auto outer_name = Utf16FlyString::from_utf16(outer_name_view);
                        for (auto const& abstract_el : it->value)
                            m_part_element_map.ensure(outer_name).set(abstract_el);
                    }
                }
                // FIXME: 2. If innerName is a pseudo-element name, append innerRoot’s
                //        pseudo-element(s) with that name to outerRoot’s part element map[outerName].
            });
        }

        return TraversalDecision::Continue;
    });
}

// https://dom.spec.whatwg.org/#dom-documentorshadowroot-customelementregistry
GC::Ptr<HTML::CustomElementRegistry> ShadowRoot::custom_element_registry() const
{
    // 1. If this is a document, then return this’s custom element registry.
    // NB: Impossible.

    // 2. Assert: this is a ShadowRoot node.
    // 3. Return this’s custom element registry.
    return m_shadow_root_core.custom_element_registry;
}

}
