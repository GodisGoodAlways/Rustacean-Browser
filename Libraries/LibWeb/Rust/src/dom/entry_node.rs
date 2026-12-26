/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The nodes and other objects that C++ lends an FFI entry point, as types that carry what the entry point needs to
//! know of them, so that an entry point that takes them has no contract of its own to state, and needs no unsafe code
//! to use them.
//!
//! C++ sees each as a pointer to the object, such as a `DOM::Node const*`, never null, and only C++ makes them: no safe
//! code in this crate can. A value exists only for the length of a call that C++ makes on the main thread, and names an
//! object that is live for that call.
//!
//! An entry point takes at most one of the types whose `enter()` gives the main thread token of the call, by value. None
//! of them can be copied or cloned, so a call gets one token.

use core::marker::PhantomData;

use super::event_target::EventTargetCell;
use super::event_target::EventTargetRef;
use super::node::NodeCell;
use super::node_ref::NodeRef;
use crate::stage::MainThread;
use crate::stage::OnMainThread;

/// The node that C++ enters Rust with, which is also the proof that it did so on the main thread, while no code holds a
/// read handle to the DOM.
///
/// An entry point takes at most one, by value, and turns it into the main thread token of the call. It can be neither
/// copied nor cloned, so a call gets one token, whose borrows keep read handles apart from code that changes the DOM.
#[repr(transparent)]
pub struct EntryNode<'call> {
    cell: &'call NodeCell,
    // NB: The marker makes the node neither Send nor Sync, whatever the cell is.
    not_send_or_sync: PhantomData<*const ()>,
}

/// What enter() shows the main thread token, which only this module makes.
#[derive(Clone, Copy)]
#[allow(dead_code, reason = "made only by the enter() methods of the entry types")]
struct Entered(PhantomData<*const ()>);

// SAFETY: Only made from the entry types here, which exist only on the main thread, and neither Send nor Sync.
unsafe impl OnMainThread for Entered {}

impl EntryNode<'_> {
    /// The main thread token of the call, and the node as code that changes the DOM holds it.
    #[inline(always)]
    #[allow(dead_code, reason = "used by the entry points that take an EntryNode")]
    pub(crate) fn enter(self) -> (MainThread<'static>, NodeRef) {
        let main_thread = MainThread::of(Entered(PhantomData));
        // SAFETY: C++ lends a live node that stays alive while the call runs.
        let node = unsafe { NodeRef::from_cell(self.cell, &main_thread) };
        (main_thread, node)
    }
}

/// The event target that C++ enters Rust with, see [`EntryNode`].
#[repr(transparent)]
pub struct EntryEventTarget<'call> {
    cell: &'call EventTargetCell,
    not_send_or_sync: PhantomData<*const ()>,
}

impl EntryEventTarget<'_> {
    /// The main thread token of the call, and the event target as code that changes the DOM holds it.
    #[inline(always)]
    #[allow(dead_code, reason = "used by the entry points that take an EntryEventTarget")]
    pub(crate) fn enter(self) -> (MainThread<'static>, EventTargetRef) {
        let main_thread = MainThread::of(Entered(PhantomData));
        // SAFETY: C++ lends a live event target that stays alive while the call runs.
        let event_target = unsafe { EventTargetRef::from_cell(self.cell, &main_thread) };
        (main_thread, event_target)
    }
}
