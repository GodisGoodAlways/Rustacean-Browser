/*
 * Copyright (c) 2022-2023, Linus Groh <linusg@serenityos.org>
 * Copyright (c) 2022, Kenneth Myhra <kennethmyhra@serenityos.org>
 * Copyright (c) 2022, Luke Wilde <lukew@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/AllOf.h>
#include <LibHTTP/HeaderList.h>
#include <LibHTTP/RustFFI.h>
#include <LibHTTP/RustInterop.h>

namespace HTTP {

static void append_byte_string_from_ffi(void* ctx, ReadonlyBytes bytes)
{
    static_cast<Vector<ByteString>*>(ctx)->append(ByteString { bytes });
}

static void append_string_from_ffi(void* ctx, ReadonlyBytes bytes)
{
    static_cast<Vector<String>*>(ctx)->append(String::from_utf8_without_validation(bytes));
}

NonnullRefPtr<HeaderList const> HeaderList::with_normalized_values() const
{
    if (all_of(m_headers, [](auto const& header) { return is_header_value(header.value); }))
        return *this;

    auto normalized_headers = create();
    for (auto const& header : m_headers)
        normalized_headers->append_with_normalized_name({ header.name, normalize_header_value(header.value) });
    return normalized_headers;
}

NonnullRefPtr<HeaderList> HeaderList::create(Vector<Header> headers)
{
    return adopt_ref(*new HeaderList { move(headers) });
}

HeaderList::HeaderList(Vector<Header> headers)
    : m_headers(move(headers))
{
}

// https://fetch.spec.whatwg.org/#header-list-contains
bool HeaderList::contains(StringView name) const
{
    return FFI::http_header_list_contains(lend_to_ffi(m_headers).span(), name.bytes());
}

// https://fetch.spec.whatwg.org/#concept-header-list-get
Optional<ByteString> HeaderList::get(StringView name) const
{
    ByteString value;
    if (!FFI::http_header_list_get(lend_to_ffi(m_headers).span(), name.bytes(), &value, [](void* ctx, ReadonlyBytes bytes) {
            *static_cast<ByteString*>(ctx) = ByteString { bytes };
        }))
        return {};
    return value;
}

// https://fetch.spec.whatwg.org/#concept-header-list-get-decode-split
Optional<Vector<String>> HeaderList::get_decode_and_split(StringView name) const
{
    Vector<String> values;
    if (!FFI::http_header_list_get_decode_and_split(lend_to_ffi(m_headers).span(), name.bytes(), &values, append_string_from_ffi))
        return {};
    return values;
}

// https://fetch.spec.whatwg.org/#concept-header-list-get-structured-header
template<StructuredFields::FieldType T>
Optional<T> HeaderList::get_structured_field_value(StringView name) const
{
    // 1. Assert: type is one of "dictionary", "list", or "item".
    // NB: FieldType constrains T to these.

    // 2. Let value be the result of getting name from list.
    auto value = get(name);

    // 3. If value is null, then return null.
    if (!value.has_value())
        return {};

    // 4. Let result be the result of parsing structured fields with input_string set to value and header_type set to
    //    type.
    auto result = StructuredFields::parse<T>(*value);

    // 5. If parsing failed, then return null.
    if (result.is_error())
        return {};

    // 6. Return result.
    return result.release_value();
}

template Optional<StructuredFields::List> HeaderList::get_structured_field_value(StringView) const;
template Optional<StructuredFields::Dictionary> HeaderList::get_structured_field_value(StringView) const;
template Optional<StructuredFields::Item> HeaderList::get_structured_field_value(StringView) const;

// https://fetch.spec.whatwg.org/#concept-header-list-append
void HeaderList::append(Header header)
{
    FFI::http_header_list_append_name(lend_to_ffi(m_headers).span(), header.name.bytes(), &header.name, [](void* ctx, ReadonlyBytes bytes) {
        *static_cast<ByteString*>(ctx) = ByteString { bytes };
    });
    m_headers.append(move(header));
}

// https://fetch.spec.whatwg.org/#concept-header-list-delete
void HeaderList::delete_(StringView name)
{
    // To delete a header name name from a header list list, remove all headers whose name is a byte-case-insensitive
    // match for name from list.
    m_headers.remove_all_matching([&](auto const& header) {
        return header.name.equals_ignoring_ascii_case(name);
    });
}

// https://fetch.spec.whatwg.org/#concept-header-list-set
void HeaderList::set(Header header)
{
    // 1. If list contains name, then set the value of the first such header to value and remove the others.
    auto it = m_headers.find_if([&](auto const& existing_header) {
        return existing_header.name.equals_ignoring_ascii_case(header.name);
    });

    if (it != m_headers.end()) {
        it->value = move(header.value);

        size_t i = 0;
        m_headers.remove_all_matching([&](auto const& existing_header) {
            if (i++ <= it.index())
                return false;

            return existing_header.name.equals_ignoring_ascii_case(it->name);
        });
    }
    // 2. Otherwise, append header (name, value) to list.
    else {
        append(move(header));
    }
}

// https://fetch.spec.whatwg.org/#concept-header-list-combine
void HeaderList::combine(Header header)
{
    // 1. If list contains name, then set the value of the first such header to its value, followed by 0x2C 0x20,
    //    followed by value.
    auto matching_header = m_headers.first_matching([&](auto const& existing_header) {
        return existing_header.name.equals_ignoring_ascii_case(header.name);
    });

    if (matching_header.has_value()) {
        ByteString combined;
        FFI::http_header_list_combine_value(matching_header->value.bytes(), header.value.bytes(), &combined, [](void* ctx, ReadonlyBytes bytes) {
            *static_cast<ByteString*>(ctx) = ByteString { bytes };
        });
        matching_header->value = move(combined);
    }
    // 2. Otherwise, append (name, value) to list.
    else {
        append(move(header));
    }
}

// https://fetch.spec.whatwg.org/#concept-header-list-sort-and-combine
Vector<Header> HeaderList::sort_and_combine() const
{
    Vector<Header> headers;
    FFI::http_header_list_sort_and_combine(lend_to_ffi(m_headers).span(), &headers, [](void* ctx, ReadonlyBytes name, ReadonlyBytes value) {
        static_cast<Vector<Header>*>(ctx)->empend(ByteString { name }, ByteString { value });
    });
    return headers;
}

// https://fetch.spec.whatwg.org/#extract-header-list-values
Variant<Empty, Vector<ByteString>, HeaderList::ExtractHeaderParseFailure> HeaderList::extract_header_list_values(StringView name) const
{
    Vector<ByteString> values;
    switch (FFI::http_header_list_extract_header_list_values(lend_to_ffi(m_headers).span(), name.bytes(), &values, append_byte_string_from_ffi)) {
    case FFI::FfiExtraction::Null:
        return Empty {};
    case FFI::FfiExtraction::Value:
        return values;
    case FFI::FfiExtraction::Failure:
        return ExtractHeaderParseFailure {};
    }
    VERIFY_NOT_REACHED();
}

// https://fetch.spec.whatwg.org/#header-list-extract-a-length
Variant<Empty, u64, HeaderList::ExtractLengthFailure> HeaderList::extract_length() const
{
    auto extracted = FFI::http_header_list_extract_length(lend_to_ffi(m_headers).span());
    switch (extracted.extraction) {
    case FFI::FfiExtraction::Null:
        return Empty {};
    case FFI::FfiExtraction::Value:
        return extracted.length;
    case FFI::FfiExtraction::Failure:
        return ExtractLengthFailure {};
    }
    VERIFY_NOT_REACHED();
}

// https://wicg.github.io/background-fetch/#extract-content-range-values
Variant<HeaderList::ContentRangeValues, HeaderList::ExtractContentRangeFailure> HeaderList::extract_content_range_values() const
{
    auto values = FFI::http_header_list_extract_content_range_values(lend_to_ffi(m_headers).span());
    if (!values.is_valid)
        return ExtractContentRangeFailure {};
    return ContentRangeValues {
        .first_byte_pos = values.first_byte_pos,
        .last_byte_pos = values.last_byte_pos,
        .complete_length = values.has_complete_length ? Optional<u64> { values.complete_length } : Optional<u64> {},
    };
}

// Non-standard
Vector<ByteString> HeaderList::unique_names() const
{
    Vector<ByteString> header_names;
    FFI::http_header_list_unique_names(lend_to_ffi(m_headers).span(), &header_names, append_byte_string_from_ffi);
    return header_names;
}

}
