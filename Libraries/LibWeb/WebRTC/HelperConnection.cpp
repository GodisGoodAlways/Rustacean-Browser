/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/ByteString.h>
#include <AK/Format.h>
#include <AK/NeverDestroyed.h>
#include <AK/Vector.h>
#include <LibIPC/TransportHandleFFI.h>
#include <LibRequests/RequestClient.h>
#include <LibWeb/Loader/ResourceLoader.h>
#include <LibWeb/WebRTC/HelperConnection.h>

namespace Web::WebRTC {

struct RustHostLookupReply;

extern "C" {
// Defined in Bindings/Rust/src/web_rtc/agent.rs.
RustHelperConnection const* web_rust_rtc_acquire_existing_helper();

// Defined in Bindings/Rust/src/web_rtc/helper_connection.rs.
void web_rust_rtc_helper_release(RustHelperConnection const*);
void web_rust_rtc_helper_add_audio_track(RustHelperConnection const*, u64 pc_id, u64 sender_id);
void web_rust_rtc_helper_add_video_track(RustHelperConnection const*, u64 pc_id, u64 sender_id, ReadonlySpan<ReadonlyBytes> sendable_codecs);
void web_rust_rtc_helper_remove_track(RustHelperConnection const*, u64 pc_id, u64 sender_id);
void web_rust_rtc_helper_send_encoded_audio_frame(RustHelperConnection const*, u64 sender_id, u32 duration_micros, ReadonlyBytes payload);
void web_rust_rtc_helper_send_encoded_video_frame(RustHelperConnection const*, u64 sender_id, u32 duration_micros, ReadonlyBytes payload);
void web_rust_rtc_helper_request_key_frame(RustHelperConnection const*, u64 pc_id, u64 receiver_id);
void web_rust_rtc_answer_host_lookup(RustHostLookupReply*, ReadonlySpan<ReadonlyBytes> addresses);
void web_rust_rtc_abandon_host_lookup(RustHostLookupReply*);

// Called by Bindings/Rust/src/web_rtc/helper_connection.rs.
void web_rtc_request_helper_transport(void* receiver, void (*receive)(void* receiver, LadybirdIPCTransportHandle handle));
void web_rtc_resolve_host_for_helper(RustHostLookupReply*, ReadonlyBytes host);
}

static NeverDestroyed<HelperConnection::TransportFactory> s_transport_factory;

void HelperConnection::set_transport_factory(TransportFactory factory)
{
    *s_transport_factory = move(factory);
}

Optional<HelperConnection> HelperConnection::existing()
{
    auto const* connection = web_rust_rtc_acquire_existing_helper();
    if (!connection)
        return {};
    return HelperConnection { connection };
}

HelperConnection::~HelperConnection()
{
    if (m_connection)
        web_rust_rtc_helper_release(m_connection);
}

void HelperConnection::add_audio_track(u64 pc_id, u64 sender_id) const
{
    web_rust_rtc_helper_add_audio_track(m_connection, pc_id, sender_id);
}

void HelperConnection::add_video_track(u64 pc_id, u64 sender_id, ReadonlySpan<StringView> sendable_codecs) const
{
    Vector<ReadonlyBytes> codecs;
    codecs.ensure_capacity(sendable_codecs.size());
    for (auto codec : sendable_codecs)
        codecs.unchecked_append(codec.bytes());
    web_rust_rtc_helper_add_video_track(m_connection, pc_id, sender_id, codecs);
}

void HelperConnection::remove_track(u64 pc_id, u64 sender_id) const
{
    web_rust_rtc_helper_remove_track(m_connection, pc_id, sender_id);
}

void HelperConnection::send_encoded_audio_frame(u64 sender_id, u32 duration_micros, ReadonlyBytes payload) const
{
    web_rust_rtc_helper_send_encoded_audio_frame(m_connection, sender_id, duration_micros, payload);
}

void HelperConnection::send_encoded_video_frame(u64 sender_id, u32 duration_micros, ReadonlyBytes payload) const
{
    web_rust_rtc_helper_send_encoded_video_frame(m_connection, sender_id, duration_micros, payload);
}

void HelperConnection::request_key_frame(u64 pc_id, u64 receiver_id) const
{
    web_rust_rtc_helper_request_key_frame(m_connection, pc_id, receiver_id);
}

void web_rtc_request_helper_transport(void* receiver, void (*receive)(void* receiver, LadybirdIPCTransportHandle handle))
{
    if (!*s_transport_factory) {
        dbgln("WebRTC: No way to reach a WebRTC helper in this process");
        return;
    }
    auto transport = (*s_transport_factory)();
    if (transport.is_error()) {
        dbgln("WebRTC: Unable to connect to a WebRTC helper: {}", transport.error());
        return;
    }
    auto handle = transport.release_value()->release_for_transfer();
    if (handle.is_error()) {
        dbgln("WebRTC: Unable to hand over the WebRTC helper's transport: {}", handle.error());
        return;
    }
    auto result = handle.value().hand_over_to_rust([&](LadybirdIPCTransportHandle ffi_handle) {
        receive(receiver, ffi_handle);
    });
    if (result.is_error())
        dbgln("WebRTC: Unable to hand the WebRTC helper's transport over: {}", result.error());
}

void web_rtc_resolve_host_for_helper(RustHostLookupReply* reply, ReadonlyBytes host)
{
    // NB: A lookup carries no site's state, so it goes to the RequestServer with no site.
    auto request_client = ResourceLoader::the().request_client_for_top_level_site({});
    if (!request_client) {
        web_rust_rtc_abandon_host_lookup(reply);
        return;
    }
    request_client->resolve_host(ByteString { StringView { host } }, Requests::RequestClient::HostCacheUse::Normal, [reply](Vector<ByteString> addresses, ByteString) {
        Vector<ReadonlyBytes> resolved;
        resolved.ensure_capacity(addresses.size());
        for (auto const& address : addresses)
            resolved.unchecked_append(address.bytes());
        web_rust_rtc_answer_host_lookup(reply, resolved);
    });
}

}
