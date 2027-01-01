/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Binary protocol between the bridge and rustacean-ui. All numbers are little endian.
//
// Bridge -> UI, on standard output. Each message starts with a u8 type:
//   1 Frame: u32 magic (0x324D5246, "FRM2"), u64 tab_id, u32 width, u32 height, u32 format
//            (1 = BGRA8888), then width * height * 4 bytes of pixels, row by row.
//   2 Event: u32 length, then length bytes of UTF-8 JSON. Events:
//            {"event":"tab_state","tab_id":N,"url":"...","title":"...","loading":bool,
//             "can_back":bool,"can_forward":bool,"zoom":1.0} ("deferred":true while a restored tab waits to load)
//            {"event":"tab_focus","tab_id":N}
//            {"event":"tab_closed","tab_id":N}
//            {"event":"find","tab_id":N,"current":N,"total":N or null}
//            {"event":"page_menu","tab_id":N,"link":"..." or null,"selected":"..." or null}
//            {"event":"external_url","id":N,"tab_id":N,"url":"...","origin":"...","application":"..."}
//            {"event":"dialog","tab_id":N,"kind":"alert"|"confirm"|"prompt","message":"...","default":"..."}
//            {"event":"permission","id":N,"tab_id":N,"name":"camera","origin":"..."}
//            {"event":"permission_cancel","id":N}
//            {"event":"paste_confirmation","id":N,"tab_id":N}
//            {"event":"paste_confirmation_cancel","id":N,"tab_id":N}
//            {"event":"download","id":N,"url":"...","destination":"...","status":"in_progress",
//             "downloaded":N,"total":N or null,"can_resume":bool,"can_retry":bool,"error":"..." or null}
//            {"event":"download_remove","id":N}
//
// UI -> bridge, on standard input. Each message starts with a u8 type:
//   1 Move:     f32 x, f32 y, u32 buttons, u32 modifiers
//   2 Down:     f32 x, f32 y, u32 button, u32 buttons, u32 modifiers
//   3 Up:       f32 x, f32 y, u32 button, u32 buttons, u32 modifiers
//   4 Wheel:    f32 x, f32 y, f32 dx, f32 dy, u32 modifiers
//   5 KeyDown:  u32 key_code, u32 code_point, u32 modifiers
//   6 KeyUp:    u32 key_code, u32 code_point, u32 modifiers
//   7 Resize:   u32 width, u32 height
//   8 Navigate: u32 length, then length bytes of UTF-8 URL (active tab)
//   9 Focus:    u32 focused (0 or 1)
//  10 Quit:     (no fields)
//  11 NewTab:   u32 length, then length bytes of UTF-8 URL (empty = about:blank)
//  12 CloseTab: u64 tab_id
//  13 SelectTab: u64 tab_id
//  14 Back:     u64 tab_id
//  15 Forward:  u64 tab_id
//  16 Reload:   u64 tab_id
//  17 Stop:     u64 tab_id
//  18 ZoomIn:   u64 tab_id
//  19 ZoomOut:  u64 tab_id
//  20 ZoomReset: u64 tab_id
//  21 Find:     u64 tab_id, u32 length, then length bytes of UTF-8 text
//  22 FindNext: u64 tab_id
//  23 FindPrev: u64 tab_id
//  24 FindEnd:  u64 tab_id
//  25 CopySelection: u64 tab_id
//  26 SelectAll: u64 tab_id
//  27 NewTabBackground: u32 length, then length bytes of UTF-8 URL
//  28 RunJavascript: u64 tab_id, u32 length, then length bytes of UTF-8 source
//  29 AlertClosed: u64 tab_id
//  30 ConfirmClosed: u64 tab_id, u32 accepted
//  31 PromptClosed: u64 tab_id, u32 accepted, u32 length, then length bytes of UTF-8 text
//  32 PermissionAnswer: u64 id, u32 outcome (0 allow once, 1 allow always, 2 block, 3 dismiss)
//  33 DownloadPause: u64 id
//  34 DownloadResume: u64 id
//  35 DownloadCancel: u64 id
//  36 DownloadRetry: u64 id
//  37 DownloadRemove: u64 id
//  38 SetContentBlocking: u32 enabled
//  39 InputTarget: u64 tab_id (0 = active view)
//  40 SetFilterList: u32 enabled, u32 length, then length bytes of UTF-8 filter rules
//  41 ClearCookies: (no fields)
//  42 ExternalURLAnswer: u64 id, u32 accepted (0 cancel, 1 open)
//  43 WindowSize: u32 width, u32 height
//  44 PasteConfirmationAnswer: u64 id, u32 accepted (0 cancel, 1 paste)
//  45 RestoreTab: u32 length, then length bytes of UTF-8 URL (a background tab that loads when first shown)
//  46 SetSplitView: u64 left_tab_id, u64 right_tab_id (0, 0 = no split view)
//
// Coordinates are in CSS pixels (the page's logical pixels). Buttons and modifiers use the
// Web::UIEvents::MouseButton and Web::UIEvents::KeyModifier bit values.

#include <AK/ByteString.h>
#include <AK/Function.h>
#include <AK/Math.h>
#include <AK/Optional.h>
#include <AK/Span.h>
#include <AK/StringBuilder.h>
#include <AK/StringView.h>
#include <AK/Time.h>
#include <AK/Utf16String.h>
#include <AK/Vector.h>
#include <LibCore/AnonymousBuffer.h>
#include <LibCore/Environment.h>
#include <LibCore/EventLoop.h>
#include <LibCore/Resource.h>
#include <LibCore/Timer.h>
#include <LibGfx/Bitmap.h>
#include <LibGfx/SystemTheme.h>
#include <LibURL/URL.h>
#include <LibWebCommon/HTML/ActivateTab.h>
#include <LibWebCommon/HTML/VisibilityState.h>
#include <LibWebCommon/Permissions/Permissions.h>
#include <LibWebCommon/Page/InputEvent.h>
#include <LibWebCommon/Page/QueuedInputEvent.h>
#include <LibWebCommon/UIEvents/KeyCode.h>
#include <LibWebCommon/UIEvents/MouseButton.h>
#include <LibWebView/Application.h>
#include <UI/Qt/Application.h>
#include <UI/Qt/HubConnection.h>
#include <UI/Qt/RemoteDownloads.h>
#include <UI/Qt/RemoteView.h>
#include <UI/Qt/RustBridge.h>

#include <QGuiApplication>
#include <QScreen>
#include <QWidget>

#include <cmath>
#include <cstdio>
#include <cstring>
#include <thread>

#if defined(AK_OS_WINDOWS)
#    include <fcntl.h>
#    include <io.h>
#endif

