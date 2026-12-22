/*
 * Copyright (c) 2025, Luke Wilde <luke@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWebCommon/ContentSecurityPolicy/Directives/SourceExpression.h>
#include <LibWebCommon/RustFFI.h>

namespace Web::ContentSecurityPolicy::Directives {

static FFI::FfiSourceExpressionInput input_from_utf16(Utf16View string)
{
    if (string.has_ascii_storage())
        return { string.ascii_bytes().data(), nullptr, nullptr, string.length_in_code_units() };
    if (string.has_latin1_storage())
        return { nullptr, string.latin1_span().data(), nullptr, string.length_in_code_units() };
    return { nullptr, nullptr, reinterpret_cast<u16 const*>(string.utf16_span().data()), string.length_in_code_units() };
}

// https://w3c.github.io/webappsec-csp/#source-expressions
Optional<SourceExpressionParseResult> parse_source_expression(Production production, Utf16View input)
{
    auto result = FFI::web_common_parse_source_expression(static_cast<FFI::Production>(production), input_from_utf16(input));
    if (!result.is_valid)
        return {};

    auto optional_view = [&](FFI::FfiOptionalSpan span) -> Optional<Utf16View> {
        if (!span.has_value)
            return {};
        return input.substring_view(span.offset, span.length);
    };

    return SourceExpressionParseResult {
        .scheme_part = optional_view(result.scheme_part),
        .host_part = optional_view(result.host_part),
        .port_part = optional_view(result.port_part),
        .path_part = optional_view(result.path_part),
        .keyword_source = optional_view(result.keyword_source),
        .base64_value = optional_view(result.base64_value),
        .hash_algorithm = optional_view(result.hash_algorithm),
    };
}

}
