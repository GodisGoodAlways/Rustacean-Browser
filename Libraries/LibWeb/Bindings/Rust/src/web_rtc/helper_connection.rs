/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The connection to the WebRTC helper, the process that runs the transports of the peer connections of this one.
//!
//! The media of a peer connection, which is in C++, posts to the helper through it too, see WebRTC/HelperConnection.cpp.

use core::ffi::c_void;
use std::sync::{Arc, Weak};

use libcore_rust::core_event_loop::CoreEventLoop;
use libipc_rust::transport::Transport;
use libipc_rust::transport_handle_ffi::{FfiTransportHandle, request_transport_from_cpp};
use libipc_rust::wire::{EndpointMessage, Utf8String};
use libipc_rust::{Connection, DispatcherSlot, SyncMessage};
use libwebrtcclient_rust::webrtc_client_client::{self, Handler};
use libwebrtcclient_rust::webrtc_client_server::{self, messages};

pub(super) type ConnectionToHelper = Arc<Connection<webrtc_client_client::Endpoint, webrtc_client_server::Endpoint>>;
type HelperDispatcherSlot = DispatcherSlot<webrtc_client_client::Endpoint, webrtc_client_server::Endpoint>;

unsafe extern "C" {
    /// Asks the Browser for a connection to the WebRTC helper, and hands its transport to receive() before returning.
    /// Nothing is handed over if the Browser connects none.
    fn web_rtc_request_helper_transport(
        receiver: *mut c_void,
        receive: unsafe extern "C" fn(receiver: *mut c_void, handle: FfiTransportHandle),
    );
    /// Looks the host up with the resolver of the browser. Takes over the reply, a HostLookupReply, and hands it back to
    /// web_rust_rtc_answer_host_lookup() or web_rust_rtc_abandon_host_lookup().
    fn web_rtc_resolve_host_for_helper(reply: *mut c_void, host: ak::Span<'_, u8>);
}

/// What handles the messages of the helper on the thread that connected to it. It gets the connection, which the
/// answers it sends go through.
pub(super) type CreateHandler = fn(ConnectionToHelper) -> Box<dyn Handler>;

pub(super) struct HostLookupReply {
    connection: ConnectionToHelper,
    request_id: u64,
}

pub(super) struct HelperConnection {
    connection: ConnectionToHelper,
    dispatcher: HelperDispatcherSlot,
    create_handler: CreateHandler,
}

impl HelperConnection {
    /// Has the Browser launch a helper, and connects this process to it without waiting for that. A launch that fails
    /// looks like a helper that died. The connection belongs to the event loop of the calling thread.
    pub(super) fn launch(create_handler: CreateHandler) -> Option<Arc<Self>> {
        let transport = request_transport_from_cpp(|receiver, receive| {
            // SAFETY: The receiver outlives the call, which is the only time receive() writes it.
            unsafe { web_rtc_request_helper_transport(receiver, receive) };
        });
        let transport = match transport {
            Some(Ok(transport)) => transport,
            Some(Err(error)) => {
                ak::dbgln!("WebRTC: Unable to connect to a WebRTC helper: {error}");
                return None;
            }
            None => {
                ak::dbgln!("WebRTC: No way to reach a WebRTC helper in this process");
                return None;
            }
        };
        Some(Self::connect(transport, create_handler))
    }

    fn connect(transport: Transport, create_handler: CreateHandler) -> Arc<Self> {
        let event_loop = CoreEventLoop::current();
        Arc::new_cyclic(|weak_self: &Weak<Self>| {
            let (connection, dispatcher) = HelperDispatcherSlot::connect(transport, {
                let arrival_target = weak_self.clone();
                let event_loop = event_loop.clone();
                move || {
                    let arrival_target = arrival_target.clone();
                    let event_loop = event_loop.clone();
                    event_loop.deferred_invoke(move || {
                        if let Some(helper) = arrival_target.upgrade() {
                            helper.dispatch();
                        }
                    });
                }
            });
            Self {
                connection,
                dispatcher,
                create_handler,
            }
        })
    }

    fn dispatch(&self) {
        let mut handler = (self.create_handler)(Arc::clone(&self.connection));
        self.dispatcher.dispatch_arrived(&mut *handler);
    }

    /// Sends the message, or drops it if the helper is gone.
    pub(super) fn post<Message: EndpointMessage<Endpoint = webrtc_client_server::Endpoint>>(&self, message: Message) {
        let _ = self.connection.post(message);
    }

    /// Blocks until the helper has answered, or is gone, for which this returns None.
    pub(super) fn request<Request: SyncMessage<Endpoint = webrtc_client_server::Endpoint>>(
        &self,
        request: Request,
    ) -> Option<Request::Response> {
        self.connection.request(request).ok()
    }

    pub(super) fn connection_with_one_reference_for_cpp(&self) -> *const ConnectionToHelper {
        Arc::into_raw(Arc::new(Arc::clone(&self.connection)))
    }
}

/// The helper has no resolver of its own, so that its lookups follow the browser's DNS settings like any other.
pub(super) fn resolve_host_for_helper(connection: &ConnectionToHelper, request_id: u64, host: &Utf8String) {
    let reply = Box::into_raw(Box::new(HostLookupReply {
        connection: Arc::clone(connection),
        request_id,
    }));
    // SAFETY: The callee takes over the reply, and lends the bytes of the host for the call.
    unsafe {
        web_rtc_resolve_host_for_helper(reply.cast(), ak::Span::new(host.as_bytes()));
    }
}

/// # Safety
///
/// `connection` must be a reference that C++ was handed, and that it hands back.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_rust_rtc_helper_release(connection: *const ConnectionToHelper) {
    // SAFETY: The caller hands back the reference.
    drop(unsafe { Arc::from_raw(connection) });
}

