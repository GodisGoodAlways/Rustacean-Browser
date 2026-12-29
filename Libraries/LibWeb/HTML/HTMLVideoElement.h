/*
 * Copyright (c) 2020, the SerenityOS developers.
 * Copyright (c) 2026, Gregory Bertilson <gregory@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/DOM/Document.h>
#include <LibWeb/HTML/HTMLMediaElement.h>

namespace Web::HTML {

class HTMLVideoElement final : public HTMLMediaElement {
    WEB_WRAPPABLE(HTMLVideoElement, HTMLMediaElement);
    friend struct DOM::RustElementObjectHooks;

private:
    explicit HTMLVideoElement(DOM::VtableProbe probe)
        : HTMLMediaElement(probe)
    {
    }
    virtual ~HTMLVideoElement() override = default;

public:
    virtual void adopted_from(DOM::Document& old_document) override
    {
        Base::adopted_from(old_document);
        DOM::RustFFI::rust_dom_run_class_adopting_steps(this, &old_document);
    }
};

}

#include <LibWeb/HTML/HTMLVideoElementInlines.h>
