/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Content Security Policy source expressions: <https://w3c.github.io/webappsec-csp/#source-expression>

use std::ops::Range;

/// The parts of a source expression that the productions of a directive can name, as code unit ranges of the input.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SourceExpressionParseResult {
    pub scheme_part: Option<Range<usize>>,
    pub host_part: Option<Range<usize>>,
    pub port_part: Option<Range<usize>>,
    pub path_part: Option<Range<usize>>,
    pub keyword_source: Option<Range<usize>>,
    pub base64_value: Option<Range<usize>>,
    pub hash_algorithm: Option<Range<usize>>,
}

/// The productions of a source expression. The values match `Production` in `SourceExpression.h`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Production {
    SchemeSource = 0,
    HostSource = 1,
    KeywordSource = 2,
    NonceSource = 3,
    HashSource = 4,
}

/// The code units of a string that C++ lends, in the storage that it has.
#[derive(Clone, Copy)]
pub enum Input<'a> {
    Ascii(&'a [u8]),
    Latin1(&'a [u8]),
    Utf16(&'a [u16]),
}

impl Input<'_> {
    fn len(self) -> usize {
        match self {
            Self::Ascii(bytes) | Self::Latin1(bytes) => bytes.len(),
            Self::Utf16(units) => units.len(),
        }
    }

    fn get(self, index: usize) -> Option<u16> {
        match self {
            Self::Ascii(bytes) => bytes.get(index).copied().map(u16::from),
            Self::Latin1(bytes) => bytes.get(index).copied().map(u16::from),
            Self::Utf16(units) => units.get(index).copied(),
        }
    }
}

/// <https://w3c.github.io/webappsec-csp/#grammardef-keyword-source>
const KEYWORD_SOURCES: &[&str] = &[
    "'self'",
    "'unsafe-inline'",
    "'unsafe-eval'",
    "'strict-dynamic'",
    "'unsafe-hashes'",
    "'report-sample'",
    "'unsafe-allow-redirects'",
    "'trusted-types-eval'",
    "'wasm-unsafe-eval'",
];

fn is_ascii_alpha(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|byte| byte.is_ascii_alphabetic())
}

fn is_ascii_digit(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|byte| byte.is_ascii_digit())
}

fn is_ascii_hex_digit(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|byte| byte.is_ascii_hexdigit())
}

fn is_unreserved(unit: u16) -> bool {
    is_ascii_alpha(unit) || is_ascii_digit(unit) || matches!(unit, 0x2D | 0x2E | 0x5F | 0x7E)
}

fn is_sub_delim(unit: u16) -> bool {
    // sub-delims = "!" / "$" / "&" / "'" / "(" / ")"
    //             / "*" / "+" / "," / ";" / "="
    // NOTE: This does not contain ';' and ',' as per the requirement specified in parse_path_part.
    matches!(unit, 0x21 | 0x24 | 0x26 | 0x27 | 0x28 | 0x29 | 0x2A | 0x2B | 0x3D)
}

fn is_base64_value_character(unit: u16) -> bool {
    is_ascii_alpha(unit) || is_ascii_digit(unit) || matches!(unit, 0x2B | 0x2F | 0x2D | 0x5F)
}

struct Parser<'a> {
    input: Input<'a>,
    position: usize,
    result: SourceExpressionParseResult,
}

impl<'a> Parser<'a> {
    fn new(input: Input<'a>) -> Self {
        Self {
            input,
            position: 0,
            result: SourceExpressionParseResult::default(),
        }
    }

    fn is_eof(&self) -> bool {
        self.position >= self.input.len()
    }

    fn peek(&self) -> Option<u16> {
        self.input.get(self.position)
    }

