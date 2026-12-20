/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibTest/TestCase.h>

#include <LibHTTP/NetworkIsolationKey.h>
#include <LibHTTP/Port.h>

TEST_CASE(bad_port_table)
{
    EXPECT(HTTP::is_bad_port(0));
    EXPECT(HTTP::is_bad_port(1));
    EXPECT(HTTP::is_bad_port(25));
    EXPECT(HTTP::is_bad_port(6697));
    EXPECT(HTTP::is_bad_port(10080));

    EXPECT(!HTTP::is_bad_port(80));
    EXPECT(!HTTP::is_bad_port(443));
    EXPECT(!HTTP::is_bad_port(8080));
    EXPECT(!HTTP::is_bad_port(10081));
    EXPECT(!HTTP::is_bad_port(65535));
}

TEST_CASE(network_isolation_key_disk_cache_partition)
{
    HTTP::NetworkIsolationKey key {
        .top_level_site = Utf16String::from_utf8("https://example.com"sv),
        .frame_site = Utf16String::from_utf8("https://frame.example"sv),
        .is_subframe_document = false,
        .is_cross_site_main_frame_navigation = false,
        .has_cross_site_ancestor = false,
    };
    auto partition = key.disk_cache_partition();
    EXPECT(partition.has_value());
    EXPECT(*partition == Utf16String::from_utf8("https://example.com https://frame.example "sv));

    key.is_subframe_document = true;
    key.is_cross_site_main_frame_navigation = true;
    key.has_cross_site_ancestor = true;
    partition = key.disk_cache_partition();
    EXPECT(partition.has_value());
    EXPECT(*partition == Utf16String::from_utf8("https://example.com https://frame.example scnx"sv));

    key.frame_site = {};
    EXPECT(!key.disk_cache_partition().has_value());
}
