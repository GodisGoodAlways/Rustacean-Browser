/*
 * Copyright (c) 2022, Linus Groh <linusg@serenityos.org>
 * Copyright (c) 2022, Kenneth Myhra <kennethmyhra@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibHTTP/Method.h>
#include <LibHTTP/RustFFI.h>

namespace HTTP {

// https://fetch.spec.whatwg.org/#concept-method
bool is_method(StringView method)
{
    return FFI::http_is_method(method.bytes());
}

// https://fetch.spec.whatwg.org/#cors-safelisted-method
bool is_cors_safelisted_method(StringView method)
{
    return FFI::http_is_cors_safelisted_method(method.bytes());
}

// https://fetch.spec.whatwg.org/#forbidden-method
bool is_forbidden_method(StringView method)
{
    return FFI::http_is_forbidden_method(method.bytes());
}

// https://fetch.spec.whatwg.org/#concept-method-normalize
ByteString normalize_method(StringView method)
{
    ByteString result;
    FFI::http_normalize_method(method.bytes(), &result, [](void* ctx, ReadonlyBytes bytes) {
        *static_cast<ByteString*>(ctx) = ByteString { bytes };
    });
    return result;
}

}
