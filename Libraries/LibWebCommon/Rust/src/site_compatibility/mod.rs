/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The parsing of site-compatibility rules and the User-Agent transformations of those rules.

use liburl_rust::BasicParseOptions;
use liburl_rust::basic_parse;
use liburl_rust::origin::Origin;
use serde_json::{Map, Value};

pub mod ffi;

/// The same values as `UserAgentTransformation` in `SiteCompatibility.h`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserAgentTransformation {
    HideLadybird = 0,
    HideChromium = 1,
}

/// The flags that C++ passes to `apply_user_agent_transformations`.
pub const HIDE_LADYBIRD_FLAG: u8 = 1 << 0;
pub const HIDE_CHROMIUM_FLAG: u8 = 1 << 1;

/// One site-compatibility rule as the JSON parser makes it. Sites and origins are serialized.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedRule {
    pub sites: Vec<String>,
    pub origins: Vec<String>,
    pub transformations: Vec<UserAgentTransformation>,
    pub exposed_interfaces: Vec<String>,
    pub hide_selectors: Vec<String>,
    pub max_chromium_major_version: Option<u32>,
}

/// The serialized site of an origin, or nothing if the origin is opaque.
fn serialized_site_of(origin: &Origin) -> Option<String> {
    match origin {
        Origin::Opaque { .. } => None,
        Origin::Tuple { scheme, host, .. } => {
            let host = host.registrable_domain().unwrap_or_else(|| host.serialization.clone());
            Some(format!("{scheme}://{host}"))
        }
    }
}

// Only a site's own serialization is accepted, such as "https://example.com", so a rule can't name a subdomain, port
// or path that matching would ignore.
pub fn parse_site(serialized_site: &str) -> Result<(), &'static str> {
    let Some(url) = basic_parse(serialized_site, BasicParseOptions::new()) else {
        return Err("Site-compatibility rule sites must be URLs");
    };

    let origin = url.origin();
    let Some(site) = serialized_site_of(&origin) else {
        return Err("Site-compatibility rule sites must not be opaque");
    };
    if site != serialized_site {
        return Err("Site-compatibility rule sites must be serialized sites, such as https://example.com");
    }
    Ok(())
}

fn parse_user_agent_transformations(object: &Map<String, Value>) -> Result<Vec<UserAgentTransformation>, &'static str> {
    let Some(value) = object.get("user_agent") else {
        return Ok(Vec::new());
    };
    let Some(entries) = value.as_array() else {
        return Err("Site-compatibility rule 'user_agent' must be a non-empty array");
    };
    if entries.is_empty() {
        return Err("Site-compatibility rule 'user_agent' must be a non-empty array");
    }

    let mut transformations = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(entry) = entry.as_str() else {
            return Err("User-Agent transformations must be strings");
        };
        if entry == "hide_Ladybird" {
            transformations.push(UserAgentTransformation::HideLadybird);
        } else if entry == "hide_Chromium" {
            transformations.push(UserAgentTransformation::HideChromium);
        } else {
            return Err("Unknown User-Agent transformation");
        }
    }
    Ok(transformations)
}

fn parse_string_array(object: &Map<String, Value>, key: &str) -> Result<Vec<String>, &'static str> {
    let Some(value) = object.get(key) else {
        return Ok(Vec::new());
    };
    let Some(entries) = value.as_array() else {
        return Err("Site-compatibility rule must specify a non-empty array of strings");
    };
    if entries.is_empty() {
        return Err("Site-compatibility rule must specify a non-empty array of strings");
    }

    let mut result = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(entry) = entry.as_str() else {
            return Err("Site-compatibility array entries must be non-empty strings");
        };
        if entry.is_empty() {
            return Err("Site-compatibility array entries must be non-empty strings");
        }
        result.push(entry.to_owned());
    }
    Ok(result)
}

