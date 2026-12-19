/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#pragma once

namespace Ladybird {

class Application;

// A small C++ bridge to the Rust egui interface (rustacean-ui). It speaks to the Hub through the
// same HubConnection that the Qt interface uses, creates one view, and sends each frame of that
// view to its standard output as a BGRA pixel buffer. It reads input commands from its standard
// input and passes them to the view.
//
// The bridge is used when the environment variable RUSTACEAN_BRIDGE is set:
//   RUSTACEAN_BRIDGE=1
//   RUSTACEAN_BRIDGE_URL=<url to load>
//   RUSTACEAN_BRIDGE_WIDTH=<width>  (default 1024)
//   RUSTACEAN_BRIDGE_HEIGHT=<height> (default 720)
ErrorOr<int> run_rust_ui_bridge(Application&);

}
