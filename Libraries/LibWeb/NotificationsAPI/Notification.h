/*
 * Copyright (c) 2025, Niccolo Antonelli-Dziri <niccolo.antonelli-dziri@protonmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/Bindings/Notification.h>
#include <LibWeb/Bindings/RustInterface.h>
#include <LibWeb/Export.h>
#include <LibWeb/Forward.h>

namespace Web::NotificationsAPI {

// https://notifications.spec.whatwg.org/#notifications
class WEB_API Notification final : public Bindings::RustInterfaceCell {
    WEB_RUST_INTERFACE(Notification, notification)
};

}
