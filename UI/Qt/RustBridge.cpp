/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Binary protocol between the bridge and rustacean-ui. All numbers are little endian.
//
// Bridge -> UI, on standard output:
//   A frame: u32 magic (0x314D5246, "FRM1"), u32 width, u32 height, u32 format (1 = BGRA8888),
//            then width * height * 4 bytes of pixels, row by row.
//
// UI -> bridge, on standard input:
//   u8 type, then the fields of that type:
//     1 Move:     f32 x, f32 y, u32 buttons, u32 modifiers
//     2 Down:     f32 x, f32 y, u32 button, u32 buttons, u32 modifiers
//     3 Up:       f32 x, f32 y, u32 button, u32 buttons, u32 modifiers
//     4 Wheel:    f32 x, f32 y, f32 dx, f32 dy, u32 modifiers
//     5 KeyDown:  u32 key_code, u32 code_point, u32 modifiers
//     6 KeyUp:    u32 key_code, u32 code_point, u32 modifiers
//     7 Resize:   u32 width, u32 height
//     8 Navigate: u32 length, then length bytes of UTF-8 URL
//     9 Focus:    u32 focused (0 or 1)
//    10 Quit:     (no fields)
//
// Coordinates are in CSS pixels (the page's logical pixels). Buttons and modifiers use the
// Web::UIEvents::MouseButton and Web::UIEvents::KeyModifier bit values.

#include <AK/ByteString.h>
#include <AK/Math.h>
#include <AK/Optional.h>
#include <AK/Span.h>
#include <AK/StringView.h>
#include <AK/Time.h>
#include <AK/Vector.h>
#include <LibCore/AnonymousBuffer.h>
#include <LibCore/Environment.h>
#include <LibCore/EventLoop.h>
#include <LibCore/Resource.h>
#include <LibCore/Timer.h>
#include <LibGfx/Bitmap.h>
#include <LibGfx/SystemTheme.h>
#include <LibURL/URL.h>
#include <LibWebCommon/HTML/VisibilityState.h>
#include <LibWebCommon/Page/InputEvent.h>
#include <LibWebCommon/Page/QueuedInputEvent.h>
#include <LibWebCommon/UIEvents/KeyCode.h>
#include <LibWebCommon/UIEvents/MouseButton.h>
#include <LibWebView/Application.h>
#include <UI/Qt/Application.h>
#include <UI/Qt/HubConnection.h>
#include <UI/Qt/RemoteView.h>
#include <UI/Qt/RustBridge.h>

#include <QWidget>

#include <cmath>
#include <cstdio>
#include <cstring>
#include <io.h>
#include <fcntl.h>
#include <thread>

namespace Ladybird {

class BridgeView final : public RemoteView {
public:
    BridgeView(QWidget& widget, Hub::View::InitialState state)
        : RemoteView(widget, {}, move(state))
    {
    }

    virtual void did_request_context_menu(WebView::ContextMenuRequest const&) override { }
    virtual void did_present_frame() override { m_has_new_frame = true; }

    bool take_new_frame() { return exchange(m_has_new_frame, false); }

protected:
    virtual Optional<ScreenRects> screen_rects() const override { return {}; }

private:
    bool m_has_new_frame { false };
};

struct Bridge {
    BridgeView* view { nullptr };
    int width { 1024 };
    int height { 720 };
    double device_pixel_ratio { 1.0 };

    Optional<MonotonicTime> last_click_time;
    Web::DevicePixelPoint last_click_position {};
    int click_count { 0 };

