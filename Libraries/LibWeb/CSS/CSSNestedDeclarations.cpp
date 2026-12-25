/*
 * Copyright (c) 2024-2026, Sam Atkins <sam@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWeb/CSS/CSSNestedDeclarations.h>

namespace Web::CSS {

RustDeclarationBlock CSSNestedDeclarations::declaration() const
{
    return RustDeclarationBlock { Parser::ValueParserFFI::rust_declaration_block_retain(native_rule().payload().declarations) };
}

}
