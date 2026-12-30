/*
 * Copyright (c) 2025, Jelle Raaijmakers <jelle@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

#include <LibWeb/Bindings/Geolocation.h>
#include <LibWeb/Bindings/RustInterface.h>
#include <LibWeb/Forward.h>

namespace Web::Geolocation {

// https://w3c.github.io/geolocation/#geolocation_interface
class Geolocation : public Bindings::RustInterfaceCell {
    WEB_RUST_INTERFACE(Geolocation, geolocation)
};

}