namespace Ladybird {

static bool write_all(void const* data, size_t size)
{
    auto const* bytes = static_cast<u8 const*>(data);
    while (size > 0) {
        auto written = ::fwrite(bytes, 1, size, stdout);
        if (written == 0)
            return false;
        bytes += written;
        size -= written;
    }
    return true;
}

static bool read_all(void* data, size_t size)
{
    auto* bytes = static_cast<u8*>(data);
    while (size > 0) {
        auto count = ::fread(bytes, 1, size, stdin);
        if (count == 0)
            return false;
        bytes += count;
        size -= count;
    }
    return true;
}

struct Bridge;
static Bridge* s_bridge;
static void send_event(StringView json);
static void append_json_string(StringBuilder& builder, StringView text);

static Optional<RemoteView::ScreenRects> screen_rects_from_qt()
{
    auto screens = QGuiApplication::screens();
    if (screens.empty())
        return {};

    // The bridge renders at a device pixel ratio of 1.0, so report the screen in CSS pixels (QScreen's
    // device-independent pixels). This matches what Chrome exposes through screen.width and screen.height.
    RemoteView::ScreenRects result;
    for (auto const& screen : screens) {
        auto to_device_pixels = [&](QRect const& geometry) {
            return Web::DevicePixelRect(geometry.x(), geometry.y(), geometry.width(), geometry.height());
        };
        result.rects.append(to_device_pixels(screen->geometry()));
        result.available_rects.append(to_device_pixels(screen->availableGeometry()));
    }
    return result;
}

class BridgeView final : public RemoteView {
public:
    BridgeView(QWidget& widget, Optional<u64> view_id, Hub::View::InitialState state)
        : RemoteView(widget, view_id, move(state))
    {
    }

    virtual void did_request_context_menu(WebView::ContextMenuRequest const&) override;
    virtual void did_present_frame() override { m_has_new_frame = true; }

    void mark_new_frame() { m_has_new_frame = true; }
    bool take_new_frame() { return exchange(m_has_new_frame, false); }

    bool was_shown { false };

    // A restored tab waits to load until it is first shown. It shows this URL in the tab strip until then.
    ByteString deferred_url;
    bool deferred_load_started { false };
    bool deferred_was_loading { false };

    int requested_viewport_width { 0 };
    int requested_viewport_height { 0 };
    bool closing { false };

protected:
    virtual Optional<ScreenRects> screen_rects() const override { return screen_rects_from_qt(); }

private:
    bool m_has_new_frame { false };
};

struct PendingPermission {
    u64 id { 0 };
    u64 tab_id { 0 };
    WebView::PermissionPromptRequest request;
    WebView::PermissionPromptCallback on_outcome;
};

struct PendingExternalURL {
    u64 id { 0 };
    u64 tab_id { 0 };
    Function<void(bool)> on_complete;
};

struct PendingPasteConfirmation {
    u64 id { 0 };
    u64 tab_id { 0 };
    Function<void(bool)> on_answer;
};

struct Bridge {
    QWidget* host { nullptr };
    Hub::View::InitialState initial_state;
    Vector<BridgeView*> views;
    BridgeView* active_view { nullptr };
    // The view that gets mouse and key input; null means the active view. Split view points it at a second view.
    BridgeView* input_view { nullptr };
    // The two panes of the split view, as tab ids. Zero when there is no split view.
    u64 split_left { 0 };
    u64 split_right { 0 };
    int width { 1024 };
    int height { 720 };
    // The outer window size in CSS pixels. It is larger than the page viewport by the browser UI.
    int window_width { 0 };
    int window_height { 0 };
    double device_pixel_ratio { 1.0 };

    Optional<MonotonicTime> last_click_time;
    Web::DevicePixelPoint last_click_position {};
    int click_count { 0 };

    Vector<PendingPermission> pending_permissions;
    u64 next_permission_id { 1 };

    Vector<PendingExternalURL> pending_external_urls;
    u64 next_external_url_id { 1 };

    Vector<PendingPasteConfirmation> pending_paste_confirmations;
    u64 next_paste_confirmation_id { 1 };

