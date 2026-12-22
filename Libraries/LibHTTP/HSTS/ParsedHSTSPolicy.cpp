/*
 * Copyright (c) 2026, Luke Wilde <luke@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibHTTP/HSTS/ParsedHSTSPolicy.h>
#include <LibHTTP/RustFFI.h>
#include <LibIPC/Decoder.h>
#include <LibIPC/Encoder.h>

namespace HTTP::HSTS {

// https://www.rfc-editor.org/rfc/rfc6797#section-6.1
Optional<ParsedHSTSPolicy> parse_header(StringView header_value)
{
    auto policy = FFI::http_parse_hsts_header(header_value.bytes());
    if (!policy.has_value)
        return {};
    return ParsedHSTSPolicy {
        .max_age = AK::Duration::from_seconds(policy.max_age_seconds),
        .include_sub_domains = policy.include_sub_domains,
    };
}

}

template<>
ErrorOr<void> IPC::encode(Encoder& encoder, HTTP::HSTS::ParsedHSTSPolicy const& policy)
{
    TRY(encoder.encode(policy.max_age));
    TRY(encoder.encode(policy.include_sub_domains));
    return {};
}

template<>
ErrorOr<HTTP::HSTS::ParsedHSTSPolicy> IPC::decode(Decoder& decoder)
{
    auto max_age = TRY(decoder.decode<AK::Duration>());
    auto include_sub_domains = TRY(decoder.decode<bool>());
    return HTTP::HSTS::ParsedHSTSPolicy { max_age, include_sub_domains };
}
