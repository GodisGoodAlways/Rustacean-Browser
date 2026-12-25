/*
 * Copyright (c) 2018-2020, Andreas Kling <andreas@ladybird.org>
 * Copyright (c) 2021-2026, Sam Atkins <sam@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWeb/CSS/CSSStyleRule.h>

namespace Web::CSS {

RustDeclarationBlock CSSStyleRule::declaration() const
{
    return RustDeclarationBlock { Parser::ValueParserFFI::rust_rule_declarations(native_rule().handle()) };
}

}
