/*
 * Copyright (c) 2020, Itamar S. <itamar8910@gmail.com>
 * Copyright (c) 2021, Mustafa Quraish <mustafa@serenityos.org>
 * Copyright (c) 2023, Shannon Booth <shannon@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include "Format.h"
#include <AK/Optional.h>
#include <AK/Span.h>
#include <AK/Stream.h>
#include <AK/StringView.h>
#include <AK/Vector.h>
#include <LibDiff/Hunks.h>
#include <RustFFI.h>

namespace Diff {

namespace {

struct WriteContext {
    Stream& stream;
    Optional<Error> error;
};

bool write_bytes(void* raw_context, u8 const* bytes, size_t length)
{
    auto& context = *static_cast<WriteContext*>(raw_context);

    if (length == 0)
        return true;

    if (auto result = context.stream.write_until_depleted(ReadonlyBytes { bytes, length }); result.is_error()) {
        context.error = result.release_error();
        return false;
    }
    return true;
}

}

ErrorOr<void> write_unified_header(StringView old_path, StringView new_path, Stream& stream)
{
    WriteContext context { stream, {} };
    auto old_bytes = old_path.bytes();
    auto new_bytes = new_path.bytes();

    auto succeeded = FFI::diff_rust_write_unified_header(old_bytes.data(), old_bytes.size(), new_bytes.data(), new_bytes.size(), &context, write_bytes);
    if (context.error.has_value())
        return context.error.release_value();
    if (!succeeded)
        return Error::from_string_literal("Failed to write unified diff header");
    return {};
}

ErrorOr<void> write_unified(Hunk const& hunk, Stream& stream, ColorOutput color_output)
{
    WriteContext context { stream, {} };
    Vector<FFI::FfiDiffLine> lines;
    for (auto const& line : hunk.lines) {
        auto bytes = StringView { line.content }.bytes();
        FFI::FfiDiffLine ffi_line {
            .operation = static_cast<u8>(line.operation),
            .content = bytes.data(),
            .content_length = bytes.size(),
        };
        if (auto result = lines.try_append(ffi_line); result.is_error())
            return result.release_error();
    }

    FFI::FfiDiffHunkLocation location {
        .old_start_line = hunk.location.old_range.start_line,
        .old_number_of_lines = hunk.location.old_range.number_of_lines,
        .new_start_line = hunk.location.new_range.start_line,
        .new_number_of_lines = hunk.location.new_range.number_of_lines,
    };

    auto succeeded = FFI::diff_rust_write_unified(location, lines.is_empty() ? nullptr : lines.data(), lines.size(), color_output == ColorOutput::Yes, &context, write_bytes);
    if (context.error.has_value())
        return context.error.release_value();
    if (!succeeded)
        return Error::from_string_literal("Failed to write unified diff");
    return {};
}

}
