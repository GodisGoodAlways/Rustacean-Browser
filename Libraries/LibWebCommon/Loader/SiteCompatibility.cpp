/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibURL/Parser.h>
#include <LibWebCommon/Loader/SiteCompatibility.h>
#include <LibWebCommon/RustFFI.h>

namespace Web {

static URL::Site site_from_serialized_site(StringView serialized_site)
{
    auto url = URL::Parser::basic_parse(serialized_site);
    VERIFY(url.has_value());
    auto origin = url->origin();
    VERIFY(!origin.is_opaque());
    return URL::Site::obtain(origin);
}

static URL::Origin origin_from_serialized_origin(StringView serialized_origin)
{
    auto url = URL::Parser::basic_parse(serialized_origin);
    VERIFY(url.has_value());
    auto origin = url->origin();
    VERIFY(!origin.is_opaque() && origin.serialize() == serialized_origin);
    return origin;
}

static String string_from_ffi(ReadonlyBytes bytes)
{
    return String::from_utf8_without_validation(bytes);
}

static Vector<String> strings_from_ffi(ReadonlySpan<ReadonlyBytes> values)
{
    Vector<String> result;
    result.ensure_capacity(values.size());
    for (auto const& value : values)
        result.unchecked_append(string_from_ffi(value));
    return result;
}

static Vector<UserAgentTransformation> transformations_from_ffi(ReadonlySpan<u8> values)
{
    Vector<UserAgentTransformation> result;
    result.ensure_capacity(values.size());
    for (auto value : values)
        result.unchecked_append(static_cast<UserAgentTransformation>(value));
    return result;
}

SiteCompatibilityRule SiteCompatibilityRule::from_parsed_parts(Vector<String> serialized_sites, Vector<String> serialized_origins, Vector<UserAgentTransformation> transformations, Vector<String> exposed_interfaces, Vector<String> hide_selectors, Optional<u32> max_chromium_major_version)
{
    Vector<URL::Site> sites;
    sites.ensure_capacity(serialized_sites.size());
    for (auto const& serialized_site : serialized_sites)
        sites.unchecked_append(site_from_serialized_site(serialized_site));

    Vector<URL::Origin> origins;
    origins.ensure_capacity(serialized_origins.size());
    for (auto const& serialized_origin : serialized_origins)
        origins.unchecked_append(origin_from_serialized_origin(serialized_origin));

    SiteCompatibilityRule rule { move(sites), move(transformations), move(exposed_interfaces) };
    rule.m_origins = move(origins);
    rule.m_max_chromium_major_version = max_chromium_major_version;
    rule.m_hide_selectors = move(hide_selectors);
    return rule;
}

ErrorOr<SiteCompatibilityRule> SiteCompatibilityRule::from_json(JsonValue const& value)
{
    auto json = value.serialized();
    Optional<SiteCompatibilityRule> result;
    auto succeeded = FFI::web_common_site_compatibility_rule_from_json(json.bytes(), &result, [](void* ctx, FFI::FfiSiteCompatibilityRule const* ffi_rule) {
        auto* result = static_cast<Optional<SiteCompatibilityRule>*>(ctx);
        *result = SiteCompatibilityRule::from_parsed_parts(
            strings_from_ffi(ffi_rule->sites),
            strings_from_ffi(ffi_rule->origins),
            transformations_from_ffi(ffi_rule->transformations),
            strings_from_ffi(ffi_rule->exposed_interfaces),
            strings_from_ffi(ffi_rule->hide_selectors),
            ffi_rule->has_max_chromium_major_version ? Optional<u32> { ffi_rule->max_chromium_major_version } : Optional<u32> {});
    });
    if (!succeeded || !result.has_value())
        return Error::from_string_literal("Invalid site-compatibility rule");
    return result.release_value();
}

ErrorOr<SiteCompatibilityRule> SiteCompatibilityRule::create(Vector<String> serialized_sites, Vector<UserAgentTransformation> transformations, Vector<String> exposed_interfaces)
{
    for (auto const& serialized_site : serialized_sites) {
        if (!FFI::web_common_validate_site_compatibility_site(serialized_site.bytes()))
            return Error::from_string_literal("Site-compatibility rule sites must be serialized sites, such as https://example.com");
    }
    return from_parsed_parts(move(serialized_sites), {}, move(transformations), move(exposed_interfaces), {}, {});
}

SiteCompatibilityRule::SiteCompatibilityRule(Vector<URL::Site> sites, Vector<UserAgentTransformation> transformations, Vector<String> exposed_interfaces)
    : m_sites(move(sites))
    , m_user_agent_transformations(move(transformations))
    , m_exposed_interfaces(move(exposed_interfaces))
{
}

bool SiteCompatibilityRule::exposes_experimental_interface(StringView name) const
{
    return m_exposed_interfaces.contains_slow(name);
}

bool SiteCompatibilityRule::matches(URL::Site const& site) const
{
    return m_sites.contains_slow(site);
}

static void set_string_from_ffi(void* ctx, ReadonlyBytes bytes)
{
    *static_cast<String*>(ctx) = String::from_utf8_without_validation(bytes);
}

String SiteCompatibilityRule::apply_user_agent_transformations(StringView user_agent) const
{
    static constexpr u8 hide_ladybird_flag = 1 << 0;
    static constexpr u8 hide_chromium_flag = 1 << 1;
    u8 flags = 0;
    for (auto transformation : m_user_agent_transformations) {
        switch (transformation) {
        case UserAgentTransformation::HideLadybird:
            flags |= hide_ladybird_flag;
            break;
        case UserAgentTransformation::HideChromium:
            flags |= hide_chromium_flag;
            break;
        }
    }

    String result;
    FFI::web_common_apply_user_agent_transformations(user_agent.bytes(), flags, m_max_chromium_major_version.has_value(), m_max_chromium_major_version.value_or(0), &result, set_string_from_ffi);
    return result;
}

bool SiteCompatibilityRule::applies_to(URL::Site const& top_level_site, URL::Site const& site, URL::Origin const& origin) const
{
    return matches(top_level_site) || matches(site) || m_origins.contains_slow(origin);
}

Vector<String> SiteCompatibilityData::selectors_to_hide(URL::Origin const& top_level_origin, URL::Origin const& origin) const
{
    auto top_level_site = URL::Site::obtain(top_level_origin);
    auto site = URL::Site::obtain(origin);

    Vector<String> selectors;
    for (auto const& rule : m_rules) {
        if (!rule.hide_selectors().is_empty() && rule.applies_to(top_level_site, site, origin))
            selectors.extend(rule.hide_selectors());
    }
    return selectors;
}

String SiteCompatibilityData::user_agent_for(URL::Origin const& top_level_origin, URL::Origin const& origin, StringView default_user_agent) const
{
    auto top_level_site = URL::Site::obtain(top_level_origin);
    auto site = URL::Site::obtain(origin);

    auto user_agent = MUST(String::from_utf8(default_user_agent));
    for (auto const& rule : m_rules) {
        if (rule.applies_to(top_level_site, site, origin))
            user_agent = rule.apply_user_agent_transformations(user_agent);
    }
    return user_agent;
}

bool SiteCompatibilityData::exposes_experimental_interface(URL::Origin const& top_level_origin, URL::Origin const& origin, StringView name) const
{
    auto top_level_site = URL::Site::obtain(top_level_origin);
    auto site = URL::Site::obtain(origin);

    for (auto const& rule : m_rules) {
        if (rule.exposes_experimental_interface(name) && rule.applies_to(top_level_site, site, origin))
            return true;
    }
    return false;
}

ErrorOr<SiteCompatibilityData> SiteCompatibilityData::from_json(JsonValue const& value)
{
    auto json = value.serialized();
    SiteCompatibilityData data;
    auto succeeded = FFI::web_common_site_compatibility_data_from_json(json.bytes(), &data, [](void* ctx, FFI::FfiSiteCompatibilityRule const* ffi_rule) {
        auto& data = *static_cast<SiteCompatibilityData*>(ctx);
        data.add_rule(SiteCompatibilityRule::from_parsed_parts(
            strings_from_ffi(ffi_rule->sites),
            strings_from_ffi(ffi_rule->origins),
            transformations_from_ffi(ffi_rule->transformations),
            strings_from_ffi(ffi_rule->exposed_interfaces),
            strings_from_ffi(ffi_rule->hide_selectors),
            ffi_rule->has_max_chromium_major_version ? Optional<u32> { ffi_rule->max_chromium_major_version } : Optional<u32> {}));
    });
    if (!succeeded)
        return Error::from_string_literal("Site-compatibility data must be a JSON array of valid rules");
    return data;
}

}
