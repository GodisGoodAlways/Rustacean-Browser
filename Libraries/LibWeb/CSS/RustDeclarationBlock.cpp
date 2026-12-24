/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWeb/CSS/Parser/RustSyntaxParsing.h>
#include <LibWeb/CSS/RustDeclarationBlock.h>
#include <LibWeb/CSS/StyleValues/StyleValue.h>

namespace Web::CSS {

using namespace Parser::ValueParserFFI;

static FfiDeclaredProperty property_view(PropertyID property_id, StyleValue const& value, Important important, Utf16View name = {})
{
    return {
        .property_id = to_underlying(property_id),
        .important = important == Important::Yes,
        .value = value.rust_style_value_data(),
        .name = Parser::ffi_utf16_view(name),
    };
}

static StyleProperty wrap_property(FfiDeclaredProperty const& property)
{
    NonnullRefPtr<StyleValue const> value { StyleValue::adopt_rust_style_value_data(StyleValueFFI::rust_style_value_retain(static_cast<StyleValueFFI::StyleValueData const*>(property.value))) };
    return { property.important ? Important::Yes : Important::No, static_cast<PropertyID>(property.property_id), move(value) };
}

RustDeclarationBlockSnapshot::RustDeclarationBlockSnapshot(DeclarationBlockHeader const* data)
    : m_data(data)
{
    VERIFY(m_data);
}

RustDeclarationBlockSnapshot::~RustDeclarationBlockSnapshot()
{
    if (m_data)
        rust_declaration_data_release(m_data);
}

RustDeclarationBlockSnapshot::RustDeclarationBlockSnapshot(RustDeclarationBlockSnapshot&& other)
    : m_data(exchange(other.m_data, nullptr))
{
}

RustDeclarationBlockSnapshot& RustDeclarationBlockSnapshot::operator=(RustDeclarationBlockSnapshot&& other)
{
    RustDeclarationBlockSnapshot moved(move(other));
    swap(m_data, moved.m_data);
    return *this;
}

RustDeclarationBlock::RustDeclarationBlock(Vector<StyleProperty> properties, OrderedHashMap<Utf16FlyString, StyleProperty> custom_properties)
{
    Vector<FfiDeclaredProperty> property_views;
    Vector<FfiDeclaredProperty> custom_property_views;
    for (auto const& property : properties)
        property_views.append(property_view(property.property_id, *property.value, property.important));
    for (auto const& property : custom_properties)
        custom_property_views.append(property_view(property.value.property_id, *property.value.value, property.value.important, property.key));
    m_block = rust_declaration_block_create(property_views.data(), property_views.size(), custom_property_views.data(), custom_property_views.size());
}

RustDeclarationBlock::RustDeclarationBlock(DeclarationBlock* block)
    : m_block(block)
{
    VERIFY(m_block);
}

RustDeclarationBlock::~RustDeclarationBlock()
{
    rust_declaration_block_destroy(m_block);
}

RustDeclarationBlock::RustDeclarationBlock(RustDeclarationBlock&& other)
    : m_block(exchange(other.m_block, nullptr))
{
}

RustDeclarationBlock& RustDeclarationBlock::operator=(RustDeclarationBlock&& other)
{
    RustDeclarationBlock moved(move(other));
    swap(m_block, moved.m_block);
    return *this;
}

Parser::ValueParserFFI::DeclarationBlock* RustDeclarationBlock::leak_handle() &&
{
    return exchange(m_block, nullptr);
}

RustDeclarationBlock RustDeclarationBlock::share() const
{
    return RustDeclarationBlock { rust_declaration_block_share(m_block) };
}

Utf16String RustDeclarationBlock::serialized() const
{
    return Utf16String::adopt_raw(rust_declaration_block_serialize(m_block));
}

Vector<StyleProperty> RustDeclarationBlock::properties() const
{
    Vector<StyleProperty> properties;
    rust_declaration_block_visit(m_block, &properties, [](void* context, FfiDeclaredProperty const* property) {
        if (property->name.length == 0)
            static_cast<Vector<StyleProperty>*>(context)->append(wrap_property(*property));
    });
    return properties;
}

OrderedHashMap<Utf16FlyString, StyleProperty> RustDeclarationBlock::custom_properties() const
{
    OrderedHashMap<Utf16FlyString, StyleProperty> custom_properties;
    rust_declaration_block_visit(m_block, &custom_properties, [](void* context, FfiDeclaredProperty const* property) {
        if (property->name.length != 0)
            static_cast<OrderedHashMap<Utf16FlyString, StyleProperty>*>(context)->set(Utf16FlyString::from_utf16({ reinterpret_cast<char16_t const*>(property->name.utf16), property->name.length }), wrap_property(*property));
    });
    return custom_properties;
}

}
