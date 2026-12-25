/*
 * Copyright (c) 2021-2022, Linus Groh <linusg@serenityos.org>
 * Copyright (c) 2021, Sam Atkins <atkinssj@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWeb/CSS/MediaQueryList.h>
#include <LibWeb/DOM/Document.h>
#include <LibWeb/HTML/Scripting/Environments.h>

namespace Web::CSS {

extern "C" {

// Defined in Bindings/Rust/src/css/exports.rs.
void* web_media_query_list_create(HTML::EnvironmentSettingsObject&, void* document, Parser::ValueParserFFI::MediaList const*);
bool web_media_query_list_has_change_listener(void* list);
void web_media_query_list_evaluate_and_report_change(void* list);

}

GC::Ref<MediaQueryList> MediaQueryList::create(DOM::Document& document, RustMediaList const& media)
{
    auto* list = web_media_query_list_create(HTML::relevant_settings_object(document), static_cast<GC::Cell*>(&document), media.handle());
    return GC::Ref { *static_cast<MediaQueryList*>(list) };
}

bool MediaQueryList::has_change_listener() const
{
    return web_media_query_list_has_change_listener(const_cast<MediaQueryList*>(this));
}

void MediaQueryList::evaluate_and_report_change()
{
    web_media_query_list_evaluate_and_report_change(this);
}

}