fn parse_rule_from_json(value: &Value) -> Result<ParsedRule, &'static str> {
    let Some(object) = value.as_object() else {
        return Err("Site-compatibility rule must be a JSON object");
    };

    let transformations = parse_user_agent_transformations(object)?;
    // The names are the ones the IDL bindings gate behind [Experimental]: an interface name for a constructor the global
    // would otherwise hide, or Interface.member for an attribute or operation. A name nothing gates simply never matches.
    let exposed_interfaces = parse_string_array(object, "expose_experimental_interfaces")?;
    let hide_selectors = parse_string_array(object, "hide_selectors")?;
    let max_chromium_major_version = match object.get("max_chromium_major_version") {
        None => None,
        Some(value) => {
            let Some(version) = value.as_u64().and_then(|value| u32::try_from(value).ok()) else {
                return Err("Maximum Chromium major version must be a positive integer");
            };
            if version == 0 {
                return Err("Maximum Chromium major version must be a positive integer");
            }
            Some(version)
        }
    };
    if transformations.is_empty()
        && exposed_interfaces.is_empty()
        && max_chromium_major_version.is_none()
        && hide_selectors.is_empty()
    {
        return Err("Site-compatibility rule must specify a compatibility action");
    }

    let match_origins = object.contains_key("origins");
    if match_origins == object.contains_key("sites") {
        return Err("Site-compatibility rule must specify either 'sites' or 'origins'");
    }
    let targets_key = if match_origins { "origins" } else { "sites" };
    let Some(targets) = object.get(targets_key).and_then(Value::as_array) else {
        return Err("Site-compatibility rule must have at least one match target");
    };
    if targets.is_empty() {
        return Err("Site-compatibility rule must have at least one match target");
    }

    let mut sites = Vec::new();
    let mut origins = Vec::new();
    for target in targets {
        let Some(target) = target.as_str() else {
            return Err("Site-compatibility rule match targets must be strings");
        };
        if match_origins {
            let Some(url) = basic_parse(target, BasicParseOptions::new()) else {
                return Err("Invalid site-compatibility origin");
            };
            let origin = url.origin();
            if origin.is_opaque() || origin.serialize() != target {
                return Err("Site-compatibility origins must be serialized tuple origins");
            }
            origins.push(target.to_owned());
        } else {
            parse_site(target)?;
            sites.push(target.to_owned());
        }
    }

    Ok(ParsedRule {
        sites,
        origins,
        transformations,
        exposed_interfaces,
        hide_selectors,
        max_chromium_major_version,
    })
}

pub fn parse_rule_json(json: &[u8]) -> Result<ParsedRule, &'static str> {
    let value: Value = serde_json::from_slice(json).map_err(|_| "Site-compatibility rule must be valid JSON")?;
    parse_rule_from_json(&value)
}

pub fn parse_data_json(json: &[u8]) -> Result<Vec<ParsedRule>, &'static str> {
    let value: Value = serde_json::from_slice(json).map_err(|_| "Site-compatibility data must be valid JSON")?;
    let Some(rules) = value.as_array() else {
        return Err("Site-compatibility data must be a JSON array");
    };
    rules.iter().map(parse_rule_from_json).collect()
}

fn remove_product(user_agent: &str, name: &str) -> String {
    let mut builder = String::new();
    let mut first = true;
    for product in user_agent.split(' ') {
        if product.starts_with(name) && product[name.len()..].starts_with('/') {
            continue;
        }
        if !first {
            builder.push(' ');
        }
        builder.push_str(product);
        first = false;
    }
    builder
}

fn cap_chromium_version(user_agent: &str, maximum: u32) -> String {
    let bytes = user_agent.as_bytes();
    let mut position = 0;
    while position < bytes.len() {
        let is_chromium = bytes[position..].starts_with(b"Chrome/");
        if is_chromium {
            position += b"Chrome/".len();
        }
        let start = position;
        while position < bytes.len() && bytes[position] != b' ' {
            position += 1;
        }
        let version = &user_agent[start..position];
        if is_chromium {
            let major = version.split('.').next().unwrap_or("").parse::<u32>().unwrap_or(0);
            if major > maximum {
                return format!("{}{}.0.0.0{}", &user_agent[..start], maximum, &user_agent[position..]);
            }
        }
        if position < bytes.len() && bytes[position] == b' ' {
            position += 1;
        }
    }
    user_agent.to_owned()
}

