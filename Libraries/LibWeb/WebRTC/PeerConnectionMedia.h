/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/HashMap.h>
#include <AK/HashTable.h>
#include <AK/NonnullOwnPtr.h>
#include <AK/NonnullRefPtr.h>
#include <AK/Optional.h>
#include <AK/OwnPtr.h>
#include <AK/RefPtr.h>
#include <AK/Time.h>
#include <LibGC/Cell.h>
#include <LibGC/Ptr.h>
#include <LibGC/Weak.h>
#include <LibMediaCodecs/CodecID.h>
#include <LibWeb/Forward.h>
#include <LibWeb/MediaCapture/AudioTrackSource.h>
#include <LibWeb/MediaCapture/TrackMedia.h>
#include <LibWeb/MediaClient/AudioDecoder.h>
#include <LibWeb/MediaClient/RemoteAudioEncoder.h>
#include <LibWeb/MediaClient/StreamFormatTracker.h>
#include <LibWeb/WebRTC/EncodedFrame.h>

namespace Web::WebRTC {

// Carries the media of an RTCPeerConnection between the tracks of its senders and receivers and the WebRTC helper. The
// connection owns it, and settles with the remote end what is sent and received.
class PeerConnectionMedia final : public GC::Cell {
    GC_CELL(PeerConnectionMedia, GC::Cell);
    GC_DECLARE_ALLOCATOR(PeerConnectionMedia);

public:
    static GC::Ref<PeerConnectionMedia> create(DOM::EventTarget& relevant_global_object, u64 pc_id);
    virtual ~PeerConnectionMedia() override;

    void close();

    // Start capturing audio only once there is a sender to feed.
    void on_sender_track_changed(RTCRtpSender&);
    void on_sender_transform_changed(RTCRtpSender&);
    void stop_sender(RTCRtpSender&);
    void request_key_frames_for_all_outgoing_video();

    // A receiver can be given another source, under another ID, before the one it had is over.
    void start_receiving(u64 receiver_id, GC::Ref<RTCRtpReceiver>);
    // Returns the receiver if that leaves it with nothing to receive.
    GC::Ptr<RTCRtpReceiver> stop_receiving(u64 receiver_id);

    // What the helper reports.
    void on_sender_track_ready(u64 sender_id, u32 ssrc);
    void on_video_sender_codec(u64 sender_id, StringView codec, u8 payload_type);
    void on_key_frame_requested(u64 sender_id);
    void on_encoded_video_frame_received(u64 receiver_id, u32 ssrc, ReadonlySpan<u32> csrcs, u32 rtp_timestamp, u8 payload_type, StringView codec, bool is_key_frame, ReadonlyBytes payload);
    void on_encoded_audio_frame_received(u64 receiver_id, u32 ssrc, ReadonlySpan<u32> csrcs, Optional<u8> audio_level, ReadonlyBytes csrc_levels, u32 rtp_timestamp, u16 sequence_number, u8 payload_type, ReadonlyBytes payload);

private:
    PeerConnectionMedia(DOM::EventTarget& relevant_global_object, u64 pc_id);

    virtual void visit_edges(Cell::Visitor&) override;
    virtual void finalize() override;

    GC::Ref<DOM::EventTarget> m_relevant_global_object;
    u64 const m_pc_id { 0 };
    bool m_is_closed { false };

    HashMap<u64, GC::Ref<RTCRtpReceiver>> m_receivers_by_id;

    // Times received media by its RTP timestamps, which keep its frames as far apart as they were captured, from the
    // frame that arrived soonest after it was sent.
    class ReceivedMediaTiming {
    public:
        MonotonicTime capture_time_of(u32 rtp_timestamp, u32 clock_rate, MonotonicTime arrived_at);

    private:
        // RTP timestamps wrap around every 13 hours or so, and are counted on from the first one received.
        Optional<u32> m_last_rtp_timestamp;
        i64 m_elapsed_rtp_ticks { 0 };
        i64 m_anchor_rtp_ticks { 0 };
        MonotonicTime m_anchor_time;
    };

    // Decoded audio goes to the receiver's track, and from there to whatever consumes it: media elements,
    // WebAudio, or another peer connection.
    struct ReceiverAudioDecoder {
        Media::CodecID codec { Media::CodecID::Unknown };
        NonnullOwnPtr<MediaClient::AudioDecoder> decoder;
        ReceivedMediaTiming timing;
    };
    HashMap<u64, ReceiverAudioDecoder> m_receiver_audio_decoders;
    Vector<float> m_decoded_audio_scratch;
    void feed_decoded_audio(u64 receiver_id, u32 ssrc, u8 payload_type, ByteBuffer payload, u32 rtp_timestamp);

