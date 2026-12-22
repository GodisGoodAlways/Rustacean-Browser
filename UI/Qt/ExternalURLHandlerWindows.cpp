/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Optional.h>
#include <AK/String.h>
#include <AK/Utf16View.h>
#include <AK/Vector.h>
#include <LibURL/URL.h>
#include <LibWebView/ExternalURLHandler.h>
#include <UI/Qt/ExternalURLHandler.h>

#include <AK/Windows.h>
#include <shellapi.h>
#include <shlwapi.h>

namespace Ladybird {

static Optional<String> from_wide_string(wchar_t const* text, size_t length)
{
    auto utf8 = Utf16View { reinterpret_cast<char16_t const*>(text), length }.to_utf8();
    if (utf8.is_error())
        return {};
    return utf8.release_value();
}

// Ask Windows for the program registered for a URL scheme, such as sc-...: links.
static Optional<String> query_protocol_handler(StringView scheme, ASSOCSTR value)
{
    auto wide_scheme = to_wide_string(scheme);
    if (wide_scheme.is_error())
        return {};

    DWORD length = 0;
    if (AssocQueryStringW(ASSOCF_IS_PROTOCOL, value, wide_scheme.value().data(), nullptr, nullptr, &length) != S_FALSE || length == 0)
        return {};

    Vector<wchar_t> buffer;
    if (buffer.try_resize(length).is_error())
        return {};
    if (AssocQueryStringW(ASSOCF_IS_PROTOCOL, value, wide_scheme.value().data(), nullptr, buffer.data(), &length) != S_OK || length == 0)
        return {};
    return from_wide_string(buffer.data(), length - 1);
}

class ShellExternalURLHandler final : public WebView::ExternalURLHandler {
public:
    explicit ShellExternalURLHandler(String application_name)
        : WebView::ExternalURLHandler(move(application_name), false)
    {
    }

    virtual void launch(URL::URL const& url, LaunchCallback callback) const override
    {
        auto serialized_url = url.serialize().to_byte_string();
        auto wide_url = to_wide_string(serialized_url);
        auto success = false;
        if (!wide_url.is_error()) {
            auto result = ShellExecuteW(nullptr, L"open", wide_url.value().data(), nullptr, nullptr, SW_SHOWNORMAL);
            success = reinterpret_cast<INT_PTR>(result) > 32;
            if (!success)
                warnln("Unable to open external URL with {}: {}", application_name().bytes_as_string_view(), reinterpret_cast<INT_PTR>(result));
        }
        if (callback)
            callback(success);
    }
};

void resolve_external_url_handler(URL::URL const& url, WebView::ExternalURLHandlerCallback callback)
{
    auto executable = query_protocol_handler(url.scheme(), ASSOCSTR_EXECUTABLE);
    if (!executable.has_value()) {
        callback(nullptr);
        return;
    }

    auto application_name = query_protocol_handler(url.scheme(), ASSOCSTR_FRIENDLYAPPNAME);
    if (!application_name.has_value() || application_name->is_empty()) {
        auto executable_view = executable->bytes_as_string_view();
        auto separator = executable_view.find_any_of("\\/"sv, StringView::SearchDirection::Backward);
        auto basename = separator.has_value() ? executable_view.substring_view(*separator + 1) : executable_view;
        application_name = String::from_utf8_with_replacement_character(basename);
    }

    callback(adopt_ref(*new ShellExternalURLHandler(application_name.release_value())));
}

}
