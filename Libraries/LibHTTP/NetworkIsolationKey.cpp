/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Utf16View.h>
#include <AK/Vector.h>
#include <LibHTTP/NetworkIsolationKey.h>
#include <LibHTTP/RustFFI.h>
#include <LibIPC/Decoder.h>
#include <LibIPC/Encoder.h>

namespace HTTP {

static Vector<u16> code_units(Utf16String const& string)
{
    Vector<u16> units;
    units.ensure_capacity(string.length_in_code_units());
    for (size_t i = 0; i < string.length_in_code_units(); ++i)
        units.append(static_cast<u16>(string.code_unit_at(i)));
    return units;
}

static Utf16String utf16_from_code_units(Vector<u16> const& units)
{
    return Utf16String::from_utf16(Utf16View { reinterpret_cast<char16_t const*>(units.data()), units.size() });
}

Optional<Utf16String> NetworkIsolationKey::disk_cache_partition() const
{
    if (!frame_site.has_value())
        return {};

    auto top_level_units = code_units(top_level_site);
    auto frame_units = code_units(*frame_site);
    Vector<u16> partition;
    FFI::http_network_isolation_key_disk_cache_partition(
        top_level_units.span(), true, frame_units.span(),
        is_subframe_document, is_cross_site_main_frame_navigation, has_cross_site_ancestor,
        &partition,
        [](void* ctx, ReadonlySpan<u16> code_units) {
            auto& partition = *static_cast<Vector<u16>*>(ctx);
            partition.ensure_capacity(code_units.size());
            for (auto code_unit : code_units)
                partition.append(code_unit);
        });
    return utf16_from_code_units(partition);
}

}

namespace IPC {

template<>
ErrorOr<void> encode(Encoder& encoder, HTTP::NetworkIsolationKey const& key)
{
    TRY(encoder.encode(key.top_level_site));
    TRY(encoder.encode(key.frame_site));
    TRY(encoder.encode(key.is_subframe_document));
    TRY(encoder.encode(key.is_cross_site_main_frame_navigation));
    TRY(encoder.encode(key.has_cross_site_ancestor));
    return {};
}

template<>
ErrorOr<HTTP::NetworkIsolationKey> decode(Decoder& decoder)
{
    auto top_level_site = TRY(decoder.decode<Utf16String>());
    auto frame_site = TRY(decoder.decode<Optional<Utf16String>>());
    auto is_subframe_document = TRY(decoder.decode<bool>());
    auto is_cross_site_main_frame_navigation = TRY(decoder.decode<bool>());
    auto has_cross_site_ancestor = TRY(decoder.decode<bool>());

    auto top_level_units = HTTP::code_units(top_level_site);
    auto frame_units = frame_site.has_value() ? HTTP::code_units(*frame_site) : Vector<u16> {};
    auto& output_has_cross_site_ancestor = has_cross_site_ancestor;
    if (!HTTP::FFI::http_network_isolation_key_validate(
            top_level_units.span(), frame_site.has_value(), frame_units.span(), has_cross_site_ancestor, &output_has_cross_site_ancestor))
        return Error::from_string_literal("Network isolation key with an invalid site");

    return HTTP::NetworkIsolationKey {
        .top_level_site = move(top_level_site),
        .frame_site = move(frame_site),
        .is_subframe_document = is_subframe_document,
        .is_cross_site_main_frame_navigation = is_cross_site_main_frame_navigation,
        .has_cross_site_ancestor = has_cross_site_ancestor,
    };
}

}