    // Received video stays encoded on its way to the receiver's track, and is decoded by whatever plays the track.
    struct ReceivedVideo {
        ReceivedMediaTiming timing;
        // Frames are numbered as they arrive. Each one but a key frame needs the one before it, so when a transform
        // doesn't hand a frame back, the ones after it are of no use until the next key frame.
        u64 next_frame_id { 0 };
        Optional<u64> last_delivered_frame_id;
        // A request for a key frame can be lost, so it is made again for as long as none comes.
        Optional<MonotonicTime> last_key_frame_request_time;
    };
    HashMap<u64, ReceivedVideo> m_received_video;
    HashTable<u64> m_receivers_with_undeliverable_video;
    // The transform whose written frames go to each receiver ID. A receiver can be given another source under another
    // ID while its transform keeps going, and the transform's frames then go to that one.
    HashMap<u64, GC::Weak<RTCRtpScriptTransform>> m_script_transforms_writing_to_receiver;
    // The SSRC that each receiver ID's audio comes under, which tells the audio a transform hands back after the
    // receiver was given another source from the new source's.
    HashMap<u64, u32> m_receiver_audio_ssrcs;
    void deliver_frames_written_by(RTCRtpScriptTransform&, u64 receiver_id, Function<void(PeerConnectionMedia&, u64 receiver_id, EncodedFrame)>);
    void deliver_received_video_frame(u64 receiver_id, EncodedFrame);

    struct OutgoingAudioPipeline {
        AK_ALLOC_WITH_KMALLOC;

        explicit OutgoingAudioPipeline(NonnullRefPtr<OutgoingAudioSender>);
        ~OutgoingAudioPipeline();

        NonnullRefPtr<OutgoingAudioSender> sender;
        OwnPtr<MediaCapture::AudioTrackSource::Subscription> subscription;
        OwnPtr<MediaClient::RemoteAudioEncoder> encoder;
    };
    HashMap<u64, NonnullOwnPtr<OutgoingAudioPipeline>> m_outgoing_audio_pipelines;
    // The senders that the helper was asked to give something to send through, and those of them that it has.
    HashMap<u64, GC::Ref<RTCRtpSender>> m_requested_senders;
    HashTable<u64> m_ready_senders;
    void start_outgoing_audio_for_sender(GC::Ref<RTCRtpSender>);
    void update_route_of_outgoing_audio(RTCRtpSender&);
    void on_outgoing_encrypted_video_frame(u64 sender_id, EncodedFrame);

    // The codec that each video sender was told to send in, and the payload type it goes out under.
    struct SentVideoCodec {
        Media::CodecID codec { Media::CodecID::Unknown };
        u8 payload_type { 0 };
    };

    // A sender's video comes from its track already encoded, and goes out as it comes, by way of the sender's
    // transform if it has one.
    struct OutgoingVideo {
        RefPtr<MediaCapture::VideoFrameSink> sink;
        GC::Ptr<MediaCapture::MediaStreamTrack> track;
        // Frames are stamped with how long after the first one they were captured.
        Optional<MonotonicTime> first_captured_at;
        u64 next_frame_id { 0 };
        u16 next_sequence_number { 0 };
        // The backend moves its clock on by a duration after each frame, which is the time from the frame before.
        Optional<u32> last_sent_rtp_timestamp;
        SentVideoCodec codec;
        bool has_warned_about_codec { false };
        u64 pipeline { 0 };
        // Follows the track's key frames for the size of their pictures, which black frames are sent at.
        OwnPtr<MediaClient::StreamFormatTracker> key_frame_format_tracker;
        // While the track's output is disabled, or the track has ended, black frames are sent instead of its own. The
        // encoder starts once there is a size to send them at.
        bool sends_black { false };
        RefPtr<MediaCapture::VideoTrackEncoder> black_frame_encoder;
    };
    HashMap<u64, OutgoingVideo> m_outgoing_video;
    u64 m_next_outgoing_video_pipeline { 1 };
    HashMap<u64, SentVideoCodec> m_sender_video_codecs;
    GC::Ptr<RTCRtpSender> find_sender(u64 sender_id) const;
    void start_outgoing_video_for_sender(GC::Ref<RTCRtpSender>);
    void stop_outgoing_video_for_sender(u64 sender_id);
    void route_outgoing_video_frame(u64 sender_id, MediaCapture::EncodedVideoFrame const&);
    void send_outgoing_video_frame(u64 sender_id, MediaCapture::EncodedVideoFrame const&);
    void update_black_video_for_sender(u64 sender_id);
    static void request_key_frame_for_outgoing_video(OutgoingVideo&);
};

}
