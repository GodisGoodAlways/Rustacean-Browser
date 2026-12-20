/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Disk cache setting values shared over IPC.

pub const DEFAULT_MAXIMUM_SIZE: u64 = 5 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskCacheSettings {
    pub maximum_size: u64,
}

impl Default for DiskCacheSettings {
    fn default() -> Self {
        Self {
            maximum_size: DEFAULT_MAXIMUM_SIZE,
        }
    }
}

impl DiskCacheSettings {
    pub fn from_maximum_size(maximum_size: u64) -> Self {
        Self { maximum_size }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_decoded_maximum_sizes() {
        assert_eq!(DiskCacheSettings::default().maximum_size, DEFAULT_MAXIMUM_SIZE);
        assert_eq!(DEFAULT_MAXIMUM_SIZE, 5 * 1024 * 1024 * 1024);
        for size in [0, 1, 1024, u64::MAX] {
            assert_eq!(DiskCacheSettings::from_maximum_size(size).maximum_size, size);
        }
    }
}
