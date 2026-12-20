/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibHTTP/ContentDisposition.h>
#include <LibHTTP/HeaderList.h>
#include <LibHTTP/RustFFI.h>

namespace HTTP {

ContentDisposition parse_content_disposition(HeaderList const& headers)
{
    auto header = headers.get("Content-Disposition"sv);
    if (!header.has_value())
        return {};

    ContentDisposition info;
    FFI::http_parse_content_disposition(header->bytes(), &info, [](void* ctx, bool is_attachment, bool has_filename, ReadonlyBytes filename) {
        auto& info = *static_cast<ContentDisposition*>(ctx);
        info.is_attachment = is_attachment;
        if (has_filename)
            info.filename = ByteString { filename };
    });
    return info;
}

}