    u64 frames_sent { 0 };
    bool failed { false };
};

static void send_tab_state(Bridge&, BridgeView&);
static void activate_view(Bridge&, BridgeView&);
static void sync_view_visibility(Bridge&);
static BridgeView* create_new_tab(Bridge& bridge, StringView url_text, bool activate, bool defer_load);
static void close_view(Bridge&, BridgeView*);

static void append_json_string(StringBuilder& builder, StringView text)
{
    builder.append('"');
    for (size_t i = 0; i < text.length(); ++i) {
        auto c = static_cast<u8>(text[i]);
        switch (c) {
        case '"':
            builder.append("\\\""sv);
            break;
        case '\\':
            builder.append("\\\\"sv);
            break;
        case '\n':
            builder.append("\\n"sv);
            break;
        case '\r':
            builder.append("\\r"sv);
            break;
        case '\t':
            builder.append("\\t"sv);
            break;
        default:
            if (c < 0x20)
                builder.appendff("\\u{:04x}", c);
            else
                builder.append(static_cast<char>(c));
            break;
        }
    }
    builder.append('"');
}

static void send_event(StringView json)
{
    u8 type = 2;
    u32 length = static_cast<u32>(json.length());
    if (!write_all(&type, 1) || !write_all(&length, 4) || !write_all(json.characters_without_null_termination(), length) || ::fflush(stdout) != 0) {
        if (s_bridge)
            s_bridge->failed = true;
    }
}

static void send_tab_closed(u64 tab_id)
{
    StringBuilder builder;
    builder.appendff("{{\"event\":\"tab_closed\",\"tab_id\":{}}}", tab_id);
    send_event(builder.string_view());
}

static void send_tab_focus(u64 tab_id)
{
    StringBuilder builder;
    builder.appendff("{{\"event\":\"tab_focus\",\"tab_id\":{}}}", tab_id);
    send_event(builder.string_view());
}

static void clear_deferred_load(BridgeView& view)
{
    view.deferred_url = {};
    view.deferred_load_started = false;
    view.deferred_was_loading = false;
}

static void send_tab_state(Bridge&, BridgeView& view)
{
    // A restored tab shows the URL it will load until the real page commits. Its placeholder page is about:blank.
    if (!view.deferred_url.is_empty() && view.deferred_load_started) {
        if (view.url() != URL::about_blank()) {
            clear_deferred_load(view);
        } else if (view.is_loading()) {
            view.deferred_was_loading = true;
        } else if (view.deferred_was_loading) {
            // The load ended before a page committed: the user stopped it, it became a download, or it failed.
            clear_deferred_load(view);
        }
    }
    auto deferred = !view.deferred_url.is_empty();
    StringBuilder builder;
    builder.appendff("{{\"event\":\"tab_state\",\"tab_id\":{},\"url\":", view.view_id());
    if (deferred) {
        append_json_string(builder, view.deferred_url.view());
    } else {
        auto url = view.url().serialize();
        append_json_string(builder, url.bytes_as_string_view());
    }
    builder.append(",\"title\":"sv);
    if (deferred) {
        append_json_string(builder, ""sv);
    } else {
        auto title = view.title().to_utf8_but_should_be_ported_to_utf16();
        append_json_string(builder, title.bytes_as_string_view());
    }
    auto loading = !deferred || view.deferred_load_started ? view.is_loading() : false;
    builder.appendff(",\"loading\":{},\"can_back\":{},\"can_forward\":{},\"zoom\":{:.2}",
        loading ? "true"sv : "false"sv,
        !deferred && view.can_navigate_back() ? "true"sv : "false"sv,
        !deferred && view.can_navigate_forward() ? "true"sv : "false"sv,
        deferred ? 1.0 : view.zoom_level());
    if (deferred)
        builder.append(",\"deferred\":true"sv);
    builder.append('}');
    send_event(builder.string_view());
}

void BridgeView::did_request_context_menu(WebView::ContextMenuRequest const& request)
{
    if (!s_bridge)
        return;
    StringBuilder builder;
    builder.appendff("{{\"event\":\"page_menu\",\"tab_id\":{},\"link\":", view_id());
    if (request.link_navigation.has_value())
        append_json_string(builder, request.link_navigation->url.serialize().bytes_as_string_view());
    else
        builder.append("null"sv);
    builder.append(",\"selected\":"sv);
    if (request.selected_text.has_value())
        append_json_string(builder, request.selected_text->bytes_as_string_view());
    else
        builder.append("null"sv);
    builder.append('}');
    send_event(builder.string_view());
}

static StringView download_status_name(WebView::FileDownloader::DownloadStatus status)
{
    switch (status) {
    case WebView::FileDownloader::DownloadStatus::InProgress:
        return "in_progress"sv;
    case WebView::FileDownloader::DownloadStatus::Paused:
        return "paused"sv;
    case WebView::FileDownloader::DownloadStatus::Completed:
        return "completed"sv;
    case WebView::FileDownloader::DownloadStatus::Canceled:
        return "canceled"sv;
    case WebView::FileDownloader::DownloadStatus::Failed:
        return "failed"sv;
    }
    return "failed"sv;
}

static void send_download(WebView::FileDownloader::Download const& download)
{
    if (!s_bridge)
        return;
    StringBuilder builder;
    auto url = download.url.serialize();
    auto destination = download.destination.string();
    builder.appendff("{{\"event\":\"download\",\"id\":{},\"url\":", download.id);
    append_json_string(builder, url.bytes_as_string_view());
    builder.append(",\"destination\":"sv);
    append_json_string(builder, destination.view());
    builder.append(",\"status\":"sv);
    append_json_string(builder, download_status_name(download.status));
    builder.appendff(",\"downloaded\":{},\"total\":", download.downloaded_size);
    if (download.total_size.has_value())
        builder.appendff("{}", *download.total_size);
    else
        builder.append("null"sv);
    builder.appendff(",\"can_resume\":{},\"can_retry\":{},\"error\":",
        download.can_resume ? "true"sv : "false"sv,
        download.can_retry ? "true"sv : "false"sv);
    if (download.error.has_value())
        append_json_string(builder, download.error->bytes_as_string_view());
    else
        builder.append("null"sv);
    builder.append('}');
    send_event(builder.string_view());
}

class BridgeDownloads final : public RemoteDownloadsObserver {
public:
    virtual void download_added(RemoteDownloads::Download const& download) override { send_download(download); }
    virtual void download_updated(RemoteDownloads::Download const& download) override { send_download(download); }
    virtual void download_removed(u64 id, WebView::IsPrivate) override
    {
        if (!s_bridge)
            return;
        StringBuilder builder;
        builder.appendff("{{\"event\":\"download_remove\",\"id\":{}}}", id);
        send_event(builder.string_view());
    }
};

static String default_ad_filter_list()
{
    return String::from_utf8_with_replacement_character("||doubleclick.net^\n"
                                                 "||googlesyndication.com^\n"
                                                 "||googleadservices.com^\n"
                                                 "||google-analytics.com^\n"
                                                 "||googletagmanager.com^\n"
                                                 "||googletagservices.com^\n"
                                                 "||adservice.google.com^\n"
                                                 "||pagead2.googlesyndication.com^\n"
                                                 "||ads.yahoo.com^\n"
                                                 "||adnxs.com^\n"
                                                 "||criteo.com^\n"
                                                 "||criteo.net^\n"
                                                 "||taboola.com^\n"
                                                 "||outbrain.com^\n"
                                                 "||scorecardresearch.com^\n"
                                                 "||quantserve.com^\n"
                                                 "||hotjar.com^\n"
                                                 "||rubiconproject.com^\n"
                                                 "||pubmatic.com^\n"
                                                 "||openx.net^\n"
                                                 "||casalemedia.com^\n"
                                                 "||amazon-adsystem.com^\n"
                                                 "||adsrvr.org^\n"
                                                 "||bidswitch.net^\n"
                                                 "||popads.net^\n"
                                                 "||propellerads.com^\n"
                                                 "||mgid.com^\n"
                                                 "||adskeeper.com^\n"
                                                 "||revcontent.com^\n"sv);
}

static void request_viewport_for(Bridge& bridge, BridgeView& view, int width, int height)
{
    auto* hub = HubConnection::the_if_connected();
    if (!hub)
        return;
    if (view.requested_viewport_width == width && view.requested_viewport_height == height)
        return;
    view.requested_viewport_width = width;
    view.requested_viewport_height = height;
    auto dpr = bridge.device_pixel_ratio;
    auto device_size = Web::DevicePixelSize { static_cast<float>(width) * static_cast<float>(dpr), static_cast<float>(height) * static_cast<float>(dpr) };
    hub->async_view_set_viewport(view.view_id(), device_size, dpr);
    auto window_width = bridge.window_width > 0 ? bridge.window_width : width;
    auto window_height = bridge.window_height > 0 ? bridge.window_height : height;
    view.set_window_size({ window_width, window_height });
}

static void install_callbacks(Bridge&, BridgeView& view)
{
    view.on_state_change = [&view](auto const&) {
        if (s_bridge)
            send_tab_state(*s_bridge, view);
    };
    view.on_title_change = [&view](auto const&) {
        if (s_bridge)
            send_tab_state(*s_bridge, view);
    };
    view.on_url_change = [&view](auto const&) {
        if (s_bridge)
            send_tab_state(*s_bridge, view);
    };
    view.on_loading_state_change = [&view](auto const&) {
        if (s_bridge)
            send_tab_state(*s_bridge, view);
    };
    view.on_find_in_page = [&view](size_t current_match_index, Optional<size_t> total_match_count) {
        StringBuilder builder;
        builder.appendff("{{\"event\":\"find\",\"tab_id\":{},\"current\":{},\"total\":", view.view_id(), current_match_index);
        if (total_match_count.has_value())
            builder.appendff("{}", *total_match_count);
        else
            builder.append("null"sv);
        builder.append('}');
        send_event(builder.string_view());
    };
    view.on_activate_tab = [&view] {
        if (s_bridge)
            activate_view(*s_bridge, view);
    };
    view.on_activate_tab_and_window = [&view] {
        if (s_bridge)
            activate_view(*s_bridge, view);
    };
    view.on_close = [&view] {
        if (s_bridge)
            close_view(*s_bridge, &view);
    };
    view.on_request_alert = [&view](Utf16String const& message) {
        if (!s_bridge)
            return;
        StringBuilder builder;
        builder.appendff("{{\"event\":\"dialog\",\"tab_id\":{},\"kind\":\"alert\",\"message\":", view.view_id());
        auto message_utf8 = message.utf16_view().to_utf8_but_should_be_ported_to_utf16();
        append_json_string(builder, message_utf8.bytes_as_string_view());
        builder.append('}');
        send_event(builder.string_view());
    };
    view.on_request_confirm = [&view](Utf16String const& message) {
        if (!s_bridge)
            return;
        StringBuilder builder;
        builder.appendff("{{\"event\":\"dialog\",\"tab_id\":{},\"kind\":\"confirm\",\"message\":", view.view_id());
        auto message_utf8 = message.utf16_view().to_utf8_but_should_be_ported_to_utf16();
        append_json_string(builder, message_utf8.bytes_as_string_view());
        builder.append('}');
        send_event(builder.string_view());
    };
    view.on_request_prompt = [&view](Utf16String const& message, Utf16String const& default_value) {
        if (!s_bridge)
            return;
        StringBuilder builder;
        builder.appendff("{{\"event\":\"dialog\",\"tab_id\":{},\"kind\":\"prompt\",\"message\":", view.view_id());
        auto message_utf8 = message.utf16_view().to_utf8_but_should_be_ported_to_utf16();
        append_json_string(builder, message_utf8.bytes_as_string_view());
        builder.append(",\"default\":"sv);
        auto default_utf8 = default_value.utf16_view().to_utf8_but_should_be_ported_to_utf16();
        append_json_string(builder, default_utf8.bytes_as_string_view());
        builder.append('}');
        send_event(builder.string_view());
    };
    view.on_request_permission = [&view](WebView::PermissionPromptRequest const& request, WebView::PermissionPromptCallback on_outcome) {
        if (!s_bridge) {
            on_outcome(Web::Permissions::PromptOutcome::Dismissed);
            return;
        }
        auto id = s_bridge->next_permission_id++;
        s_bridge->pending_permissions.append({ id, view.view_id(), request, move(on_outcome) });
        StringBuilder builder;
        builder.appendff("{{\"event\":\"permission\",\"id\":{},\"tab_id\":{},\"name\":\"", id, view.view_id());
        builder.append(Web::Permissions::to_string(request.name));
        builder.append("\",\"origin\":"sv);
        auto origin = request.is_file ? String::from_utf8_with_replacement_character("file://"sv) : request.top_level_origin.serialize();
        append_json_string(builder, origin.bytes_as_string_view());
        builder.append('}');
        send_event(builder.string_view());
    };
    view.on_cancel_permission_prompt = [&view](WebView::PermissionPromptRequest const& request) {
        if (!s_bridge)
            return;
        auto& pending = s_bridge->pending_permissions;
        for (size_t i = pending.size(); i-- > 0;) {
            if (pending[i].tab_id != view.view_id() || !pending[i].request.is_same_request_as(request))
                continue;
            StringBuilder builder;
            builder.appendff("{{\"event\":\"permission_cancel\",\"id\":{}}}", pending[i].id);
            send_event(builder.string_view());
            pending.remove(i);
        }
    };
    view.on_request_external_url_confirmation = [&view](URL::URL const& url, URL::Origin const& initiator_origin, String const& application_name, Function<void(bool)> on_complete) {
        if (!s_bridge) {
            on_complete(false);
            return;
        }
        auto id = s_bridge->next_external_url_id++;
        s_bridge->pending_external_urls.append({ id, view.view_id(), move(on_complete) });
        StringBuilder builder;
        builder.appendff("{{\"event\":\"external_url\",\"id\":{},\"tab_id\":{},\"url\":", id, view.view_id());
        auto serialized_url = url.serialize();
        append_json_string(builder, serialized_url.bytes_as_string_view());
        builder.append(",\"origin\":"sv);
        if (initiator_origin.is_opaque()) {
            append_json_string(builder, ""sv);
        } else {
            auto serialized_origin = initiator_origin.serialize();
            append_json_string(builder, serialized_origin.bytes_as_string_view());
        }
        builder.append(",\"application\":"sv);
        append_json_string(builder, application_name.bytes_as_string_view());
        builder.append('}');
        send_event(builder.string_view());
    };
    view.on_request_paste_confirmation = [&view](Function<void(bool)> on_answer) {
        if (!s_bridge) {
            on_answer(false);
            return;
        }
        auto id = s_bridge->next_paste_confirmation_id++;
        s_bridge->pending_paste_confirmations.append({ id, view.view_id(), move(on_answer) });
        StringBuilder builder;
        builder.appendff("{{\"event\":\"paste_confirmation\",\"id\":{},\"tab_id\":{}}}", id, view.view_id());
        send_event(builder.string_view());
    };
    view.on_cancel_paste_confirmation = [&view] {
        if (!s_bridge)
            return;
        auto& pending = s_bridge->pending_paste_confirmations;
        for (size_t i = pending.size(); i-- > 0;) {
            if (pending[i].tab_id != view.view_id())
                continue;
            StringBuilder builder;
            builder.appendff("{{\"event\":\"paste_confirmation_cancel\",\"id\":{},\"tab_id\":{}}}", pending[i].id, pending[i].tab_id);
            pending.remove(i);
            send_event(builder.string_view());
        }
    };
    view.on_open_new_view = [](Web::HTML::ActivateTab activate_tab, Web::HTML::WebViewHints, u64 new_view_id) mutable {
        if (new_view_id == 0 || !s_bridge)
            return;
        auto state = s_bridge->initial_state;
        auto* new_view = new BridgeView(*s_bridge->host, new_view_id, move(state));
        if (new_view->view_id() == 0) {
            delete new_view;
            return;
        }
        s_bridge->views.append(new_view);
        install_callbacks(*s_bridge, *new_view);
        new_view->set_presents_from_cpu_memory(true);
        send_tab_state(*s_bridge, *new_view);
        request_viewport_for(*s_bridge, *new_view, s_bridge->width, s_bridge->height);
        if (activate_tab == Web::HTML::ActivateTab::Yes)
            activate_view(*s_bridge, *new_view);
        else
            sync_view_visibility(*s_bridge);
    };
}

// A view shows on screen when it is the active tab or one of the split view panes that gets input.
static bool view_is_shown(Bridge const& bridge, BridgeView const& view)
{
    if (&view == bridge.active_view || &view == bridge.input_view)
        return true;
    auto tab_id = view.view_id();
    return (bridge.split_left != 0 && tab_id == bridge.split_left) || (bridge.split_right != 0 && tab_id == bridge.split_right);
}

static void load_deferred_view(BridgeView& view)
{
    if (view.deferred_url.is_empty() || view.deferred_load_started)
        return;
    view.deferred_load_started = true;
    if (auto url = URL::create_with_url_or_path(view.deferred_url); url.has_value()) {
        view.load_from_user_input(*url);
        return;
    }
    dbgln("RustBridge: cannot parse URL '{}'", view.deferred_url);
    clear_deferred_load(view);
    if (s_bridge)
        send_tab_state(*s_bridge, view);
}

// Only the tabs on screen render, run animations and send frames. A background tab stays hidden until it is shown.
static void sync_view_visibility(Bridge& bridge)
{
    for (auto* view : bridge.views) {
        auto shown = view_is_shown(bridge, *view);
        if (shown && !view->was_shown)
            view->mark_new_frame();
        view->was_shown = shown;
        view->set_current_tab_of_window(view == bridge.active_view);
        view->set_system_visibility_state(shown ? Web::HTML::VisibilityState::Visible : Web::HTML::VisibilityState::Hidden);
        if (shown)
            load_deferred_view(*view);
    }
}

static void activate_view(Bridge& bridge, BridgeView& view)
{
    if (bridge.active_view == &view) {
        view.set_has_system_focus(true);
        sync_view_visibility(bridge);
        send_tab_focus(view.view_id());
        return;
    }
    if (bridge.active_view)
        bridge.active_view->set_has_system_focus(false);
    bridge.active_view = &view;
    view.set_has_system_focus(true);
    request_viewport_for(bridge, view, bridge.width, bridge.height);
    sync_view_visibility(bridge);
    send_tab_focus(view.view_id());
}

static BridgeView* view_by_id(Bridge& bridge, u64 tab_id)
{
    for (auto* view : bridge.views) {
        if (view->view_id() == tab_id)
            return view;
    }
    return nullptr;
}

static BridgeView* create_new_tab(Bridge& bridge, StringView url_text, bool activate, bool defer_load)
{
    if (!bridge.host)
        return nullptr;
    auto state = bridge.initial_state;
    auto* view = new BridgeView(*bridge.host, {}, move(state));
    if (view->view_id() == 0) {
        delete view;
        return nullptr;
    }
    bridge.views.append(view);
    install_callbacks(bridge, *view);
    view->set_presents_from_cpu_memory(true);
    request_viewport_for(bridge, *view, bridge.width, bridge.height);
    auto text = url_text.is_empty() ? "about:blank"sv : url_text;
    auto will_activate = activate || !bridge.active_view;
    if (will_activate) {
        view->set_current_tab_of_window(true);
        view->set_system_visibility_state(Web::HTML::VisibilityState::Visible);
    } else {
        sync_view_visibility(bridge);
    }
    if (defer_load && !will_activate && text != "about:blank"sv) {
        view->deferred_url = ByteString(text);
    } else if (auto url = URL::create_with_url_or_path(ByteString(text)); url.has_value()) {
        view->load_from_user_input(*url);
    } else {
        dbgln("RustBridge: cannot parse URL '{}'", text);
    }
    send_tab_state(bridge, *view);
    if (will_activate)
        activate_view(bridge, *view);
    else
        sync_view_visibility(bridge);
    return view;
}

static void close_view(Bridge& bridge, BridgeView* view)
{
    if (!view || view == nullptr)
        return;
    auto tab_id = view->view_id();
    auto& pending_paste_confirmations = bridge.pending_paste_confirmations;
    for (size_t i = pending_paste_confirmations.size(); i-- > 0;) {
        if (pending_paste_confirmations[i].tab_id != tab_id)
            continue;
        StringBuilder builder;
        builder.appendff("{{\"event\":\"paste_confirmation_cancel\",\"id\":{},\"tab_id\":{}}}", pending_paste_confirmations[i].id, pending_paste_confirmations[i].tab_id);
        pending_paste_confirmations.remove(i);
        send_event(builder.string_view());
    }
    bool was_active = bridge.active_view == view;
    if (bridge.input_view == view)
        bridge.input_view = nullptr;
    if (bridge.split_left == tab_id)
        bridge.split_left = 0;
    if (bridge.split_right == tab_id)
        bridge.split_right = 0;
    bridge.views.remove_first_matching([&](auto* item) { return item == view; });
    if (was_active)
        bridge.active_view = nullptr;
    send_tab_closed(tab_id);
    Core::deferred_invoke([view] {
        delete view;
    });
    if (!was_active) {
        sync_view_visibility(bridge);
        return;
    }
    if (!bridge.views.is_empty())
        activate_view(bridge, *bridge.views.last());
    else
        create_new_tab(bridge, "about:blank"sv, true, false);
}

static void send_frame(Bridge& bridge, BridgeView& view)
{
    auto frame = view.backing_stores().displayed_frame();
    if (!frame.has_value() || !frame->shared_image_buffer)
        return;

    auto bitmap = frame->shared_image_buffer->bitmap_if_present();
    if (!bitmap)
        return;

    auto width = bitmap->width();
    auto height = bitmap->height();
    // A backing store can be bigger than the page while the window is resized (the compositor pads it).
    // Only its top-left frame->size pixels belong to the displayed frame.
    if (frame->size.width() > 0 && frame->size.width() < width)
        width = frame->size.width();
    if (frame->size.height() > 0 && frame->size.height() < height)
        height = frame->size.height();
    if (width <= 0 || height <= 0)
        return;

    auto row_bytes = static_cast<size_t>(width) * 4;
    Vector<u8> pixels;
    if (pixels.try_resize(row_bytes * static_cast<size_t>(height)).is_error()) {
        dbgln("RustBridge: out of memory for a frame of {}x{}", width, height);
        return;
    }
    for (int y = 0; y < height; ++y)
        memcpy(pixels.data() + static_cast<size_t>(y) * row_bytes, bitmap->scanline_u8(y), row_bytes);

    u8 type = 1;
    u32 magic = 0x324D5246u;
    u64 tab_id = view.view_id();
    u32 frame_width = static_cast<u32>(width);
    u32 frame_height = static_cast<u32>(height);
    u32 format = 1;
    if (!write_all(&type, 1) || !write_all(&magic, 4) || !write_all(&tab_id, 8) || !write_all(&frame_width, 4) || !write_all(&frame_height, 4) || !write_all(&format, 4) || !write_all(pixels.data(), pixels.size()) || ::fflush(stdout) != 0) {
        dbgln("RustBridge: cannot write a frame to the UI");
        bridge.failed = true;
        return;
    }

    if (bridge.frames_sent == 0)
        dbgln("RustBridge: first frame from tab {} {}x{}", view.view_id(), width, height);
    ++bridge.frames_sent;
}

static Web::UIEvents::MouseButton button_from_bit(u32 bit)
{
    switch (bit) {
    case 1:
        return Web::UIEvents::MouseButton::Primary;
    case 2:
        return Web::UIEvents::MouseButton::Secondary;
    case 4:
        return Web::UIEvents::MouseButton::Middle;
    case 8:
        return Web::UIEvents::MouseButton::Backward;
    case 16:
        return Web::UIEvents::MouseButton::Forward;
    default:
        return Web::UIEvents::MouseButton::None;
    }
}

static Web::UIEvents::MouseButton buttons_from_mask(u32 mask)
{
    u32 value = 0;
    if (mask & 1)
        value |= Web::UIEvents::MouseButton::Primary;
    if (mask & 2)
        value |= Web::UIEvents::MouseButton::Secondary;
    if (mask & 4)
        value |= Web::UIEvents::MouseButton::Middle;
    if (mask & 8)
        value |= Web::UIEvents::MouseButton::Backward;
    if (mask & 16)
        value |= Web::UIEvents::MouseButton::Forward;
    return static_cast<Web::UIEvents::MouseButton>(value);
}

static float read_f32(u8 const*& p)
{
    float value;
    memcpy(&value, p, sizeof(value));
    p += sizeof(value);
    return value;
}

static u32 read_u32(u8 const*& p)
{
    u32 value;
    memcpy(&value, p, sizeof(value));
    p += sizeof(value);
    return value;
}

static u64 read_u64(u8 const*& p)
{
    u64 value;
    memcpy(&value, p, sizeof(value));
    p += sizeof(value);
    return value;
}

static bool is_valid_key_code(u32 code)
{
    switch (code) {
#define __ENUMERATE_KEY_CODE(name, ui_name, value) case value:
        ENUMERATE_KEY_CODES
#undef __ENUMERATE_KEY_CODE
        return true;
    default:
        return false;
    }
}

static BridgeView* target_view(Bridge& bridge, u64 tab_id)
{
    if (tab_id == 0)
        return bridge.active_view;
    if (auto* view = view_by_id(bridge, tab_id))
        return view;
    return bridge.active_view;
}

// An empty payload has a null data pointer. StringView rejects null pointers,
// so empty messages (for example a blank new tab) use an empty literal.
static StringView string_view_from_payload(ReadonlySpan<u8> payload)
{
    if (payload.is_empty())
        return ""sv;
    return StringView { reinterpret_cast<char const*>(payload.data()), payload.size() };
}

static void handle_command(Bridge& bridge, u8 type, ReadonlySpan<u8> payload)
{
    if (bridge.failed || bridge.views.is_empty())
        return;

    auto dpr = static_cast<float>(bridge.device_pixel_ratio);
    auto const* p = payload.data();

    auto make_position = [&](float x, float y) {
        return Web::DevicePixelPoint { x * dpr, y * dpr };
    };

    auto active = [&]() -> BridgeView* { return bridge.active_view; };
    auto input = [&]() -> BridgeView* { return bridge.input_view ? bridge.input_view : bridge.active_view; };

    switch (type) {
    case 1: { // Move
        if (!input())
            break;
        auto x = read_f32(p);
        auto y = read_f32(p);
        auto buttons = read_u32(p);
        auto modifiers = read_u32(p);
        auto position = make_position(x, y);
        Web::MouseEvent event { Web::MouseEvent::Type::MouseMove, position, position, Web::UIEvents::MouseButton::None, buttons_from_mask(buttons), static_cast<Web::UIEvents::KeyModifier>(modifiers), 0, 0, 0, 0, Web::WheelDeltaPrecision::Discrete, Web::ScrollGesturePhase::None, bridge.click_count, {} };
        input()->enqueue_input_event(move(event));
        break;
    }
    case 2:
    case 3: { // Down / Up
        if (!input())
            break;
        auto x = read_f32(p);
        auto y = read_f32(p);
        auto button_bit = read_u32(p);
        auto buttons = read_u32(p);
        auto modifiers = read_u32(p);
        auto position = make_position(x, y);
        auto button = button_from_bit(button_bit);

        if (type == 2) {
            auto now = MonotonicTime::now();
            auto is_double_click = bridge.last_click_time.has_value()
                && (now - *bridge.last_click_time) < AK::Duration::from_milliseconds(500)
                && std::abs((position.x() - bridge.last_click_position.x()).value()) < 5 * dpr
                && std::abs((position.y() - bridge.last_click_position.y()).value()) < 5 * dpr
                && button == Web::UIEvents::MouseButton::Primary;
            if (is_double_click)
                ++bridge.click_count;
            else
                bridge.click_count = 1;
            bridge.last_click_time = now;
            bridge.last_click_position = position;
        }

        Web::MouseEvent event { type == 2 ? Web::MouseEvent::Type::MouseDown : Web::MouseEvent::Type::MouseUp, position, position, button, buttons_from_mask(buttons), static_cast<Web::UIEvents::KeyModifier>(modifiers), 0, 0, 0, 0, Web::WheelDeltaPrecision::Discrete, Web::ScrollGesturePhase::None, bridge.click_count, {} };
        input()->enqueue_input_event(move(event));
        break;
    }
    case 4: { // Wheel
        if (!input())
            break;
        auto x = read_f32(p);
        auto y = read_f32(p);
        auto dx = read_f32(p);
        auto dy = read_f32(p);
        auto modifiers = read_u32(p);
        auto position = make_position(x, y);
        // The UI gives positive dy when the page scrolls up. The page sees positive deltas as right and down.
        auto wheel_dx = dx * 40.0;
        auto wheel_dy = -dy * 40.0;
        Web::MouseEvent event { Web::MouseEvent::Type::MouseWheel, position, position, Web::UIEvents::MouseButton::None, Web::UIEvents::MouseButton::None, static_cast<Web::UIEvents::KeyModifier>(modifiers), wheel_dx, wheel_dy, wheel_dx * 3.0, wheel_dy * 3.0, Web::WheelDeltaPrecision::Discrete, Web::ScrollGesturePhase::None, 0, {} };
        input()->enqueue_input_event(move(event));
        break;
    }
    case 5:
    case 6: { // KeyDown / KeyUp
        if (!input())
            break;
        auto raw_key_code = read_u32(p);
        auto code_point = read_u32(p);
        auto modifiers = read_u32(p);

        Web::KeyEvent event;
        event.type = type == 5 ? Web::KeyEvent::Type::KeyDown : Web::KeyEvent::Type::KeyUp;
        // A key code outside the engine's list cannot be encoded for the Hub;
        // keep the text input alive by treating it as Key_Invalid.
        auto key_code = is_valid_key_code(raw_key_code) ? static_cast<Web::UIEvents::KeyCode>(raw_key_code) : Web::UIEvents::KeyCode::Key_Invalid;
        event.key = key_code;
        event.modifiers = static_cast<Web::UIEvents::KeyModifier>(modifiers);
        event.code_point = code_point;
        event.should_insert_text = type == 5 && code_point != 0;
        event.physical_key = event.key;
        event.unmodified_key = event.key;
        input()->enqueue_input_event(move(event));
        break;
    }
    case 7: { // Resize
        auto width = static_cast<int>(read_u32(p));
        auto height = static_cast<int>(read_u32(p));
        if (width <= 0 || height <= 0)
            break;
        bridge.width = width;
        bridge.height = height;
        for (auto* view : bridge.views)
            request_viewport_for(bridge, *view, width, height);
        break;
    }
    case 8: { // Navigate
        if (payload.size() > 16 * 1024)
            break;
        auto url_text = string_view_from_payload(payload);
        if (!active())
            break;
        if (auto url = URL::create_with_url_or_path(ByteString(url_text)); url.has_value())
            active()->load_from_user_input(*url);
        else
            dbgln("RustBridge: cannot parse URL '{}'", url_text);
        break;
    }
    case 9: { // Focus
        auto focused = read_u32(p) != 0;
        if (active())
            active()->set_has_system_focus(focused);
        break;
    }
    case 10: { // Quit
        Core::EventLoop::current().quit(0);
        break;
    }
    case 11: { // NewTab
        if (payload.size() > 16 * 1024)
            break;
        auto url_text = string_view_from_payload(payload);
        create_new_tab(bridge, url_text, true, false);
        break;
    }
    case 27: { // NewTabBackground
        if (payload.size() > 16 * 1024)
            break;
        auto url_text = string_view_from_payload(payload);
        create_new_tab(bridge, url_text, false, false);
        break;
    }
    case 45: { // RestoreTab
        if (payload.size() > 16 * 1024)
            break;
        auto url_text = string_view_from_payload(payload);
        create_new_tab(bridge, url_text, false, true);
        break;
    }
    case 12: { // CloseTab
        auto tab_id = read_u64(p);
        if (auto* view = view_by_id(bridge, tab_id))
            close_view(bridge, view);
        break;
    }
    case 13: { // SelectTab
        auto tab_id = read_u64(p);
        if (auto* view = view_by_id(bridge, tab_id))
            activate_view(bridge, *view);
        break;
    }
    case 14: { // Back
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->traverse_the_history_by_delta(-1);
        break;
    }
    case 15: { // Forward
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->traverse_the_history_by_delta(+1);
        break;
    }
    case 16: { // Reload
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id)) {
            if (!view->deferred_url.is_empty() && view->url() == URL::about_blank() && view_is_shown(bridge, *view)) {
                view->deferred_load_started = false;
                view->deferred_was_loading = false;
                load_deferred_view(*view);
            } else {
                view->reload();
            }
        }
        break;
    }
    case 17: { // Stop
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id)) {
            if (!view->deferred_url.is_empty() && view->deferred_load_started && view->url() == URL::about_blank()) {
                clear_deferred_load(*view);
                view->stop_loading();
                send_tab_state(bridge, *view);
            } else {
                view->stop_loading();
            }
        }
        break;
    }
    case 18: { // ZoomIn
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->zoom_in();
        break;
    }
    case 19: { // ZoomOut
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->zoom_out();
        break;
    }
    case 20: { // ZoomReset
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->reset_zoom();
        break;
    }
    case 21: { // Find
        auto tab_id = read_u64(p);
        auto length = read_u32(p);
        if (length > 4096)
            break;
        auto text = StringView { reinterpret_cast<char const*>(p), length };
        if (auto* view = target_view(bridge, tab_id))
            view->find_in_page(Utf16String::from_utf8(text));
        break;
    }
    case 22: { // FindNext
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->find_in_page_next_match();
        break;
    }
    case 23: { // FindPrev
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->find_in_page_previous_match();
        break;
    }
    case 24: { // FindEnd
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->find_in_page_end();
        break;
    }
    case 25: { // CopySelection
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->copy_selection();
        break;
    }
    case 26: { // SelectAll
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->select_all();
        break;
    }
    case 28: { // RunJavascript
        auto tab_id = read_u64(p);
        auto length = read_u32(p);
        if (length > 64 * 1024)
            break;
        auto source = StringView { reinterpret_cast<char const*>(p), length };
        if (auto* view = target_view(bridge, tab_id))
            view->run_javascript(String::from_utf8_with_replacement_character(source));
        break;
    }
    case 29: { // AlertClosed
        auto tab_id = read_u64(p);
        if (auto* view = target_view(bridge, tab_id))
            view->alert_closed();
        break;
    }
    case 30: { // ConfirmClosed
        auto tab_id = read_u64(p);
        auto accepted = read_u32(p) != 0;
        if (auto* view = target_view(bridge, tab_id))
            view->confirm_closed(accepted);
        break;
    }
    case 31: { // PromptClosed
        auto tab_id = read_u64(p);
        auto accepted = read_u32(p) != 0;
        auto length = read_u32(p);
        if (length > 4096)
            break;
        auto text = StringView { reinterpret_cast<char const*>(p), length };
        if (auto* view = target_view(bridge, tab_id)) {
            if (accepted)
                view->prompt_closed(Utf16String::from_utf8(text));
            else
                view->prompt_closed({});
        }
        break;
    }
    case 32: { // PermissionAnswer
        auto id = read_u64(p);
        auto choice = read_u32(p);
        Web::Permissions::PromptOutcome outcome = Web::Permissions::PromptOutcome::Dismissed;
        switch (choice) {
        case 0:
            outcome = Web::Permissions::PromptOutcome::AllowOnce;
            break;
        case 1:
            outcome = Web::Permissions::PromptOutcome::AllowAlways;
            break;
        case 2:
            outcome = Web::Permissions::PromptOutcome::Block;
            break;
        default:
            break;
        }
        auto& pending = bridge.pending_permissions;
        for (size_t i = 0; i < pending.size(); ++i) {
            if (pending[i].id != id)
                continue;
            auto callback = move(pending[i].on_outcome);
            pending.remove(i);
            callback(outcome);
            break;
        }
        break;
    }
    case 33: { // DownloadPause
        RemoteDownloads::the().pause_download(read_u64(p));
        break;
    }
    case 34: { // DownloadResume
        RemoteDownloads::the().resume_download(read_u64(p));
        break;
    }
    case 35: { // DownloadCancel
        RemoteDownloads::the().cancel_download(read_u64(p));
        break;
    }
    case 36: { // DownloadRetry
        RemoteDownloads::the().retry_download(read_u64(p));
        break;
    }
    case 37: { // DownloadRemove
        RemoteDownloads::the().remove_inactive_download(read_u64(p));
        break;
    }
    case 38: { // SetContentBlocking
        auto enabled = read_u32(p) != 0;
        if (!Application::has_settings())
            break;
        auto& settings = Application::settings();
        if (enabled)
            settings.set_custom_content_blocker_filters(default_ad_filter_list());
        settings.set_content_blocker_enabled(enabled);
        break;
    }
    case 40: { // SetFilterList
        auto enabled = read_u32(p) != 0;
        auto length = read_u32(p);
        if (length > 4 * 1024 * 1024)
            break;
        auto text = StringView { reinterpret_cast<char const*>(p), length };
        if (!Application::has_settings())
            break;
        auto& settings = Application::settings();
        settings.set_custom_content_blocker_filters(String::from_utf8_with_replacement_character(text));
        settings.set_content_blocker_enabled(enabled);
        break;
    }
    case 39: { // InputTarget
        auto tab_id = read_u64(p);
        bridge.input_view = tab_id == 0 ? nullptr : view_by_id(bridge, tab_id);
        sync_view_visibility(bridge);
        break;
    }
    case 41: { // ClearCookies
        // The cookie jar lives in the Hub process, so ask the Hub to clear it.
        HubConnection::the().async_clear_cookies();
        break;
    }
    case 42: { // ExternalURLAnswer
        auto id = read_u64(p);
        auto accepted = read_u32(p) != 0;
        auto& pending = bridge.pending_external_urls;
        for (size_t i = 0; i < pending.size(); ++i) {
            if (pending[i].id != id)
                continue;
            auto on_complete = move(pending[i].on_complete);
            pending.remove(i);
            if (on_complete)
                on_complete(accepted);
            break;
        }
        break;
    }
    case 43: { // WindowSize
        auto width = static_cast<int>(read_u32(p));
        auto height = static_cast<int>(read_u32(p));
        if (width <= 0 || height <= 0)
            break;
        bridge.window_width = width;
        bridge.window_height = height;
        for (auto* view : bridge.views)
            view->set_window_size({ width, height });
        break;
    }
    case 44: { // PasteConfirmationAnswer
        auto id = read_u64(p);
        auto accepted = read_u32(p) != 0;
        auto& pending = bridge.pending_paste_confirmations;
        for (size_t i = 0; i < pending.size(); ++i) {
            if (pending[i].id != id)
                continue;
            auto on_answer = move(pending[i].on_answer);
            pending.remove(i);
            if (on_answer)
                on_answer(accepted);
            break;
        }
        break;
    }
    case 46: { // SetSplitView
        bridge.split_left = read_u64(p);
        bridge.split_right = read_u64(p);
        sync_view_visibility(bridge);
        break;
    }
    default:
        break;
    }
}

