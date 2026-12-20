/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The proxies that requests go through.

use std::net::{Ipv4Addr, Ipv6Addr};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyType {
    Http,
    Https,
    Socks4,
    Socks4a,
    Socks5,
    Socks5Hostname,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proxy {
    pub kind: ProxyType,
    /// A name or an address. An IPv6 address has no brackets.
    pub host: Vec<u8>,
    pub port: u16,
    pub userinfo: Vec<u8>,
}

fn is_ascii_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn trim_whitespace(mut value: &[u8]) -> &[u8] {
    while let Some((first, rest)) = value.split_first() {
        if is_ascii_space(*first) {
            value = rest;
        } else {
            break;
        }
    }
    while let Some((last, rest)) = value.split_last() {
        if is_ascii_space(*last) {
            value = rest;
        } else {
            break;
        }
    }
    value
}

fn lowercase_ascii(value: &[u8]) -> Vec<u8> {
    value.iter().map(u8::to_ascii_lowercase).collect()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn percent_decode(input: &[u8]) -> Vec<u8> {
    if !input.contains(&b'%') {
        return input.to_vec();
    }
    let mut output = Vec::with_capacity(input.len());
    let mut index = 0;
    while index < input.len() {
        if input[index] != b'%' {
            output.push(input[index]);
        } else if index + 2 >= input.len() {
            output.push(b'%');
        } else if let (Some(high), Some(low)) = (hex_value(input[index + 1]), hex_value(input[index + 2])) {
            output.push((high << 4) | low);
            index += 2;
        } else {
            output.push(b'%');
        }
        index += 1;
    }
    output
}

fn parse_port(value: &[u8]) -> Option<u16> {
    let value = trim_whitespace(value);
    if value.is_empty() || !value.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut port: u16 = 0;
    for &byte in value {
        port = port.checked_mul(10)?.checked_add(u16::from(byte - b'0'))?;
    }
    Some(port)
}

impl ProxyType {
    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Http),
            1 => Some(Self::Https),
            2 => Some(Self::Socks4),
            3 => Some(Self::Socks4a),
            4 => Some(Self::Socks5),
            5 => Some(Self::Socks5Hostname),
            _ => None,
        }
    }
}

impl Proxy {
    /// Parses a proxy URL or `host:port` string the way the proxy environment variables use it.
    pub fn parse(input: &[u8]) -> Option<Self> {
        let mut string = trim_whitespace(input);
        if string.is_empty() {
            return None;
        }

        let mut kind = ProxyType::Http;
        if let Some(scheme_end) = string.windows(3).position(|window| window == b"://") {
            let scheme = &string[..scheme_end];
            kind = if scheme.eq_ignore_ascii_case(b"http") {
                ProxyType::Http
            } else if scheme.eq_ignore_ascii_case(b"https") {
                ProxyType::Https
            } else if scheme.eq_ignore_ascii_case(b"socks4") {
                ProxyType::Socks4
            } else if scheme.eq_ignore_ascii_case(b"socks4a") {
                ProxyType::Socks4a
            } else if scheme.eq_ignore_ascii_case(b"socks5") {
                ProxyType::Socks5
            } else if scheme.eq_ignore_ascii_case(b"socks5h") {
                ProxyType::Socks5Hostname
            } else {
                return None;
            };
            string = &string[scheme_end + 3..];
        }

        if let Some(path_start) = string.iter().position(|&byte| byte == b'/') {
            string = &string[..path_start];
        }

        let mut userinfo = Vec::new();
        if let Some(userinfo_end) = string.iter().rposition(|&byte| byte == b'@') {
            userinfo = string[..userinfo_end].to_vec();
            string = &string[userinfo_end + 1..];
        }

        let mut port = None;
        let mut host;
        if string.starts_with(b"[") {
            let Some(host_end) = string.iter().position(|&byte| byte == b']') else {
                return None;
            };
            host = lowercase_ascii(&string[1..host_end]);
            let rest = &string[host_end + 1..];
            if !rest.is_empty() {
                if !rest.starts_with(b":") {
                    return None;
                }
                port = Some(&rest[1..]);
            }
        } else if let Some(port_start) = string.iter().rposition(|&byte| byte == b':') {
            let candidate_host = &string[..port_start];
            if candidate_host.contains(&b':') {
                return None;
            }
            host = lowercase_ascii(candidate_host);
            port = Some(&string[port_start + 1..]);
        } else {
            host = lowercase_ascii(string);
        }

        if !host.contains(&b':') {
            host = lowercase_ascii(&percent_decode(&host));
        }
        if host.is_empty() {
            return None;
        }

        let port = match port {
            Some(port) => {
                let port = parse_port(port)?;
                if port == 0 {
                    return None;
                }
                port
            }
            None => {
                if kind == ProxyType::Https {
                    443
                } else {
                    1080
                }
            }
        };

        Some(Proxy {
            kind,
            host,
            port,
            userinfo,
        })
    }

