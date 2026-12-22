/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The sanitizing and numbering of suggested download filenames.

pub mod ffi;

/// The same limit as `maximum_filename_byte_length` in `DownloadFilename.h`.
pub const MAXIMUM_FILENAME_BYTE_LENGTH: usize = 255;

fn is_utf8_continuation_byte(byte: u8) -> bool {
    byte & 0b1100_0000 == 0b1000_0000
}

/// The longest prefix of `filename` that is at most `maximum_byte_length` bytes and does not split a UTF-8 sequence.
pub fn truncate_filename_to_byte_length(filename: &[u8], maximum_byte_length: usize) -> &[u8] {
    if filename.len() <= maximum_byte_length {
        return filename;
    }

    // Avoid truncating in the middle of a multi-byte UTF-8 sequence.
    let mut length = maximum_byte_length;
    for _ in 0..3 {
        if length == 0 || !is_utf8_continuation_byte(filename[length]) {
            break;
        }
        length -= 1;
    }
    &filename[..length]
}

/// Replaces the bytes that a filename must not hold and shortens the filename, keeping its extension when it can.
/// `basename` is the last part of a path, valid UTF-8.
pub fn sanitize_download_filename(basename: &[u8]) -> Vec<u8> {
    let sanitized: Vec<u8> = basename
        .iter()
        .map(|&byte| match byte {
            0 | b'/' | b'\\' => b'_',
            _ => byte,
        })
        .collect();

    if sanitized.is_empty() || sanitized == b"." || sanitized == b".." {
        return b"download".to_vec();
    }

    if sanitized.len() > MAXIMUM_FILENAME_BYTE_LENGTH {
        // Preserve the extension when truncating, so the file type is not lost.
        let last_dot_index = sanitized.iter().rposition(|&byte| byte == b'.');
        if let Some(dot_index) = last_dot_index {
            let extension_length = sanitized.len() - dot_index - 1;
            if dot_index != 0 && extension_length != 0 && extension_length + 1 < MAXIMUM_FILENAME_BYTE_LENGTH {
                let title = &sanitized[..dot_index];
                let truncated_title =
                    truncate_filename_to_byte_length(title, MAXIMUM_FILENAME_BYTE_LENGTH - extension_length - 1);
                let mut result = Vec::with_capacity(truncated_title.len() + 1 + extension_length);
                result.extend_from_slice(truncated_title);
                result.push(b'.');
                result.extend_from_slice(&sanitized[dot_index + 1..]);
                return result;
            }
        }
        return truncate_filename_to_byte_length(&sanitized, MAXIMUM_FILENAME_BYTE_LENGTH).to_vec();
    }
    sanitized
}

/// The filename with " (index)" before its extension, shortened to fit the maximum filename length.
/// `extension` is empty or the extension without its dot.
pub fn numbered_download_filename(title: &[u8], extension: &[u8], index: u64) -> Vec<u8> {
    let number = format!(" ({index})");
    let room_for_extension_and_title = MAXIMUM_FILENAME_BYTE_LENGTH - number.len();

    let dotted_extension = if extension.is_empty() {
        Vec::new()
    } else {
        let mut dotted = Vec::with_capacity(extension.len() + 1);
        dotted.push(b'.');
        dotted.extend_from_slice(extension);
        truncate_filename_to_byte_length(&dotted, room_for_extension_and_title).to_vec()
    };
    let truncated_title =
        truncate_filename_to_byte_length(title, room_for_extension_and_title - dotted_extension.len());

    let mut result = Vec::with_capacity(truncated_title.len() + number.len() + dotted_extension.len());
    result.extend_from_slice(truncated_title);
    result.extend_from_slice(number.as_bytes());
    result.extend_from_slice(&dotted_extension);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_at_code_point_boundaries() {
        assert_eq!(truncate_filename_to_byte_length(b"file.txt", 20), b"file.txt");
        assert_eq!(truncate_filename_to_byte_length(b"file.txt", 4), b"file");
        // The bytes of "é" are 0xC3 0xA9; cutting between them backs up to the start of the code point.
        assert_eq!(truncate_filename_to_byte_length(b"caf\xc3\xa9.txt", 4), b"caf");
        assert_eq!(truncate_filename_to_byte_length(b"caf\xc3\xa9.txt", 5), b"caf\xc3\xa9");
        assert_eq!(truncate_filename_to_byte_length(b"\xc3\xa9x", 1), b"");
        assert_eq!(truncate_filename_to_byte_length(b"abc", 0), b"");
    }

    #[test]
    fn sanitizes_basenames() {
        assert_eq!(sanitize_download_filename(b"caf\xc3\xa9.txt"), b"caf\xc3\xa9.txt");
        assert_eq!(sanitize_download_filename(b"a\0b"), b"a_b");
        assert_eq!(sanitize_download_filename(b"a/b\\c"), b"a_b_c");
        assert_eq!(sanitize_download_filename(b""), b"download");
        assert_eq!(sanitize_download_filename(b"."), b"download");
        assert_eq!(sanitize_download_filename(b".."), b"download");
    }

    #[test]
    fn sanitize_keeps_the_extension_when_truncating() {
        let long_name = format!("{}.txt", "a".repeat(300));
        let sanitized = sanitize_download_filename(long_name.as_bytes());
        assert_eq!(sanitized.len(), 255);
        assert!(sanitized.ends_with(b".txt"));
        assert!(sanitized.starts_with(b"aaa"));

        let no_extension = sanitize_download_filename(&[b'a'; 300]);
        assert_eq!(no_extension.len(), 255);

        // An extension that leaves too little room is dropped and the whole name is cut.
        let long_extension = format!("a.{}", "b".repeat(253));
        assert_eq!(sanitize_download_filename(long_extension.as_bytes()).len(), 255);
    }

    #[test]
    fn numbers_filenames_before_the_extension() {
        assert_eq!(numbered_download_filename(b"file", b"txt", 3), b"file (3).txt");
        assert_eq!(numbered_download_filename(b"file", b"", 12), b"file (12)");
        let long_title = vec![b'a'; 300];
        let numbered = numbered_download_filename(&long_title, b"tar.gz", 7);
        assert_eq!(numbered.len(), 255);
        assert!(numbered.ends_with(b" (7).tar.gz"));
    }
}