static void read_commands_from_ui(NonnullRefPtr<Core::WeakEventLoopReference> loop_ref)
{
    for (;;) {
        u8 type = 0;
        if (!read_all(&type, 1))
            break;

        Vector<u8> payload;
        auto need = [&](size_t size) {
            payload.resize(size);
            return read_all(payload.data(), size);
        };

        bool ok = false;
        switch (type) {
        case 1:
            ok = need(16);
            break;
        case 2:
        case 3:
            ok = need(20);
            break;
        case 4:
            ok = need(20);
            break;
        case 5:
        case 6:
            ok = need(12);
            break;
        case 7:
            ok = need(8);
            break;
        case 8:
        case 11:
        case 27:
        case 45: {
            u32 length = 0;
            if (read_all(&length, 4) && length <= 16 * 1024) {
                payload.resize(length);
                ok = read_all(payload.data(), length);
            }
            break;
        }
        case 9:
            ok = need(4);
            break;
        case 10:
        case 41:
            ok = true;
            break;
        case 12:
        case 13:
        case 14:
        case 15:
        case 16:
        case 17:
        case 18:
        case 19:
        case 20:
        case 22:
        case 23:
        case 24:
        case 25:
        case 26:
        case 29:
        case 33:
        case 34:
        case 35:
        case 36:
        case 37:
        case 39:
            ok = need(8);
            break;
        case 30:
        case 32:
        case 42:
        case 44:
            ok = need(12);
            break;
        case 38:
            ok = need(4);
            break;
        case 43:
            ok = need(8);
            break;
        case 46:
            ok = need(16);
            break;
        case 40: {
            Vector<u8> head;
            head.resize(8);
            if (read_all(head.data(), 8)) {
                u32 length;
                memcpy(&length, head.data() + 4, 4);
                if (length <= 4 * 1024 * 1024) {
                    payload.append(head.data(), head.size());
                    payload.resize(8 + length);
                    ok = read_all(payload.data() + 8, length);
                }
            }
            break;
        }
        case 21: {
            Vector<u8> head;
            head.resize(12);
            if (read_all(head.data(), 12)) {
                u32 length;
                memcpy(&length, head.data() + 8, 4);
                if (length <= 4096) {
                    payload.append(head.data(), head.size());
                    payload.resize(12 + length);
                    ok = read_all(payload.data() + 12, length);
                }
            }
            break;
        }
        case 28: {
            Vector<u8> head;
            head.resize(12);
            if (read_all(head.data(), 12)) {
                u32 length;
                memcpy(&length, head.data() + 8, 4);
                if (length <= 64 * 1024) {
                    payload.append(head.data(), head.size());
                    payload.resize(12 + length);
                    ok = read_all(payload.data() + 12, length);
                }
            }
            break;
        }
        case 31: {
            Vector<u8> head;
            head.resize(12);
            if (read_all(head.data(), 12)) {
                u32 length = 0;
                if (read_all(&length, 4) && length <= 4096) {
                    payload.append(head.data(), head.size());
                    payload.append(reinterpret_cast<u8 const*>(&length), 4);
                    payload.resize(16 + length);
                    ok = read_all(payload.data() + 16, length);
                }
            }
            break;
        }
        default:
            dbgln("RustBridge: unknown command {}", type);
            return;
        }
        if (!ok)
            break;

        if (!loop_ref->deferred_invoke([type, payload = move(payload)]() {
                if (s_bridge)
                    handle_command(*s_bridge, type, payload.span());
            }))
            break;
    }

    // The UI closed its end of the pipe: it is gone, so the bridge ends too.
    loop_ref->deferred_invoke([] {
        if (Core::EventLoop::is_running())
            Core::EventLoop::current().quit(0);
    });
}

