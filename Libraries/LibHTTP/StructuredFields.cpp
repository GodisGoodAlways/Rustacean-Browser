/*
 * Copyright (c) 2026, Shannon Booth <shannon@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Optional.h>
#include <LibHTTP/RustFFI.h>
#include <LibHTTP/StructuredFields.h>

namespace HTTP::StructuredFields {

static ErrorOr<BareItem> bare_item_from_ffi(FFI::FfiStructuredFieldBareItem const& bare_item)
{
    switch (bare_item.kind) {
    case FFI::FfiStructuredFieldBareItemKind::Integer:
        return BareItem { bare_item.integer };
    case FFI::FfiStructuredFieldBareItemKind::Decimal:
        return BareItem { bare_item.decimal };
    case FFI::FfiStructuredFieldBareItemKind::String:
        return BareItem { ByteString { bare_item.bytes } };
    case FFI::FfiStructuredFieldBareItemKind::Token:
        return BareItem { Token { ByteString { bare_item.bytes } } };
    case FFI::FfiStructuredFieldBareItemKind::ByteSequence:
        return BareItem { TRY(ByteBuffer::copy(bare_item.bytes)) };
    case FFI::FfiStructuredFieldBareItemKind::Boolean:
        return BareItem { bare_item.integer != 0 };
    case FFI::FfiStructuredFieldBareItemKind::Date:
        return BareItem { Date { bare_item.integer } };
    case FFI::FfiStructuredFieldBareItemKind::DisplayString:
        return BareItem { DisplayString { String::from_utf8_without_validation(bare_item.bytes) } };
    }
    VERIFY_NOT_REACHED();
}

static ErrorOr<Parameters> parameters_from_ffi(FFI::FfiStructuredField const& field, size_t start, size_t length)
{
    Parameters parameters;
    for (size_t i = 0; i < length; ++i) {
        auto const& parameter = field.parameters.data()[start + i];
        TRY(parameters.try_set(ByteString { parameter.key }, TRY(bare_item_from_ffi(parameter.value))));
    }
    return parameters;
}

static ErrorOr<Item> item_from_ffi(FFI::FfiStructuredField const& field, FFI::FfiStructuredFieldItem const& item)
{
    return Item {
        TRY(bare_item_from_ffi(item.bare_item)),
        TRY(parameters_from_ffi(field, item.parameters_start, item.parameters_length)),
    };
}

static ErrorOr<ItemOrInnerList> member_from_ffi(FFI::FfiStructuredField const& field, FFI::FfiStructuredFieldMember const& member)
{
    if (!member.is_inner_list)
        return ItemOrInnerList { TRY(item_from_ffi(field, field.items.data()[member.index])) };

    auto const& inner_list_from_ffi = field.inner_lists.data()[member.index];
    InnerList inner_list;
    for (size_t i = 0; i < inner_list_from_ffi.items_length; ++i)
        inner_list.items.append(TRY(item_from_ffi(field, field.items.data()[inner_list_from_ffi.items_start + i])));
    inner_list.parameters = TRY(parameters_from_ffi(field, inner_list_from_ffi.parameters_start, inner_list_from_ffi.parameters_length));
    return ItemOrInnerList { move(inner_list) };
}

// https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-structured-fields
template<FieldType T>
ErrorOr<T> parse(StringView input_bytes)
{
    constexpr auto field_type = [] {
        if constexpr (IsSame<T, List>)
            return FFI::FfiStructuredFieldType::List;
        else if constexpr (IsSame<T, Dictionary>)
            return FFI::FfiStructuredFieldType::Dictionary;
        else
            return FFI::FfiStructuredFieldType::Item;
    }();

    Optional<ErrorOr<T>> result;
    auto succeeded = FFI::http_parse_structured_field(input_bytes.bytes(), field_type, &result, [](void* ctx, FFI::FfiStructuredField const* field) {
        auto* output = static_cast<Optional<ErrorOr<T>>*>(ctx);
        *output = [&]() -> ErrorOr<T> {
            if constexpr (IsSame<T, Item>) {
                return item_from_ffi(*field, field->item);
            } else if constexpr (IsSame<T, List>) {
                List list;
                for (size_t i = 0; i < field->members.size(); ++i)
                    list.append(TRY(member_from_ffi(*field, field->members.data()[i])));
                return list;
            } else {
                Dictionary dictionary;
                for (size_t i = 0; i < field->dictionary_entries.size(); ++i) {
                    auto const& entry = field->dictionary_entries.data()[i];
                    TRY(dictionary.try_set(ByteString { entry.key }, TRY(member_from_ffi(*field, entry.member))));
                }
                return dictionary;
            }
        }();
    });

    if (!succeeded || !result.has_value())
        return Error::from_string_literal("Structured field parse error");
    return result.release_value();
}

template ErrorOr<List> parse(StringView);
template ErrorOr<Dictionary> parse(StringView);
template ErrorOr<Item> parse(StringView);

}
