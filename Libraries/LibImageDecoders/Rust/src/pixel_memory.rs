/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Owned byte storage for decoded pixel data.
//!
//! Decoders that build pixels before handing them to a bitmap keep the bytes here.

use std::mem::size_of;

/// A contiguous block of pixel bytes, held in Rust memory.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PixelMemory {
    bytes: Vec<u8>,
}

impl PixelMemory {
    /// Allocates zeroed storage for `pixel_count` pixels of four bytes each.
    pub fn zeroed(pixel_count: usize) -> Option<Self> {
        let length = pixel_count.checked_mul(size_of::<u32>())?;
        Some(Self { bytes: vec![0; length] })
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.bytes
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::PixelMemory;

    #[test]
    fn allocation_holds_zeroed_four_byte_pixels() {
        let mut memory = PixelMemory::zeroed(3).unwrap();
        assert_eq!(memory.len(), 12);
        assert!(memory.as_slice().iter().all(|&byte| byte == 0));
        memory.as_mut_slice()[7] = 0x80;
        assert_eq!(memory.as_slice()[7], 0x80);
    }

    #[test]
    fn oversized_allocation_is_refused() {
        assert!(PixelMemory::zeroed(usize::MAX).is_none());
    }
}