    fn consume_specific(&mut self, unit: u16) -> bool {
        if self.peek() == Some(unit) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn consume_specific_with_predicate(&mut self, predicate: impl Fn(u16) -> bool) -> bool {
        if self.peek().is_some_and(predicate) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn consume_while(&mut self, predicate: impl Fn(u16) -> bool) {
        while self.peek().is_some_and(&predicate) {
            self.position += 1;
        }
    }

    /// Consumes `string` when the input at the current position is `string`, whose code units are ASCII.
    fn consume_ascii_string(&mut self, string: &str) -> bool {
        let matches = string
            .bytes()
            .enumerate()
            .all(|(index, byte)| self.input.get(self.position + index) == Some(u16::from(byte)));
        if matches {
            self.position += string.len();
        }
        matches
    }

    fn consume_ascii_string_ignoring_case(&mut self, string: &str) -> bool {
        let matches = string.bytes().enumerate().all(|(index, byte)| {
            self.input
                .get(self.position + index)
                .and_then(|unit| u8::try_from(unit).ok())
                .is_some_and(|unit| unit.eq_ignore_ascii_case(&byte))
        });
        if matches {
            self.position += string.len();
        }
        matches
    }

    fn span_from(&self, start: usize) -> Range<usize> {
        start..self.position
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-scheme-source
    fn parse_scheme_source(&mut self) -> bool {
        // ; Schemes: "https:" / "custom-scheme:" / "another.custom-scheme:"
        // scheme-source = scheme-part ":"
        if !self.parse_scheme_part() {
            return false;
        }

        self.consume_specific(u16::from(b':'))
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-scheme-part
    fn parse_scheme_part(&mut self) -> bool {
        // scheme-part = scheme
        // ; scheme is defined in section 3.1 of RFC 3986.
        let start = self.position;

        if !self.parse_scheme() {
            return false;
        }

        self.result.scheme_part = Some(self.span_from(start));
        true
    }

    // https://datatracker.ietf.org/doc/html/rfc3986#section-3.1
    fn parse_scheme(&mut self) -> bool {
        // scheme = ALPHA *( ALPHA / DIGIT / "+" / "-" / "." )
        if !self.consume_specific_with_predicate(is_ascii_alpha) {
            return false;
        }

        self.consume_while(|unit| is_ascii_alpha(unit) || is_ascii_digit(unit) || matches!(unit, 0x2B | 0x2D | 0x2E));
        true
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-host-source
    fn parse_host_source(&mut self) -> bool {
        // ; Hosts: "example.com" / "*.example.com" / "https://*.example.com:12/path/to/file.js"
        // host-source = [ scheme-part "://" ] host-part [ ":" port-part ] [ path-part ]
        let saved_position = self.position;
        let saved_scheme_part = self.result.scheme_part.clone();

        let has_scheme = self.parse_scheme_part() && self.consume_ascii_string("://");
        if !has_scheme {
            self.position = saved_position;
            self.result.scheme_part = saved_scheme_part;
        }

        if !self.parse_host_part() {
            return false;
        }

        if self.consume_specific(u16::from(b':')) && !self.parse_port_part() {
            return false;
        }

        let _ = self.parse_path_part();
        true
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-host-part
    fn parse_host_part(&mut self) -> bool {
        // host-part = "*" / [ "*." ] 1*host-char *( "." 1*host-char ) [ "." ]
        let start = self.position;

        if self.consume_specific(u16::from(b'*')) && !self.consume_specific(u16::from(b'.')) {
            self.result.host_part = Some(self.span_from(start));
            return true;
        }

        if !self.parse_host_char() {
            return false;
        }

        while self.parse_host_char() {}

        while self.consume_specific(u16::from(b'.')) {
            if self.parse_host_char() {
                while self.parse_host_char() {}
            } else {
                break;
            }
        }

        self.result.host_part = Some(self.span_from(start));
        true
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-host-char
    fn parse_host_char(&mut self) -> bool {
        // host-char = ALPHA / DIGIT / "-"
        self.consume_specific_with_predicate(is_ascii_alpha)
            || self.consume_specific_with_predicate(is_ascii_digit)
            || self.consume_specific(u16::from(b'-'))
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-port-part
    fn parse_port_part(&mut self) -> bool {
        // port-part = 1*DIGIT / "*"
        let start = self.position;

        if self.consume_specific(u16::from(b'*')) {
            self.result.port_part = Some(self.span_from(start));
            return true;
        }

        if !self.consume_specific_with_predicate(is_ascii_digit) {
            return false;
        }

        self.consume_while(is_ascii_digit);

        self.result.port_part = Some(self.span_from(start));
        true
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-path-part
    fn parse_path_part(&mut self) -> bool {
        // path-part = path-absolute (but not including ";" or ",")
        // ; path-absolute is defined in section 3.3 of RFC 3986.
        let start = self.position;

        if !self.parse_path_absolute() {
            return false;
        }

        self.result.path_part = Some(self.span_from(start));
        true
    }

    // https://datatracker.ietf.org/doc/html/rfc3986#section-3.3
    fn parse_path_absolute(&mut self) -> bool {
        // path-absolute = "/" [ segment-nz *( "/" segment ) ]
        if !self.consume_specific(u16::from(b'/')) {
            return false;
        }

        if self.parse_segment_non_zero() {
            while self.consume_specific(u16::from(b'/')) {
                self.parse_segment();
            }
        }

        true
    }

    // https://datatracker.ietf.org/doc/html/rfc3986#section-3.3
    fn parse_segment(&mut self) {
        // segment = *pchar
        while self.parse_path_character() {}
    }

    // https://datatracker.ietf.org/doc/html/rfc3986#section-3.3
    fn parse_segment_non_zero(&mut self) -> bool {
        // segment-nz = 1*pchar
        if !self.parse_path_character() {
            return false;
        }

        while self.parse_path_character() {}

        true
    }

    // https://datatracker.ietf.org/doc/html/rfc3986#section-3.3
    fn parse_path_character(&mut self) -> bool {
        // pchar = unreserved / pct-encoded / sub-delims / ":" / "@"
        self.parse_unreserved()
            || self.parse_percent_encoded()
            || self.parse_sub_delims()
            || self.consume_specific_with_predicate(|unit| unit == u16::from(b':') || unit == u16::from(b'@'))
    }

    // https://datatracker.ietf.org/doc/html/rfc3986#section-2.3
    fn parse_unreserved(&mut self) -> bool {
        // unreserved = ALPHA / DIGIT / "-" / "." / "_" / "~"
        self.consume_specific_with_predicate(is_unreserved)
    }

    // https://datatracker.ietf.org/doc/html/rfc3986#section-2.1
    fn parse_percent_encoded(&mut self) -> bool {
        // pct-encoded = "%" HEXDIG HEXDIG
        self.consume_specific(u16::from(b'%'))
            && self.consume_specific_with_predicate(is_ascii_hex_digit)
            && self.consume_specific_with_predicate(is_ascii_hex_digit)
    }

    // https://datatracker.ietf.org/doc/html/rfc3986#section-2.2
    fn parse_sub_delims(&mut self) -> bool {
        // sub-delims = "!" / "$" / "&" / "'" / "(" / ")"
        //             / "*" / "+" / "," / ";" / "="
        // NOTE: This does not contain ';' and ',' as per the requirement specified in parse_path_part.
        self.consume_specific_with_predicate(is_sub_delim)
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-keyword-source
    fn parse_keyword_source(&mut self) -> bool {
        // ; Keywords:
        // keyword-source = "'self'" / "'unsafe-inline'" / "'unsafe-eval'"
        //                  / "'strict-dynamic'" / "'unsafe-hashes'" /
        //                  / "'report-sample'" / "'unsafe-allow-redirects'"
        //                  / "'wasm-unsafe-eval'"
        let start = self.position;

        for keyword in KEYWORD_SOURCES {
            if self.consume_ascii_string(keyword) {
                self.result.keyword_source = Some(self.span_from(start));
                return true;
            }
        }

        false
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-nonce-source
    fn parse_nonce_source(&mut self) -> bool {
        // ; Nonces: 'nonce-[nonce goes here]'
        // nonce-source = "'nonce-" base64-value "'"
        if !self.consume_ascii_string_ignoring_case("'nonce-") {
            return false;
        }

        if !self.parse_base64_value() {
            return false;
        }

        self.consume_specific(u16::from(b'\''))
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-base64-value
    fn parse_base64_value(&mut self) -> bool {
        // base64-value = 1*( ALPHA / DIGIT / "+" / "/" / "-" / "_" )*2( "=" )
        let start = self.position;

        if !self.consume_specific_with_predicate(is_base64_value_character) {
            return false;
        }

        self.consume_while(is_base64_value_character);
        let _ = self.consume_specific(u16::from(b'='));
        let _ = self.consume_specific(u16::from(b'='));

        self.result.base64_value = Some(self.span_from(start));
        true
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-hash-source
    fn parse_hash_source(&mut self) -> bool {
        // ; Digests: 'sha256-[digest goes here]'
        // hash-source = "'" hash-algorithm "-" base64-value "'"
        if !self.consume_specific(u16::from(b'\'')) {
            return false;
        }

        if !self.parse_hash_algorithm() {
            return false;
        }

        if !self.consume_specific(u16::from(b'-')) {
            return false;
        }

        if !self.parse_base64_value() {
            return false;
        }

        self.consume_specific(u16::from(b'\''))
    }

    // https://w3c.github.io/webappsec-csp/#grammardef-hash-algorithm
    fn parse_hash_algorithm(&mut self) -> bool {
        // hash-algorithm = "sha256" / "sha384" / "sha512"
        let start = self.position;
        if !(self.consume_ascii_string_ignoring_case("sha256")
            || self.consume_ascii_string_ignoring_case("sha384")
            || self.consume_ascii_string_ignoring_case("sha512"))
        {
            return false;
        }

        self.result.hash_algorithm = Some(self.span_from(start));
        true
    }
}

// https://w3c.github.io/webappsec-csp/#source-expressions
pub fn parse_source_expression(production: Production, input: Input<'_>) -> Option<SourceExpressionParseResult> {
    let mut parser = Parser::new(input);

    let parsed = match production {
        Production::SchemeSource => parser.parse_scheme_source(),
        Production::HostSource => parser.parse_host_source(),
        Production::KeywordSource => parser.parse_keyword_source(),
        Production::NonceSource => parser.parse_nonce_source(),
        Production::HashSource => parser.parse_hash_source(),
    };
    if !parsed {
        return None;
    }

    // If we parsed successfully but didn't reach the end, the string doesn't match the given production.
    if !parser.is_eof() {
        return None;
    }

    Some(parser.result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Range;

    fn parse(production: Production, input: &str) -> Option<SourceExpressionParseResult> {
        let units: Vec<u16> = input.encode_utf16().collect();
        parse_source_expression(production, Input::Utf16(&units))
    }

    fn slice(input: &str, range: Option<Range<usize>>) -> Option<String> {
        let units: Vec<u16> = input.encode_utf16().collect();
        range.map(|range| String::from_utf16(&units[range]).unwrap())
    }

    #[test]
    fn parses_scheme_sources() {
        let input = "https:";
        let result = parse(Production::SchemeSource, input).unwrap();
        assert_eq!(slice(input, result.scheme_part), Some("https".to_owned()));
        assert_eq!(
            parse(Production::SchemeSource, "custom-scheme:").unwrap().scheme_part,
            Some(0..13)
        );
        assert_eq!(
            parse(Production::SchemeSource, "a+b-c.d:").unwrap().scheme_part,
            Some(0..7)
        );

        assert!(parse(Production::SchemeSource, "https").is_none());
        assert!(parse(Production::SchemeSource, "https:/").is_none());
        assert!(parse(Production::SchemeSource, "1http:").is_none());
        assert!(parse(Production::SchemeSource, "").is_none());
    }

    #[test]
    fn parses_host_sources() {
        let input = "example.com";
        let result = parse(Production::HostSource, input).unwrap();
        assert_eq!(slice(input, result.host_part), Some("example.com".to_owned()));
        assert_eq!(result.path_part, None);

        let input = "*.example.com";
        let result = parse(Production::HostSource, input).unwrap();
        assert_eq!(slice(input, result.host_part), Some("*.example.com".to_owned()));

        let input = "*";
        let result = parse(Production::HostSource, input).unwrap();
        assert_eq!(slice(input, result.host_part), Some("*".to_owned()));

        let input = "https://*.example.com:12/path/to/file.js";
        let result = parse(Production::HostSource, input).unwrap();
        assert_eq!(slice(input, result.scheme_part), Some("https".to_owned()));
        assert_eq!(slice(input, result.host_part), Some("*.example.com".to_owned()));
        assert_eq!(slice(input, result.port_part), Some("12".to_owned()));
        assert_eq!(slice(input, result.path_part), Some("/path/to/file.js".to_owned()));

        let input = "example.com:*";
        let result = parse(Production::HostSource, input).unwrap();
        assert_eq!(slice(input, result.port_part), Some("*".to_owned()));

        let input = "example.com/a%20b";
        let result = parse(Production::HostSource, input).unwrap();
        assert_eq!(slice(input, result.host_part), Some("example.com".to_owned()));
        assert_eq!(slice(input, result.path_part), Some("/a%20b".to_owned()));

        assert!(parse(Production::HostSource, "*.").is_none());
        assert!(parse(Production::HostSource, "example.com:").is_none());
        assert!(parse(Production::HostSource, "example.com:abc").is_none());
        assert!(parse(Production::HostSource, "example.com/a b").is_none());
        assert!(parse(Production::HostSource, "exa mple.com").is_none());
        assert!(parse(Production::HostSource, "").is_none());
    }

    #[test]
    fn parses_keyword_sources() {
        for keyword in [
            "'self'",
            "'unsafe-inline'",
            "'unsafe-eval'",
            "'strict-dynamic'",
            "'unsafe-hashes'",
            "'report-sample'",
            "'unsafe-allow-redirects'",
            "'trusted-types-eval'",
            "'wasm-unsafe-eval'",
        ] {
            let result = parse(Production::KeywordSource, keyword).unwrap();
            assert_eq!(slice(keyword, result.keyword_source), Some(keyword.to_owned()));
        }

        assert!(parse(Production::KeywordSource, "'none'").is_none());
        assert!(parse(Production::KeywordSource, "'SELF'").is_none());
        assert!(parse(Production::KeywordSource, "self").is_none());
        assert!(parse(Production::KeywordSource, "").is_none());
    }

    #[test]
    fn parses_nonce_sources() {
        let input = "'nonce-abc123=='";
        let result = parse(Production::NonceSource, input).unwrap();
        assert_eq!(slice(input, result.base64_value), Some("abc123==".to_owned()));

        let input = "'NONCE-abc'";
        let result = parse(Production::NonceSource, input).unwrap();
        assert_eq!(slice(input, result.base64_value), Some("abc".to_owned()));

        assert!(parse(Production::NonceSource, "'nonce-'").is_none());
        assert!(parse(Production::NonceSource, "'nonce").is_none());
        assert!(parse(Production::NonceSource, "'nonce-abc'x").is_none());
        assert!(parse(Production::NonceSource, "nonce-abc").is_none());
        assert!(parse(Production::NonceSource, "").is_none());
    }

    #[test]
    fn parses_hash_sources() {
        let input = "'sha256-abc='";
        let result = parse(Production::HashSource, input).unwrap();
        assert_eq!(slice(input, result.hash_algorithm), Some("sha256".to_owned()));
        assert_eq!(slice(input, result.base64_value), Some("abc=".to_owned()));

        let input = "'SHA384-abc'";
        let result = parse(Production::HashSource, input).unwrap();
        assert_eq!(slice(input, result.hash_algorithm), Some("SHA384".to_owned()));
        assert_eq!(slice(input, result.base64_value), Some("abc".to_owned()));

        assert!(parse(Production::HashSource, "'sha512-abc'").is_some());
        assert!(parse(Production::HashSource, "'md5-abc'").is_none());
        assert!(parse(Production::HashSource, "'sha256-'").is_none());
        assert!(parse(Production::HashSource, "'sha256-abc").is_none());
        assert!(parse(Production::HashSource, "sha256-abc").is_none());
        assert!(parse(Production::HashSource, "").is_none());
    }

    #[test]
    fn rejects_non_ascii_code_units() {
        let input: Vec<u16> = "example.comé".encode_utf16().collect();
        assert!(parse_source_expression(Production::HostSource, Input::Utf16(&input)).is_none());

        let input: Vec<u16> = "httpsé:".encode_utf16().collect();
        assert!(parse_source_expression(Production::SchemeSource, Input::Utf16(&input)).is_none());
    }
}
