/*
 * Copyright (c) 2022, Tobias Christiansen <tobyase@serenityos.org>
 * Copyright (c) 2023-2026, Tim Flynn <trflynn89@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibHTTP/Cookie/Cookie.h>
#include <LibHTTP/RustFFI.h>
#include <LibIPC/Decoder.h>
#include <LibIPC/Encoder.h>
#include <LibURL/PublicSuffixData.h>
#include <LibURL/URL.h>

namespace HTTP::Cookie {

static String time_to_string(UnixDateTime const& time)
{
    return MUST(time.to_string("%Y-%m-%d %H:%M:%S %Z"sv));
}

String Cookie::creation_time_to_string() const
{
    return time_to_string(creation_time);
}

String Cookie::last_access_time_to_string() const
{
    return time_to_string(last_access_time);
}

String Cookie::expiry_time_to_string() const
{
    return time_to_string(expiry_time);
}

StringView same_site_to_string(SameSite same_site)
{
    ReadonlyBytes result;
    FFI::http_same_site_to_string(same_site, &result, [](void* ctx, ReadonlyBytes bytes) {
        *static_cast<ReadonlyBytes*>(ctx) = bytes;
    });
    return { reinterpret_cast<char const*>(result.data()), result.size() };
}

SameSite same_site_from_string(StringView same_site_mode)
{
    return FFI::http_same_site_from_string(same_site_mode.bytes());
}

// https://datatracker.ietf.org/doc/html/draft-ietf-httpbis-rfc6265bis-22#section-5.1.2
Optional<String> canonicalize_domain(URL::URL const& url)
{
    if (!url.host().has_value())
        return {};

    // 1. Convert the host name to a sequence of individual domain name labels.
    // 2. All labels must be one of U-label, A-label, or Non-Reserved LDH (NR-LDH) label (see Section 2.3.1 of [RFC5890]).
    //    If any label is not one of these then abort this algorithm and fail to canonicalize the host name.
    // 3. Convert each U-label to an A-label (see Section 2.3.2.1 of [RFC5890]).
    // 4. If any label is a Fake A-label then abort this algorithm and fail to canonicalize the host name.
    // 5. Concatenate the resulting labels, separated by a %x2E (".") character.
    // FIXME: Implement the above conversions.

    String domain;
    auto ok = FFI::http_cookie_canonicalize_domain(url.serialized_host().bytes(), &domain, [](void* ctx, ReadonlyBytes bytes) {
        *static_cast<String*>(ctx) = String::from_utf8_without_validation(bytes);
    });
    VERIFY(ok);
    return domain;
}

// https://datatracker.ietf.org/doc/html/draft-ietf-httpbis-rfc6265bis-22#section-5.1.3
bool domain_matches(StringView string, StringView domain_string)
{
    return FFI::http_cookie_domain_matches(string.bytes(), domain_string.bytes());
}

// https://datatracker.ietf.org/doc/html/draft-ietf-httpbis-rfc6265bis-22#section-5.1.4-3
bool path_matches(StringView request_path, StringView cookie_path)
{
    return FFI::http_cookie_path_matches(request_path.bytes(), cookie_path.bytes());
}

// https://datatracker.ietf.org/doc/html/draft-ietf-httpbis-rfc6265bis-22#section-5.1.4-1
String default_path(URL::URL const& url)
{
    auto uri_path = url.serialize_path();
    auto default_path_length = FFI::http_cookie_default_path_length(uri_path.bytes());
    if (default_path_length == 0)
        return "/"_string;
    return MUST(String::from_utf8(uri_path.substring_view(0, default_path_length)));
}

static bool cookie_domain_is_public_suffix(void*, ReadonlyBytes domain)
{
    return URL::PublicSuffixData::is_matching_public_suffix(
        StringView { reinterpret_cast<char const*>(domain.data()), domain.size() }, URL::PublicSuffixData::IncludeStarRule::Yes);
}

// https://datatracker.ietf.org/doc/html/draft-ietf-httpbis-rfc6265bis-22#section-5.8.3
bool denotes_secure_connection(URL::URL const& url)
{
    bool host_is_loopback_or_localhost = url.host().has_value() && url.host()->is_loopback_or_localhost();
    return FFI::http_cookie_denotes_secure_connection(url.scheme().bytes(), host_is_loopback_or_localhost);
}

bool cookie_matches_url(Cookie const& cookie, URL::URL const& url, String const& retrieval_host_canonical, Source source, SameSiteContext same_site_context)
{
    auto url_path = url.serialize_path();
    bool host_is_loopback_or_localhost = url.host().has_value() && url.host()->is_loopback_or_localhost();
    FFI::FfiCookieMatchInput input {
        .cookie_domain = cookie.domain.bytes(),
        .cookie_path = cookie.path.bytes(),
        .cookie_same_site = cookie.same_site,
        .cookie_host_only = cookie.host_only,
        .cookie_secure = cookie.secure,
        .cookie_http_only = cookie.http_only,
        .url_scheme = url.scheme().bytes(),
        .url_path = url_path.bytes(),
        .url_host_is_loopback_or_localhost = host_is_loopback_or_localhost,
        .retrieval_host_canonical = retrieval_host_canonical.bytes(),
        .is_http_source = source == Source::Http,
        .is_cross_site = same_site_context.status == SameSiteStatus::CrossSite,
        .is_top_level_navigation = same_site_context.is_top_level_navigation,
        .is_safe_method = same_site_context.is_safe_method,
        .ctx = nullptr,
        .is_public_suffix = cookie_domain_is_public_suffix,
    };
    return FFI::http_cookie_matches_url(input);
}

// https://datatracker.ietf.org/doc/html/draft-ietf-httpbis-rfc6265bis-22#section-5.8.2
SameSiteContext non_http_same_site_context(PartitionContext const& context)
{
    auto converted = FFI::http_cookie_non_http_same_site_context(context.has_cross_site_ancestor);
    return {
        .status = converted.is_cross_site ? SameSiteStatus::CrossSite : SameSiteStatus::SameSite,
        .is_top_level_navigation = converted.is_top_level_navigation,
        .is_safe_method = converted.is_safe_method,
    };
}

}

template<>
ErrorOr<void> IPC::encode(Encoder& encoder, HTTP::Cookie::Cookie const& cookie)
{
    TRY(encoder.encode(cookie.name));
    TRY(encoder.encode(cookie.value));
    TRY(encoder.encode(cookie.domain));
    TRY(encoder.encode(cookie.path));
    TRY(encoder.encode(cookie.creation_time));
    TRY(encoder.encode(cookie.expiry_time));
    TRY(encoder.encode(cookie.host_only));
    TRY(encoder.encode(cookie.http_only));
    TRY(encoder.encode(cookie.last_access_time));
    TRY(encoder.encode(cookie.persistent));
    TRY(encoder.encode(cookie.secure));
    TRY(encoder.encode(cookie.same_site));
    TRY(encoder.encode(cookie.partition_key));
    TRY(encoder.encode(cookie.partitioned));

    return {};
}

template<>
ErrorOr<HTTP::Cookie::Cookie> IPC::decode(Decoder& decoder)
{
    auto name = TRY(decoder.decode<String>());
    auto value = TRY(decoder.decode<String>());
    auto domain = TRY(decoder.decode<String>());
    auto path = TRY(decoder.decode<String>());
    auto creation_time = TRY(decoder.decode<UnixDateTime>());
    auto expiry_time = TRY(decoder.decode<UnixDateTime>());
    auto host_only = TRY(decoder.decode<bool>());
    auto http_only = TRY(decoder.decode<bool>());
    auto last_access_time = TRY(decoder.decode<UnixDateTime>());
    auto persistent = TRY(decoder.decode<bool>());
    auto secure = TRY(decoder.decode<bool>());
    auto same_site = TRY(decoder.decode<HTTP::Cookie::SameSite>());
    auto partition_key = TRY(decoder.decode<Utf16String>());
    auto partitioned = TRY(decoder.decode<bool>());

    return HTTP::Cookie::Cookie { move(name), move(value), same_site, creation_time, last_access_time, expiry_time, move(domain), move(path), secure, http_only, host_only, persistent, move(partition_key), partitioned };
}

template<>
ErrorOr<void> IPC::encode(Encoder& encoder, HTTP::Cookie::SameSiteContext const& context)
{
    TRY(encoder.encode(context.status));
    TRY(encoder.encode(context.is_top_level_navigation));
    TRY(encoder.encode(context.is_safe_method));
    return {};
}

template<>
ErrorOr<HTTP::Cookie::SameSiteContext> IPC::decode(Decoder& decoder)
{
    return HTTP::Cookie::SameSiteContext {
        .status = TRY(decoder.decode<HTTP::Cookie::SameSiteStatus>()),
        .is_top_level_navigation = TRY(decoder.decode<bool>()),
        .is_safe_method = TRY(decoder.decode<bool>()),
    };
}

template<>
ErrorOr<void> IPC::encode(Encoder& encoder, HTTP::Cookie::PartitionContext const& context)
{
    TRY(encoder.encode(context.top_level_site));
    TRY(encoder.encode(context.has_cross_site_ancestor));
    return {};
}

template<>
ErrorOr<HTTP::Cookie::PartitionContext> IPC::decode(Decoder& decoder)
{
    auto top_level_site = TRY(decoder.decode<Utf16String>());
    auto has_cross_site_ancestor = TRY(decoder.decode<bool>());
    return HTTP::Cookie::PartitionContext { move(top_level_site), has_cross_site_ancestor };
}

template<>
ErrorOr<void> IPC::encode(Encoder& encoder, HTTP::Cookie::VersionedCookie const& cookie)
{
    TRY(encoder.encode(cookie.cookie_version));
    TRY(encoder.encode(cookie.cookie));

    return {};
}

template<>
ErrorOr<HTTP::Cookie::VersionedCookie> IPC::decode(Decoder& decoder)
{
    auto cookie_version = TRY(decoder.decode<Optional<Core::SharedVersion>>());
    auto cookie = TRY(decoder.decode<String>());

    return HTTP::Cookie::VersionedCookie { cookie_version, move(cookie) };
}
