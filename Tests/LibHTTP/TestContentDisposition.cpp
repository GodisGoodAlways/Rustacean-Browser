/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibTest/TestCase.h>

#include <LibHTTP/ContentDisposition.h>
#include <LibHTTP/HeaderList.h>

static HTTP::ContentDisposition parse(StringView header_value)
{
    auto headers = HTTP::HeaderList::create();
    headers->set({ "Content-Disposition"sv, header_value });
    return HTTP::parse_content_disposition(*headers);
}

TEST_CASE(content_disposition_missing_or_inline)
{
    auto headers = HTTP::HeaderList::create();
    auto missing = HTTP::parse_content_disposition(*headers);
    EXPECT(!missing.is_attachment);
    EXPECT(!missing.filename.has_value());

    auto inline_disposition = parse("inline; filename=preview.png"sv);
    EXPECT(!inline_disposition.is_attachment);
    EXPECT_EQ(inline_disposition.filename, Optional<ByteString> { "preview.png" });
}

TEST_CASE(content_disposition_quoted_and_escaped_filenames)
{
    auto attachment = parse("attachment; filename=\"report.pdf\""sv);
    EXPECT(attachment.is_attachment);
    EXPECT_EQ(attachment.filename, Optional<ByteString> { "report.pdf" });

    auto escaped = parse("ATTACHMENT; FileName = \"a\\\"b\\\\c.txt\""sv);
    EXPECT(escaped.is_attachment);
    EXPECT_EQ(escaped.filename, Optional<ByteString> { "a\"b\\c.txt" });

    auto quoted_semicolon = parse("attachment; filename=\"a;b.txt\""sv);
    EXPECT_EQ(quoted_semicolon.filename, Optional<ByteString> { "a;b.txt" });

    auto unterminated = parse("attachment; filename=\"unterminated"sv);
    EXPECT_EQ(unterminated.filename, Optional<ByteString> { "unterminated" });
}

TEST_CASE(content_disposition_extended_filenames)
{
    auto encoded = parse("attachment; filename*=UTF-8''na%C3%AFve%20file.txt"sv);
    EXPECT(encoded.is_attachment);
    EXPECT_EQ(encoded.filename, Optional<ByteString> { "na\xc3\xafve file.txt" });

    auto invalid_escapes = parse("attachment; filename*=UTF-8''a%ZZb%2"sv);
    EXPECT_EQ(invalid_escapes.filename, Optional<ByteString> { "a%ZZb%2" });

    auto no_separator = parse("attachment; filename*=UTF-8"sv);
    EXPECT_EQ(no_separator.filename, Optional<ByteString> { "UTF-8" });

    auto empty = parse("attachment; filename*=UTF-8''"sv);
    EXPECT_EQ(empty.filename, Optional<ByteString> { "" });

    auto quoted = parse("attachment; filename*=\"UTF-8''chosen%20name.txt\""sv);
    EXPECT_EQ(quoted.filename, Optional<ByteString> { "chosen name.txt" });
}

TEST_CASE(content_disposition_filename_precedence_and_malformed_parameters)
{
    auto chosen = parse("attachment; filename=fallback.txt; filename*=UTF-8''chosen.txt"sv);
    EXPECT_EQ(chosen.filename, Optional<ByteString> { "chosen.txt" });

    auto fallback = parse("attachment; filename=fallback.txt; filename*=UTF-8'broken"sv);
    EXPECT_EQ(fallback.filename, Optional<ByteString> { "fallback.txt" });

    auto ignored = parse("attachment; filename; filename=kept.txt; unknown=value"sv);
    EXPECT_EQ(ignored.filename, Optional<ByteString> { "kept.txt" });
}
