/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Debug.h>
#include <LibGC/Heap.h>
#include <LibGC/WeakInlines.h>
#include <LibMediaCodecs/AudioBlock.h>
#include <LibWeb/HighResolutionTime/TimeOrigin.h>
#include <LibWeb/HTML/DedicatedWorkerThreadLink.h>
#include <LibWeb/HTML/Scripting/Environments.h>
#include <LibWeb/HTML/Scripting/TemporaryExecutionContext.h>
#include <LibWeb/HTML/WindowOrWorkerGlobalScope.h>
#include <LibWeb/MediaCapture/BlackVideoSource.h>
#include <LibWeb/MediaCapture/EncodedVideoSource.h>
#include <LibWeb/MediaCapture/MediaStreamTrack.h>
#include <LibWeb/MediaCapture/VideoTrackEncoder.h>
#include <LibWeb/WebRTC/HelperConnection.h>
#include <LibWeb/WebRTC/OutgoingAudioSender.h>
#include <LibWeb/WebRTC/PeerConnectionMedia.h>
#include <LibWeb/WebRTC/RTCRtpReceiver.h>
#include <LibWeb/WebRTC/RTCRtpScriptTransform.h>
#include <LibWeb/WebRTC/RTCRtpSender.h>

namespace Web::WebRTC {

GC_DEFINE_ALLOCATOR(PeerConnectionMedia);

static constexpr u32 VIDEO_CLOCK_RATE = 90'000;

static Optional<Media::CodecID> video_codec_from_name(StringView name)
{
    if (name == "VP8"sv)
        return Media::CodecID::VP8;
    if (name == "VP9"sv)
        return Media::CodecID::VP9;
    if (name == "H264"sv)
        return Media::CodecID::H264;
    return {};
}

static StringView name_of_video_codec(Media::CodecID codec)
{
    switch (codec) {
    case Media::CodecID::VP8:
        return "VP8"sv;
    case Media::CodecID::VP9:
        return "VP9"sv;
    case Media::CodecID::H264:
        return "H264"sv;
    default:
        return {};
    }
}

static Vector<StringView> sendable_video_codecs()
{
    Vector<StringView> codecs;
    for (auto codec : MediaCapture::VideoTrackEncoder::supported_codecs()) {
        if (auto name = name_of_video_codec(codec); !name.is_empty())
            codecs.append(name);
    }
    return codecs;
}

extern "C" {
// Called by Bindings/Rust/src/web_rtc/peer_connection_media.rs.
PeerConnectionMedia* web_rtc_peer_connection_media_create(HTML::EnvironmentSettingsObject&, u64 pc_id);
void web_rtc_peer_connection_media_close(PeerConnectionMedia&);
void web_rtc_peer_connection_media_on_sender_track_changed(PeerConnectionMedia&, RTCRtpSender&);
void web_rtc_peer_connection_media_on_sender_transform_changed(PeerConnectionMedia&, RTCRtpSender&);
void web_rtc_peer_connection_media_stop_sender(PeerConnectionMedia&, RTCRtpSender&);
void web_rtc_peer_connection_media_request_key_frames_for_all_outgoing_video(PeerConnectionMedia&);
void web_rtc_peer_connection_media_start_receiving(PeerConnectionMedia&, u64 receiver_id, RTCRtpReceiver&);
RTCRtpReceiver* web_rtc_peer_connection_media_stop_receiving(PeerConnectionMedia&, u64 receiver_id);
void web_rtc_peer_connection_media_on_sender_track_ready(PeerConnectionMedia&, u64 sender_id, u32 ssrc);
void web_rtc_peer_connection_media_on_video_sender_codec(PeerConnectionMedia&, u64 sender_id, ReadonlyBytes codec, u8 payload_type);
void web_rtc_peer_connection_media_on_key_frame_requested(PeerConnectionMedia&, u64 sender_id);
void web_rtc_peer_connection_media_on_encoded_video_frame_received(PeerConnectionMedia&, u64 receiver_id, u32 ssrc, ReadonlySpan<u32> csrcs, u32 rtp_timestamp, u8 payload_type, ReadonlyBytes codec, bool is_key_frame, ReadonlyBytes payload);
void web_rtc_peer_connection_media_on_encoded_audio_frame_received(PeerConnectionMedia&, u64 receiver_id, u32 ssrc, ReadonlySpan<u32> csrcs, i32 audio_level, ReadonlyBytes csrc_levels, u32 rtp_timestamp, u16 sequence_number, u8 payload_type, ReadonlyBytes payload);
}

GC::Ref<PeerConnectionMedia> PeerConnectionMedia::create(DOM::EventTarget& relevant_global_object, u64 pc_id)
{
    return GC::Heap::the().allocate<PeerConnectionMedia>(relevant_global_object, pc_id);
}

PeerConnectionMedia::PeerConnectionMedia(DOM::EventTarget& relevant_global_object, u64 pc_id)
    : m_relevant_global_object(relevant_global_object)
    , m_pc_id(pc_id)
{
}

PeerConnectionMedia::~PeerConnectionMedia() = default;

void PeerConnectionMedia::finalize()
{
    Base::finalize();
}

void PeerConnectionMedia::visit_edges(Cell::Visitor& visitor)
{
    Base::visit_edges(visitor);
    visitor.visit(m_relevant_global_object);
    visitor.visit(m_requested_senders);
    visitor.visit(m_receivers_by_id);
    for (auto& [_, video] : m_outgoing_video)
        visitor.visit(video.track);
}

void PeerConnectionMedia::close()
{
    m_is_closed = true;
    m_outgoing_audio_pipelines.clear();
    for (auto sender_id : m_outgoing_video.keys())
        stop_outgoing_video_for_sender(sender_id);
    m_sender_video_codecs.clear();
    m_receiver_audio_decoders.clear();
    m_receiver_audio_ssrcs.clear();
    m_received_video.clear();
    m_script_transforms_writing_to_receiver.clear();
}

GC::Ptr<RTCRtpSender> PeerConnectionMedia::find_sender(u64 sender_id) const
{
    if (auto sender = m_requested_senders.get(sender_id); sender.has_value())
        return *sender;
    return nullptr;
}

void PeerConnectionMedia::on_sender_track_changed(RTCRtpSender& sender)
{
    if (m_is_closed)
        return;
    auto sender_id = sender.sender_id();
    m_outgoing_audio_pipelines.remove(sender_id);
    stop_outgoing_video_for_sender(sender_id);
    auto track = sender.track();
    if (!track)
        return;
    if (m_ready_senders.contains(sender_id)) {
        if (track->is_audio())
            start_outgoing_audio_for_sender(sender);
        else
            start_outgoing_video_for_sender(sender);
        return;
    }
    if (m_requested_senders.contains(sender_id))
        return;
    m_requested_senders.set(sender_id, sender);
    auto helper = HelperConnection::existing();
    if (!helper.has_value())
        return;
    if (track->is_audio())
        helper->add_audio_track(m_pc_id, sender_id);
    else
        helper->add_video_track(m_pc_id, sender_id, sendable_video_codecs());
}

// The backend has given a sender what it sends through, and says which SSRC that goes out under.
void PeerConnectionMedia::on_sender_track_ready(u64 sender_id, u32 ssrc)
{
    if (m_is_closed)
        return;
    auto sender = find_sender(sender_id);
    if (!sender) {
        dbgln_if(WEBRTC_DEBUG, "PeerConnectionMedia: on_sender_track_ready for unknown sender_id={}", sender_id);
        return;
    }
    sender->set_ssrc(ssrc);
    if (auto pipeline = m_outgoing_audio_pipelines.get(sender_id); pipeline.has_value())
        pipeline.value()->sender->set_ssrc(ssrc);
    m_ready_senders.set(sender_id);
    auto track = sender->track();
    if (!track)
        return;
    if (track->is_audio()) {
        if (!m_outgoing_audio_pipelines.contains(sender_id))
            start_outgoing_audio_for_sender(*sender);
    } else if (!m_outgoing_video.contains(sender_id)) {
        start_outgoing_video_for_sender(*sender);
    }
}

void PeerConnectionMedia::on_sender_transform_changed(RTCRtpSender& sender)
{
    update_route_of_outgoing_audio(sender);
    auto script_transform = sender.script_transform();
    if (!script_transform)
        return;
    auto sender_id = sender.sender_id();
    if (script_transform->has_frame_written_callback())
        return;
    script_transform->set_on_frame_written([self = GC::Weak { *this }, sender_id](EncodedFrame frame) {
        if (self)
            self->on_outgoing_encrypted_video_frame(sender_id, move(frame));
    });
}

void PeerConnectionMedia::stop_sender(RTCRtpSender& sender)
{
    auto id = sender.sender_id();
    m_outgoing_audio_pipelines.remove(id);
    stop_outgoing_video_for_sender(id);
    if (m_requested_senders.contains(id)) {
        if (auto helper = HelperConnection::existing(); helper.has_value())
            helper->remove_track(m_pc_id, id);
    }
    m_requested_senders.remove(id);
    m_ready_senders.remove(id);
}

void PeerConnectionMedia::start_outgoing_video_for_sender(GC::Ref<RTCRtpSender> sender)
{
    auto sender_id = sender->sender_id();
    auto track = sender->track();
    if (!track || !track->is_video())
        return;
    // Nothing is sent until the session has a codec for the sender that there is an encoder for.
    auto codec = m_sender_video_codecs.get(sender_id);
    if (!codec.has_value())
        return;

    auto sink = adopt_ref(*new MediaCapture::VideoFrameSink);
    sink->codec = codec->codec;
    sink->on_frame = [weak_self = GC::Weak { *this }, sender_id](MediaCapture::EncodedVideoFrame const& frame) {
        if (auto self = weak_self.ptr())
            self->route_outgoing_video_frame(sender_id, frame);
    };
    sink->on_output_change = [weak_self = GC::Weak { *this }, sender_id] {
        if (auto self = weak_self.ptr())
            self->update_black_video_for_sender(sender_id);
    };
    OutgoingVideo video;
    video.sink = sink;
    video.track = track;
    video.codec = *codec;
    video.pipeline = m_next_outgoing_video_pipeline++;
    m_outgoing_video.set(sender_id, move(video));
    // The sink is given the track's recent frames as it is added, so a disabled track must be sending black first.
    update_black_video_for_sender(sender_id);
    track->media().add_video_sink(sink);
}

// https://w3c.github.io/webrtc-pc/#dom-rtcrtpsender-track
void PeerConnectionMedia::update_black_video_for_sender(u64 sender_id)
{
    auto video = m_outgoing_video.get(sender_id);
    if (!video.has_value() || !video->track)
        return;
    auto& track = *video->track;

    // If track is ended, or if the track's output is disabled, i.e. the track is disabled and/or muted, the
    // RTCRtpSender MUST send black frames (video) and MUST NOT send (audio). In the case of video, the RTCRtpSender
    // SHOULD send one black frame per second.
    // NB: The MediaServer repeats a source's latest picture every second.
    auto sends_black = track.output_is_disabled() || track.track_ready_state() == Bindings::MediaStreamTrackState::Ended;
    if (!sends_black) {
        if (!video->sends_black)
            return;
        video->sends_black = false;
        video->black_frame_encoder = nullptr;
        // NB: The track's own frames go out again from a key frame.
        video->sink->needs_key_frame = true;
        track.media().request_video_key_frame();
        return;
    }

    video->sends_black = true;
    if (video->black_frame_encoder)
        return;
    // NB: Black frames are sent at the size of the track's latest key frame, or of the pictures of a track that hasn't
    //     given one.
    Optional<Gfx::IntSize> size;
    if (video->key_frame_format_tracker)
        size = video->key_frame_format_tracker->picture_size();
    if (!size.has_value())
        size = track.media().video_picture_size();
    if (!size.has_value() || size->is_empty())
        return;
    video->black_frame_encoder = MediaCapture::VideoTrackEncoder::create(video->codec.codec, MediaCapture::BlackVideoSource::create(*size), [weak_self = GC::Weak { *this }, sender_id](Media::CodecID codec_id, bool is_key_frame, MonotonicTime captured_at, ReadonlyBytes data) {
        if (auto self = weak_self.ptr())
            self->send_outgoing_video_frame(sender_id, { .codec_id = codec_id, .is_key_frame = is_key_frame, .captured_at = captured_at, .data = data });
    });
}

void PeerConnectionMedia::stop_outgoing_video_for_sender(u64 sender_id)
{
    auto video = m_outgoing_video.take(sender_id);
    if (!video.has_value())
        return;
    if (video->sink) {
        video->sink->on_frame = nullptr;
        video->sink->on_output_change = nullptr;
    }
    if (video->track && video->sink)
        video->track->media().remove_video_sink(*video->sink);
}

void PeerConnectionMedia::route_outgoing_video_frame(u64 sender_id, MediaCapture::EncodedVideoFrame const& frame)
{
    if (m_is_closed)
        return;
    auto video = m_outgoing_video.get(sender_id);
    auto sender = find_sender(sender_id);
    if (!video.has_value() || !sender)
        return;

    // FIXME: A track that carries what another connection received may be in another codec, which this should
    //        decode and encode again in the sender's.
    if (frame.codec_id != video->codec.codec) {
        if (!video->has_warned_about_codec)
            dbgln("PeerConnectionMedia: Not sending a track's video, which is in {} and would have to be in {}", frame.codec_id, video->codec.codec);
        video->has_warned_about_codec = true;
        return;
    }

    // The parameter sets that give a size come with key frames, so the frames between them are left unread.
    if (frame.is_key_frame) {
        if (!video->key_frame_format_tracker)
            video->key_frame_format_tracker = MediaClient::StreamFormatTracker::create(frame.codec_id);
        video->key_frame_format_tracker->apply_frame_data(frame.data);
    }
    if (video->sends_black) {
        // The black frames start once a key frame has given their size.
        update_black_video_for_sender(sender_id);
        return;
    }
    send_outgoing_video_frame(sender_id, frame);
}

void PeerConnectionMedia::send_outgoing_video_frame(u64 sender_id, MediaCapture::EncodedVideoFrame const& frame)
{
    auto video = m_outgoing_video.get(sender_id);
    auto sender = find_sender(sender_id);
    if (m_is_closed || !video.has_value() || !sender)
        return;

    auto payload = ByteBuffer::copy(frame.data);
    if (payload.is_error())
        return;
    if (!video->first_captured_at.has_value())
        video->first_captured_at = frame.captured_at;
    auto elapsed = frame.captured_at - video->first_captured_at.value();
    EncodedFrame encoded_frame {
        .payload = payload.release_value(),
        .ssrc = sender->ssrc(),
        .payload_type = video->codec.payload_type,
        // NB: RTP timestamps wrap around.
        .rtp_timestamp = static_cast<u32>(elapsed.to_microseconds() * VIDEO_CLOCK_RATE / 1'000'000),
        .sequence_number = video->next_sequence_number++,
        .video = EncodedFrame::Video {
            .codec = frame.codec_id,
            .is_key_frame = frame.is_key_frame,
            .frame_id = video->next_frame_id++,
            .sender_pipeline = video->pipeline,
        },
    };

    // https://w3c.github.io/webrtc-encoded-transform/#stream-processing
    // The frame goes through the sender's transform, if it has one, and what the transform writes is what is sent.
    if (auto script_transform = sender->script_transform()) {
        script_transform->enqueue_encoded_frame(move(encoded_frame));
        return;
    }
    // FIXME: An SFrame transform should encrypt the frame, rather than keep it from being sent.
    if (!sender->has_transform())
        on_outgoing_encrypted_video_frame(sender_id, move(encoded_frame));
}

// Hands the backend a video frame that is ready for the wire: encoded, and transformed if the sender has a transform.
void PeerConnectionMedia::on_outgoing_encrypted_video_frame(u64 sender_id, EncodedFrame frame)
{
    if (m_is_closed || !frame.video.has_value())
        return;
    auto helper = HelperConnection::existing();
    if (!helper.has_value())
        return;
    dbgln_if(WEBRTC_DEBUG, "PeerConnectionMedia: shipping encoded frame to rust sender_id={} len={}", sender_id, frame.payload.size());

    auto video = m_outgoing_video.get(sender_id);
    if (!video.has_value() || frame.video->sender_pipeline != video->pipeline)
        return;
    static constexpr u32 FIRST_FRAME_DURATION_MICROS = 33'333;
    auto duration_micros = duration_since_last_sent_frame_micros(video->last_sent_rtp_timestamp, frame.rtp_timestamp, VIDEO_CLOCK_RATE, FIRST_FRAME_DURATION_MICROS);
    helper->send_encoded_video_frame(sender_id, duration_micros, frame.payload.bytes());
}

// The session has settled on what a sender's video is sent in, or on something else than before.
void PeerConnectionMedia::on_video_sender_codec(u64 sender_id, StringView codec, u8 payload_type)
{
    if (m_is_closed)
        return;
    auto codec_id = video_codec_from_name(codec);
    if (codec_id.has_value() && MediaCapture::VideoTrackEncoder::supported_codecs().contains_slow(*codec_id)) {
        m_sender_video_codecs.set(sender_id, { .codec = *codec_id, .payload_type = payload_type });
    } else {
        if (m_outgoing_video.contains(sender_id))
            dbgln("PeerConnectionMedia: The session has no codec to send video in that there is an encoder for");
        m_sender_video_codecs.remove(sender_id);
    }

    auto was_sending = m_outgoing_video.contains(sender_id);
    stop_outgoing_video_for_sender(sender_id);
    auto sender = find_sender(sender_id);
    if (sender && (was_sending || m_ready_senders.contains(sender_id)))
        start_outgoing_video_for_sender(*sender);
}

// The end receiving a sender's video has lost too much of it to go on decoding.
void PeerConnectionMedia::on_key_frame_requested(u64 sender_id)
{
    if (m_is_closed)
        return;
    if (auto video = m_outgoing_video.get(sender_id); video.has_value())
        request_key_frame_for_outgoing_video(video.value());
}

void PeerConnectionMedia::request_key_frames_for_all_outgoing_video()
{
    for (auto& [_, video] : m_outgoing_video)
        request_key_frame_for_outgoing_video(video);
}

void PeerConnectionMedia::request_key_frame_for_outgoing_video(OutgoingVideo& video)
{
    if (video.black_frame_encoder)
        video.black_frame_encoder->request_key_frame();
    else if (video.track)
        video.track->media().request_video_key_frame();
}

PeerConnectionMedia::OutgoingAudioPipeline::OutgoingAudioPipeline(NonnullRefPtr<OutgoingAudioSender> sender)
    : sender(move(sender))
{
}

PeerConnectionMedia::OutgoingAudioPipeline::~OutgoingAudioPipeline()
{
    // The encoder's thread and the worker of a script transform may both still hold on to the sender.
    sender->set_route(OutgoingAudioSender::Nowhere {});
}

void PeerConnectionMedia::start_outgoing_audio_for_sender(GC::Ref<RTCRtpSender> sender)
{
    auto sender_id = sender->sender_id();
    auto track = sender->track();
    if (!track) {
        dbgln_if(WEBRTC_DEBUG, "PeerConnectionMedia: sender_id={} has no track yet, deferring", sender_id);
        return;
    }
    auto helper = HelperConnection::existing();
    if (!helper.has_value())
        return;
    auto audio_sender = OutgoingAudioSender::create(sender_id, helper.release_value(), track->media().audio_fanout());
    audio_sender->set_ssrc(sender->ssrc());
    auto new_pipeline = make<OutgoingAudioPipeline>(move(audio_sender));
    auto* pipeline = new_pipeline.ptr();
    m_outgoing_audio_pipelines.set(sender_id, move(new_pipeline));
    update_route_of_outgoing_audio(*sender);
    pipeline->subscription = make<MediaCapture::AudioTrackSource::Subscription>(*track->media().audio_source(), [weak_self = GC::Weak { *this }, sender_id, pipeline](MediaClient::RemoteLiveAudioSource const& source) {
        auto on_packet = [audio_sender = pipeline->sender](u64 first_sample_index, ByteBuffer packet) {
            audio_sender->send_packet(first_sample_index, move(packet));
        };
        auto on_refused = [weak_self, sender_id] {
            if (auto self = weak_self.ptr())
                self->m_outgoing_audio_pipelines.remove(sender_id);
        };
        pipeline->encoder = MediaClient::RemoteAudioEncoder::create(source, Media::CodecID::Opus, move(on_packet), move(on_refused));
    });
}

void PeerConnectionMedia::update_route_of_outgoing_audio(RTCRtpSender& sender)
{
    auto pipeline = m_outgoing_audio_pipelines.get(sender.sender_id());
    if (!pipeline.has_value())
        return;
    auto& audio_sender = *pipeline.value()->sender;
    if (!sender.has_transform()) {
        audio_sender.set_route(OutgoingAudioSender::ToHelper {});
        return;
    }
    auto script_transform = sender.script_transform();
    auto worker = script_transform ? script_transform->worker_thread_link() : nullptr;
    if (!worker) {
        audio_sender.set_route(OutgoingAudioSender::Nowhere {});
        return;
    }
    // NB: The worker has to know the sender before it is given the sender's first packet.
    auto transform_id = script_transform->transform_id();
    worker->rtc_transform_send_audio_through(transform_id, audio_sender);
    audio_sender.set_route(OutgoingAudioSender::ToScriptTransform { .worker = worker.release_nonnull(), .transform_id = transform_id });
}

void PeerConnectionMedia::start_receiving(u64 receiver_id, GC::Ref<RTCRtpReceiver> receiver)
{
    m_receivers_by_id.set(receiver_id, receiver);

    if (receiver->track()->is_video()) {
        // Whatever starts playing the track, or a clone of it, partway through needs a frame to start decoding from.
        auto request_key_frame = [pc_id = m_pc_id, receiver_id] {
            if (auto helper = HelperConnection::existing(); helper.has_value())
                helper->request_key_frame(pc_id, receiver_id);
        };
        if (auto source = receiver->encoded_video_source()) {
            source->set_key_frame_request_handler(move(request_key_frame));
        } else {
            auto new_source = MediaCapture::EncodedVideoSource::create(move(request_key_frame));
            receiver->set_encoded_video_source(new_source);
            receiver->track()->media().set_encoded_video_source(new_source);
        }
    }
}

GC::Ptr<RTCRtpReceiver> PeerConnectionMedia::stop_receiving(u64 receiver_id)
{
    m_received_video.remove(receiver_id);
    m_receivers_with_undeliverable_video.remove(receiver_id);
    m_script_transforms_writing_to_receiver.remove(receiver_id);
    m_receiver_audio_decoders.remove(receiver_id);
    m_receiver_audio_ssrcs.remove(receiver_id);

    auto receiver = m_receivers_by_id.take(receiver_id);
    if (!receiver.has_value())
        return nullptr;
    // The receiver may already be receiving the source that took this one's place.
    for (auto const& [_, other_receiver] : m_receivers_by_id) {
        if (other_receiver == *receiver)
            return nullptr;
    }
    return *receiver;
}

void PeerConnectionMedia::on_encoded_video_frame_received(u64 receiver_id, u32 ssrc, ReadonlySpan<u32> csrcs, u32 rtp_timestamp, u8 payload_type, StringView codec, bool is_key_frame, ReadonlyBytes payload)
{
    if (m_is_closed)
        return;
    auto receiver = m_receivers_by_id.get(receiver_id);
    if (!receiver.has_value())
        return;

    auto codec_id = video_codec_from_name(codec);
    auto script_transform = (*receiver)->script_transform();
    // FIXME: Pass video through SFrame transforms too.
    if (!codec_id.has_value() || (!script_transform && (*receiver)->has_transform())) {
        if (m_receivers_with_undeliverable_video.set(receiver_id) == HashSetResult::InsertedNewEntry)
            dbgln("PeerConnectionMedia: Unable to deliver {} video of receiver {}{}", codec, receiver_id, codec_id.has_value() ? ", which has an SFrame transform"sv : ""sv);
        return;
    }

    (*receiver)->received_frame(ssrc, rtp_timestamp, csrcs);
    EncodedFrame frame {
        .payload = MUST(ByteBuffer::copy(payload)),
        .ssrc = ssrc,
        .payload_type = payload_type,
        .rtp_timestamp = rtp_timestamp,
        .sequence_number = 0,
        .video = EncodedFrame::Video {
            .codec = *codec_id,
            .is_key_frame = is_key_frame,
            .frame_id = m_received_video.ensure(receiver_id).next_frame_id++,
            .receiver_id = receiver_id,
        },
    };
    if (!script_transform) {
        deliver_received_video_frame(receiver_id, move(frame));
        return;
    }

    deliver_frames_written_by(*script_transform, receiver_id, [](PeerConnectionMedia& self, u64 receiver_id, EncodedFrame frame) {
        if (frame.video.has_value() && frame.video->receiver_id == receiver_id)
            self.deliver_received_video_frame(receiver_id, move(frame));
    });
    script_transform->enqueue_encoded_frame(move(frame));
}

void PeerConnectionMedia::deliver_frames_written_by(RTCRtpScriptTransform& script_transform, u64 receiver_id, Function<void(PeerConnectionMedia&, u64 receiver_id, EncodedFrame)> deliver)
{
    if (auto writing = m_script_transforms_writing_to_receiver.get(receiver_id); script_transform.has_frame_written_callback() && writing.has_value() && writing->ptr().ptr() == &script_transform)
        return;
    m_script_transforms_writing_to_receiver.set(receiver_id, script_transform);
    script_transform.set_on_frame_written([self = GC::Weak { *this }, receiver_id, deliver = move(deliver)](EncodedFrame frame) {
        if (self)
            deliver(*self, receiver_id, move(frame));
    });
}

void PeerConnectionMedia::deliver_received_video_frame(u64 receiver_id, EncodedFrame frame)
{
    static constexpr u32 VIDEO_RTP_CLOCK_RATE = 90'000;

    if (m_is_closed)
        return;
    auto receiver = m_receivers_by_id.get(receiver_id);
    if (!receiver.has_value())
        return;
    auto const& video = frame.video.value();
    auto& received = m_received_video.ensure(receiver_id);

    // The backend only lets through frames that follow on from each other, and a transform is free to undo that:
    // its script may drop a frame, or fall behind until frames are dropped for it.
    auto is_stale = received.last_delivered_frame_id.has_value() && video.frame_id <= *received.last_delivered_frame_id;
    auto follows_the_last_frame = received.last_delivered_frame_id.has_value() && video.frame_id == *received.last_delivered_frame_id + 1;
    if (is_stale || (!video.is_key_frame && !follows_the_last_frame)) {
        static constexpr auto KEY_FRAME_REQUEST_INTERVAL = AK::Duration::from_milliseconds(500);
        auto now = MonotonicTime::now();
        if (!is_stale && (!received.last_key_frame_request_time.has_value() || now - *received.last_key_frame_request_time >= KEY_FRAME_REQUEST_INTERVAL)) {
            received.last_key_frame_request_time = now;
            if (auto helper = HelperConnection::existing(); helper.has_value())
                helper->request_key_frame(m_pc_id, receiver_id);
        }
        return;
    }
    received.last_delivered_frame_id = video.frame_id;
    received.last_key_frame_request_time = {};

    auto captured_at = received.timing.capture_time_of(frame.rtp_timestamp, VIDEO_RTP_CLOCK_RATE, MonotonicTime::now());

    HTML::TemporaryExecutionContext context(HTML::relevant_settings_object(HTML::relevant_window_or_worker_global_scope(*m_relevant_global_object)));
    // NB: The receiver's track and its clones share the source, so they all get the frame.
    RefPtr source = (*receiver)->encoded_video_source();
    if (!source)
        return;
    auto& settings_object = HTML::relevant_settings_object(HTML::relevant_window_or_worker_global_scope(*m_relevant_global_object));
    (*receiver)->delivered_frame(frame.ssrc, frame.rtp_timestamp, HighResolutionTime::get_time_origin_timestamp(settings_object) + HighResolutionTime::current_high_resolution_time(settings_object));
    source->deliver({
        .codec_id = video.codec,
        .is_key_frame = video.is_key_frame,
        .captured_at = captured_at,
        .data = frame.payload.bytes(),
    });
}

MonotonicTime PeerConnectionMedia::ReceivedMediaTiming::capture_time_of(u32 rtp_timestamp, u32 clock_rate, MonotonicTime arrived_at)
{
    static constexpr auto maximum_lateness = AK::Duration::from_milliseconds(500);

    if (!m_last_rtp_timestamp.has_value()) {
        m_last_rtp_timestamp = rtp_timestamp;
        m_anchor_time = arrived_at;
        return arrived_at;
    }
    m_elapsed_rtp_ticks += static_cast<i32>(rtp_timestamp - m_last_rtp_timestamp.value());
    m_last_rtp_timestamp = rtp_timestamp;

    auto capture_time = m_anchor_time + AK::Duration::from_time_units(m_elapsed_rtp_ticks - m_anchor_rtp_ticks, 1, clock_rate);
    if (capture_time > arrived_at || arrived_at - capture_time > maximum_lateness) {
        m_anchor_rtp_ticks = m_elapsed_rtp_ticks;
        m_anchor_time = arrived_at;
        return arrived_at;
    }
    return capture_time;
}

void PeerConnectionMedia::on_encoded_audio_frame_received(u64 receiver_id, u32 ssrc, ReadonlySpan<u32> csrcs, Optional<u8> audio_level, ReadonlyBytes csrc_levels, u32 rtp_timestamp, u16 sequence_number, u8 payload_type, ReadonlyBytes payload)
{
    if (m_is_closed)
        return;
    auto receiver_iter = m_receivers_by_id.get(receiver_id);
    if (!receiver_iter.has_value())
        return;
    auto receiver = *receiver_iter;
    receiver->received_frame(ssrc, rtp_timestamp, csrcs, audio_level, csrc_levels);

    auto script_transform = receiver->script_transform();
    if (!script_transform) {
        if (!receiver->has_transform())
            feed_decoded_audio(receiver_id, ssrc, payload_type, MUST(ByteBuffer::copy(payload)), rtp_timestamp);
        return;
    }
    m_receiver_audio_ssrcs.set(receiver_id, ssrc);
    deliver_frames_written_by(*script_transform, receiver_id, [](PeerConnectionMedia& self, u64 receiver_id, EncodedFrame frame) {
        if (self.m_receiver_audio_ssrcs.get(receiver_id) == frame.ssrc)
            self.feed_decoded_audio(receiver_id, frame.ssrc, frame.payload_type, move(frame.payload), frame.rtp_timestamp);
    });

    script_transform->enqueue_encoded_frame({
        .payload = MUST(ByteBuffer::copy(payload)),
        .ssrc = ssrc,
        .payload_type = payload_type,
        .rtp_timestamp = rtp_timestamp,
        .sequence_number = sequence_number,
        .video = {},
    });
}

void PeerConnectionMedia::feed_decoded_audio(u64 receiver_id, u32 ssrc, u8 payload_type, ByteBuffer payload, u32 rtp_timestamp)
{
    if (m_is_closed)
        return;
    auto receiver = m_receivers_by_id.get(receiver_id);
    if (!receiver.has_value())
        return;

    static constexpr u8 PCMU_PAYLOAD_TYPE = 0;
    static constexpr u8 PCMA_PAYLOAD_TYPE = 8;
    auto codec = payload_type == PCMU_PAYLOAD_TYPE ? Media::CodecID::MuLaw
        : payload_type == PCMA_PAYLOAD_TYPE        ? Media::CodecID::ALaw
                                                   : Media::CodecID::Opus;
    auto is_opus = codec == Media::CodecID::Opus;
    auto sample_specification = is_opus ? Audio::SampleSpecification(48000, Audio::ChannelMap::stereo()) : Audio::SampleSpecification(8000, Audio::ChannelMap::mono());

    auto existing_decoder = m_receiver_audio_decoders.get(receiver_id);
    if (!existing_decoder.has_value() || existing_decoder->codec != codec) {
        auto decoder_or_error = MediaClient::AudioDecoder::try_create(codec, sample_specification, {});
        if (decoder_or_error.is_error()) {
            dbgln("PeerConnectionMedia: {} decoder init failed for receiver={}: {}", codec, receiver_id, decoder_or_error.error().description());
            return;
        }
        m_receiver_audio_decoders.set(receiver_id, { .codec = codec, .decoder = decoder_or_error.release_value(), .timing = {} });
    }
    auto& receiver_decoder = m_receiver_audio_decoders.get(receiver_id).value();
    auto& decoder = *receiver_decoder.decoder;
    auto captured_at = receiver_decoder.timing.capture_time_of(rtp_timestamp, sample_specification.sample_rate(), MonotonicTime::now());

    auto timestamp = AK::Duration::from_time_units(rtp_timestamp, 1, sample_specification.sample_rate());
    if (auto result = decoder.receive_coded_data(timestamp, payload.bytes()); result.is_error()) {
        dbgln_if(WEBRTC_DEBUG, "PeerConnectionMedia: {} receive_coded_data failed: {}", codec, result.error().description());
        return;
    }
    Media::AudioBlock block {};
    if (auto result = decoder.write_next_block(block); result.is_error() || block.is_empty())
        return;

    m_decoded_audio_scratch.resize(block.sample_count());
    block.copy_to_interleaved(m_decoded_audio_scratch.span());
    auto& settings_object = HTML::relevant_settings_object(HTML::relevant_window_or_worker_global_scope(*m_relevant_global_object));
    (*receiver)->delivered_frame(ssrc, rtp_timestamp, HighResolutionTime::get_time_origin_timestamp(settings_object) + HighResolutionTime::current_high_resolution_time(settings_object));
    (*receiver)->track()->media().deliver_audio_frames(m_decoded_audio_scratch.data(), block.frame_count(), block.channel_count(), block.sample_specification().sample_rate(), captured_at);
}

PeerConnectionMedia* web_rtc_peer_connection_media_create(HTML::EnvironmentSettingsObject& settings_object, u64 pc_id)
{
    // NB: Only a Window has peer connections.
    auto* global_object = HTML::global_window_or_worker_global_scope_if_any(settings_object);
    VERIFY(global_object);
    return PeerConnectionMedia::create(global_object->this_impl(), pc_id).ptr();
}

void web_rtc_peer_connection_media_close(PeerConnectionMedia& media)
{
    media.close();
}

void web_rtc_peer_connection_media_on_sender_track_changed(PeerConnectionMedia& media, RTCRtpSender& sender)
{
    media.on_sender_track_changed(sender);
}

void web_rtc_peer_connection_media_on_sender_transform_changed(PeerConnectionMedia& media, RTCRtpSender& sender)
{
    media.on_sender_transform_changed(sender);
}

void web_rtc_peer_connection_media_stop_sender(PeerConnectionMedia& media, RTCRtpSender& sender)
{
    media.stop_sender(sender);
}

void web_rtc_peer_connection_media_request_key_frames_for_all_outgoing_video(PeerConnectionMedia& media)
{
    media.request_key_frames_for_all_outgoing_video();
}

void web_rtc_peer_connection_media_start_receiving(PeerConnectionMedia& media, u64 receiver_id, RTCRtpReceiver& receiver)
{
    media.start_receiving(receiver_id, receiver);
}

RTCRtpReceiver* web_rtc_peer_connection_media_stop_receiving(PeerConnectionMedia& media, u64 receiver_id)
{
    return media.stop_receiving(receiver_id).ptr();
}

void web_rtc_peer_connection_media_on_sender_track_ready(PeerConnectionMedia& media, u64 sender_id, u32 ssrc)
{
    media.on_sender_track_ready(sender_id, ssrc);
}

void web_rtc_peer_connection_media_on_video_sender_codec(PeerConnectionMedia& media, u64 sender_id, ReadonlyBytes codec, u8 payload_type)
{
    media.on_video_sender_codec(sender_id, StringView { codec }, payload_type);
}

void web_rtc_peer_connection_media_on_key_frame_requested(PeerConnectionMedia& media, u64 sender_id)
{
    media.on_key_frame_requested(sender_id);
}

void web_rtc_peer_connection_media_on_encoded_video_frame_received(PeerConnectionMedia& media, u64 receiver_id, u32 ssrc, ReadonlySpan<u32> csrcs, u32 rtp_timestamp, u8 payload_type, ReadonlyBytes codec, bool is_key_frame, ReadonlyBytes payload)
{
    media.on_encoded_video_frame_received(receiver_id, ssrc, csrcs, rtp_timestamp, payload_type, StringView { codec }, is_key_frame, payload);
}

void web_rtc_peer_connection_media_on_encoded_audio_frame_received(PeerConnectionMedia& media, u64 receiver_id, u32 ssrc, ReadonlySpan<u32> csrcs, i32 audio_level, ReadonlyBytes csrc_levels, u32 rtp_timestamp, u16 sequence_number, u8 payload_type, ReadonlyBytes payload)
{
    media.on_encoded_audio_frame_received(receiver_id, ssrc, csrcs, audio_level >= 0 ? Optional<u8> { static_cast<u8>(audio_level) } : Optional<u8> {}, csrc_levels, rtp_timestamp, sequence_number, payload_type, payload);
}

}
