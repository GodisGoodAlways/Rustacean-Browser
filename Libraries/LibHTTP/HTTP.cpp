/*
 * Copyright (c) 2022, Luke Wilde <lukew@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/GenericLexer.h>
#include <LibHTTP/HTTP.h>
#include <LibHTTP/RustFFI.h>

namespace HTTP {

// https://www.rfc-editor.org/rfc/rfc7230#section-3.2.6
bool is_token(StringView value)
{
    return FFI::http_is_token(value.bytes());
}

// https://fetch.spec.whatwg.org/#collect-an-http-quoted-string
String collect_an_http_quoted_string(GenericLexer& lexer, HttpQuotedStringExtractValue extract_value)
{
    String result;
    size_t end = lexer.tell();
    FFI::http_collect_an_http_quoted_string(lexer.input().bytes(), lexer.tell(), extract_value == HttpQuotedStringExtractValue::Yes, &result, [](void* ctx, ReadonlyBytes bytes) {
        *static_cast<String*>(ctx) = String::from_utf8_without_validation(bytes);
    }, &end);
    VERIFY(end >= lexer.tell());
    lexer.ignore(end - lexer.tell());
    return result;
}

}
