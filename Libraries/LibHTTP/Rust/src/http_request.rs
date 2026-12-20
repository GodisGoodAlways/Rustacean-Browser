/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Raw HTTP request parsing, method rules, and the quoted-string helper used by LibHTTP.

use ak::GenericLexer;

use crate::header::Header;
use crate::http::{
    collect_an_http_quoted_string_extracting_the_value, is_cors_safelisted_method, is_forbidden_method, is_method,
    normalize_method,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    RequestTooLarge = 0,
    RequestIncomplete = 1,
    UnsupportedMethod = 3,
    InvalidURL = 4,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParsedRequest {
    /// The value of the matching C++ `HttpRequest::Method` enum.
    pub method: u8,
    pub resource: Vec<u8>,
    pub headers: Vec<Header>,
    pub body: Vec<u8>,
}

fn peek(raw_request: &[u8], index: usize, offset: usize) -> u8 {
    index
        .checked_add(offset)
        .and_then(|position| raw_request.get(position))
        .copied()
        .unwrap_or(0)
}

fn consume(raw_request: &[u8], index: &mut usize) -> u8 {
    let byte = raw_request[*index];
    *index += 1;
    byte
}

fn method_code(method: &[u8]) -> Option<u8> {
    match method {
        b"HEAD" => Some(1),
        b"GET" => Some(2),
        b"POST" => Some(3),
        b"DELETE" => Some(4),
        b"PATCH" => Some(5),
        b"OPTIONS" => Some(6),
        b"TRACE" => Some(7),
        b"CONNECT" => Some(8),
        b"PUT" => Some(9),
        _ => None,
    }
}

pub fn parse_raw_request(raw_request: &[u8]) -> Result<ParsedRequest, ParseError> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        InMethod,
        InResource,
        InProtocol,
        InHeaderName,
        InHeaderValue,
        InBody,
    }

    let mut state = State::InMethod;
    let mut index = 0;

    let mut buffer = Vec::new();
    let mut content_length: Option<u32> = None;
    let mut method = Vec::new();
    let mut resource = Vec::new();
    let mut headers = Vec::new();
    let mut current_header = Header::default();

    while index < raw_request.len() {
        // FIXME: Figure out what the appropriate limitations should be.
        if buffer.len() > 65536 {
            return Err(ParseError::RequestTooLarge);
        }

        match state {
            State::InMethod => {
                if peek(raw_request, index, 0) == b' ' {
                    consume(raw_request, &mut index);
                    method = std::mem::take(&mut buffer);
                    state = State::InResource;
                } else {
                    buffer.push(consume(raw_request, &mut index));
                }
            }
            State::InResource => {
                if peek(raw_request, index, 0) == b' ' {
                    consume(raw_request, &mut index);
                    resource = std::mem::take(&mut buffer);
                    state = State::InProtocol;
                } else {
                    buffer.push(consume(raw_request, &mut index));
                }
            }
            State::InProtocol => {
                if peek(raw_request, index, 0) == b'\r' && peek(raw_request, index, 1) == b'\n' {
                    consume(raw_request, &mut index);
                    consume(raw_request, &mut index);
                    buffer.clear();
                    state = State::InHeaderName;
                } else {
                    buffer.push(consume(raw_request, &mut index));
                }
            }
            State::InHeaderName => {
                if peek(raw_request, index, 0) == b':' && peek(raw_request, index, 1) == b' ' {
                    consume(raw_request, &mut index);
                    consume(raw_request, &mut index);
                    current_header.name = std::mem::take(&mut buffer);
                    state = State::InHeaderValue;
                } else {
                    buffer.push(consume(raw_request, &mut index));
                }
            }
            State::InHeaderValue => {
                if peek(raw_request, index, 0) == b'\r' && peek(raw_request, index, 1) == b'\n' {
                    consume(raw_request, &mut index);
                    consume(raw_request, &mut index);

                    // Detect end of headers
                    let mut next_state = State::InHeaderName;
                    if peek(raw_request, index, 0) == b'\r' && peek(raw_request, index, 1) == b'\n' {
                        consume(raw_request, &mut index);
                        consume(raw_request, &mut index);
                        next_state = State::InBody;
                    }

                    current_header.value = std::mem::take(&mut buffer);

                    if current_header.name.eq_ignore_ascii_case(b"Content-Length") {
                        content_length = std::str::from_utf8(&current_header.value)
                            .ok()
                            .and_then(|value| value.parse::<u32>().ok());
                    }

                    headers.push(std::mem::take(&mut current_header));
                    state = next_state;
                } else {
                    buffer.push(consume(raw_request, &mut index));
                }
            }
            State::InBody => {
                buffer.push(consume(raw_request, &mut index));
            }
        }
    }

    if state != State::InBody {
        return Err(ParseError::RequestIncomplete);
    }

    let body = buffer;
    if content_length.is_some_and(|content_length| content_length as usize != body.len()) {
        return Err(ParseError::RequestIncomplete);
    }

    let Some(method) = method_code(&method) else {
        return Err(ParseError::UnsupportedMethod);
    };

    let (path, query) = match resource.iter().position(|&byte| byte == b'?') {
        Some(position) => (&resource[..position], Some(&resource[position + 1..])),
        None => (resource.as_slice(), None),
    };
    if std::str::from_utf8(path).is_err() || query.is_some_and(|query| std::str::from_utf8(query).is_err()) {
        return Err(ParseError::InvalidURL);
    }

    Ok(ParsedRequest {
        method,
        resource,
        headers,
        body,
    })
}

