/*
 * Copyright (c) 2023, Linus Groh <linusg@serenityos.org>
 * Copyright (c) 2023, Luke Wilde <lukew@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Forward.h>
#include <AK/HashMap.h>
#include <AK/HashTable.h>
#include <AK/Utf16FlyString.h>
#include <AK/Utf16String.h>
#include <AK/Utf16View.h>
#include <AK/Variant.h>
#include <LibCore/Forward.h>
#include <LibWeb/DOM/EventTarget.h>
#include <LibWeb/Export.h>
#include <LibWeb/Forward.h>
#include <LibWeb/HTML/ImageBitmap.h>
#include <LibWeb/PerformanceTimeline/PerformanceEntry.h>

namespace Web::HTML {

// https://html.spec.whatwg.org/multipage/webappapis.html#windoworworkerglobalscope
class WEB_API WindowOrWorkerGlobalScopeMixin : public DOM::EventTarget {
public:
    virtual ~WindowOrWorkerGlobalScopeMixin() override;

    DOM::EventTarget& this_impl() { return *this; }
    DOM::EventTarget const& this_impl() const { return *this; }

    void clear_map_of_active_timers();

    enum class CheckIfPerformanceBufferIsFull {
        No,
        Yes,
    };

    void queue_performance_entry(GC::Ref<PerformanceTimeline::PerformanceEntry> new_entry);
    void add_performance_entry(GC::Ref<PerformanceTimeline::PerformanceEntry> new_entry, CheckIfPerformanceBufferIsFull check_if_performance_buffer_is_full = CheckIfPerformanceBufferIsFull::No);

    void forcibly_close_all_event_sources();

    void close_all_idb_connections();

    enum class AffectedAnyWebSockets {
        No,
        Yes,
    };
    AffectedAnyWebSockets make_disappear_all_web_sockets();

    static void set_experimental_interfaces_exposed(bool);
    static bool expose_experimental_interfaces();
    static bool expose_experimental_interface(EnvironmentSettingsObject const&, StringView name);
};

void set_has_pending_activity(EnvironmentSettingsObject& global_settings_object, DOM::EventTarget&, bool has_pending_activity);
bool has_pending_activity(EnvironmentSettingsObject& global_settings_object, DOM::EventTarget const&);
void clear_objects_with_pending_activity(EnvironmentSettingsObject& global_settings_object);

}
