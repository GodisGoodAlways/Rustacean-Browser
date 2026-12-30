/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/Function.h>
#include <AK/JsonValue.h>
#include <AK/String.h>
#include <LibWebCommon/HTML/CrossProcessId.h>
#include <LibWebCommon/WebAuthentication/AuthenticatorMessages.h>
#include <LibWebView/Forward.h>

// The WebAuthn client's side of a ceremony, https://w3c.github.io/webauthn/, which must not be left to a renderer. The
// ceremonies, the authenticators and their credentials are in Rust (Libraries/LibWebView/Rust/src/passkeys). This
// gives them the documents, the views and the devices of the browser.
namespace WebView::Passkeys {

// NB: The completion can come later, when the user has answered an authenticator, or at once with a refusal when the
//     page may not ask. A request that the page or the renderer takes back completes with nothing.
void make_credential(WebContentPage&, u64 request_id, Web::HTML::CrossProcessId document_id, Web::WebAuthentication::MakeCredentialRequest const&, Function<void(Web::WebAuthentication::MakeCredentialResult)>);
void get_assertion(WebContentPage&, u64 request_id, Web::HTML::CrossProcessId document_id, Web::WebAuthentication::GetAssertionRequest const&, Function<void(Web::WebAuthentication::GetAssertionResult)>);
void cancel_request(WebContentPage&, u64 request_id);
void did_focus_field(WebContentPage&, Web::HTML::CrossProcessId document_id);
// Ends the requests of the page, and takes away what the user is being asked for them.
void page_did_close(WebContentPage&);

bool is_user_verifying_platform_authenticator_available(ViewImplementation const&);

// Runs a command of the WebAuthn WebDriver extension, https://w3c.github.io/webauthn/#sctn-automation, on the virtual
// authenticators of the view, and gives {"value": ...} or {"error": a WebDriver error code}.
String run_automation_command(u64 view_id, StringView command, StringView parameters);
WEBVIEW_API void remove_virtual_authenticators_of_view(u64 view_id);

// Lets the platform open what keeps the passkeys, which can ask the user, before the passkeys are read. The answer can
// come before the call returns.
void open_storage(Function<void()> on_done);
// The passkeys that the platform keeps, as the settings page takes them.
JsonValue passkeys_for_settings();
// Whether the passkey with this ID of the settings page is gone, from the platform too.
bool remove_passkey(StringView id);

}
