/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Stand-ins for the C++ side that the unit tests do not link: AK strings, LibUnicode tables, LibURL helpers, and
//! LibIPC handles. The tests build short ASCII strings, parse ASCII URLs, and never use base64, IPC handles, or blob
//! URLs. The string stand-ins mirror the AK string layout so that URL parsing works on test strings.

use core::ffi::{c_char, c_void};
use core::sync::atomic::{AtomicU32, Ordering};
use std::alloc::{Layout, alloc_zeroed};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const HAS_UTF16_STORAGE: u32 = 1;
const CONTAINS_NON_ASCII: u32 = 1 << 3;

/// Mirrors `AK::Detail::Utf16StringDataHeader`.
#[repr(C, align(8))]
struct Utf16StringDataHeader {
    reference_count: AtomicU32,
    length_in_code_units: u32,
    length_in_code_points: AtomicU32,
    hash: AtomicU32,
    flags: AtomicU32,
}

const HEADER_SIZE: usize = core::mem::size_of::<Utf16StringDataHeader>();

fn alloc_string(units: &[u16], force_utf16: bool) -> usize {
    let has_utf16 = force_utf16 || units.iter().any(|&unit| unit > 0xff);
    let is_ascii = units.iter().all(|&unit| unit <= 0x7f);
    let unit_size = if has_utf16 { 2 } else { 1 };
    let layout = Layout::from_size_align(HEADER_SIZE + units.len() * unit_size, 8).expect("a string layout");
    let raw = unsafe { alloc_zeroed(layout) };
    assert!(!raw.is_null(), "the test allocator returned null");
    let header = raw.cast::<Utf16StringDataHeader>();
    let mut flags = 0;
    if has_utf16 {
        flags |= HAS_UTF16_STORAGE;
    } else if !is_ascii {
        flags |= CONTAINS_NON_ASCII;
    }
    // SAFETY: The allocation has room for the header.
    unsafe {
        header.write(Utf16StringDataHeader {
            reference_count: AtomicU32::new(1),
            length_in_code_units: units.len() as u32,
            length_in_code_points: AtomicU32::new(0),
            hash: AtomicU32::new(0),
            flags: AtomicU32::new(flags),
        });
    }
    // SAFETY: The storage follows the header and has room for every unit.
    unsafe {
        let storage = raw.add(HEADER_SIZE);
        if has_utf16 {
            for (index, &unit) in units.iter().enumerate() {
                storage.cast::<u16>().add(index).write(unit);
            }
        } else {
            for (index, &unit) in units.iter().enumerate() {
                storage.add(index).write(unit as u8);
            }
        }
    }
    raw as usize
}

fn header_of(raw: usize) -> &'static Utf16StringDataHeader {
    // SAFETY: Callers pass a live long-string allocation.
    unsafe { &*(raw as *const Utf16StringDataHeader) }
}

fn storage_of(raw: usize) -> *const u8 {
    // SAFETY: Callers pass a live long-string allocation.
    unsafe { (raw as *const u8).add(HEADER_SIZE) }
}

/// Decodes the code units of a raw AK string that the stand-ins made.
fn units_of(raw: usize) -> Vec<u16> {
    if raw & 1 == 1 {
        let tag = (raw & 0xff) as u8;
        let length = usize::from(tag >> 2);
        let bytes = raw.to_ne_bytes();
        return bytes[1..1 + length].iter().map(|&byte| u16::from(byte)).collect();
    }
    let header = header_of(raw);
    let length = header.length_in_code_units as usize;
    let flags = header.flags.load(Ordering::Acquire);
    let storage = storage_of(raw);
    if flags & HAS_UTF16_STORAGE == 0 {
        // SAFETY: One-byte storage holds `length` bytes.
        unsafe { core::slice::from_raw_parts(storage, length) }
            .iter()
            .map(|&byte| u16::from(byte))
            .collect()
    } else {
        // SAFETY: UTF-16 storage holds `length` code units.
        unsafe { core::slice::from_raw_parts(storage.cast::<u16>(), length) }.to_vec()
    }
}

