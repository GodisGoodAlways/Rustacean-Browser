/*
 * Copyright (c) 2021, Mustafa Quraish <mustafa@serenityos.org>
 * Copyright (c) 2023, Shannon Booth <shannon@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include "Generator.h"
#include <AK/Optional.h>
#include <AK/String.h>
#include <AK/StringView.h>
#include <AK/Vector.h>
#include <RustFFI.h>

namespace Diff {

namespace {

struct FromTextContext {
    Vector<Hunk> hunks;
    Optional<Error> error;
};

bool on_hunk(void* raw_context, size_t old_start_line, size_t old_number_of_lines, size_t new_start_line, size_t new_number_of_lines)
{
    auto& context = *static_cast<FromTextContext*>(raw_context);

    Hunk hunk;
    hunk.location.old_range = { old_start_line, old_number_of_lines };
    hunk.location.new_range = { new_start_line, new_number_of_lines };

    if (auto result = context.hunks.try_append(move(hunk)); result.is_error()) {
        context.error = result.release_error();
        return false;
    }
    return true;
}

bool on_line(void* raw_context, u8 operation, u8 const* content_bytes, size_t content_length)
{
    auto& context = *static_cast<FromTextContext*>(raw_context);

    StringView content_view;
    if (content_length > 0)
        content_view = StringView { content_bytes, content_length };
    auto content = String::from_utf8(content_view);
    if (content.is_error()) {
        context.error = content.release_error();
        return false;
    }

    Line line { static_cast<Line::Operation>(operation), content.release_value() };
    if (auto result = context.hunks.last().lines.try_append(move(line)); result.is_error()) {
        context.error = result.release_error();
        return false;
    }
    return true;
}

}

ErrorOr<Vector<Hunk>> from_text(StringView old_text, StringView new_text, size_t context)
{
    FromTextContext from_text_context;
    auto old_bytes = old_text.bytes();
    auto new_bytes = new_text.bytes();

    auto succeeded = FFI::diff_rust_from_text(old_bytes.data(), old_bytes.size(), new_bytes.data(), new_bytes.size(), context, &from_text_context, on_hunk, on_line);
    if (from_text_context.error.has_value())
        return from_text_context.error.release_value();
    if (!succeeded)
        return Error::from_string_literal("Failed to generate diff");

    return from_text_context.hunks;
}

}
