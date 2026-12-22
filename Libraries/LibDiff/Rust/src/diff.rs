/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Line-based diff generation, using the same longest-common-subsequence algorithm as the original C++ LibDiff.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Range {
    pub start_line: usize,
    pub number_of_lines: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HunkLocation {
    pub old_range: Range,
    pub new_range: Range,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Addition,
    Removal,
    Context,
}

impl Operation {
    pub const fn as_byte(self) -> u8 {
        match self {
            Self::Addition => b'+',
            Self::Removal => b'-',
            Self::Context => b' ',
        }
    }

    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            b'+' => Some(Self::Addition),
            b'-' => Some(Self::Removal),
            b' ' => Some(Self::Context),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub operation: Operation,
    pub content: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hunk {
    pub location: HunkLocation,
    pub lines: Vec<Line>,
}

/// Splits text into lines the way `AK::StringView::lines()` does: CRLF, CR, and LF end lines, and a trailing newline
/// does not produce an empty final line.
pub fn split_lines(text: &[u8]) -> Vec<&[u8]> {
    if text.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    let mut start = 0;
    let mut previous_was_carriage_return = false;

    for (index, &byte) in text.iter().enumerate() {
        let mut split_line = false;
        match byte {
            b'\n' => {
                if previous_was_carriage_return {
                    start = index + 1;
                } else {
                    split_line = true;
                }
                previous_was_carriage_return = false;
            }
            b'\r' => {
                split_line = true;
                previous_was_carriage_return = true;
            }
            _ => previous_was_carriage_return = false,
        }

        if split_line {
            lines.push(&text[start..index]);
            start = index + 1;
        }
    }

    if start != text.len() {
        lines.push(&text[start..]);
    }

    lines
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Down,
    Right,
    Diagonal,
}

#[derive(Clone, Copy)]
struct Cell {
    length: usize,
    direction: Direction,
}

pub fn from_text(old_text: &[u8], new_text: &[u8], context: usize) -> Vec<Hunk> {
    let old_lines = split_lines(old_text);
    let new_lines = split_lines(new_text);

    let width = old_lines.len() + 1;
    // NB: Zeroed cells have Direction::Down, as the original vector did for the bottom row.
    let mut dp_matrix = vec![
        Cell {
            length: 0,
            direction: Direction::Down,
        };
        width * (new_lines.len() + 1)
    ];

    let index = |row: usize, column: usize| row + width * column;

    // Initialize the first row and column.
    for row in 0..=old_lines.len() {
        dp_matrix[index(row, new_lines.len())] = Cell {
            length: 0,
            direction: Direction::Right,
        };
    }
    dp_matrix[index(old_lines.len(), 0)] = Cell {
        length: 0,
        direction: Direction::Down,
    };

    // Fill in the rest of the DP table.
    for row in (0..old_lines.len()).rev() {
        for column in (0..new_lines.len()).rev() {
            let cell = if old_lines[row] == new_lines[column] {
                Cell {
                    length: dp_matrix[index(row + 1, column + 1)].length + 1,
                    direction: Direction::Diagonal,
                }
            } else {
                let down = dp_matrix[index(row, column + 1)].length;
                let right = dp_matrix[index(row + 1, column)].length;
                if down > right {
                    Cell {
                        length: down,
                        direction: Direction::Down,
                    }
                } else {
                    Cell {
                        length: right,
                        direction: Direction::Right,
                    }
                }
            };
            dp_matrix[index(row, column)] = cell;
        }
    }

    let mut hunks = Vec::new();
    let mut current_hunk = Hunk::default();

    let flush_hunk = |hunks: &mut Vec<Hunk>, current_hunk: &mut Hunk| {
        // A file with no content has a zero indexed start line.
        if current_hunk.location.new_range.start_line != 0 || current_hunk.location.new_range.number_of_lines != 0 {
            current_hunk.location.new_range.start_line += 1;
        }
        if current_hunk.location.old_range.start_line != 0 || current_hunk.location.old_range.number_of_lines != 0 {
            current_hunk.location.old_range.start_line += 1;
        }

        let lines = std::mem::take(&mut current_hunk.lines);
        hunks.push(Hunk {
            location: current_hunk.location,
            lines,
        });
    };

    let mut row = 0;
    let mut column = 0;

    let set_up_hunk_prepended_with_context = |hunk: &mut Hunk, row: usize, column: usize| {
        // Prefix the hunk with requested number context lines, and set the hunk location to where that context begins.
        let available_context = row.min(context);
        let old_start = row - available_context;
        let new_start = column.wrapping_sub(available_context);
        hunk.location.old_range = Range {
            start_line: old_start,
            number_of_lines: available_context,
        };
        hunk.location.new_range = Range {
            start_line: new_start,
            number_of_lines: available_context,
        };

        for offset in 0..available_context {
            let context_line = old_start + offset;
            hunk.lines.push(Line {
                operation: Operation::Context,
                content: old_lines[context_line].to_vec(),
            });
        }
    };

    let mut current_context = 0;
    while row < old_lines.len() && column < new_lines.len() {
        let cell = dp_matrix[index(row, column)];
        match cell.direction {
            Direction::Down => {
                if current_hunk.lines.is_empty() {
                    set_up_hunk_prepended_with_context(&mut current_hunk, row, column);
                }
                current_hunk.lines.push(Line {
                    operation: Operation::Addition,
                    content: new_lines[column].to_vec(),
                });
                current_hunk.location.new_range.number_of_lines += 1;

                column += 1;
                current_context = 0;
            }
            Direction::Right => {
                if current_hunk.lines.is_empty() {
                    set_up_hunk_prepended_with_context(&mut current_hunk, row, column);
                }
                current_hunk.lines.push(Line {
                    operation: Operation::Removal,
                    content: old_lines[row].to_vec(),
                });
                current_hunk.location.old_range.number_of_lines += 1;

                row += 1;
                current_context = 0;
            }
            Direction::Diagonal => {
                if !current_hunk.lines.is_empty() {
                    // We're currently in the middle of generating a hunk and have found a context line. If we have
                    // already added the requested number of context lines, then this hunk is finished. Otherwise,
                    // continue until we have the requested number of context lines in a row.
                    if current_context == context {
                        flush_hunk(&mut hunks, &mut current_hunk);
                    } else {
                        current_hunk.lines.push(Line {
                            operation: Operation::Context,
                            content: old_lines[row].to_vec(),
                        });
                        current_hunk.location.new_range.number_of_lines += 1;
                        current_hunk.location.old_range.number_of_lines += 1;
                    }

                    current_context += 1;
                }

                row += 1;
                column += 1;
            }
        }
    }

    while row < old_lines.len() {
        if current_hunk.lines.is_empty() {
            set_up_hunk_prepended_with_context(&mut current_hunk, row, column);
        }

        current_hunk.lines.push(Line {
            operation: Operation::Removal,
            content: old_lines[row].to_vec(),
        });
        current_hunk.location.old_range.number_of_lines += 1;
        row += 1;
    }

    while column < new_lines.len() {
        if current_hunk.lines.is_empty() {
            set_up_hunk_prepended_with_context(&mut current_hunk, row, column);
        }
        current_hunk.lines.push(Line {
            operation: Operation::Addition,
            content: new_lines[column].to_vec(),
        });
        current_hunk.location.new_range.number_of_lines += 1;

        column += 1;
    }

    if !current_hunk.lines.is_empty() {
        flush_hunk(&mut hunks, &mut current_hunk);
    }

    hunks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines_of(hunk: &Hunk) -> Vec<(u8, &[u8])> {
        hunk.lines
            .iter()
            .map(|line| (line.operation.as_byte(), line.content.as_slice()))
            .collect()
    }

    #[test]
    fn split_lines_matches_string_view_lines() {
        assert!(split_lines(b"").is_empty());
        assert_eq!(split_lines(b"a"), vec![b"a".as_slice()]);
        assert_eq!(split_lines(b"a\n"), vec![b"a".as_slice()]);
        assert_eq!(split_lines(b"a\n\n"), vec![b"a".as_slice(), b"".as_slice()]);
        assert_eq!(
            split_lines(b"a\r\nb\rc\nd"),
            vec![b"a".as_slice(), b"b".as_slice(), b"c".as_slice(), b"d".as_slice()]
        );
        assert_eq!(split_lines(b"a\r\r\n"), vec![b"a".as_slice(), b"".as_slice()]);
    }

    #[test]
    fn from_text_of_identical_text_has_no_hunks() {
        assert!(from_text(b"one\ntwo\n", b"one\ntwo\n", 3).is_empty());
        assert!(from_text(b"", b"", 3).is_empty());
    }

    #[test]
    fn from_text_reports_added_and_removed_lines() {
        let hunks = from_text(b"one\ntwo\nthree\n", b"one\nTWO\nthree\n", 0);
        assert_eq!(hunks.len(), 1);
        assert_eq!(
            hunks[0].location,
            HunkLocation {
                old_range: Range {
                    start_line: 2,
                    number_of_lines: 1,
                },
                new_range: Range {
                    start_line: 2,
                    number_of_lines: 1,
                },
            }
        );
        assert_eq!(
            lines_of(&hunks[0]),
            vec![(b'-', b"two".as_slice()), (b'+', b"TWO".as_slice())]
        );
    }

    #[test]
    fn from_text_handles_empty_old_or_new_text() {
        let added = from_text(b"", b"first\nsecond\n", 3);
        assert_eq!(added.len(), 1);
        assert_eq!(
            added[0].location,
            HunkLocation {
                old_range: Range {
                    start_line: 0,
                    number_of_lines: 0,
                },
                new_range: Range {
                    start_line: 1,
                    number_of_lines: 2,
                },
            }
        );
        assert_eq!(
            lines_of(&added[0]),
            vec![(b'+', b"first".as_slice()), (b'+', b"second".as_slice())]
        );

        let removed = from_text(b"first\nsecond\n", b"", 3);
        assert_eq!(removed.len(), 1);
        assert_eq!(
            removed[0].location,
            HunkLocation {
                old_range: Range {
                    start_line: 1,
                    number_of_lines: 2,
                },
                new_range: Range {
                    start_line: 0,
                    number_of_lines: 0,
                },
            }
        );
        assert_eq!(
            lines_of(&removed[0]),
            vec![(b'-', b"first".as_slice()), (b'-', b"second".as_slice())]
        );
    }

    #[test]
    fn from_text_splits_hunks_with_requested_context() {
        let old = b"a\nb\nc\nd\ne\nf\ng\nh\ni\n";
        let new = b"A\nb\nc\nd\ne\nf\ng\nh\nI\n";
        let hunks = from_text(old, new, 2);
        assert_eq!(hunks.len(), 2);

        assert_eq!(
            hunks[0].location,
            HunkLocation {
                old_range: Range {
                    start_line: 1,
                    number_of_lines: 3,
                },
                new_range: Range {
                    start_line: 1,
                    number_of_lines: 3,
                },
            }
        );
        assert_eq!(
            lines_of(&hunks[0]),
            vec![
                (b'-', b"a".as_slice()),
                (b'+', b"A".as_slice()),
                (b' ', b"b".as_slice()),
                (b' ', b"c".as_slice()),
            ]
        );

        assert_eq!(
            hunks[1].location,
            HunkLocation {
                old_range: Range {
                    start_line: 7,
                    number_of_lines: 3,
                },
                new_range: Range {
                    start_line: 7,
                    number_of_lines: 3,
                },
            }
        );
        assert_eq!(
            lines_of(&hunks[1]),
            vec![
                (b' ', b"g".as_slice()),
                (b' ', b"h".as_slice()),
                (b'-', b"i".as_slice()),
                (b'+', b"I".as_slice()),
            ]
        );
    }

    #[test]
    fn from_text_treats_crlf_and_lf_line_endings_as_equal() {
        let hunks = from_text(b"one\r\ntwo\r\n", b"one\ntwo\n", 0);
        assert!(hunks.is_empty());
    }
}
