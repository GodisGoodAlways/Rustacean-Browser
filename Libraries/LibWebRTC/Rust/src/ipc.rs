/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The messages between the helper and the renderer it serves, and the transport that carries them.

use anyhow::{Result, anyhow};
use libipc_rust::EndpointMessage;
use libipc_rust::wire::{Encoder, Utf8String};

pub use libipc_rust::transport::{ReceivedMessage, Transport};

/// Both ends of a new connection within this process.
pub fn create_paired_transports() -> std::io::Result<(Transport, Transport)> {
    let (local, handle) = Transport::create_paired()?;
    let remote = Transport::from_handle(handle)?;
    Ok((local, remote))
}

pub use libwebrtcclient_rust::TransceiverState;
pub use libwebrtcclient_rust::webrtc_client_client::Message as ClientMessage;
pub use libwebrtcclient_rust::webrtc_client_client::messages as client;
pub use libwebrtcclient_rust::webrtc_client_server::Message as ServerMessage;
pub use libwebrtcclient_rust::webrtc_client_server::messages as server;

/// Converts a C++ `String` to a Rust one, replacing any lone surrogates it carries.
pub fn to_string(string: Utf8String) -> String {
    String::from_utf8(string.into_bytes())
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

pub fn to_optional_string(string: Option<Utf8String>) -> Option<String> {
    string.map(to_string)
}

pub fn encode<M: EndpointMessage>(message: &M) -> Result<(Vec<u8>, Vec<libipc_rust::Attachment>)> {
    let mut encoder = Encoder::new();
    encoder
        .encode(&M::ENDPOINT_MAGIC)
        .map_err(|error| anyhow!("{error:?}"))?;
    encoder.encode(&M::MESSAGE_ID).map_err(|error| anyhow!("{error:?}"))?;
    encoder.encode(message).map_err(|error| anyhow!("{error:?}"))?;
    Ok(encoder.finish())
}

pub fn send<M: EndpointMessage>(transport: &Transport, message: &M) -> Result<()> {
    let (bytes, attachments) = encode(message)?;
    transport.post_message(bytes, attachments)?;
    Ok(())
}