    u64 frames_sent { 0 };
    bool failed { false };
    int requested_viewport_width { 0 };
    int requested_viewport_height { 0 };
};

static Bridge* s_bridge;

static void request_viewport(Bridge& bridge, int width, int height)
{
    auto* hub = HubConnection::the_if_connected();
    if (!hub || !bridge.view)
        return;
    if (bridge.requested_viewport_width == width && bridge.requested_viewport_height == height)
        return;
    bridge.requested_viewport_width = width;
    bridge.requested_viewport_height = height;
    auto dpr = bridge.device_pixel_ratio;
    auto device_size = Web::DevicePixelSize { static_cast<float>(width) * static_cast<float>(dpr), static_cast<float>(height) * static_cast<float>(dpr) };
    hub->async_view_set_viewport(bridge.view->view_id(), device_size, dpr);
    bridge.view->set_window_size({ static_cast<int>(device_size.width()), static_cast<int>(device_size.height()) });
}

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

struct FrameHeader {
    u32 magic;
    u32 width;
    u32 height;
    u32 format;
};

static void send_frame(Bridge& bridge)
{
    auto frame = bridge.view->backing_stores().displayed_frame();
    if (!frame.has_value() || !frame->shared_image_buffer)
        return;

    auto bitmap = frame->shared_image_buffer->bitmap_if_present();
    if (!bitmap)
        return;

    auto width = bitmap->width();
    auto height = bitmap->height();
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

    FrameHeader header { 0x314D5246u, static_cast<u32>(width), static_cast<u32>(height), 1 };
    if (!write_all(&header, sizeof(header)) || !write_all(pixels.data(), pixels.size()) || ::fflush(stdout) != 0) {
        dbgln("RustBridge: cannot write a frame to the UI");
        bridge.failed = true;
        return;
    }

    if (bridge.frames_sent == 0)
        dbgln("RustBridge: first frame {}x{}", width, height);
    ++bridge.frames_sent;

    // At startup the page can lay out before the UI's size reaches it, at a size of its own. Ask for the
    // UI's size again, once per size.
    if (width != bridge.width || height != bridge.height)
        request_viewport(bridge, bridge.width, bridge.height);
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

static void handle_command(Bridge& bridge, u8 type, ReadonlySpan<u8> payload)
{
    if (bridge.failed || !bridge.view)
        return;

    auto dpr = static_cast<float>(bridge.device_pixel_ratio);
    auto const* p = payload.data();

    auto make_position = [&](float x, float y) {
        return Web::DevicePixelPoint { x * dpr, y * dpr };
    };

    switch (type) {
    case 1: { // Move
        auto x = read_f32(p);
        auto y = read_f32(p);
        auto buttons = read_u32(p);
        auto modifiers = read_u32(p);
        auto position = make_position(x, y);
        Web::MouseEvent event { Web::MouseEvent::Type::MouseMove, position, position, Web::UIEvents::MouseButton::None, buttons_from_mask(buttons), static_cast<Web::UIEvents::KeyModifier>(modifiers), 0, 0, 0, 0, Web::WheelDeltaPrecision::Discrete, Web::ScrollGesturePhase::None, bridge.click_count, {} };
        bridge.view->enqueue_input_event(move(event));
        break;
    }
    case 2:
    case 3: { // Down / Up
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
                && std::abs(position.x() - bridge.last_click_position.x()) < 5 * dpr
                && std::abs(position.y() - bridge.last_click_position.y()) < 5 * dpr
                && button == Web::UIEvents::MouseButton::Primary;
            if (is_double_click)
                ++bridge.click_count;
            else
                bridge.click_count = 1;
            bridge.last_click_time = now;
            bridge.last_click_position = position;
        }

        Web::MouseEvent event { type == 2 ? Web::MouseEvent::Type::MouseDown : Web::MouseEvent::Type::MouseUp, position, position, button, buttons_from_mask(buttons), static_cast<Web::UIEvents::KeyModifier>(modifiers), 0, 0, 0, 0, Web::WheelDeltaPrecision::Discrete, Web::ScrollGesturePhase::None, bridge.click_count, {} };
        bridge.view->enqueue_input_event(move(event));
        break;
    }
    case 4: { // Wheel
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
        bridge.view->enqueue_input_event(move(event));
        break;
    }
    case 5:
    case 6: { // KeyDown / KeyUp
        auto key_code = read_u32(p);
        auto code_point = read_u32(p);
        auto modifiers = read_u32(p);

        Web::KeyEvent event;
        event.type = type == 5 ? Web::KeyEvent::Type::KeyDown : Web::KeyEvent::Type::KeyUp;
        event.key = static_cast<Web::UIEvents::KeyCode>(key_code);
        event.modifiers = static_cast<Web::UIEvents::KeyModifier>(modifiers);
        event.code_point = code_point;
        event.should_insert_text = type == 5 && code_point != 0;
        event.physical_key = event.key;
        event.unmodified_key = event.key;
        bridge.view->enqueue_input_event(move(event));
        break;
    }
    case 7: { // Resize
        auto width = static_cast<int>(read_u32(p));
        auto height = static_cast<int>(read_u32(p));
        if (width <= 0 || height <= 0)
            break;
        bridge.width = width;
        bridge.height = height;
        request_viewport(bridge, width, height);
        break;
    }
    case 8: { // Navigate
        auto length = read_u32(p);
        if (length > 16 * 1024)
            break;
        auto url_text = StringView { reinterpret_cast<char const*>(p), length };
        if (auto url = URL::create_with_url_or_path(ByteString(url_text)); url.has_value())
            bridge.view->load(*url);
        else
            dbgln("RustBridge: cannot parse URL '{}'", url_text);
        break;
    }
    case 9: { // Focus
        auto focused = read_u32(p) != 0;
        bridge.view->set_has_system_focus(focused);
        break;
    }
    case 10: { // Quit
        Core::EventLoop::current().quit(0);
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
        case 8: {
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
            ok = true;
            break;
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

ErrorOr<int> run_rust_ui_bridge(Application& application)
{
    // The pipe to the UI is binary.
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
    setvbuf(stdout, nullptr, _IONBF, 0);

    static Bridge bridge;
    s_bridge = &bridge;

    bridge.width = static_cast<int>(env_number("RUSTACEAN_BRIDGE_WIDTH"sv, 1024));
    bridge.height = static_cast<int>(env_number("RUSTACEAN_BRIDGE_HEIGHT"sv, 720));

    auto url_text = Core::Environment::get("RUSTACEAN_BRIDGE_URL"sv).value_or("about:blank"sv);

    Hub::View::InitialState initial_state;
    initial_state.is_private = WebView::IsPrivate::No;
    initial_state.device_pixel_ratio = bridge.device_pixel_ratio;
    initial_state.maximum_frames_per_second = 60.0;
    {
        auto theme_ini = TRY(Core::Resource::load_from_uri("resource://themes/Default.ini"sv));
        initial_state.system_theme = TRY(Gfx::load_system_theme(theme_ini->filesystem_path().to_byte_string()));
    }
    initial_state.websites_prefer_dark = false;
    initial_state.is_tab = true;

    // RemoteView holds the widget it belongs to for dialogs and menus. The bridge shows no dialogs,
    // so a hidden widget is enough.
    auto* host = new QWidget;
    host->hide();

    auto* view = new BridgeView(*host, move(initial_state));
    bridge.view = view;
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

    request_viewport(bridge, bridge.width, bridge.height);
    hub->async_view_set_presents_from_cpu_memory(view->view_id(), true);
    view->set_has_system_focus(true);
    view->set_current_tab_of_window(true);
    hub->async_view_set_system_visibility_state(view->view_id(), Web::HTML::VisibilityState::Visible);

    auto url = URL::create_with_url_or_path(ByteString(url_text));
    if (!url.has_value()) {
        warnln("RustBridge: cannot parse URL '{}'", url_text);
        return 1;
    }
    view->load(*url);
    dbgln("RustBridge: loading {}", url_text);

    hub->async_ui_did_start();

    auto pump = Core::Timer::create_repeating(AK::Duration::from_milliseconds(16), [] {
        if (!s_bridge || s_bridge->failed || !s_bridge->view)
            return;
        if (!s_bridge->view->take_new_frame())
            return;
        send_frame(*s_bridge);
    });
    pump->start();

    std::thread(read_commands_from_ui, Core::EventLoop::current_weak()).detach();

    auto exit_status = TRY(application.execute());
    s_bridge = nullptr;
    return exit_status;
}

}
