/*
 * Copyright (c) 2022, Linus Groh <linusg@serenityos.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibHTTP/Port.h>
#include <LibHTTP/RustFFI.h>

namespace HTTP {

// https://fetch.spec.whatwg.org/#bad-port
bool is_bad_port(u16 port)
{
    return FFI::http_is_bad_port(port);
}

}