/// Applies the transformations whose flag bits are set, then caps the Chromium major version when one is given.
pub fn apply_user_agent_transformations(
    user_agent: &str,
    flags: u8,
    max_chromium_major_version: Option<u32>,
) -> String {
    let mut result = user_agent.to_owned();
    if flags & HIDE_LADYBIRD_FLAG != 0 {
        result = remove_product(&result, "Ladybird");
    }
    if flags & HIDE_CHROMIUM_FLAG != 0 {
        result = remove_product(&result, "Chrome");
    }
    if let Some(maximum) = max_chromium_major_version {
        result = cap_chromium_version(&result, maximum);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 Ladybird/1.0 Chrome/146.0.0.0 Safari/537.36";

    #[test]
    fn hide_ladybird_only_removes_ladybird_products() {
        let result = apply_user_agent_transformations(DEFAULT_USER_AGENT, HIDE_LADYBIRD_FLAG, None);
        assert_eq!(result, "Mozilla/5.0 Chrome/146.0.0.0 Safari/537.36");
        assert_eq!(
            apply_user_agent_transformations("Ladybird/1.0", HIDE_LADYBIRD_FLAG, None),
            ""
        );
        assert_eq!(
            apply_user_agent_transformations("Ladybird/1.0 Mozilla/5.0", HIDE_LADYBIRD_FLAG, None),
            "Mozilla/5.0"
        );
        assert_eq!(
            apply_user_agent_transformations("Mozilla/5.0 Ladybird Preview/1.0", HIDE_LADYBIRD_FLAG, None),
            "Mozilla/5.0 Ladybird Preview/1.0"
        );
        assert_eq!(
            apply_user_agent_transformations("Mozilla/5.0 MyLadybird/1.0", HIDE_LADYBIRD_FLAG, None),
            "Mozilla/5.0 MyLadybird/1.0"
        );
    }

    #[test]
    fn hide_chromium_only_removes_chrome_products() {
        let flags = HIDE_LADYBIRD_FLAG | HIDE_CHROMIUM_FLAG;
        let user_agent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Ladybird/1.0 AppleWebKit/537.36 (KHTML, like Gecko) Chrome/153.0.0.0 Safari/537.36";
        assert_eq!(
            apply_user_agent_transformations(user_agent, flags, None),
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Safari/537.36"
        );
        assert_eq!(
            apply_user_agent_transformations("Mozilla/5.0 Chrome Mobile/1.0 MyChrome/1.0", HIDE_CHROMIUM_FLAG, None),
            "Mozilla/5.0 Chrome Mobile/1.0 MyChrome/1.0"
        );
    }

    #[test]
    fn caps_the_chromium_major_version() {
        assert_eq!(
            apply_user_agent_transformations(DEFAULT_USER_AGENT, 0, Some(121)),
            "Mozilla/5.0 Ladybird/1.0 Chrome/121.0.0.0 Safari/537.36"
        );
        for user_agent in [
            "Chrome/121.0.5.2",
            "Chrome/99.1",
            "MyChrome/200.0",
            "Version/27.2 Safari/605.1.15",
            "Chrome/invalid",
        ] {
            assert_eq!(apply_user_agent_transformations(user_agent, 0, Some(121)), user_agent);
        }
    }

    #[test]
    fn parses_rules_and_data() {
        let rule = parse_rule_json(
            br#"{
                "sites": ["https://example.com"],
                "user_agent": ["hide_Ladybird", "hide_Chromium"],
                "max_chromium_major_version": 121,
                "hide_selectors": [".notice"]
            }"#,
        )
        .unwrap();
        assert_eq!(rule.sites, vec!["https://example.com"]);
        assert!(rule.origins.is_empty());
        assert_eq!(
            rule.transformations,
            vec![
                UserAgentTransformation::HideLadybird,
                UserAgentTransformation::HideChromium
            ]
        );
        assert_eq!(rule.max_chromium_major_version, Some(121));
        assert_eq!(rule.hide_selectors, vec![".notice"]);

        let origin_rule =
            parse_rule_json(br#"{"origins": ["https://video.example.com"], "user_agent": ["hide_Chromium"]}"#).unwrap();
        assert!(origin_rule.sites.is_empty());
        assert_eq!(origin_rule.origins, vec!["https://video.example.com"]);

        let data = parse_data_json(
            br#"[{"sites": ["https://example.com"], "user_agent": ["hide_Ladybird"]},
                 {"sites": ["https://example.org"], "user_agent": ["hide_Chromium"]}]"#,
        )
        .unwrap();
        assert_eq!(data.len(), 2);
        assert_eq!(data[1].transformations, vec![UserAgentTransformation::HideChromium]);
    }

    #[test]
    fn rejects_invalid_rules() {
        for json in [
            br#"{"user_agent": ["hide_Ladybird"]}"#.as_slice(),
            br#"{"sites": ["https://example.com"], "user_agent": ["dance"]}"#,
            br#"{"sites": ["https://example.com"], "user_agent": []}"#,
            br#"{"sites": ["https://example.com"], "max_chromium_major_version": 0}"#,
            br#"{"sites": ["https://example.com"], "max_chromium_major_version": -1}"#,
            br#"{"sites": ["https://example.com"], "max_chromium_major_version": "121"}"#,
            br#"{"sites": ["https://example.com"], "hide_selectors": []}"#,
            br#"{"sites": ["https://example.com"], "hide_selectors": [42]}"#,
            br#"{"sites": ["https://example.com"], "hide_selectors": [""]}"#,
            br#"{"origins": [], "user_agent": ["hide_Chromium"]}"#,
            br#"{"origins": [null], "user_agent": ["hide_Chromium"]}"#,
            br#"{"origins": ["https://example.com/path"], "user_agent": ["hide_Chromium"]}"#,
            br#"{"origins": ["https://example.com"], "sites": ["https://example.com"], "user_agent": ["hide_Chromium"]}"#,
            br#"{"sites": ["https://www.example.com"], "user_agent": ["hide_Ladybird"]}"#,
            br#"{"sites": ["https://example.com/"], "user_agent": ["hide_Ladybird"]}"#,
            br#"{"sites": ["https://example.com:8443"], "user_agent": ["hide_Ladybird"]}"#,
            br#"{"matches": ["https://example.com/*"], "user_agent": ["hide_Ladybird"]}"#,
        ] {
            assert!(parse_rule_json(json).is_err(), "rule should fail: {}", String::from_utf8_lossy(json));
        }
        assert!(parse_data_json(br#"{"sites": ["https://example.com"]}"#).is_err());
        assert!(parse_site("https://www.example.com").is_err());
        assert!(parse_site("https://example.com").is_ok());
    }
}
