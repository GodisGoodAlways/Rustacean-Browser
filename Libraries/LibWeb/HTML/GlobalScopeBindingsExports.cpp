/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <AK/Utf16String.h>
#include <LibGC/RootVector.h>
#include <LibWeb/Bindings/CSS.h>
#include <LibWeb/Bindings/MessagePort.h>
#include <LibWeb/Bindings/RustInterface.h>
#include <LibWeb/Bindings/Wrappable.h>
#include <LibWeb/Bindings/WrapperWorld.h>
#include <LibWeb/CSS/CSSStyleProperties.h>
#include <LibWeb/CSS/MediaQueryList.h>
#include <LibWeb/DOM/Document.h>
#include <LibWeb/DOM/Element.h>
#include <LibWeb/DOM/Event.h>
#include <LibWeb/DOM/RustFFI.h>
#include <LibWeb/HTML/BrowsingContext.h>
#include <LibWeb/HTML/CustomElements/CustomElementRegistry.h>
#include <LibWeb/HTML/DedicatedWorkerGlobalScope.h>
#include <LibWeb/HTML/EventLoop/EventLoop.h>
#include <LibWeb/HTML/History.h>
#include <LibWeb/HTML/LocalNavigable.h>
#include <LibWeb/HTML/Location.h>
#include <LibWeb/HTML/Navigation.h>
#include <LibWeb/HTML/RemoteWindow.h>
#include <LibWeb/HTML/SharedWorkerGlobalScope.h>
#include <LibWeb/HTML/Storage.h>
#include <LibWeb/HTML/Window.h>
#include <LibWeb/HTML/WindowProxy.h>
#include <LibWeb/HTML/WorkerGlobalScope.h>
#include <LibWeb/Page/Page.h>
#include <LibWeb/Page/RenderingStats.h>
#include <LibWeb/Selection/Selection.h>
#include <LibWeb/ServiceWorker/ServiceWorker.h>
#include <LibWeb/ServiceWorker/ServiceWorkerGlobalScope.h>
#include <LibWeb/ServiceWorker/ServiceWorkerRegistration.h>
#include <LibWeb/WebIDL/AbstractOperations.h>
#include <LibWeb/WebIDL/Promise.h>
#include <LibWebCommon/HTML/SandboxingFlagSet.h>

// NB: The engine functions that the Rust bindings of the members of Window and of the worker global scopes call. The
//     Rust bindings check the this value and pass the start of its cell, the DOM::EventTarget of the global scope, and
//     whether it is a Window where a member of WindowOrWorkerGlobalScope runs on either.

