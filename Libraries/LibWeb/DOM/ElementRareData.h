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

};

}
