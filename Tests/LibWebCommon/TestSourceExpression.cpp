/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibTest/TestCase.h>

#include <LibWebCommon/ContentSecurityPolicy/Directives/SourceExpression.h>

using namespace Web::ContentSecurityPolicy::Directives;

TEST_CASE(parses_scheme_source)
{
    auto result = parse_source_expression(Production::SchemeSource, "https:"sv);
    EXPECT(result.has_value());
    EXPECT(result->scheme_part == "https"sv);

    EXPECT(!parse_source_expression(Production::SchemeSource, "https"sv).has_value());
    EXPECT(!parse_source_expression(Production::SchemeSource, "1http:"sv).has_value());
}

TEST_CASE(parses_host_source)
{
    auto result = parse_source_expression(Production::HostSource, "https://*.example.com:12/path/to/file.js"sv);
    EXPECT(result.has_value());
    EXPECT(result->scheme_part == "https"sv);
    EXPECT(result->host_part == "*.example.com"sv);
    EXPECT(result->port_part == "12"sv);
    EXPECT(result->path_part == "/path/to/file.js"sv);

    auto wildcard = parse_source_expression(Production::HostSource, "*"sv);
    EXPECT(wildcard.has_value());
    EXPECT(wildcard->host_part == "*"sv);

    EXPECT(!parse_source_expression(Production::HostSource, "example.com:abc"sv).has_value());
    EXPECT(!parse_source_expression(Production::HostSource, "example.com/a b"sv).has_value());
}

TEST_CASE(parses_keyword_source)
{
    auto result = parse_source_expression(Production::KeywordSource, "'strict-dynamic'"sv);
    EXPECT(result.has_value());
    EXPECT(result->keyword_source == "'strict-dynamic'"sv);

    EXPECT(!parse_source_expression(Production::KeywordSource, "'none'"sv).has_value());
    EXPECT(!parse_source_expression(Production::KeywordSource, "'SELF'"sv).has_value());
}

TEST_CASE(parses_nonce_source)
{
    auto result = parse_source_expression(Production::NonceSource, "'nonce-abc123=='"sv);
    EXPECT(result.has_value());
    EXPECT(result->base64_value == "abc123=="sv);

    EXPECT(!parse_source_expression(Production::NonceSource, "'nonce-'"sv).has_value());
}

TEST_CASE(parses_hash_source)
{
    auto result = parse_source_expression(Production::HashSource, "'SHA256-abc='"sv);
    EXPECT(result.has_value());
    EXPECT(result->hash_algorithm == "SHA256"sv);
    EXPECT(result->base64_value == "abc="sv);

    EXPECT(!parse_source_expression(Production::HashSource, "'md5-abc'"sv).has_value());
    EXPECT(!parse_source_expression(Production::HashSource, "'sha256-abc"sv).has_value());
}

TEST_CASE(rejects_non_ascii_code_units)
{
    EXPECT(!parse_source_expression(Production::HostSource, u"example.com\u00e9"sv).has_value());
    EXPECT(!parse_source_expression(Production::SchemeSource, u"https\u00e9:"sv).has_value());
}
