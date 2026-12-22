/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibTest/TestCase.h>

#include <LibHTTP/Cookie/Cookie.h>
#include <LibHTTP/Cookie/ParsedCookie.h>
#include <LibURL/Parser.h>

static URL::URL url(StringView string)
{
    return URL::Parser::basic_parse(string).release_value();
}

TEST_CASE(same_site_conversions)
{
    EXPECT_EQ(HTTP::Cookie::same_site_to_string(HTTP::Cookie::SameSite::Default), "Default"sv);
    EXPECT_EQ(HTTP::Cookie::same_site_to_string(HTTP::Cookie::SameSite::None), "None"sv);
    EXPECT_EQ(HTTP::Cookie::same_site_to_string(HTTP::Cookie::SameSite::Strict), "Strict"sv);
    EXPECT_EQ(HTTP::Cookie::same_site_to_string(HTTP::Cookie::SameSite::Lax), "Lax"sv);

    EXPECT(HTTP::Cookie::same_site_from_string("lax"sv) == HTTP::Cookie::SameSite::Lax);
    EXPECT(HTTP::Cookie::same_site_from_string("NONE"sv) == HTTP::Cookie::SameSite::None);
    EXPECT(HTTP::Cookie::same_site_from_string("Strict"sv) == HTTP::Cookie::SameSite::Strict);
    EXPECT(HTTP::Cookie::same_site_from_string("bogus"sv) == HTTP::Cookie::SameSite::Default);
}

TEST_CASE(canonicalize_domain_and_default_path)
{
    auto with_host = HTTP::Cookie::canonicalize_domain(url("https://Example.COM/a/b/c"sv));
    EXPECT(with_host.has_value());
    EXPECT_EQ(with_host.value(), "example.com"_string);

    auto without_host = HTTP::Cookie::canonicalize_domain(url("mailto:user@example.com"sv));
    EXPECT(!without_host.has_value());

    EXPECT_EQ(HTTP::Cookie::default_path(url("https://example.com/a/b/c"sv)), "/a/b"_string);
    EXPECT_EQ(HTTP::Cookie::default_path(url("https://example.com/"sv)), "/"_string);
}

TEST_CASE(domain_and_path_matching)
{
    EXPECT(HTTP::Cookie::domain_matches("www.example.com"sv, "example.com"sv));
    EXPECT(HTTP::Cookie::domain_matches("example.com"sv, "example.com"sv));
    EXPECT(!HTTP::Cookie::domain_matches("wwwexample.com"sv, "example.com"sv));
    EXPECT(!HTTP::Cookie::domain_matches("example.com"sv, ""sv));

    EXPECT(HTTP::Cookie::path_matches("/a/b"sv, "/a"sv));
    EXPECT(HTTP::Cookie::path_matches("/a/b"sv, "/"sv));
    EXPECT(!HTTP::Cookie::path_matches("/ab"sv, "/a"sv));
    EXPECT(!HTTP::Cookie::path_matches("/a"sv, "/a/b"sv));
}

