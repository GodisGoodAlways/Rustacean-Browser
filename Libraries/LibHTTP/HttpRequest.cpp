/*
 * Copyright (c) 2018-2020, Andreas Kling <andreas@ladybird.org>
 * Copyright (c) 2022, the SerenityOS developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibHTTP/HttpRequest.h>
#include <LibHTTP/RustFFI.h>

namespace HTTP {

HttpRequest::HttpRequest(NonnullRefPtr<HeaderList> headers)
    : m_headers(move(headers))
{
}

StringView to_string_view(HttpRequest::Method method)
{
    switch (method) {
    case HttpRequest::Method::GET:
        return "GET"sv;
    case HttpRequest::Method::HEAD:
        return "HEAD"sv;
    case HttpRequest::Method::POST:
        return "POST"sv;
    case HttpRequest::Method::DELETE:
        return "DELETE"sv;
    case HttpRequest::Method::PATCH:
        return "PATCH"sv;
    case HttpRequest::Method::OPTIONS:
        return "OPTIONS"sv;
    case HttpRequest::Method::TRACE:
        return "TRACE"sv;
    case HttpRequest::Method::CONNECT:
        return "CONNECT"sv;
    case HttpRequest::Method::PUT:
        return "PUT"sv;
    default:
        VERIFY_NOT_REACHED();
    }
}

StringView HttpRequest::method_name() const
{
    return to_string_view(m_method);
}

ErrorOr<HttpRequest, HttpRequest::ParseError> HttpRequest::from_raw_request(ReadonlyBytes raw_request)
{
    struct ParsedData {
        Method method { GET };
        ByteString resource;
        Vector<Header> headers;
        ByteBuffer body;
        bool out_of_memory { false };
    } data;

    auto status = FFI::http_parse_raw_request(
        raw_request,
        &data,
        [](void* ctx, ReadonlyBytes name, ReadonlyBytes value) {
            auto& data = *static_cast<ParsedData*>(ctx);
            data.headers.empend(ByteString { name }, ByteString { value });
        },
        [](void* ctx, u8 method, ReadonlyBytes resource, ReadonlyBytes body) {
            auto& data = *static_cast<ParsedData*>(ctx);
            data.method = static_cast<Method>(method);
            data.resource = ByteString { resource };

            auto maybe_body = ByteBuffer::copy(body);
            if (maybe_body.is_error()) {
                data.out_of_memory = maybe_body.error().code() == ENOMEM;
                return;
            }
            data.body = maybe_body.release_value();
        });

    if (!status.success)
        return static_cast<ParseError>(status.error);
    if (data.out_of_memory)
        return ParseError::OutOfMemory;

    HttpRequest request { HeaderList::create() };
    request.m_method = data.method;
    for (auto& header : data.headers)
        request.m_headers->append(move(header));

    auto url_parts = data.resource.split_limit('?', 2, SplitBehavior::KeepEmpty);

    auto url_part_to_string = [](ByteString const& url_part) -> ErrorOr<String, ParseError> {
        auto query_string_or_error = String::from_byte_string(url_part);
        if (!query_string_or_error.is_error())
            return query_string_or_error.release_value();

        if (query_string_or_error.error().code() == ENOMEM)
            return ParseError::OutOfMemory;

        return ParseError::InvalidURL;
    };

    if (url_parts.size() == 2) {
        request.m_resource = url_parts[0];
        request.m_url.set_opaque_path(URL::percent_encode(url_parts[0], URL::PercentEncodeSet::Path));
        auto query = TRY(url_part_to_string(url_parts[1]));
        request.m_url.set_query(query);
    } else {
        request.m_resource = data.resource;
        request.m_url.set_opaque_path(URL::percent_encode(data.resource, URL::PercentEncodeSet::Path));
    }

    request.set_body(move(data.body));
    return request;
}

}
