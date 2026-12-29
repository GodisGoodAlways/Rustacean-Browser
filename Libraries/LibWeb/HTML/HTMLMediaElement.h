/*
 * Copyright (c) 2020, the SerenityOS developers.
 * Copyright (c) 2023-2026, Tim Flynn <trflynn89@ladybird.org>
 * Copyright (c) 2025-2026, Gregory Bertilson <gregory@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/HTML/HTMLElement.h>

namespace Web::HTML {

class HTMLMediaElement : public HTMLElement {
    WEB_WRAPPABLE(HTMLMediaElement, HTMLElement);
    friend struct DOM::RustElementObjectHooks;

protected:
    explicit HTMLMediaElement(DOM::VtableProbe probe)
        : HTMLElement(probe)
    {
    }
    virtual ~HTMLMediaElement() override = default;
};

}

#include <LibWeb/HTML/HTMLMediaElementInlines.h>
