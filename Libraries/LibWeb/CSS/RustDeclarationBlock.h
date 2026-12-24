/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/HashMap.h>
#include <AK/Noncopyable.h>
#include <AK/Utf16FlyString.h>
#include <AK/Utf16String.h>
#include <AK/Vector.h>
#include <LibWeb/CSS/StyleProperty.h>
#include <LibWeb/ValueParserRustFFI.h>

namespace Web::CSS {

// A read-only reference to a declaration block. The cascade never needs a live CSSOM owner.
class WEB_API RustDeclarationBlockSnapshot {
    AK_MAKE_NONCOPYABLE(RustDeclarationBlockSnapshot);

public:
    explicit RustDeclarationBlockSnapshot(Parser::ValueParserFFI::DeclarationBlockHeader const*);
    ~RustDeclarationBlockSnapshot();
    RustDeclarationBlockSnapshot(RustDeclarationBlockSnapshot&&);
    RustDeclarationBlockSnapshot& operator=(RustDeclarationBlockSnapshot&&);

    Parser::ValueParserFFI::DeclarationBlockHeader const* data() const { return m_data; }

private:
    Parser::ValueParserFFI::DeclarationBlockHeader const* m_data;
};

// An owner of declarations that live in Rust.
class WEB_API RustDeclarationBlock {
    AK_MAKE_NONCOPYABLE(RustDeclarationBlock);

public:
    RustDeclarationBlock(Vector<StyleProperty>, OrderedHashMap<Utf16FlyString, StyleProperty>);
    explicit RustDeclarationBlock(Parser::ValueParserFFI::DeclarationBlock*);
    ~RustDeclarationBlock();

    RustDeclarationBlock(RustDeclarationBlock&&);
    RustDeclarationBlock& operator=(RustDeclarationBlock&&);
    // Fork an independent copy-on-write owner of the current immutable data.
    RustDeclarationBlock share() const;
    Utf16String serialized() const;
    Vector<StyleProperty> properties() const;
    OrderedHashMap<Utf16FlyString, StyleProperty> custom_properties() const;
    Parser::ValueParserFFI::DeclarationBlock const* handle() const { return m_block; }
    // Hands the block to the caller, who destroys it with rust_declaration_block_destroy().
    [[nodiscard]] Parser::ValueParserFFI::DeclarationBlock* leak_handle() &&;

private:
    Parser::ValueParserFFI::DeclarationBlock* m_block;
};

}