fn intern(units: &[u16]) -> usize {
    static TABLE: OnceLock<Mutex<HashMap<Vec<u16>, usize>>> = OnceLock::new();
    let table = TABLE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut table = table.lock().expect("the fly-string table is not poisoned");
    if let Some(&raw) = table.get(units) {
        return raw;
    }
    let raw = alloc_string(units, false);
    table.insert(units.to_vec(), raw);
    raw
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf16_string_unref(_raw: usize) {}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf16_string_create_uninitialized(length: usize, has_latin1_storage: bool) -> usize {
    let unit_size = if has_latin1_storage { 1 } else { 2 };
    let layout = Layout::from_size_align(HEADER_SIZE + length * unit_size, 8).expect("a string layout");
    let raw = unsafe { alloc_zeroed(layout) };
    assert!(!raw.is_null(), "the test allocator returned null");
    // SAFETY: The allocation has room for the header.
    unsafe {
        raw.cast::<Utf16StringDataHeader>().write(Utf16StringDataHeader {
            reference_count: AtomicU32::new(1),
            length_in_code_units: length as u32,
            length_in_code_points: AtomicU32::new(0),
            hash: AtomicU32::new(0),
            flags: AtomicU32::new(if has_latin1_storage { 0 } else { HAS_UTF16_STORAGE }),
        });
    }
    raw as usize
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf16_string_from_utf8(data: *const u8, length: usize) -> usize {
    // SAFETY: The caller lends `length` bytes.
    let bytes = unsafe { core::slice::from_raw_parts(data, length) };
    let text = std::str::from_utf8(bytes).expect("AK passes valid UTF-8");
    let units: Vec<u16> = text.encode_utf16().collect();
    alloc_string(&units, false)
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf16_string_to_well_formed(data: *const u16, length: usize) -> usize {
    // SAFETY: The caller lends `length` code units.
    let units = unsafe { core::slice::from_raw_parts(data, length) };
    let mut result = Vec::with_capacity(units.len());
    let mut index = 0;
    while index < units.len() {
        let unit = units[index];
        if (0xd800..=0xdbff).contains(&unit) && index + 1 < units.len() && (0xdc00..=0xdfff).contains(&units[index + 1])
        {
            result.push(unit);
            result.push(units[index + 1]);
            index += 2;
            continue;
        }
        if (0xd800..=0xdfff).contains(&unit) {
            result.push(0xfffd);
        } else {
            result.push(unit);
        }
        index += 1;
    }
    alloc_string(&result, false)
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf16_fly_string_from_utf8(data: *const u8, length: usize) -> usize {
    // SAFETY: The caller lends `length` bytes.
    let bytes = unsafe { core::slice::from_raw_parts(data, length) };
    let text = std::str::from_utf8(bytes).expect("AK passes valid UTF-8");
    intern(&text.encode_utf16().collect::<Vec<_>>())
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf16_fly_string_from_utf16(data: *const u16, length: usize) -> usize {
    // SAFETY: The caller lends `length` code units.
    let units = unsafe { core::slice::from_raw_parts(data, length) };
    intern(units)
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf16_fly_string_from_utf16_string(raw: usize) -> usize {
    intern(&units_of(raw))
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf16_validate(data: *const u16, length: usize) -> bool {
    // SAFETY: The caller lends `length` code units.
    let units = unsafe { core::slice::from_raw_parts(data, length) };
    char::decode_utf16(units.iter().copied()).all(|result| result.is_ok())
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf16_validate_prefix(data: *const u16, length: usize, valid_code_units: *mut usize) -> bool {
    // SAFETY: The caller lends `length` code units.
    let units = unsafe { core::slice::from_raw_parts(data, length) };
    let mut index = 0;
    let mut valid = true;
    while index < units.len() {
        let unit = units[index];
        if (0xd800..=0xdbff).contains(&unit) {
            if index + 1 < units.len() && (0xdc00..=0xdfff).contains(&units[index + 1]) {
                index += 2;
                continue;
            }
            valid = false;
            break;
        }
        if (0xdc00..=0xdfff).contains(&unit) {
            valid = false;
            break;
        }
        index += 1;
    }
    // SAFETY: The caller lends a valid pointer for the call.
    unsafe { *valid_code_units = index };
    valid
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_utf8_length_from_valid_utf16(data: *const u16, length: usize) -> usize {
    // SAFETY: The caller lends `length` code units.
    let units = unsafe { core::slice::from_raw_parts(data, length) };
    char::decode_utf16(units.iter().copied())
        .map(|result| char::from(result.expect("the caller lent well-formed UTF-16")).len_utf8())
        .sum()
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_convert_valid_utf16_to_utf8(data: *const u16, length: usize, output: *mut u8) -> usize {
    // SAFETY: The caller lends `length` code units.
    let units = unsafe { core::slice::from_raw_parts(data, length) };
    let mut written = 0;
    for result in char::decode_utf16(units.iter().copied()) {
        let character = result.expect("the caller lent well-formed UTF-16");
        let mut buffer = [0u8; 4];
        let encoded = character.encode_utf8(&mut buffer).as_bytes();
        // SAFETY: The caller lends room for the UTF-8 encoding.
        unsafe { core::ptr::copy_nonoverlapping(encoded.as_ptr(), output.add(written), encoded.len()) };
        written += encoded.len();
    }
    written
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_release_unused_allocator_memory() {}

#[unsafe(no_mangle)]
extern "C" fn ladybird_add_idle_thread_memory_release(_release: extern "C" fn()) {}

#[unsafe(no_mangle)]
extern "C" fn ladybird_release_idle_thread_memory() {}

#[unsafe(no_mangle)]
extern "C" fn ladybird_size_required_to_decode_base64(
    _data: *const u8,
    _length: usize,
    _has_latin1_storage: bool,
) -> usize {
    unreachable!("no unit test decodes base64")
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_decode_base64_into(
    _data: *const u8,
    _length: usize,
    _has_latin1_storage: bool,
    _url: bool,
    _last_chunk_handling: u8,
    _output: *mut u8,
    _output_length: *mut usize,
    _read: *mut usize,
) -> u8 {
    unreachable!("no unit test decodes base64")
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_encode_base64_to_utf16(
    _data: *const u8,
    _length: usize,
    _url: bool,
    _omit_padding: bool,
) -> usize {
    unreachable!("no unit test encodes base64")
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_rust_panic(
    _message: *const u8,
    _message_length: usize,
    _filename: *const u8,
    _filename_length: usize,
    _line: u32,
    _column: u32,
    _is_panicking: extern "C" fn() -> bool,
) {
    unreachable!("no unit test panics through the C++ hook")
}

#[unsafe(no_mangle)]
extern "C" fn ladybird_rust_panic_hook_returned() {}

#[unsafe(no_mangle)]
extern "C" fn ladybird_rust_panic_will_abort() {
    std::process::abort();
}

type Append = extern "C" fn(*mut c_void, *const c_char, usize);

#[unsafe(no_mangle)]
extern "C" fn ladybird_set_rust_symbol_demangler(
    _demangler: extern "C" fn(*const c_char, usize, Append, *mut c_void) -> bool,
) {
}

#[unsafe(no_mangle)]
extern "C" fn url_rust_blob_url_entry_ref(_entry: *const c_void) {}

#[unsafe(no_mangle)]
extern "C" fn url_rust_blob_url_entry_unref(_entry: *const c_void) {}

#[unsafe(no_mangle)]
extern "C" fn url_rust_blob_url_entry_environment_origin(
    _entry: *const c_void,
    _origin: *mut c_void,
    _on_origin: unsafe extern "C" fn(*mut c_void, *const c_void),
) {
    unreachable!("no unit test uses a blob URL entry")
}

#[unsafe(no_mangle)]
extern "C" fn url_rust_file_scheme_urls_have_tuple_origins() -> bool {
    false
}

#[unsafe(no_mangle)]
extern "C" fn url_rust_registrable_domain(
    domain: *const u8,
    domain_length: usize,
    ctx: *mut c_void,
    on_success: unsafe extern "C" fn(*mut c_void, *const u8, usize),
) {
    // SAFETY: The caller lends `domain_length` bytes.
    let domain = unsafe { core::slice::from_raw_parts(domain, domain_length) };
    let labels: Vec<&[u8]> = domain
        .split(|&byte| byte == b'.')
        .filter(|label| !label.is_empty())
        .collect();
    if labels.len() < 2 {
        return;
    }
    // The tests only use simple two-label registrable domains such as example.com.
    let registrable = labels[labels.len() - 2..].join(&b'.');
    // SAFETY: The callback is safe to call with `ctx`, and the string outlives the call.
    unsafe { on_success(ctx, registrable.as_ptr(), registrable.len()) };
}

#[unsafe(no_mangle)]
extern "C" fn unicode_rust_idna_to_ascii(
    _domain: *const u16,
    _domain_length: usize,
    _options: *const c_void,
    _context: *mut c_void,
    _on_success: unsafe extern "C" fn(*mut c_void, *const u8, usize),
) {
    unreachable!("no unit test parses a URL with a host that is not ASCII");
}

#[unsafe(no_mangle)]
extern "C" fn unicode_resolve_property(
    _name_ptr: *const u8,
    _name_len: usize,
    _value_ptr: *const u8,
    _value_len: usize,
    _out_kind: *mut u8,
    _out_id: *mut u32,
) -> bool {
    false
}

#[unsafe(no_mangle)]
extern "C" fn unicode_resolved_property_matches(_code_point: u32, _kind: u8, _id: u32) -> bool {
    false
}

#[unsafe(no_mangle)]
extern "C" fn unicode_code_point_has_identifier_start_property(code_point: u32) -> bool {
    char::from_u32(code_point).is_some_and(|character| character.is_alphabetic() || character == '_')
}

#[unsafe(no_mangle)]
extern "C" fn unicode_code_point_has_identifier_continue_property(code_point: u32) -> bool {
    char::from_u32(code_point).is_some_and(|character| {
        character.is_alphanumeric() || character == '_' || character == '-' || character.is_alphabetic()
    })
}

#[unsafe(no_mangle)]
extern "C" fn unicode_is_string_property(_name_ptr: *const u8, _name_len: usize) -> bool {
    false
}

#[unsafe(no_mangle)]
extern "C" fn unicode_is_valid_ecma262_property(
    _name_ptr: *const u8,
    _name_len: usize,
    _value_ptr: *const u8,
    _value_len: usize,
) -> bool {
    false
}

#[unsafe(no_mangle)]
extern "C" fn unicode_get_string_property_data(
    _name_ptr: *const u8,
    _name_len: usize,
    _out: *mut u32,
    _capacity: u32,
) -> u32 {
    0
}

#[unsafe(no_mangle)]
extern "C" fn unicode_simple_case_fold(code_point: u32, _unicode_mode: bool) -> u32 {
    if (0x41..=0x5a).contains(&code_point) {
        return code_point + 0x20;
    }
    char::from_u32(code_point)
        .and_then(|character| character.to_lowercase().next())
        .map_or(code_point, u32::from)
}

#[unsafe(no_mangle)]
extern "C" fn unicode_code_point_matches_range_ignoring_case(
    code_point: u32,
    from: u32,
    to: u32,
    unicode_mode: bool,
) -> bool {
    let folded = unicode_simple_case_fold(code_point, unicode_mode);
    (from..=to).contains(&code_point) || (from..=to).contains(&folded)
}

#[unsafe(no_mangle)]
extern "C" fn unicode_get_case_closure(code_point: u32, out_buffer: *mut u32, buffer_capacity: u32) -> u32 {
    if buffer_capacity == 0 {
        return 0;
    }
    // SAFETY: The caller lends room for at least one code point.
    unsafe { out_buffer.write(code_point) };
    1
}

#[unsafe(no_mangle)]
extern "C" fn ipc_handle_broker_redeem(_token: u64, _expected_count: usize, _attachments: *mut c_void) -> bool {
    unreachable!("no unit test redeems IPC handles")
}

#[unsafe(no_mangle)]
extern "C" fn ipc_windows_take_over_startup_descriptor(_handle: *mut *mut c_void) -> bool {
    unreachable!("no unit test takes over an IPC startup handle")
}

#[unsafe(no_mangle)]
extern "C" fn ipc_handle_broker_park(
    _channel: u64,
    _attachments: *const c_void,
    _count: usize,
    _token: *mut u64,
) -> bool {
    unreachable!("no unit test parks IPC handles")
}

#[unsafe(no_mangle)]
extern "C" fn ipc_handle_broker_forget_channel(_channel: u64) {
    unreachable!("no unit test forgets an IPC channel")
}

#[unsafe(no_mangle)]
extern "C" fn ipc_handle_broker_discard(_token: u64) {
    unreachable!("no unit test discards IPC handles")
}

#[unsafe(no_mangle)]
extern "C" fn ipc_handle_broker_make_duplex_pipe(_ends: *mut *mut c_void) -> bool {
    unreachable!("no unit test makes an IPC pipe")
}
