/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibTest/TestCase.h>

#include <AK/GenericLexer.h>
#include <LibHTTP/HTTP.h>
#include <LibHTTP/HttpRequest.h>
#include <LibHTTP/Method.h>

TEST_CASE(raw_request_parses_request_line_and_headers)
{
    auto result = HTTP::HttpRequest::from_raw_request("GET /index.html?q=1 HTTP/1.1\r\nHost: example.com\r\nX-Test: yes\r\n\r\n"sv.bytes());
    EXPECT(!result.is_error());

    auto request = result.release_value();
    EXPECT_EQ(request.method(), HTTP::HttpRequest::Method::GET);
    EXPECT_EQ(request.method_name(), "GET"sv);
    EXPECT_EQ(request.resource(), "/index.html"sv);
    EXPECT_EQ(request.headers().get("host"sv), Optional<ByteString> { "example.com" });
    EXPECT_EQ(request.headers().get("x-test"sv), Optional<ByteString> { "yes" });
    EXPECT(request.body().is_empty());
    EXPECT_EQ(request.url().query(), Optional<String> { "q=1"_string });
}

TEST_CASE(raw_request_parses_body_and_content_length)
{
    auto result = HTTP::HttpRequest::from_raw_request("POST /submit HTTP/1.1\r\nContent-Length: 5\r\n\r\nhello"sv.bytes());
    EXPECT(!result.is_error());

    auto request = result.release_value();
    EXPECT_EQ(request.method(), HTTP::HttpRequest::Method::POST);
    EXPECT_EQ(StringView { request.body().bytes() }, "hello"sv);
}

TEST_CASE(raw_request_reports_parse_errors)
{
    auto incomplete = HTTP::HttpRequest::from_raw_request("GET / HTTP/1.1\r\nHost: example.com\r\n"sv.bytes());
    EXPECT(incomplete.is_error());
    EXPECT_EQ(incomplete.error(), HTTP::HttpRequest::ParseError::RequestIncomplete);

    auto wrong_length = HTTP::HttpRequest::from_raw_request("POST / HTTP/1.1\r\nContent-Length: 2\r\n\r\na"sv.bytes());
    EXPECT(wrong_length.is_error());
    EXPECT_EQ(wrong_length.error(), HTTP::HttpRequest::ParseError::RequestIncomplete);

    auto unsupported = HTTP::HttpRequest::from_raw_request("BREW / HTTP/1.1\r\nHost: example.com\r\n\r\n"sv.bytes());
    EXPECT(unsupported.is_error());
    EXPECT_EQ(unsupported.error(), HTTP::HttpRequest::ParseError::UnsupportedMethod);

    auto invalid_url = HTTP::HttpRequest::from_raw_request("GET /\xff HTTP/1.1\r\nHost: example.com\r\n\r\n"sv.bytes());
    EXPECT(invalid_url.is_error());
    EXPECT_EQ(invalid_url.error(), HTTP::HttpRequest::ParseError::InvalidURL);

    ByteString large = ByteString::repeated('a', 65538);
    auto too_large = HTTP::HttpRequest::from_raw_request(large.bytes());
    EXPECT(too_large.is_error());
    EXPECT_EQ(too_large.error(), HTTP::HttpRequest::ParseError::RequestTooLarge);
}

TEST_CASE(method_rules_match_fetch)
{
    EXPECT(HTTP::is_method("GET"sv));
    EXPECT(!HTTP::is_method(""sv));
    EXPECT(!HTTP::is_method("GET POST"sv));
    EXPECT(HTTP::is_cors_safelisted_method("POST"sv));
    EXPECT(!HTTP::is_cors_safelisted_method("PATCH"sv));
    EXPECT(HTTP::is_forbidden_method("trace"sv));
    EXPECT(!HTTP::is_forbidden_method("GET"sv));
    EXPECT_EQ(HTTP::normalize_method("get"sv), "GET"sv);
    EXPECT_EQ(HTTP::normalize_method("patch"sv), "patch"sv);
}

TEST_CASE(quoted_string_helper_updates_lexer_position)
{
    String input = "foo \"a\\\"b\" tail"_string;
    GenericLexer lexer { input };

    lexer.ignore(4);
    EXPECT_EQ(HTTP::collect_an_http_quoted_string(lexer, HTTP::HttpQuotedStringExtractValue::Yes), "a\"b"_string);
    EXPECT_EQ(lexer.tell(), 10u);

    GenericLexer raw_lexer { input };
    raw_lexer.ignore(4);
    EXPECT_EQ(HTTP::collect_an_http_quoted_string(raw_lexer), "\"a\\\"b\""_string);
    EXPECT_EQ(raw_lexer.tell(), 10u);

    String unterminated = "\"unterminated"_string;
    GenericLexer unterminated_lexer { unterminated };
    EXPECT_EQ(HTTP::collect_an_http_quoted_string(unterminated_lexer, HTTP::HttpQuotedStringExtractValue::Yes), "unterminated"_string);
    EXPECT_EQ(unterminated_lexer.tell(), 13u);
}