namespace Web::HTML {

enum class GlobalScopeObject : u8 {
    ServiceWorkerRegistration,
    ServiceWorker,
};

enum class GlobalScopeString : u8 {
    WorkerName,
};

static Window& as_window(DOM::EventTarget* target)
{
    return static_cast<Window&>(*target);
}

static WorkerGlobalScope& as_worker_global_scope(DOM::EventTarget* target)
{
    return static_cast<WorkerGlobalScope&>(*target);
}

// NB: An object that the Rust bindings wrap: the cell of a Bindings::GCAllocatedWrappable, or that of an object of an
//     interface implemented in Rust, which they wrap as an object of the interface it names. A null cell is null.
struct ObjectToWrap {
    void* cell { nullptr };
    bool is_rust_interface_object { false };
    u16 interface_name { 0 };
};

template<typename T>
static ObjectToWrap object_to_wrap(GC::Ref<T> object)
{
    if constexpr (Bindings::RustInterfaceHandle<T>)
        return { static_cast<Bindings::RustInterfaceCell*>(object.ptr()), true, to_underlying(T::s_interface_name) };
    else
        return { static_cast<GC::Cell*>(object.ptr()), false, 0 };
}

template<typename T>
static ObjectToWrap object_to_wrap(GC::Ptr<T> object)
{
    if (!object)
        return {};
    return object_to_wrap(GC::Ref { *object });
}

extern "C" {
bool web_html_global_scope_object(DOM::RustFFI::HookException*, DOM::EventTarget*, GlobalScopeObject, ObjectToWrap* result);
WebIDL::Promise* web_html_service_worker_global_scope_skip_waiting(DOM::EventTarget*);
FlatPtr web_html_global_scope_string(DOM::EventTarget*, GlobalScopeString);
bool web_html_window_associated_document_is_sandboxed_from_modals(DOM::EventTarget*);
size_t web_html_event_loop_termination_nesting_level();
void web_html_window_page_did_request_alert(DOM::EventTarget*, FlatPtr message);
bool web_html_window_page_did_request_confirm(DOM::EventTarget*, FlatPtr message);
bool web_html_window_page_did_request_prompt(DOM::EventTarget*, FlatPtr message, FlatPtr default_, FlatPtr* result);
bool web_html_window_open(DOM::RustFFI::HookException*, DOM::EventTarget*, FlatPtr url, FlatPtr target, FlatPtr features, WindowProxy** result);
void web_html_window_update_layout_of_container(NavigableContainer&);
WindowProxy* web_html_remote_window_window(RemoteWindow const&);
Location* web_html_remote_window_location(RemoteWindow*);
void web_html_remote_window_close(RemoteWindow&);
bool web_html_remote_window_closed(RemoteWindow const&);
void web_html_remote_window_focus(RemoteWindow&);
u32 web_html_remote_window_length(RemoteWindow&);
WindowProxy* web_html_remote_window_top(RemoteWindow const&);
WindowProxy* web_html_remote_window_opener(RemoteWindow const&);
WindowProxy* web_html_remote_window_parent(RemoteWindow const&);
RemoteNavigable* web_html_remote_window_navigable(RemoteWindow*);
CSS::MediaQueryList* web_html_window_match_media(DOM::EventTarget*, FlatPtr query);
void web_html_window_did_request_animation_frame(DOM::EventTarget*, size_t callback_count);
void web_html_window_did_cancel_animation_frame(DOM::EventTarget*, size_t callback_count);
void web_html_run_animation_frame_steps(GC::Function<void(double)>&, double now);
GC::ForeignCell* web_html_window_state(DOM::EventTarget*);
bool web_html_worker_global_scope_import_scripts(DOM::RustFFI::HookException*, DOM::EventTarget*, FlatPtr const* urls, size_t count, bool (*run_classic_script)(void*, ClassicScript&), void* context);
MessagePort* web_html_dedicated_worker_global_scope_internal_port(DOM::EventTarget*);
void web_html_worker_global_scope_close(DOM::EventTarget*, bool is_dedicated);
}

bool web_html_global_scope_object(DOM::RustFFI::HookException* exception, DOM::EventTarget* target, GlobalScopeObject which, ObjectToWrap* result)
{
    auto value = [&]() -> WebIDL::ExceptionOr<ObjectToWrap> {
        switch (which) {
        case GlobalScopeObject::ServiceWorkerRegistration:
            return object_to_wrap(static_cast<ServiceWorker::ServiceWorkerGlobalScope&>(*target).registration());
        case GlobalScopeObject::ServiceWorker:
            return object_to_wrap(static_cast<ServiceWorker::ServiceWorkerGlobalScope&>(*target).service_worker());
        }
        VERIFY_NOT_REACHED();
    }();
    if (!DOM::completed_normally(*exception, value))
        return false;
    *result = value.release_value();
    return true;
}

WebIDL::Promise* web_html_service_worker_global_scope_skip_waiting(DOM::EventTarget* target)
{
    return static_cast<ServiceWorker::ServiceWorkerGlobalScope&>(*target).skip_waiting().ptr();
}

FlatPtr web_html_global_scope_string(DOM::EventTarget* target, GlobalScopeString which)
{
    switch (which) {
    case GlobalScopeString::WorkerName:
        return as_worker_global_scope(target).name().to_raw_leaked();
    }
    VERIFY_NOT_REACHED();
}

bool web_html_window_associated_document_is_sandboxed_from_modals(DOM::EventTarget* target)
{
    return has_flag(as_window(target).associated_document().active_sandboxing_flag_set(), SandboxingFlagSet::SandboxedModals);
}

size_t web_html_event_loop_termination_nesting_level()
{
    return main_thread_event_loop().termination_nesting_level();
}

void web_html_window_page_did_request_alert(DOM::EventTarget* target, FlatPtr message)
{
    as_window(target).page().did_request_alert(Utf16String::from_raw(message));
}

bool web_html_window_page_did_request_confirm(DOM::EventTarget* target, FlatPtr message)
{
    return as_window(target).page().did_request_confirm(Utf16String::from_raw(message));
}

bool web_html_window_page_did_request_prompt(DOM::EventTarget* target, FlatPtr message, FlatPtr default_, FlatPtr* result)
{
    *result = 0;
    auto answer = as_window(target).page().did_request_prompt(Utf16String::from_raw(message), Utf16String::from_raw(default_));
    if (!answer.has_value())
        return false;
    *result = answer.release_value().to_raw_leaked();
    return true;
}

bool web_html_window_open(DOM::RustFFI::HookException* exception, DOM::EventTarget* target, FlatPtr url, FlatPtr window_target, FlatPtr features, WindowProxy** result)
{
    *result = nullptr;
    auto window_proxy = as_window(target).open(Utf16String::from_raw(url), Utf16String::from_raw(window_target), Utf16String::from_raw(features));
    if (!DOM::completed_normally(*exception, window_proxy))
        return false;
    *result = window_proxy.release_value().ptr();
    return true;
}

Location* web_html_remote_window_location(RemoteWindow* remote_window)
{
    return remote_window->location().ptr();
}

void web_html_window_update_layout_of_container(NavigableContainer& container)
{
    // NB: A layout update that is running sizes the viewport itself before it is over.
    if (!container.document().is_running_update_layout())
        container.document().update_layout_if_needed_for_node(container, DOM::UpdateLayoutReason::WindowInnerSize);
}

WindowProxy* web_html_remote_window_window(RemoteWindow const& remote_window)
{
    return remote_window.window().ptr();
}

void web_html_remote_window_close(RemoteWindow& remote_window)
{
    remote_window.close();
}

bool web_html_remote_window_closed(RemoteWindow const& remote_window)
{
    return remote_window.closed();
}

void web_html_remote_window_focus(RemoteWindow& remote_window)
{
    remote_window.focus();
}

u32 web_html_remote_window_length(RemoteWindow& remote_window)
{
    return remote_window.length();
}

WindowProxy* web_html_remote_window_top(RemoteWindow const& remote_window)
{
    return const_cast<WindowProxy*>(remote_window.top().ptr());
}

WindowProxy* web_html_remote_window_opener(RemoteWindow const& remote_window)
{
    return remote_window.opener().ptr();
}

WindowProxy* web_html_remote_window_parent(RemoteWindow const& remote_window)
{
    return const_cast<WindowProxy*>(remote_window.parent().ptr());
}

RemoteNavigable* web_html_remote_window_navigable(RemoteWindow* remote_window)
{
    return remote_window->post_message_target().ptr();
}

CSS::MediaQueryList* web_html_window_match_media(DOM::EventTarget* target, FlatPtr query)
{
    return MUST(as_window(target).match_media(Utf16String::from_raw(query))).ptr();
}

void web_html_window_did_request_animation_frame(DOM::EventTarget* target, size_t callback_count)
{
    auto& window = as_window(target);
    set_rendering_pending(window.associated_document(), RenderingPendingReason::ScheduledAnimationFrameCallbacks, callback_count);
    window.page().client().request_frame();
}

void web_html_window_did_cancel_animation_frame(DOM::EventTarget* target, size_t callback_count)
{
    set_rendering_pending(as_window(target).associated_document(), RenderingPendingReason::ScheduledAnimationFrameCallbacks, callback_count);
}

void web_html_run_animation_frame_steps(GC::Function<void(double)>& steps, double now)
{
    steps.function()(now);
}

GC::ForeignCell* web_html_window_state(DOM::EventTarget* target)
{
    return as_window(target).state().ptr();
}

bool web_html_worker_global_scope_import_scripts(DOM::RustFFI::HookException* exception, DOM::EventTarget* target, FlatPtr const* urls, size_t count, bool (*run_classic_script)(void*, ClassicScript&), void* context)
{
    Vector<Utf16String> url_strings;
    url_strings.ensure_capacity(count);
    for (size_t i = 0; i < count; ++i)
        url_strings.unchecked_append(Utf16String::from_raw(urls[i]));
    auto result = as_worker_global_scope(target).import_scripts(url_strings, [&](ClassicScript& script) {
        return run_classic_script(context, script);
    });
    return DOM::completed_normally(*exception, result);
}

MessagePort* web_html_dedicated_worker_global_scope_internal_port(DOM::EventTarget* target)
{
    return static_cast<DedicatedWorkerGlobalScope&>(*target).internal_port().ptr();
}

void web_html_worker_global_scope_close(DOM::EventTarget* target, bool is_dedicated)
{
    if (is_dedicated)
        return static_cast<DedicatedWorkerGlobalScope&>(*target).close();
    static_cast<SharedWorkerGlobalScope&>(*target).close();
}

}
