/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/DOM/Element.h>

namespace Web::DOM {

struct Element::RareData : Node::RareData {
    AK_ALLOC_WITH_KMALLOC;

    virtual ~RareData() override;
    virtual void visit_edges(Cell::Visitor&) override;

    // NB: libweb_rust defines this, and reads and writes it in place, see Rust/src/dom/element_core.rs.
    RustFFI::ElementRareCore core {};

    // NB: Elements with only a class list need no additional allocation.
    struct AdditionalData {
        AK_ALLOC_WITH_KMALLOC;

        // The presentational hints the element last published to its style engine, which only elements whose
        // attributes map to hints have.
        Vector<CSS::PresentationalHint> published_presentational_hint_properties;
    };
    OwnPtr<AdditionalData> additional_data;

    AdditionalData& ensure_additional_data()
    {
        if (!additional_data)
            additional_data = make<AdditionalData>();
        return *additional_data;
    }

    // https://w3c.github.io/webappsec-csp/#is-element-nonceable
    // AD-HOC: We need to know the element had a duplicate attribute when it was created from the HTML parser.
    //         However, there currently isn't any specified way to do this, so we store a flag on the token, which is
    //         then passed down to here. This is used by Content Security Policy to disable the nonce attribute if this
    //         flag is set.
    bool had_duplicate_attribute_during_tokenization { false };
};

}
