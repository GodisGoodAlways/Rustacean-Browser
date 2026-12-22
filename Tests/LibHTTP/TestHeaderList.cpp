/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibTest/TestCase.h>

#include <LibHTTP/Header.h>
#include <LibHTTP/HeaderList.h>

TEST_CASE(header_list_contains_and_get_ignore_case)
{
    auto headers = HTTP::HeaderList::create();
    headers->append({ "Accept"sv, "a"sv });
    headers->append({ "accept"sv, "b"sv });

    EXPECT(headers->contains("ACCEPT"sv));
    EXPECT(!headers->contains("Content-Type"sv));
    EXPECT_EQ(headers->get("accept"sv), Optional<ByteString> { "a, b" });
    EXPECT_EQ(headers->get("missing"sv), OptionalNone {});
}

TEST_CASE(header_list_get_decode_and_split_decodes_values)
{
    auto headers = HTTP::HeaderList::create();
    headers->append({ "X-Values"sv, " a ,, b "sv });

    auto values = headers->get_decode_and_split("x-values"sv);
    EXPECT(values.has_value());
    EXPECT_EQ(values->size(), 3u);
    EXPECT_EQ(values->at(0), "a"_string);
    EXPECT_EQ(values->at(1), ""_string);
    EXPECT_EQ(values->at(2), "b"_string);
    EXPECT_EQ(headers->get_decode_and_split("missing"sv), OptionalNone {});
}

TEST_CASE(header_list_append_keeps_first_name_spelling_and_combine_adds_values)
{
    auto headers = HTTP::HeaderList::create();
    headers->append({ "X-Test"sv, "one"sv });
    headers->append({ "x-test"sv, "two"sv });
    EXPECT_EQ(headers->headers().size(), 2u);
    EXPECT_EQ(headers->headers()[1].name, "X-Test"sv);

    headers->combine({ "X-Test"sv, "three"sv });
    EXPECT_EQ(headers->headers().size(), 2u);
    EXPECT_EQ(headers->headers()[0].value, "one, three"sv);
    EXPECT_EQ(headers->headers()[1].value, "two"sv);

    headers->combine({ "X-New"sv, "value"sv });
    EXPECT_EQ(headers->headers().size(), 3u);
    EXPECT_EQ(headers->headers()[2].name, "X-New"sv);
}

TEST_CASE(header_list_set_delete_and_unique_names)
{
    auto headers = HTTP::HeaderList::create();
    headers->append({ "A"sv, "1"sv });
    headers->append({ "B"sv, "2"sv });
    headers->append({ "a"sv, "3"sv });

    auto names = headers->unique_names();
    EXPECT_EQ(names.size(), 2u);
    EXPECT_EQ(names[0], "A"sv);
    EXPECT_EQ(names[1], "B"sv);

    headers->set({ "A"sv, "updated"sv });
    EXPECT_EQ(headers->headers().size(), 2u);
    EXPECT_EQ(headers->get("A"sv), Optional<ByteString> { "updated" });

    headers->delete_("b"sv);
    EXPECT_EQ(headers->headers().size(), 1u);
    EXPECT(!headers->contains("B"sv));
}

TEST_CASE(header_list_with_normalized_values_uses_rust_rules)
{
    auto headers = HTTP::HeaderList::create();
    headers->append({ "A"sv, "1"sv });
    EXPECT_EQ(headers->with_normalized_values().ptr(), headers.ptr());

    headers->append({ "B"sv, " 2 "sv });
    auto normalized = headers->with_normalized_values();
    EXPECT(normalized.ptr() != headers.ptr());
    EXPECT_EQ(normalized->headers().size(), 2u);
    EXPECT_EQ(normalized->headers()[0].value, "1"sv);
    EXPECT_EQ(normalized->headers()[1].value, "2"sv);
    EXPECT_EQ(headers->headers()[1].value, " 2 "sv);
}

TEST_CASE(header_list_sort_and_combine_keeps_set_cookies_separate)
{
    auto headers = HTTP::HeaderList::create();
    headers->append({ "X-B"sv, "2"sv });
    headers->append({ "Set-Cookie"sv, "a=1"sv });
    headers->append({ "X-A"sv, "1"sv });
    headers->append({ "set-cookie"sv, "b=2"sv });

    auto sorted = headers->sort_and_combine();
    EXPECT_EQ(sorted.size(), 4u);
    EXPECT_EQ(sorted[0].name, "set-cookie"sv);
    EXPECT_EQ(sorted[0].value, "a=1"sv);
    EXPECT_EQ(sorted[1].name, "set-cookie"sv);
    EXPECT_EQ(sorted[1].value, "b=2"sv);
    EXPECT_EQ(sorted[2].name, "x-a"sv);
    EXPECT_EQ(sorted[3].name, "x-b"sv);
}

TEST_CASE(build_content_range_uses_rules)
{
    EXPECT_EQ(HTTP::build_content_range(0, 9, 100), "bytes 0-9/100"sv);
    EXPECT_EQ(HTTP::build_content_range(5, 5, 5), "bytes 5-5/5"sv);
}