pub fn quoted_string(input: &[u8], position_start: usize, extract_value: bool) -> (Vec<u8>, usize) {
    let slice = &input[position_start..];
    let mut lexer = GenericLexer::new(slice);
    let parsed = collect_an_http_quoted_string_extracting_the_value(&mut lexer);
    let end = position_start + lexer.tell();
    if extract_value {
        (parsed.value, end)
    } else {
        (input[position_start..end].to_vec(), end)
    }
}

pub fn method_is_valid(method: &[u8]) -> bool {
    is_method(method)
}

pub fn method_is_cors_safelisted(method: &[u8]) -> bool {
    is_cors_safelisted_method(method)
}

pub fn method_is_forbidden(method: &[u8]) -> bool {
    is_forbidden_method(method)
}

pub fn method_normalize(method: &[u8]) -> Vec<u8> {
    normalize_method(method).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_get_request() {
        let parsed =
            parse_raw_request(b"GET /index.html?a=1 HTTP/1.1\r\nHost: example.com\r\n\r\n").expect("valid request");
        assert_eq!(parsed.method, 2);
        assert_eq!(parsed.resource, b"/index.html?a=1");
        assert_eq!(parsed.headers.len(), 1);
        assert_eq!(parsed.headers[0].name, b"Host");
        assert_eq!(parsed.headers[0].value, b"example.com");
        assert!(parsed.body.is_empty());
    }

    #[test]
    fn parses_body_and_content_length() {
        let parsed = parse_raw_request(b"POST /submit HTTP/1.1\r\ncontent-length: 5\r\nX-Test: yes\r\n\r\nhello")
            .expect("valid request");
        assert_eq!(parsed.method, 3);
        assert_eq!(parsed.body, b"hello");
        assert_eq!(parsed.headers[1].name, b"X-Test");
    }

    #[test]
    fn rejects_incomplete_and_large_requests() {
        assert_eq!(
            parse_raw_request(b"GET / HTTP/1.1\r\nHost: example.com\r\n"),
            Err(ParseError::RequestIncomplete)
        );
        assert_eq!(
            parse_raw_request(b"POST / HTTP/1.1\r\nContent-Length: 2\r\n\r\na"),
            Err(ParseError::RequestIncomplete)
        );
        let mut large = b"GET /".to_vec();
        large.extend(std::iter::repeat_n(b'a', 65537));
        assert_eq!(parse_raw_request(&large), Err(ParseError::RequestTooLarge));
    }

    #[test]
    fn rejects_unsupported_methods_and_invalid_resource_utf8() {
        assert_eq!(
            parse_raw_request(b"BREW / HTTP/1.1\r\nHost: example.com\r\n\r\n"),
            Err(ParseError::UnsupportedMethod)
        );
        assert_eq!(
            parse_raw_request(b"GET /\xff HTTP/1.1\r\nHost: example.com\r\n\r\n"),
            Err(ParseError::InvalidURL)
        );
    }

    #[test]
    fn classifies_and_normalizes_methods() {
        assert!(method_is_valid(b"GET"));
        assert!(!method_is_valid(b""));
        assert!(!method_is_valid(b"GET POST"));
        assert!(method_is_cors_safelisted(b"POST"));
        assert!(!method_is_cors_safelisted(b"PATCH"));
        assert!(method_is_forbidden(b"trace"));
        assert!(!method_is_forbidden(b"GET"));
        assert_eq!(method_normalize(b"get"), b"GET");
        assert_eq!(method_normalize(b"patch"), b"patch");
    }

    #[test]
    fn collects_quoted_strings_with_and_without_escapes() {
        let input = b"foo \"a\\\"b\" tail";
        let (value, end) = quoted_string(input, 4, true);
        assert_eq!(value, b"a\"b");
        assert_eq!(end, 10);
        let (value, end) = quoted_string(input, 4, false);
        assert_eq!(value, b"\"a\\\"b\"");
        assert_eq!(end, 10);
        let (value, end) = quoted_string(b"\"unterminated", 0, true);
        assert_eq!(value, b"unterminated");
        assert_eq!(end, 13);
        let (value, end) = quoted_string(b"\"tail\\", 0, true);
        assert_eq!(value, b"tail\\");
        assert_eq!(end, 6);
    }
}
