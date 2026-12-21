/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! HSTS preload data lookup rules.

/// Set in an entry's offset when the entry includes its subdomains.
pub const INCLUDE_SUBDOMAINS_BIT: u32 = 1 << 31;

/// An entry from the sorted preload table. `name_start` is where `name` starts in the table's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreloadEntry<'a> {
    pub name: &'a [u8],
    pub name_start: usize,
    pub include_subdomains: bool,
}

fn name_of_entry<'a>(names: &'a [u8], offsets: &[u32], index: usize) -> Option<(&'a [u8], usize, bool)> {
    let start = (offsets[index] & !INCLUDE_SUBDOMAINS_BIT) as usize;
    let end = (offsets.get(index + 1)? & !INCLUDE_SUBDOMAINS_BIT) as usize;
    if start > end || end > names.len() {
        return None;
    }
    Some((&names[start..end], start, offsets[index] & INCLUDE_SUBDOMAINS_BIT != 0))
}

/// Finds the entry with exactly `needle` in the sorted preload table. `offsets` holds one offset per name and a final
/// offset where the names end.
pub fn find_exact<'a>(names: &'a [u8], offsets: &[u32], needle: &[u8]) -> Option<PreloadEntry<'a>> {
    let mut low = 0;
    let mut high = offsets.len().checked_sub(1)?;
    while low < high {
        let middle = low + (high - low) / 2;
        let (name, name_start, include_subdomains) = name_of_entry(names, offsets, middle)?;
        match needle.cmp(name) {
            core::cmp::Ordering::Equal => {
                return Some(PreloadEntry {
                    name,
                    name_start,
                    include_subdomains,
                });
            }
            core::cmp::Ordering::Less => high = middle,
            core::cmp::Ordering::Greater => low = middle + 1,
        }
    }
    None
}

/// <https://www.rfc-editor.org/rfc/rfc6797#section-8.2>
pub fn is_known_preloaded_hsts_host(names: &[u8], offsets: &[u32], domain: &[u8]) -> bool {
    if find_exact(names, offsets, domain).is_some() {
        return true;
    }
    let mut remaining = domain;
    while let Some(dot) = remaining.iter().position(|&byte| byte == b'.') {
        remaining = &remaining[dot + 1..];
        if let Some(entry) = find_exact(names, offsets, remaining) {
            if entry.include_subdomains {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(entries: &[(&str, bool)]) -> (Vec<u8>, Vec<u32>) {
        let mut names = Vec::new();
        let mut offsets = Vec::new();
        for (name, include_subdomains) in entries {
            let offset = names.len() as u32 | if *include_subdomains { INCLUDE_SUBDOMAINS_BIT } else { 0 };
            offsets.push(offset);
            names.extend_from_slice(name.as_bytes());
        }
        offsets.push(names.len() as u32);
        (names, offsets)
    }

    #[test]
    fn finds_exact_entries() {
        let (names, offsets) = table(&[("a.test", false), ("b.test", true), ("c.test", false)]);

        let entry = find_exact(&names, &offsets, b"b.test").unwrap();
        assert_eq!(entry.name, b"b.test");
        assert_eq!(entry.name_start, 6);
        assert!(entry.include_subdomains);
        assert!(!find_exact(&names, &offsets, b"a.test").unwrap().include_subdomains);
        assert!(find_exact(&names, &offsets, b"").is_none());
        assert!(find_exact(&names, &offsets, b"d.test").is_none());
        assert!(find_exact(&names, &offsets, b"B.test").is_none());
    }

    #[test]
    fn handles_empty_and_malformed_tables() {
        assert!(find_exact(b"", &[0], b"a.test").is_none());
        assert!(!is_known_preloaded_hsts_host(b"", &[0], b"a.test"));
        assert!(find_exact(b"", &[], b"a.test").is_none());
        assert!(!is_known_preloaded_hsts_host(b"short", &[0, 99], b"a.test"));
    }

    #[test]
    fn matches_subdomains_only_when_included() {
        let (names, offsets) = table(&[("a.test", false), ("dev", true), ("test", false)]);

        assert!(is_known_preloaded_hsts_host(&names, &offsets, b"a.test"));
        assert!(!is_known_preloaded_hsts_host(&names, &offsets, b"sub.a.test"));
        assert!(is_known_preloaded_hsts_host(&names, &offsets, b"dev"));
        assert!(is_known_preloaded_hsts_host(&names, &offsets, b"anything.dev"));
        assert!(is_known_preloaded_hsts_host(&names, &offsets, b"deep.sub.dev"));
        assert!(!is_known_preloaded_hsts_host(&names, &offsets, b"not-dev"));
        assert!(is_known_preloaded_hsts_host(&names, &offsets, b"test"));
        assert!(!is_known_preloaded_hsts_host(&names, &offsets, b"sub.test"));
        assert!(!is_known_preloaded_hsts_host(&names, &offsets, b"unrelated.test"));
    }
}
