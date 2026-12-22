/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Content-Disposition header parsing.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContentDisposition {
    pub is_attachment: bool,
    pub filename: Option<Vec<u8>>,
}

fn trim_wsp(mut value: &[u8]) -> &[u8] {
    while let Some((first, rest)) = value.split_first() {
        if *first == b' ' || *first == b'\t' {
            value = rest;
        } else {
            break;
        }
    }
    while let Some((last, rest)) = value.split_last() {
        if *last == b' ' || *last == b'\t' {
            value = rest;
        } else {
            break;
        }
    }
    value
}

fn split_parameters(value: &[u8]) -> Vec<&[u8]> {
    let mut parameters = Vec::new();
    let mut in_quoted_string = false;
    let mut escaped = false;
    let mut parameter_start = 0;

    for (index, &byte) in value.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quoted_string && byte == b'\\' {
            escaped = true;
            continue;
        }
        if byte == b'"' {
            in_quoted_string = !in_quoted_string;
            continue;
        }
        if byte != b';' || in_quoted_string {
            continue;
        }
        parameters.push(trim_wsp(&value[parameter_start..index]));
        parameter_start = index + 1;
    }
    parameters.push(trim_wsp(&value[parameter_start..]));
    parameters
}

fn parse_parameter_value(mut value: &[u8]) -> Vec<u8> {
    value = trim_wsp(value);
    if !value.starts_with(b"\"") {
        return value.to_vec();
    }

    let mut result = Vec::new();
    let mut escaped = false;
    for &byte in &value[1..] {
        if escaped {
            result.push(byte);
            escaped = false;
            continue;
        }
        if byte == b'\\' {
            escaped = true;
            continue;
        }
        if byte == b'"' {
            break;
        }
        result.push(byte);
    }
    result
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

// https://url.spec.whatwg.org/#percent-decode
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

fn parse_extended_filename(value: &[u8]) -> Option<Vec<u8>> {
    let decoded = parse_parameter_value(value);
    let Some(first_separator) = decoded.iter().position(|&byte| byte == b'\'') else {
        return Some(percent_decode(&decoded));
    };
    let Some(second_separator) = decoded[first_separator + 1..]
        .iter()
        .position(|&byte| byte == b'\'')
        .map(|position| first_separator + 1 + position)
    else {
        return None;
    };
    Some(percent_decode(&decoded[second_separator + 1..]))
}

pub fn parse_content_disposition(header_value: &[u8]) -> ContentDisposition {
    let parameters = split_parameters(header_value);
    let is_attachment = parameters
        .first()
        .is_some_and(|value| value.eq_ignore_ascii_case(b"attachment"));

    let mut filename = None;
    let mut extended_filename = None;
    for parameter in parameters.iter().skip(1) {
        let Some(equals_index) = parameter.iter().position(|&byte| byte == b'=') else {
            continue;
        };
        let name = trim_wsp(&parameter[..equals_index]);
        let value = &parameter[equals_index + 1..];
        if name.eq_ignore_ascii_case(b"filename*") {
            extended_filename = parse_extended_filename(value);
        } else if name.eq_ignore_ascii_case(b"filename") {
            filename = Some(parse_parameter_value(value));
        }
    }

    // NB: An empty filename* does not win over filename, and an empty filename leaves no filename.
    let filename = if extended_filename.as_ref().is_some_and(|name| !name.is_empty()) {
        extended_filename
    } else if filename.as_ref().is_some_and(|name| !name.is_empty()) {
        filename
    } else {
        None
    };

    ContentDisposition { is_attachment, filename }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_attachment_and_quoted_filenames() {
        let disposition = parse_content_disposition(b"attachment; filename=\"report.pdf\"");
        assert!(disposition.is_attachment);
        assert_eq!(disposition.filename.as_deref(), Some(&b"report.pdf"[..]));

        let disposition = parse_content_disposition(b"ATTACHMENT; FileName = \"a;b.txt\"");
        assert!(disposition.is_attachment);
        assert_eq!(disposition.filename.as_deref(), Some(&b"a;b.txt"[..]));

        let disposition = parse_content_disposition(b"inline");
        assert!(!disposition.is_attachment);
        assert_eq!(disposition.filename, None);
    }

    #[test]
    fn unescapes_quoted_parameter_values() {
        let disposition = parse_content_disposition(b"attachment; filename=\"a\\\"b\\\\c.txt\"");
        assert_eq!(disposition.filename.as_deref(), Some(&b"a\"b\\c.txt"[..]));

        let disposition = parse_content_disposition(b"attachment; filename=plain.txt ");
        assert_eq!(disposition.filename.as_deref(), Some(&b"plain.txt"[..]));

        let disposition = parse_content_disposition(b"attachment; filename=\"unterminated");
        assert_eq!(disposition.filename.as_deref(), Some(&b"unterminated"[..]));
    }

    #[test]
    fn decodes_extended_filenames() {
        let disposition = parse_content_disposition(b"attachment; filename*=UTF-8''na%C3%AFve%20file.txt");
        assert_eq!(disposition.filename.as_deref(), Some(&b"na\xc3\xafve file.txt"[..]));

        let disposition = parse_content_disposition(b"attachment; filename*=UTF-8''a%ZZb%2");
        assert_eq!(disposition.filename.as_deref(), Some(&b"a%ZZb%2"[..]));

        let disposition = parse_content_disposition(b"attachment; filename*=UTF-8");
        assert_eq!(disposition.filename.as_deref(), Some(&b"UTF-8"[..]));

        let disposition = parse_content_disposition(b"attachment; filename*=UTF-8''");
        assert_eq!(disposition.filename, None);
    }

    #[test]
    fn prefers_extended_filename_and_falls_back_when_malformed() {
        let disposition = parse_content_disposition(b"attachment; filename=fallback.txt; filename*=UTF-8''chosen.txt");
        assert_eq!(disposition.filename.as_deref(), Some(&b"chosen.txt"[..]));

        let disposition = parse_content_disposition(b"attachment; filename=fallback.txt; filename*=UTF-8'broken");
        assert_eq!(disposition.filename.as_deref(), Some(&b"fallback.txt"[..]));

        let disposition = parse_content_disposition(b"attachment; filename*=\"UTF-8''chosen%20name.txt\"");
        assert_eq!(disposition.filename.as_deref(), Some(&b"chosen name.txt"[..]));

        let disposition = parse_content_disposition(b"attachment; filename=fallback.txt; filename*=UTF-8''");
        assert_eq!(disposition.filename.as_deref(), Some(&b"fallback.txt"[..]));

        let disposition = parse_content_disposition(b"attachment; filename=\"\"");
        assert_eq!(disposition.filename, None);
    }
}
