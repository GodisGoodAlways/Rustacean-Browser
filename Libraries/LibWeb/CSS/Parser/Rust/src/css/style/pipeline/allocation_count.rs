/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The global allocator of this crate's unit test binary: the system allocator, counting the
//! bytes a thread allocates while it runs `count_live_bytes`. Only the test binary has it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct CountingAllocator;

#[global_allocator]
static COUNTING_ALLOCATOR: CountingAllocator = CountingAllocator;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static LIVE_BYTES: Cell<i64> = const { Cell::new(0) };
}

/// Notes that the calling thread's live heap grew by `bytes`, or shrank where negative, while it counts.
fn note_live_bytes(bytes: i64) {
    let Ok(true) = COUNTING.try_with(Cell::get) else {
        return;
    };
    LIVE_BYTES.with(|live| live.set(live.get() + bytes));
}

// SAFETY: Every call goes to the system allocator as it is.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note_live_bytes(layout.size() as i64);
        // SAFETY: Guaranteed by the caller.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note_live_bytes(layout.size() as i64);
        // SAFETY: Guaranteed by the caller.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        note_live_bytes(-(layout.size() as i64));
        // SAFETY: Guaranteed by the caller.
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note_live_bytes(new_size as i64 - layout.size() as i64);
        // SAFETY: Guaranteed by the caller.
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

/// Runs `body`, answering what it answers and the bytes the calling thread allocated meanwhile
/// that are still allocated when it returns: what the answer holds, and what `body` left
/// elsewhere, as in a cache. What other threads allocate is not counted.
pub(crate) fn count_live_bytes<T>(body: impl FnOnce() -> T) -> (T, i64) {
    assert!(!COUNTING.with(Cell::get), "allocations are counted once at a time");
    LIVE_BYTES.with(|live| live.set(0));
    COUNTING.with(|counting| counting.set(true));
    let answer = body();
    COUNTING.with(|counting| counting.set(false));
    (answer, LIVE_BYTES.with(Cell::get))
}
