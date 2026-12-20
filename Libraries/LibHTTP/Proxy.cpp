/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Debug.h>
#include <LibCore/Environment.h>
#include <LibHTTP/Proxy.h>
#include <LibHTTP/RustFFI.h>
#include <LibIPC/Decoder.h>
#include <LibIPC/Encoder.h>
#include <LibURL/URL.h>

namespace HTTP {

Optional<Proxy> Proxy::parse(StringView string)
{
    Optional<Proxy> result;
    FFI::http_parse_proxy(string.bytes(), &result, [](void* ctx, u8 kind, ReadonlyBytes host, u16 port, ReadonlyBytes userinfo) {
        *static_cast<Optional<Proxy>*>(ctx) = Proxy { static_cast<Type>(kind), ByteString { host }, port, ByteString { userinfo } };
    });
    return result;
}

bool Proxy::resolves_hostnames() const
{
    return FFI::http_proxy_resolves_hostnames(static_cast<u8>(type));
}

ByteString Proxy::to_curl_url() const
{
    ByteString result;
    FFI::http_proxy_to_curl_url(static_cast<u8>(type), host.bytes(), port, userinfo.bytes(), &result, [](void* ctx, ReadonlyBytes bytes) {
        *static_cast<ByteString*>(ctx) = ByteString { bytes };
    });
    return result;
}

ProxyConfiguration ProxyConfiguration::from_environment()
{
    return from_environment([](StringView name) { return Core::Environment::get(name); });
}

ProxyConfiguration ProxyConfiguration::from_environment(EnvironmentLookup const& lookup)
{
    struct Context {
        EnvironmentLookup const& lookup;
        Optional<Proxy> http_proxy;
        Optional<Proxy> https_proxy;
        Vector<ByteString> no_proxy;
    } context { .lookup = lookup, .http_proxy = {}, .https_proxy = {}, .no_proxy = {} };

    FFI::http_proxy_configuration_from_environment(
        &context,
        [](void* ctx, ReadonlyBytes name, FFI::FfiBorrowedBytes* out_value) -> bool {
            auto const& lookup = static_cast<Context*>(ctx)->lookup;
            auto value = lookup(StringView { name });
            if (!value.has_value())
                return false;
            out_value->data = value->bytes().data();
            out_value->length = value->bytes().size();
            return true;
        },
        [](void* ctx, ReadonlyBytes value) {
            (void)ctx;
            dbgln("Ignoring invalid proxy '{}'", StringView { value });
        },
        [](void* ctx, u8 kind, ReadonlyBytes host, u16 port, ReadonlyBytes userinfo) {
            static_cast<Context*>(ctx)->http_proxy = Proxy { static_cast<Proxy::Type>(kind), ByteString { host }, port, ByteString { userinfo } };
        },
        [](void* ctx, u8 kind, ReadonlyBytes host, u16 port, ReadonlyBytes userinfo) {
            static_cast<Context*>(ctx)->https_proxy = Proxy { static_cast<Proxy::Type>(kind), ByteString { host }, port, ByteString { userinfo } };
        },
        [](void* ctx, ReadonlyBytes entry) {
            static_cast<Context*>(ctx)->no_proxy.append(ByteString { entry });
        });

    return ProxyConfiguration { move(context.http_proxy), move(context.https_proxy), move(context.no_proxy) };
}

Optional<Proxy const&> ProxyConfiguration::proxy_for(URL::URL const& url) const
{
    Vector<ReadonlyBytes> no_proxy;
    no_proxy.ensure_capacity(m_no_proxy.size());
    for (auto const& entry : m_no_proxy)
        no_proxy.append(entry.bytes());

    bool has_host = url.host().has_value();
    auto selection = FFI::http_proxy_configuration_proxy_for(
        m_http_proxy.has_value(),
        m_http_proxy.has_value() ? static_cast<u8>(m_http_proxy->type) : 0,
        m_http_proxy.has_value() ? m_http_proxy->host.bytes() : ReadonlyBytes {},
        m_http_proxy.has_value() ? m_http_proxy->port : 0,
        m_http_proxy.has_value() ? m_http_proxy->userinfo.bytes() : ReadonlyBytes {},
        m_https_proxy.has_value(),
        m_https_proxy.has_value() ? static_cast<u8>(m_https_proxy->type) : 0,
        m_https_proxy.has_value() ? m_https_proxy->host.bytes() : ReadonlyBytes {},
        m_https_proxy.has_value() ? m_https_proxy->port : 0,
        m_https_proxy.has_value() ? m_https_proxy->userinfo.bytes() : ReadonlyBytes {},
        no_proxy.span(),
        url.scheme().bytes(),
        has_host,
        has_host ? url.serialized_host().bytes() : ReadonlyBytes {});

    if (selection == 1 && m_http_proxy.has_value())
        return *m_http_proxy;
    if (selection == 2 && m_https_proxy.has_value())
        return *m_https_proxy;
    return {};
}

bool ProxyConfiguration::is_excluded(StringView host) const
{
    Vector<ReadonlyBytes> no_proxy;
    no_proxy.ensure_capacity(m_no_proxy.size());
    for (auto const& entry : m_no_proxy)
        no_proxy.append(entry.bytes());
    return FFI::http_proxy_configuration_is_excluded(no_proxy.span(), host.bytes());
}

}

namespace IPC {

template<>
ErrorOr<void> encode(Encoder& encoder, HTTP::Proxy const& proxy)
{
    TRY(encoder.encode(proxy.type));
    TRY(encoder.encode(proxy.host));
    TRY(encoder.encode(proxy.port));
    TRY(encoder.encode(proxy.userinfo));
    return {};
}

template<>
ErrorOr<HTTP::Proxy> decode(Decoder& decoder)
{
    auto type = TRY(decoder.decode<HTTP::Proxy::Type>());
    if (to_underlying(type) > to_underlying(HTTP::Proxy::Type::SOCKS5Hostname))
        return Error::from_string_literal("Invalid proxy type");

    auto host = TRY(decoder.decode<ByteString>());
    auto port = TRY(decoder.decode<u16>());
    auto userinfo = TRY(decoder.decode<ByteString>());
    return HTTP::Proxy { type, move(host), port, move(userinfo) };
}

template<>
ErrorOr<void> encode(Encoder& encoder, HTTP::ProxyConfiguration const& configuration)
{
    TRY(encoder.encode(configuration.http_proxy()));
    TRY(encoder.encode(configuration.https_proxy()));
    TRY(encoder.encode(configuration.no_proxy()));
    return {};
}

template<>
ErrorOr<HTTP::ProxyConfiguration> decode(Decoder& decoder)
{
    auto http_proxy = TRY(decoder.decode<Optional<HTTP::Proxy>>());
    auto https_proxy = TRY(decoder.decode<Optional<HTTP::Proxy>>());
    auto no_proxy = TRY(decoder.decode<Vector<ByteString>>());
    return HTTP::ProxyConfiguration { move(http_proxy), move(https_proxy), move(no_proxy) };
}

}