static size_t env_number(StringView name, size_t fallback)
{
    auto value = Core::Environment::get(name);
    if (!value.has_value())
        return fallback;
    auto number = value->to_number<size_t>();
    if (!number.has_value() || *number == 0)
        return fallback;
    return *number;
}

static Hub::View::InitialState make_initial_state(Bridge const& bridge)
{
    return bridge.initial_state;
}

ErrorOr<int> run_rust_ui_bridge(Application& application)
{
    // The pipe to the UI is binary.
#if defined(AK_OS_WINDOWS)
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
#endif
    setvbuf(stdout, nullptr, _IONBF, 0);

    static Bridge bridge;
    s_bridge = &bridge;

    bridge.width = static_cast<int>(env_number("RUSTACEAN_BRIDGE_WIDTH"sv, 1024));
    bridge.height = static_cast<int>(env_number("RUSTACEAN_BRIDGE_HEIGHT"sv, 720));
    bridge.window_width = static_cast<int>(env_number("RUSTACEAN_BRIDGE_WINDOW_WIDTH"sv, static_cast<size_t>(bridge.width)));
    bridge.window_height = static_cast<int>(env_number("RUSTACEAN_BRIDGE_WINDOW_HEIGHT"sv, static_cast<size_t>(bridge.height)));

    auto url_text = Core::Environment::get("RUSTACEAN_BRIDGE_URL"sv).value_or("about:blank"sv);

    bridge.initial_state.is_private = WebView::IsPrivate::No;
    bridge.initial_state.device_pixel_ratio = bridge.device_pixel_ratio;
    bridge.initial_state.screen_rects = screen_rects_from_qt();
    bridge.initial_state.maximum_frames_per_second = 60.0;
    {
        auto theme_ini = TRY(Core::Resource::load_from_uri("resource://themes/Default.ini"sv));
        bridge.initial_state.system_theme = TRY(Gfx::load_system_theme(theme_ini->filesystem_path().to_byte_string()));
    }
    bridge.initial_state.websites_prefer_dark = false;
    bridge.initial_state.is_tab = true;

    // RemoteView holds the widget it belongs to for dialogs and menus. The bridge shows no dialogs,
    // so a hidden widget is enough.
    bridge.host = new QWidget;
    bridge.host->hide();

    auto* host = bridge.host;

    auto* view = new BridgeView(*host, {}, make_initial_state(bridge));
    bridge.views.append(view);
    install_callbacks(bridge, *view);
    if (view->view_id() == 0) {
        warnln("RustBridge: the Hub could not create a view");
        return 1;
    }
    dbgln("RustBridge: view {} created", view->view_id());

    auto* hub = HubConnection::the_if_connected();
    if (!hub) {
        warnln("RustBridge: no connection to the Hub");
        return 1;
    }

    view->set_presents_from_cpu_memory(true);
    request_viewport_for(bridge, *view, bridge.width, bridge.height);
    activate_view(bridge, *view);

    auto url = URL::create_with_url_or_path(ByteString(url_text));
    if (!url.has_value()) {
        warnln("RustBridge: cannot parse URL '{}'", url_text);
        return 1;
    }
    view->load_from_user_input(*url);
    send_tab_state(bridge, *view);
    dbgln("RustBridge: loading {}", url_text);

    hub->async_ui_did_start();

    static BridgeDownloads downloads_observer;
    for (auto const& download : RemoteDownloads::the().downloads_of_session(WebView::IsPrivate::No))
        send_download(download);

    auto pump = Core::Timer::create_repeating(AK::Duration::from_milliseconds(16), [] {
        if (!s_bridge || s_bridge->failed)
            return;
        for (auto* view : s_bridge->views) {
            // Keep the new-frame flag while hidden so showing the tab sends
            // its latest frame instead of waiting for another paint.
            if (!view_is_shown(*s_bridge, *view))
                continue;
            if (view->take_new_frame())
                send_frame(*s_bridge, *view);
        }
    });
    pump->start();

    std::thread(read_commands_from_ui, Core::EventLoop::current_weak()).detach();

    auto exit_status = TRY(application.execute());
    s_bridge = nullptr;
    bridge.host = nullptr;
    return exit_status;
}

}