// NB: C++ may post from any thread.

#[unsafe(no_mangle)]
pub extern "C" fn web_rust_rtc_helper_add_audio_track(connection: &ConnectionToHelper, pc_id: u64, sender_id: u64) {
    let _ = connection.post(messages::AddAudioTrack { pc_id, sender_id });
}

#[unsafe(no_mangle)]
pub extern "C" fn web_rust_rtc_helper_add_video_track(
    connection: &ConnectionToHelper,
    pc_id: u64,
    sender_id: u64,
    sendable_codecs: ak::Span<'_, ak::Span<'_, u8>>,
) {
    let codecs = sendable_codecs.as_slice().iter().map(utf8_string_from_cpp).collect();
    let _ = connection.post(messages::AddVideoTrack {
        pc_id,
        sender_id,
        codecs,
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn web_rust_rtc_helper_remove_track(connection: &ConnectionToHelper, pc_id: u64, sender_id: u64) {
    let _ = connection.post(messages::RemoveTrack { pc_id, sender_id });
}

#[unsafe(no_mangle)]
pub extern "C" fn web_rust_rtc_helper_send_encoded_audio_frame(
    connection: &ConnectionToHelper,
    sender_id: u64,
    duration_micros: u32,
    payload: ak::Span<'_, u8>,
) {
    let _ = connection.post(messages::AudioTrackEncodedFrame {
        sender_id,
        duration_micros,
        payload: payload.as_slice().to_vec(),
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn web_rust_rtc_helper_send_encoded_video_frame(
    connection: &ConnectionToHelper,
    sender_id: u64,
    duration_micros: u32,
    payload: ak::Span<'_, u8>,
) {
    let _ = connection.post(messages::VideoTrackEncodedFrame {
        sender_id,
        duration_micros,
        payload: payload.as_slice().to_vec(),
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn web_rust_rtc_helper_request_key_frame(connection: &ConnectionToHelper, pc_id: u64, receiver_id: u64) {
    let _ = connection.post(messages::RequestKeyFrame { pc_id, receiver_id });
}

/// # Safety
///
/// `reply` must be one that web_rtc_resolve_host_for_helper() was handed, and that C++ gives up.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_rust_rtc_answer_host_lookup(
    reply: *mut HostLookupReply,
    addresses: ak::Span<'_, ak::Span<'_, u8>>,
) {
    // SAFETY: The caller gives up the reply.
    let reply = unsafe { Box::from_raw(reply) };
    let addresses = addresses.as_slice().iter().map(utf8_string_from_cpp).collect();
    let _ = reply.connection.post(messages::ResolvedHost {
        request_id: reply.request_id,
        addresses,
    });
}

/// # Safety
///
/// As for web_rust_rtc_answer_host_lookup().
#[unsafe(no_mangle)]
pub unsafe extern "C" fn web_rust_rtc_abandon_host_lookup(reply: *mut HostLookupReply) {
    // SAFETY: The caller gives up the reply.
    drop(unsafe { Box::from_raw(reply) });
}

fn utf8_string_from_cpp(bytes: &ak::Span<'_, u8>) -> Utf8String {
    Utf8String::from(String::from_utf8_lossy(bytes.as_slice()).into_owned())
}
