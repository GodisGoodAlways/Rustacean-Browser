/*
 * Copyright (c) 2020, the SerenityOS developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWeb/DOM/Document.h>
#include <LibWeb/DOM/DocumentOrShadowRoot.h>
#include <LibWeb/DOM/ShadowRoot.h>
#include <LibWeb/HTML/CustomElements/CustomElementRegistry.h>

namespace Web::DOM {

GC::Ref<ShadowRoot> ShadowRoot::create(Document& document, Element& host, ShadowRootMode mode)
{
    return static_cast<ShadowRoot&>(*RustFFI::rust_dom_create_shadow_root(&document, &host, mode == ShadowRootMode::Closed));
}

ShadowRoot::ShadowRoot(VtableProbe probe)
    : DocumentFragment(probe)
{
    // NB: libweb_rust reads a shadow root as the ShadowRootPrefix it starts with, and allocates the whole object.
    static_assert(sizeof(ShadowRoot) == sizeof(RustFFI::ShadowRootObject));
    static_assert(offsetof(ShadowRoot, m_shadow_root_core) == offsetof(RustFFI::ShadowRootPrefix, core));
    static_assert(offsetof(ShadowRoot, m_shadow_root_core) >= sizeof(DocumentFragment));
    static_assert(alignof(ShadowRoot) == alignof(RustFFI::ShadowRootObject));
}

GC::Ptr<Element> ShadowRoot::active_element()
{
    return calculate_active_element(*this);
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
