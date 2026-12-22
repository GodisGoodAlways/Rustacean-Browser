/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! KeyboardLayoutMap, https://w3c.github.io/keyboard-map/#keyboardlayoutmap-interface

use ak::Utf16String;
use libjs_rust::api::{Gc, Map, Trace, Vm};

use crate::bindings::conversions::ToJs;
use crate::bindings::interface::{Ref, Wrappable, allocate};
use crate::bindings::maplike::Maplike;
use crate::bindings::world::BrandedCallContext;

/// The US keyboard layout entries that Chrome reports for `navigator.keyboard.getLayoutMap()` on Windows.
const US_LAYOUT: &[(&str, &str)] = &[
    ("Backquote", "`"),
    ("Backslash", "\\"),
    ("BracketLeft", "["),
    ("BracketRight", "]"),
    ("Comma", ","),
    ("Digit0", "0"),
    ("Digit1", "1"),
    ("Digit2", "2"),
    ("Digit3", "3"),
    ("Digit4", "4"),
    ("Digit5", "5"),
    ("Digit6", "6"),
    ("Digit7", "7"),
    ("Digit8", "8"),
    ("Digit9", "9"),
    ("Equal", "="),
    ("IntlBackslash", "\\"),
    ("KeyA", "a"),
    ("KeyB", "b"),
    ("KeyC", "c"),
    ("KeyD", "d"),
    ("KeyE", "e"),
    ("KeyF", "f"),
    ("KeyG", "g"),
    ("KeyH", "h"),
    ("KeyI", "i"),
    ("KeyJ", "j"),
    ("KeyK", "k"),
    ("KeyL", "l"),
    ("KeyM", "m"),
    ("KeyN", "n"),
    ("KeyO", "o"),
    ("KeyP", "p"),
    ("KeyQ", "q"),
    ("KeyR", "r"),
    ("KeyS", "s"),
    ("KeyT", "t"),
    ("KeyU", "u"),
    ("KeyV", "v"),
    ("KeyW", "w"),
    ("KeyX", "x"),
    ("KeyY", "y"),
    ("KeyZ", "z"),
    ("Minus", "-"),
    ("Period", "."),
    ("Quote", "'"),
    ("Semicolon", ";"),
    ("Slash", "/"),
];

// https://w3c.github.io/keyboard-map/#keyboardlayoutmap-interface
#[derive(Trace)]
pub(crate) struct KeyboardLayoutMap;

impl Wrappable for KeyboardLayoutMap {}

impl KeyboardLayoutMap {
    pub(crate) fn create(vm: &Vm) -> Ref<KeyboardLayoutMap> {
        allocate(vm, |_| KeyboardLayoutMap)
    }
}

impl Maplike for KeyboardLayoutMap {
    fn map_entries(&self, cx: &BrandedCallContext<'_>) -> Gc<Map> {
        let map_entries = Map::create(cx.vm(), cx.realm());
        for &(key, value) in US_LAYOUT {
            let key = Utf16String::from_ascii(key.as_bytes())
                .to_js(cx)
                .expect("a string converts to a JS value");
            let value = Utf16String::from_ascii(value.as_bytes())
                .to_js(cx)
                .expect("a string converts to a JS value");
            map_entries.map_set(cx.vm(), key, value);
        }
        map_entries
    }
}