TEST_CASE(cookie_request_matching)
{
    EXPECT(HTTP::Cookie::denotes_secure_connection(url("https://example.com/"sv)));
    EXPECT(HTTP::Cookie::denotes_secure_connection(url("wss://example.com/"sv)));
    EXPECT(HTTP::Cookie::denotes_secure_connection(url("http://localhost/"sv)));
    EXPECT(!HTTP::Cookie::denotes_secure_connection(url("http://example.com/"sv)));

    auto partition_context = [](bool has_cross_site_ancestor) {
        HTTP::Cookie::PartitionContext context;
        context.has_cross_site_ancestor = has_cross_site_ancestor;
        return context;
    };
    auto cross_site = HTTP::Cookie::non_http_same_site_context(partition_context(true));
    EXPECT(cross_site.status == HTTP::Cookie::SameSiteStatus::CrossSite);
    EXPECT(!cross_site.is_top_level_navigation);
    EXPECT(!cross_site.is_safe_method);
    auto same_site = HTTP::Cookie::non_http_same_site_context(partition_context(false));
    EXPECT(same_site.status == HTTP::Cookie::SameSiteStatus::SameSite);

    HTTP::Cookie::Cookie cookie {
        .name = "a"_string,
        .value = "b"_string,
        .same_site = HTTP::Cookie::SameSite::Lax,
        .domain = "example.com"_string,
        .path = "/a"_string,
        .host_only = true,
    };
    auto context = HTTP::Cookie::SameSiteContext::same_site();
    EXPECT(HTTP::Cookie::cookie_matches_url(cookie, url("https://example.com/a/b"sv), "example.com"_string, HTTP::Cookie::Source::Http, context));
    EXPECT(!HTTP::Cookie::cookie_matches_url(cookie, url("https://www.example.com/a/b"sv), "www.example.com"_string, HTTP::Cookie::Source::Http, context));
    EXPECT(!HTTP::Cookie::cookie_matches_url(cookie, url("https://example.com/b"sv), "example.com"_string, HTTP::Cookie::Source::Http, context));

    cookie.host_only = false;
    EXPECT(HTTP::Cookie::cookie_matches_url(cookie, url("https://www.example.com/a/b"sv), "www.example.com"_string, HTTP::Cookie::Source::Http, context));

    HTTP::Cookie::Cookie public_suffix = cookie;
    public_suffix.domain = "com"_string;
    EXPECT(!HTTP::Cookie::cookie_matches_url(public_suffix, url("https://example.com/a/b"sv), "example.com"_string, HTTP::Cookie::Source::Http, context));

    cookie.secure = true;
    EXPECT(HTTP::Cookie::cookie_matches_url(cookie, url("https://example.com/a/b"sv), "example.com"_string, HTTP::Cookie::Source::Http, context));
    EXPECT(!HTTP::Cookie::cookie_matches_url(cookie, url("http://example.com/a/b"sv), "example.com"_string, HTTP::Cookie::Source::Http, context));

    HTTP::Cookie::Cookie loopback {
        .name = "a"_string,
        .value = "b"_string,
        .same_site = HTTP::Cookie::SameSite::Lax,
        .domain = "localhost"_string,
        .path = "/a"_string,
        .secure = true,
        .host_only = true,
    };
    EXPECT(HTTP::Cookie::cookie_matches_url(loopback, url("http://localhost/a/b"sv), "localhost"_string, HTTP::Cookie::Source::Http, context));

    cookie.secure = false;
    cookie.http_only = true;
    EXPECT(!HTTP::Cookie::cookie_matches_url(cookie, url("https://example.com/a/b"sv), "example.com"_string, HTTP::Cookie::Source::NonHttp, context));

    cookie.http_only = false;
    HTTP::Cookie::SameSiteContext cross_site_context {
        .status = HTTP::Cookie::SameSiteStatus::CrossSite,
        .is_top_level_navigation = true,
        .is_safe_method = true,
    };
    EXPECT(HTTP::Cookie::cookie_matches_url(cookie, url("https://example.com/a/b"sv), "example.com"_string, HTTP::Cookie::Source::Http, cross_site_context));
    cookie.same_site = HTTP::Cookie::SameSite::Strict;
    EXPECT(!HTTP::Cookie::cookie_matches_url(cookie, url("https://example.com/a/b"sv), "example.com"_string, HTTP::Cookie::Source::Http, cross_site_context));
}

TEST_CASE(parse_set_cookie_string)
{
    auto cookie = HTTP::Cookie::parse_cookie(url("https://example.com/a/b/c"sv), "a=b; Path=/x; Secure; HttpOnly; SameSite=Lax"sv);
    EXPECT(cookie.has_value());
    EXPECT_EQ(cookie->name, "a"_string);
    EXPECT_EQ(cookie->value, "b"_string);
    EXPECT_EQ(cookie->path, Optional<String> { "/x"_string });
    EXPECT(!cookie->domain.has_value());
    EXPECT(cookie->secure_attribute_present);
    EXPECT(cookie->http_only_attribute_present);
    EXPECT(!cookie->partitioned_attribute_present);
    EXPECT(cookie->same_site_attribute == HTTP::Cookie::SameSite::Lax);
    EXPECT(!cookie->expiry_time_from_expires_attribute.has_value());

    auto partitioned = HTTP::Cookie::parse_cookie(url("https://example.com/"sv), "a=b; Secure; PARTITIONED=ignored"sv);
    EXPECT(partitioned.has_value());
    if (partitioned.has_value()) {
        EXPECT(partitioned->secure_attribute_present);
        EXPECT(partitioned->partitioned_attribute_present);
    }
    auto unsecured_partitioned = HTTP::Cookie::parse_cookie(url("https://example.com/"sv), "a=b; Partitioned"sv);
    EXPECT(unsecured_partitioned.has_value());
    if (unsecured_partitioned.has_value()) {
        EXPECT(!unsecured_partitioned->secure_attribute_present);
        EXPECT(unsecured_partitioned->partitioned_attribute_present);
    }

    EXPECT_EQ(HTTP::Cookie::parse_cookie(url("https://example.com/"sv), "a=b; Path=x"sv)->path, Optional<String> { "/"_string });
    EXPECT(!HTTP::Cookie::parse_cookie(url("https://example.com/"sv), "a=b; Secure\n"sv).has_value());
    EXPECT(!HTTP::Cookie::parse_cookie(url("https://example.com/"sv), "a=bad\x7f"sv).has_value());

    EXPECT(HTTP::Cookie::cookie_contains_invalid_control_character("a\nb"sv));
    EXPECT(!HTTP::Cookie::cookie_contains_invalid_control_character("a\tb"sv));
}