    /// Whether the proxy looks up the names of the hosts that requests go to, so that nothing else has to.
    pub fn resolves_hostnames(&self) -> bool {
        match self.kind {
            ProxyType::Http | ProxyType::Https | ProxyType::Socks4a | ProxyType::Socks5Hostname => true,
            ProxyType::Socks4 | ProxyType::Socks5 => false,
        }
    }

    /// For CURLOPT_PROXY.
    pub fn to_curl_url(&self) -> Vec<u8> {
        let scheme = match self.kind {
            ProxyType::Http => "http",
            ProxyType::Https => "https",
            ProxyType::Socks4 => "socks4",
            ProxyType::Socks4a => "socks4a",
            ProxyType::Socks5 => "socks5",
            ProxyType::Socks5Hostname => "socks5h",
        };

        let mut url = format!("{scheme}://").into_bytes();
        if !self.userinfo.is_empty() {
            url.extend_from_slice(&self.userinfo);
            url.push(b'@');
        }
        if self.host.contains(&b':') {
            url.push(b'[');
            url.extend_from_slice(&self.host);
            url.push(b']');
        } else {
            url.extend_from_slice(&self.host);
        }
        url.extend_from_slice(format!(":{}", self.port).as_bytes());
        url
    }
}

/// The proxies to use for each kind of URL, and the hosts to use none for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProxyConfiguration {
    pub http_proxy: Option<Proxy>,
    pub https_proxy: Option<Proxy>,
    /// Lowercase entries, each "*", a name, an address or a CIDR range.
    pub no_proxy: Vec<Vec<u8>>,
}

fn split_prefix_length(entry: &str, maximum_prefix_length: u32) -> Option<(&str, u32)> {
    match entry.split_once('/') {
        Some((network, length)) => {
            if length.is_empty() || !length.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let length = length.parse().ok().filter(|&length| length <= maximum_prefix_length)?;
            Some((network, length))
        }
        None => Some((entry, maximum_prefix_length)),
    }
}

fn ipv4_address_matches(address: Ipv4Addr, entry: &str) -> bool {
    let Some((network, prefix_length)) = split_prefix_length(entry, 32) else {
        return false;
    };
    let Ok(network_address) = network.parse::<Ipv4Addr>() else {
        return false;
    };
    let mask = if prefix_length == 0 {
        0
    } else {
        u32::MAX << (32 - prefix_length)
    };
    u32::from(address) & mask == u32::from(network_address) & mask
}

fn ipv6_address_matches(address: Ipv6Addr, entry: &str) -> bool {
    let Some((network, prefix_length)) = split_prefix_length(entry, 128) else {
        return false;
    };
    let network = network
        .strip_prefix('[')
        .and_then(|network| network.strip_suffix(']'))
        .unwrap_or(network);
    let Ok(network_address) = network.parse::<Ipv6Addr>() else {
        return false;
    };
    let mask = if prefix_length == 0 {
        0
    } else {
        u128::MAX << (128 - prefix_length)
    };
    u128::from(address) & mask == u128::from(network_address) & mask
}

