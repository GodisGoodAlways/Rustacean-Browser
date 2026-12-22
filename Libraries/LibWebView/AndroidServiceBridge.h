/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <AK/ByteString.h>
#include <AK/Error.h>
#include <AK/Vector.h>

namespace WebView {

enum class AndroidServiceKind {
    WebContent,
    RequestServer,
    ImageDecoder,
    Compositor,
};

// Hands one end of an IPC socketpair to an Android Service running in its own process.
// On success, the Android side owns `socket_fd`; on error, the caller still owns it.
ErrorOr<void> bind_android_service(AndroidServiceKind, int socket_fd, Vector<ByteString> const& arguments);

}
