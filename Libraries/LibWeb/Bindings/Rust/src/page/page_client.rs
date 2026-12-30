/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

use core::ffi::c_void;

use ak::{Span, Utf16String};
use libjs_rust::api::{Root, Trace, Value, Vm};
use liburl_rust::{RustUrl, Url};

use crate::bindings::cpp_cell::{CppCell, LentCppCell, cpp_class};
use crate::dom::document::CppDocument;
use crate::fetch::infrastructure::http::response_view::CppResponseView;
use crate::fetch::infrastructure::http::responses::ImmutableBytes;
use crate::html::navigable::CppBrowsingContext;
use crate::html::window::UserActivationConsumption;
use crate::webdriver::json::{ErrorSlot, JsonBuilder, JsonCloneSteps, Session, json_clone_steps};

/// Gamepad::ReceivedDualRumbleEffect.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ReceivedDualRumbleEffect {
    pub(crate) low_frequency_rumble: u16,
    pub(crate) high_frequency_rumble: u16,
}

/// Gamepad::ReceivedTriggerRumbleEffect.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ReceivedTriggerRumbleEffect {
    pub(crate) left_rumble: u16,
    pub(crate) right_rumble: u16,
}

#[derive(Default)]
pub(crate) struct ReceivedRumbleEffects {
    pub(crate) dual_rumble_effects: Vec<ReceivedDualRumbleEffect>,
    pub(crate) trigger_rumble_effects: Vec<ReceivedTriggerRumbleEffect>,
}

type ReceiveRumbleEffects =
    unsafe extern "C" fn(*mut c_void, Span<'_, ReceivedDualRumbleEffect>, Span<'_, ReceivedTriggerRumbleEffect>);

unsafe extern "C" {
    fn web_page_client_id(page_client: *mut c_void) -> u64;
    fn web_page_client_maximum_frames_per_second(page_client: *mut c_void) -> f64;
    fn web_page_client_wait_for_display_tick(page_client: *mut c_void) -> bool;
    fn web_page_client_page_did_report_worker_exception(
        page_client: *mut c_void,
        message: usize,
        filename: usize,
        lineno: u32,
        colno: u32,
    );
    fn web_page_client_page_did_close_shared_worker(page_client: *mut c_void);
    fn web_page_client_page_did_import_service_worker_script(
        page_client: *mut c_void,
        url: &RustUrl,
        response: *mut c_void,
        body: &ImmutableBytes,
    );
    fn web_page_client_page_did_use_service_worker_script(page_client: *mut c_void, url: &RustUrl);
    fn web_page_client_page_did_fetch_imported_service_worker_script_from_network(page_client: *mut c_void);
    fn web_page_client_device_pixels_per_css_pixel(page_client: *mut c_void) -> f64;
    fn web_page_client_page_did_consume_user_activation(
        page_client: *mut c_void,
        consumption: UserActivationConsumption,
    );
    fn web_page_client_page_did_notify_about_user_activation(page_client: *mut c_void, document: *mut c_void);
    fn web_page_client_set_virtual_gamepad_button(page_client: *mut c_void, handle: u32, button: i32, down: bool);
    fn web_page_client_set_virtual_gamepad_axis(page_client: *mut c_void, handle: u32, axis: i32, value: i16);
    fn web_page_client_disconnect_virtual_gamepad(page_client: *mut c_void, handle: u32);
    fn web_page_client_virtual_gamepad_received_rumble_effects(
        page_client: *mut c_void,
        handle: u32,
        context: *mut c_void,
        receive: ReceiveRumbleEffects,
    );
    fn web_page_client_received_message_from_web_ui(
        page_client: *mut c_void,
        name: usize,
        context: *mut c_void,
        steps: JsonCloneSteps,
    );
}

#[derive(Clone, Trace)]
pub(crate) struct CppPageClient(CppCell);

impl CppPageClient {
    pub(crate) fn from_lent(page_client: &LentCppCell<cpp_class::PageClient>) -> Self {
        Self(CppCell::from_lent(page_client))
    }

    /// # Safety
    ///
    /// `page_client` must be a live PageClient.
    pub(crate) unsafe fn from_raw(page_client: *mut c_void) -> Self {
        // SAFETY: The caller passes a live PageClient.
        Self(unsafe { CppCell::from_raw(page_client) })
    }

    pub(crate) fn id(&self) -> u64 {
        // SAFETY: The page client is live.
        unsafe { web_page_client_id(self.0.as_ptr()) }
    }

    pub(crate) fn maximum_frames_per_second(&self) -> f64 {
        // SAFETY: The page client is live.
        unsafe { web_page_client_maximum_frames_per_second(self.0.as_ptr()) }
    }

    /// Whether the dedicated worker of the client will hear of a display tick, or of a refusal to wait for one.
    pub(crate) fn wait_for_display_tick(&self) -> bool {
        // SAFETY: The page client is live.
        unsafe { web_page_client_wait_for_display_tick(self.0.as_ptr()) }
    }