impl ProxyConfiguration {
    pub fn from_environment<F, G>(mut lookup: F, mut on_invalid_proxy: G) -> Self
    where
        F: FnMut(&[u8]) -> Option<Vec<u8>>,
        G: FnMut(&[u8]),
    {
        fn first_set<F>(lookup: &mut F, names: &[&[u8]]) -> Option<Vec<u8>>
        where
            F: FnMut(&[u8]) -> Option<Vec<u8>>,
        {
            for name in names {
                if let Some(value) = lookup(name) {
                    if !trim_whitespace(&value).is_empty() {
                        return Some(value);
                    }
                }
            }
            None
        }

        fn proxy_from<F, G>(lookup: &mut F, on_invalid_proxy: &mut G, names: &[&[u8]]) -> Option<Proxy>
        where
            F: FnMut(&[u8]) -> Option<Vec<u8>>,
            G: FnMut(&[u8]),
        {
            if let Some(value) = first_set(lookup, names) {
                if let Some(proxy) = Proxy::parse(&value) {
                    return Some(proxy);
                }
                on_invalid_proxy(&value);
            }
            None
        }

        // Ignore HTTP_PROXY: CGI can populate it from a request's Proxy header.
        let all_proxy = proxy_from(&mut lookup, &mut on_invalid_proxy, &[b"all_proxy", b"ALL_PROXY"]);
        let http_proxy = proxy_from(&mut lookup, &mut on_invalid_proxy, &[b"http_proxy"]);
        let https_proxy = proxy_from(&mut lookup, &mut on_invalid_proxy, &[b"https_proxy", b"HTTPS_PROXY"]);

        let mut no_proxy = Vec::new();
        if let Some(value) = first_set(&mut lookup, &[b"no_proxy", b"NO_PROXY"]) {
            for entry in value
                .split(|&byte| byte == b',' || is_ascii_space(byte))
                .filter(|entry| !entry.is_empty())
            {
                no_proxy.push(lowercase_ascii(entry));
            }
        }

        let https_proxy = https_proxy.or(all_proxy.clone());

        Self {
            http_proxy: http_proxy.or(all_proxy),
            https_proxy,
            no_proxy,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.http_proxy.is_none() && self.https_proxy.is_none()
    }

    /// The proxy for a URL with the given scheme and serialized host, if it goes through one.
    pub fn proxy_for(&self, scheme: &str, host: Option<&str>) -> Option<&Proxy> {
        let proxy = match scheme {
            "http" | "ws" => &self.http_proxy,
            "https" | "wss" => &self.https_proxy,
            _ => return None,
        };
        let proxy = proxy.as_ref()?;
        if self.is_excluded(host?) {
            return None;
        }
        Some(proxy)
    }

    // Matches the host the way libcurl matches NO_PROXY: "*" excludes every host, an address or CIDR range excludes the
    // addresses in it, and a name excludes itself and every name below it.
    pub fn is_excluded(&self, host: &str) -> bool {
        let host = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(host);
        let host = host.strip_suffix('.').unwrap_or(host);

        let ipv4_address = host.parse::<Ipv4Addr>().ok();
        let ipv6_address = if ipv4_address.is_some() {
            None
        } else {
            host.parse::<Ipv6Addr>().ok()
        };

        for entry in &self.no_proxy {
            if entry == b"*" {
                return true;
            }
            let Ok(entry) = std::str::from_utf8(entry) else {
                continue;
            };

            if let Some(address) = ipv4_address {
                if ipv4_address_matches(address, entry) {
                    return true;
                }
                continue;
            }
            if let Some(address) = ipv6_address {
                if ipv6_address_matches(address, entry) {
                    return true;
                }
                continue;
            }

            let name = entry.strip_prefix('.').unwrap_or(entry);
            let name = name.strip_suffix('.').unwrap_or(name);
            if name.is_empty() {
                continue;
            }

            if host.eq_ignore_ascii_case(name) {
                return true;
            }
            let (host, name) = (host.as_bytes(), name.as_bytes());
            if host.len() > name.len()
                && host[host.len() - name.len() - 1] == b'.'
                && host[host.len() - name.len()..].eq_ignore_ascii_case(name)
            {
                return true;
            }
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proxy(kind: ProxyType, host: &str, port: u16) -> Proxy {
        Proxy {
            kind,
            host: host.as_bytes().to_vec(),
            port,
            userinfo: Vec::new(),
        }
    }

    fn configuration(no_proxy: &[&str]) -> ProxyConfiguration {
        ProxyConfiguration {
            http_proxy: Some(proxy(ProxyType::Http, "proxy.example", 8080)),
            https_proxy: Some(proxy(ProxyType::Socks5, "::1", 1080)),
            no_proxy: no_proxy.iter().map(|entry| entry.as_bytes().to_vec()).collect(),
        }
    }

    fn configuration_from(environment: &[(&str, &str)]) -> (ProxyConfiguration, Vec<String>) {
        let environment: std::collections::HashMap<&str, &str> = environment.iter().copied().collect();
        let mut invalid = Vec::new();
        let configuration = ProxyConfiguration::from_environment(
            |name| {
                environment
                    .get(std::str::from_utf8(name).ok()?)
                    .map(|value| value.as_bytes().to_vec())
            },
            |value| invalid.push(String::from_utf8_lossy(value).into_owned()),
        );
        (configuration, invalid)
    }

    #[test]
    fn parses_proxy_strings() {
        for (input, kind) in [
            ("http://proxy", ProxyType::Http),
            ("https://proxy", ProxyType::Https),
            ("socks4://proxy", ProxyType::Socks4),
            ("socks4a://proxy", ProxyType::Socks4a),
            ("socks5://proxy", ProxyType::Socks5),
            ("socks5h://proxy", ProxyType::Socks5Hostname),
        ] {
            assert_eq!(Proxy::parse(input.as_bytes()).unwrap().kind, kind);
        }

        let parsed = Proxy::parse(b" SOCKS5H://user:pass@Proxy.Example/ ").unwrap();
        assert_eq!(parsed.kind, ProxyType::Socks5Hostname);
        assert_eq!(parsed.host, b"proxy.example");
        assert_eq!(parsed.port, 1080);
        assert_eq!(parsed.userinfo, b"user:pass");

        let ipv6 = Proxy::parse(b"https://[::1]").unwrap();
        assert_eq!(ipv6.host, b"::1");
        assert_eq!(ipv6.port, 443);

        let zone = Proxy::parse(b"http://[fe80::1%25eth0]:3128").unwrap();
        assert_eq!(zone.host, b"fe80::1%25eth0");
        assert_eq!(zone.port, 3128);

        let encoded = Proxy::parse(b"http://%6cocal%2EHost:3128").unwrap();
        assert_eq!(encoded.host, b"local.host");
        assert_eq!(encoded.port, 3128);

        assert_eq!(Proxy::parse(b"http://proxy:65535").unwrap().port, 65535);
        for invalid in [
            &b""[..],
            b"ftp://proxy.example",
            b"proxy.example:0",
            b"proxy.example:99999",
            b"proxy.example:65536",
            b"proxy.example:",
            b"http://:8080",
            b"http://[::1:8080",
            b"http://2001:db8::1:8080",
        ] {
            assert_eq!(Proxy::parse(invalid), None, "{invalid:?}");
        }
    }

    #[test]
    fn environment_configuration() {
        let (configuration, invalid) = configuration_from(&[
            ("all_proxy", "socks5://all"),
            ("https_proxy", "http://secure"),
            ("ALL_PROXY", "http://ignored"),
            ("HTTP_PROXY", "http://upper"),
            ("NO_PROXY", "LocalHost, .Internal.Example corp.example."),
        ]);
        assert_eq!(invalid, Vec::<String>::new());
        assert_eq!(configuration.http_proxy.as_ref().unwrap().host, b"all");
        assert_eq!(configuration.https_proxy.as_ref().unwrap().host, b"secure");
        assert_eq!(
            configuration.no_proxy,
            vec![
                b"localhost".to_vec(),
                b".internal.example".to_vec(),
                b"corp.example.".to_vec()
            ]
        );

        let (configuration, invalid) =
            configuration_from(&[("http_proxy", "ftp://invalid"), ("all_proxy", "http://all")]);
        assert_eq!(invalid, vec!["ftp://invalid".to_string()]);
        assert_eq!(configuration.http_proxy.as_ref().unwrap().host, b"all");
        assert_eq!(configuration.https_proxy.as_ref().unwrap().host, b"all");

        let (configuration, _) = configuration_from(&[("http_proxy", " "), ("https_proxy", "http://upper")]);
        assert_eq!(configuration.http_proxy, None);
        assert_eq!(configuration.https_proxy.as_ref().unwrap().host, b"upper");
    }

    #[test]
    fn curl_urls() {
        assert_eq!(
            proxy(ProxyType::Http, "proxy.example", 8080).to_curl_url(),
            b"http://proxy.example:8080"
        );
        assert_eq!(
            proxy(ProxyType::Socks5Hostname, "::1", 1080).to_curl_url(),
            b"socks5h://[::1]:1080"
        );

        let mut with_userinfo = proxy(ProxyType::Https, "proxy.example", 443);
        with_userinfo.userinfo = b"user:secret".to_vec();
        assert_eq!(with_userinfo.to_curl_url(), b"https://user:secret@proxy.example:443");
    }

    #[test]
    fn proxies_by_scheme() {
        let configuration = configuration(&[]);
        assert_eq!(
            configuration.proxy_for("http", Some("a.example")),
            configuration.http_proxy.as_ref()
        );
        assert_eq!(
            configuration.proxy_for("ws", Some("a.example")),
            configuration.http_proxy.as_ref()
        );
        assert_eq!(
            configuration.proxy_for("wss", Some("a.example")),
            configuration.https_proxy.as_ref()
        );
        assert_eq!(configuration.proxy_for("ftp", Some("a.example")), None);
        assert_eq!(configuration.proxy_for("http", None), None);
    }

    #[test]
    fn excluded_hosts() {
        let with_exclusions = configuration(&[".example.com", "localhost.", "10.0.0.0/8", "fe80::/10", "192.168.1.5"]);
        let is_proxied = |host| with_exclusions.proxy_for("http", Some(host)).is_some();

        assert!(!is_proxied("example.com"));
        assert!(!is_proxied("WWW.Example.com."));
        assert!(is_proxied("notexample.com"));
        assert!(!is_proxied("localhost"));
        assert!(!is_proxied("10.20.30.40"));
        assert!(is_proxied("11.0.0.1"));
        assert!(!is_proxied("192.168.1.5"));
        assert!(is_proxied("192.168.1.6"));
        assert!(!is_proxied("[fe80::1]"));
        assert!(is_proxied("[2001:db8::1]"));

        assert!(configuration(&["*"]).proxy_for("https", Some("a.example")).is_none());
    }
}