TEST_CASE(parse_stored_cookie_and_dates)
{
    HTTP::Cookie::Cookie stored {
        .name = "a"_string,
        .value = "b"_string,
        .same_site = HTTP::Cookie::SameSite::Lax,
        .expiry_time = UnixDateTime::from_seconds_since_epoch(42),
        .domain = "example.com"_string,
        .path = "/"_string,
        .secure = true,
        .http_only = true,
        .host_only = true,
    };

    auto parsed = HTTP::Cookie::parse_cookie(stored);
    EXPECT(!parsed.is_error());
    if (!parsed.is_error()) {
        auto cookie = parsed.release_value();
        EXPECT_EQ(cookie.name, "a"_string);
        EXPECT_EQ(cookie.path, Optional<String> { "/"_string });
        EXPECT(cookie.same_site_attribute == HTTP::Cookie::SameSite::Lax);
        EXPECT(!cookie.expiry_time_from_expires_attribute.has_value());
        EXPECT(!cookie.partitioned_attribute_present);
        EXPECT(!cookie.domain.has_value());
    }

    HTTP::Cookie::Cookie partitioned_cookie = stored;
    partitioned_cookie.partitioned = true;
    auto parsed_partitioned = HTTP::Cookie::parse_cookie(partitioned_cookie);
    EXPECT(!parsed_partitioned.is_error());
    if (!parsed_partitioned.is_error())
        EXPECT(parsed_partitioned.value().partitioned_attribute_present);

    HTTP::Cookie::Cookie insecure_partitioned = partitioned_cookie;
    insecure_partitioned.secure = false;
    auto rejected_partitioned = HTTP::Cookie::parse_cookie(insecure_partitioned);
    EXPECT(rejected_partitioned.is_error());
    if (rejected_partitioned.is_error())
        EXPECT_EQ(rejected_partitioned.error().string_literal(), "Partitioned cookies must be secure"sv);

    HTTP::Cookie::Cookie persistent_cookie = stored;
    persistent_cookie.host_only = false;
    persistent_cookie.persistent = true;
    auto persistent = HTTP::Cookie::parse_cookie(persistent_cookie);
    EXPECT(!persistent.is_error());
    if (!persistent.is_error()) {
        auto cookie = persistent.release_value();
        EXPECT_EQ(cookie.domain, Optional<String> { "example.com"_string });
        EXPECT(cookie.expiry_time_from_expires_attribute.has_value());
        if (cookie.expiry_time_from_expires_attribute.has_value())
            EXPECT_EQ(cookie.expiry_time_from_expires_attribute->seconds_since_epoch(), 42);
    }

    HTTP::Cookie::Cookie insecure_none = stored;
    insecure_none.same_site = HTTP::Cookie::SameSite::None;
    insecure_none.secure = false;
    auto rejected = HTTP::Cookie::parse_cookie(insecure_none);
    EXPECT(rejected.is_error());
    if (rejected.is_error())
        EXPECT_EQ(rejected.error().string_literal(), "SameSite=None cookies must be secure"sv);

    auto date = HTTP::Cookie::parse_cookie_date("Thu, 03 Dec 2026 01:02:03 GMT"sv);
    EXPECT(date.has_value());
    EXPECT_EQ(date->seconds_since_epoch(), 1'796'259'723);
    EXPECT(!HTTP::Cookie::parse_cookie_date("bogus"sv).has_value());

    HTTP::Cookie::ParsedCookie parsed_cookie;
    HTTP::Cookie::on_max_age_attribute(parsed_cookie, "3600"sv);
    EXPECT(parsed_cookie.expiry_time_from_max_age_attribute.has_value());
}
