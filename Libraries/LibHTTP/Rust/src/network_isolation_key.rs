/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Formatting and validation for network isolation keys.

/// The disk cache partition of a key, or none when its frame site is absent.
pub fn disk_cache_partition(
    top_level_site: &[u16],
    frame_site: Option<&[u16]>,
    is_subframe_document: bool,
    is_cross_site_main_frame_navigation: bool,
    has_cross_site_ancestor: bool,
) -> Option<Vec<u16>> {
    let frame_site = frame_site?;
    // NB: A serialized site never contains a space, so the parts cannot run into each other.
    let mut partition = Vec::with_capacity(top_level_site.len() + 1 + frame_site.len() + 4);
    partition.extend_from_slice(top_level_site);
    partition.push(u16::from(b' '));
    partition.extend_from_slice(frame_site);
    partition.push(u16::from(b' '));
    if is_subframe_document {
        partition.push(u16::from(b's'));
    }
    if is_cross_site_main_frame_navigation {
        partition.push(u16::from(b'c'));
        partition.push(u16::from(b'n'));
    }
    if has_cross_site_ancestor {
        partition.push(u16::from(b'x'));
    }
    Some(partition)
}

pub fn is_valid_site(site: &[u16]) -> bool {
    !site.is_empty() && !site.contains(&u16::from(b' '))
}

/// Validates the sites of a decoded key and returns the corrected cross-site ancestor flag.
pub fn validate_key(
    top_level_site: &[u16],
    frame_site: Option<&[u16]>,
    has_cross_site_ancestor: bool,
) -> Result<bool, ()> {
    if !is_valid_site(top_level_site) || frame_site.is_some_and(|site| !is_valid_site(site)) {
        return Err(());
    }

    // NB: The top-level document is an ancestor of every other document under it, so a document of another site has a
    //     cross-site ancestor, whatever the sender claims. Otherwise a process could use the unpartitioned cookies of
    //     the top-level site in a frame of its own site.
    let has_cross_site_ancestor = has_cross_site_ancestor || frame_site.is_some_and(|site| site != top_level_site);
    Ok(has_cross_site_ancestor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(value: &str) -> Vec<u16> {
        value.encode_utf16().collect()
    }

    #[test]
    fn formats_disk_cache_partitions() {
        let top = utf16("https://example.com");
        let frame = utf16("https://frame.example");
        assert_eq!(disk_cache_partition(&top, None, true, true, true), None);
        assert_eq!(
            disk_cache_partition(&top, Some(&top), false, false, false),
            Some(utf16("https://example.com https://example.com "))
        );
        assert_eq!(
            disk_cache_partition(&top, Some(&frame), true, true, true),
            Some(utf16("https://example.com https://frame.example scnx"))
        );
        assert_eq!(
            disk_cache_partition(&top, Some(&frame), false, true, false),
            Some(utf16("https://example.com https://frame.example cn"))
        );
    }

    #[test]
    fn validates_sites_and_cross_site_ancestor() {
        let top = utf16("https://example.com");
        let same = utf16("https://example.com");
        let other = utf16("https://other.example");
        assert_eq!(validate_key(&top, None, false), Ok(false));
        assert_eq!(validate_key(&top, Some(&same), false), Ok(false));
        assert_eq!(validate_key(&top, Some(&other), false), Ok(true));
        assert_eq!(validate_key(&top, Some(&other), true), Ok(true));

        assert_eq!(validate_key(&[], None, false), Err(()));
        assert_eq!(validate_key(&top, Some(&[]), false), Err(()));
        assert_eq!(validate_key(&utf16("https://bad site"), None, false), Err(()));
        assert_eq!(validate_key(&top, Some(&utf16("bad site")), true), Err(()));
    }
}