    pub(crate) fn page_did_report_worker_exception(
        &self,
        message: &Utf16String,
        filename: &Utf16String,
        lineno: u32,
        colno: u32,
    ) {
        // SAFETY: The page client is live, and the strings are lent for the call.
        unsafe {
            web_page_client_page_did_report_worker_exception(
                self.0.as_ptr(),
                message.raw_identity(),
                filename.raw_identity(),
                lineno,
                colno,
            );
        }
    }

    pub(crate) fn page_did_close_shared_worker(&self) {
        // SAFETY: The page client is live.
        unsafe { web_page_client_page_did_close_shared_worker(self.0.as_ptr()) };
    }

    pub(crate) fn page_did_import_service_worker_script(
        &self,
        url: &Url,
        response: &CppResponseView,
        body: &ImmutableBytes,
    ) {
        // SAFETY: The page client and the response are live, and the URL and the body are lent for the call.
        unsafe {
            web_page_client_page_did_import_service_worker_script(
                self.0.as_ptr(),
                &RustUrl::from_url(url),
                response.as_ptr(),
                body,
            );
        }
    }

    pub(crate) fn page_did_use_service_worker_script(&self, url: &Url) {
        // SAFETY: The page client is live, and the URL is lent for the call.
        unsafe { web_page_client_page_did_use_service_worker_script(self.0.as_ptr(), &RustUrl::from_url(url)) };
    }

    pub(crate) fn page_did_fetch_imported_service_worker_script_from_network(&self) {
        // SAFETY: The page client is live.
        unsafe { web_page_client_page_did_fetch_imported_service_worker_script_from_network(self.0.as_ptr()) };
    }

    pub(crate) fn device_pixels_per_css_pixel(&self) -> f64 {
        // SAFETY: The page client is live.
        unsafe { web_page_client_device_pixels_per_css_pixel(self.0.as_ptr()) }
    }

    pub(crate) fn page_did_consume_user_activation(&self, consumption: UserActivationConsumption) {
        // SAFETY: The page client is live.
        unsafe { web_page_client_page_did_consume_user_activation(self.0.as_ptr(), consumption) };
    }

    pub(crate) fn page_did_notify_about_user_activation(&self, document: &CppDocument) {
        // SAFETY: The page client and the document are live.
        unsafe { web_page_client_page_did_notify_about_user_activation(self.0.as_ptr(), document.as_ptr()) };
    }

    pub(crate) fn set_virtual_gamepad_button(&self, handle: u32, button: i32, down: bool) {
        // SAFETY: The page client is live.
        unsafe { web_page_client_set_virtual_gamepad_button(self.0.as_ptr(), handle, button, down) };
    }

    pub(crate) fn set_virtual_gamepad_axis(&self, handle: u32, axis: i32, value: i16) {
        // SAFETY: The page client is live.
        unsafe { web_page_client_set_virtual_gamepad_axis(self.0.as_ptr(), handle, axis, value) };
    }

    pub(crate) fn disconnect_virtual_gamepad(&self, handle: u32) {
        // SAFETY: The page client is live.
        unsafe { web_page_client_disconnect_virtual_gamepad(self.0.as_ptr(), handle) };
    }

    pub(crate) fn virtual_gamepad_received_rumble_effects(&self, handle: u32) -> ReceivedRumbleEffects {
        unsafe extern "C" fn receive(
            context: *mut c_void,
            dual_rumble_effects: Span<'_, ReceivedDualRumbleEffect>,
            trigger_rumble_effects: Span<'_, ReceivedTriggerRumbleEffect>,
        ) {
            // SAFETY: The context is the effects below, which nothing else refers to during the call.
            let effects = unsafe { &mut *context.cast::<ReceivedRumbleEffects>() };
            effects.dual_rumble_effects = dual_rumble_effects.as_slice().to_vec();
            effects.trigger_rumble_effects = trigger_rumble_effects.as_slice().to_vec();
        }

        let mut effects = ReceivedRumbleEffects::default();
        // SAFETY: The page client is live, and the effects outlive the call.
        unsafe {
            web_page_client_virtual_gamepad_received_rumble_effects(
                self.0.as_ptr(),
                handle,
                (&raw mut effects).cast(),
                receive,
            );
        }
        effects
    }

    pub(crate) fn received_message_from_web_ui(
        &self,
        vm: &Vm,
        browsing_context: &CppBrowsingContext,
        name: &Utf16String,
        data: Value,
    ) {
        let data = Root::new(vm, data);
        let mut steps = |builder: &JsonBuilder, error: &ErrorSlot| {
            // SAFETY: The browsing context is live, and outlives the session.
            let mut session = unsafe { Session::new(vm, browsing_context.as_ptr(), error) };
            session.json_clone(builder, data.value()).is_ok()
        };
        let (context, steps) = json_clone_steps(&mut steps);
        // SAFETY: The page client and the name are live, and the context outlives the call.
        unsafe {
            web_page_client_received_message_from_web_ui(self.0.as_ptr(), name.raw_identity(), context, steps);
        }
    }
}
