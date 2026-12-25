/*
 * Copyright (c) 2018-2020, Andreas Kling <andreas@ladybird.org>
 * Copyright (c) 2021, the SerenityOS developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/Bindings/CSSStyleRule.h>
#include <LibWeb/CSS/CSSGroupingRule.h>
#include <LibWeb/CSS/RustDeclarationBlock.h>

namespace Web::CSS {

class CSSStyleRule final : public CSSGroupingRule {
    WEB_RUST_INTERFACE(CSSStyleRule, css_style_rule)

public:
    RustDeclarationBlock declaration() const;
};

template<>
inline bool CSSRule::fast_is<CSSStyleRule>() const { return type() == CSSRule::Type::Style; }

}
