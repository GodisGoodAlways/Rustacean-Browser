/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Unified diff formatting.

use std::fmt::Write as _;

use crate::diff::{HunkLocation, Operation};

pub fn hunk_location_text(location: &HunkLocation) -> String {
    let mut text = format!("@@ -{}", location.old_range.start_line);
    if location.old_range.number_of_lines != 1 {
        write!(text, ",{}", location.old_range.number_of_lines).expect("writing to a String cannot fail");
    }

    write!(text, " +{}", location.new_range.start_line).expect("writing to a String cannot fail");
    if location.new_range.number_of_lines != 1 {
        write!(text, ",{}", location.new_range.number_of_lines).expect("writing to a String cannot fail");
    }

    text.push_str(" @@");
    text
}

fn write_line(
    line_buffer: &mut Vec<u8>,
    operation: Operation,
    content: &[u8],
    color_output: bool,
    emit_bytes: &mut impl FnMut(&[u8]) -> bool,
) -> bool {
    line_buffer.clear();
    match (color_output, operation) {
        (true, Operation::Addition) => line_buffer.extend_from_slice(b"\x1b[32;1m+"),
        (true, Operation::Removal) => line_buffer.extend_from_slice(b"\x1b[31;1m-"),
        _ => line_buffer.push(operation.as_byte()),
    }
    line_buffer.extend_from_slice(content);
    if color_output && operation != Operation::Context {
        line_buffer.extend_from_slice(b"\x1b[0m");
    }
    line_buffer.push(b'\n');

    emit_bytes(line_buffer)
}

fn write_location(location: &HunkLocation, emit_bytes: &mut impl FnMut(&[u8]) -> bool) -> bool {
    let mut location_text = hunk_location_text(location);
    location_text.push('\n');
    emit_bytes(location_text.as_bytes())
}

pub fn write_unified_header(old_path: &[u8], new_path: &[u8], mut emit_bytes: impl FnMut(&[u8]) -> bool) -> bool {
    let mut line = Vec::with_capacity(5 + old_path.len());
    line.extend_from_slice(b"--- ");
    line.extend_from_slice(old_path);
    line.push(b'\n');
    if !emit_bytes(&line) {
        return false;
    }

    line.clear();
    line.reserve(5 + new_path.len());
    line.extend_from_slice(b"+++ ");
    line.extend_from_slice(new_path);
    line.push(b'\n');
    emit_bytes(&line)
}

pub fn write_unified<'a>(
    location: &HunkLocation,
    lines: impl IntoIterator<Item = (Operation, &'a [u8])>,
    color_output: bool,
    mut emit_bytes: impl FnMut(&[u8]) -> bool,
) -> bool {
    if !write_location(location, &mut emit_bytes) {
        return false;
    }

    let mut line_buffer = Vec::new();
    for (operation, content) in lines {
        if !write_line(&mut line_buffer, operation, content, color_output, &mut emit_bytes) {
            return false;
        }
    }

    true
}

pub fn write_unified_bytes<'a>(
    location: &HunkLocation,
    lines: impl IntoIterator<Item = (u8, &'a [u8])>,
    color_output: bool,
    mut emit_bytes: impl FnMut(&[u8]) -> bool,
) -> bool {
    if !write_location(location, &mut emit_bytes) {
        return false;
    }

    let mut line_buffer = Vec::new();
    for (operation_byte, content) in lines {
        let Some(operation) = Operation::from_byte(operation_byte) else {
            return false;
        };
        if !write_line(&mut line_buffer, operation, content, color_output, &mut emit_bytes) {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::{Hunk, Range};

    fn format_hunk(hunk: &Hunk, color: bool) -> Vec<u8> {
        let mut output = Vec::new();
        let wrote = write_unified(
            &hunk.location,
            hunk.lines.iter().map(|line| (line.operation, line.content.as_slice())),
            color,
            |bytes| {
                output.extend_from_slice(bytes);
                true
            },
        );
        assert!(wrote);
        output
    }

    #[test]
    fn formats_unified_header() {
        let mut writes = 0;
        let mut output = Vec::new();
        assert!(write_unified_header(b"a.txt", b"b.txt", |bytes| {
            writes += 1;
            output.extend_from_slice(bytes);
            true
        }));
        assert_eq!(output, b"--- a.txt\n+++ b.txt\n");
        assert_eq!(writes, 2);
    }

    #[test]
    fn formats_hunk_without_color() {
        let hunk = Hunk {
            location: HunkLocation {
                old_range: Range {
                    start_line: 10,
                    number_of_lines: 3,
                },
                new_range: Range {
                    start_line: 10,
                    number_of_lines: 1,
                },
            },
            lines: vec![
                crate::diff::Line {
                    operation: Operation::Context,
                    content: b"same".to_vec(),
                },
                crate::diff::Line {
                    operation: Operation::Removal,
                    content: b"old".to_vec(),
                },
                crate::diff::Line {
                    operation: Operation::Addition,
                    content: b"new".to_vec(),
                },
            ],
        };

        assert_eq!(
            format_hunk(&hunk, false),
            b"@@ -10,3 +10 @@\n same\n-old\n+new\n".to_vec()
        );
        assert_eq!(
            format_hunk(&hunk, true),
            b"@@ -10,3 +10 @@\n same\n\x1b[31;1m-old\x1b[0m\n\x1b[32;1m+new\x1b[0m\n".to_vec()
        );
    }

    #[test]
    fn formats_single_line_ranges_without_counts() {
        let location = HunkLocation {
            old_range: Range {
                start_line: 1,
                number_of_lines: 1,
            },
            new_range: Range {
                start_line: 1,
                number_of_lines: 1,
            },
        };
        assert_eq!(hunk_location_text(&location), "@@ -1 +1 @@");

        let zero_old = HunkLocation {
            old_range: Range {
                start_line: 0,
                number_of_lines: 0,
            },
            new_range: Range {
                start_line: 1,
                number_of_lines: 2,
            },
        };
        assert_eq!(hunk_location_text(&zero_old), "@@ -0,0 +1,2 @@");
    }

    #[test]
    fn formats_byte_operation_lines() {
        let location = HunkLocation {
            old_range: Range {
                start_line: 1,
                number_of_lines: 1,
            },
            new_range: Range {
                start_line: 1,
                number_of_lines: 1,
            },
        };
        let mut output = Vec::new();
        assert!(write_unified_bytes(
            &location,
            [(b' ', b"line".as_slice())],
            false,
            |bytes| {
                output.extend_from_slice(bytes);
                true
            }
        ));
        assert_eq!(output, b"@@ -1 +1 @@\n line\n");
        assert!(!write_unified_bytes(
            &location,
            [(b'?', b"line".as_slice())],
            false,
            |_| true
        ));
    }

    #[test]
    fn stops_when_callback_fails() {
        let mut emitted = 0;
        let wrote = write_unified_header(b"old", b"new", |_| {
            emitted += 1;
            emitted < 2
        });
        assert!(!wrote);
        assert_eq!(emitted, 2);

        let location = HunkLocation {
            old_range: Range {
                start_line: 1,
                number_of_lines: 1,
            },
            new_range: Range {
                start_line: 1,
                number_of_lines: 1,
            },
        };
        let mut writes = 0;
        let wrote = write_unified(&location, [(Operation::Context, b"line".as_slice())], false, |_| {
            writes += 1;
            writes < 1
        });
        assert!(!wrote);
        assert_eq!(writes, 1);
    }
}
