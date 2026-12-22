/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! Structured Field Values for HTTP: <https://www.rfc-editor.org/rfc/rfc9651.html>

/// An ordered map whose keys are ASCII byte strings. Replacing a key keeps the position of the key it replaces.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderedMap<V>(pub Vec<(Vec<u8>, V)>);

impl<V> Default for OrderedMap<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<V> OrderedMap<V> {
    pub fn set(&mut self, key: Vec<u8>, value: V) {
        if let Some(entry) = self.0.iter_mut().find(|(existing_key, _)| *existing_key == key) {
            entry.1 = value;
        } else {
            self.0.push((key, value));
        }
    }
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-items>
#[derive(Clone, Debug, PartialEq)]
pub enum BareItem {
    Integer(i64),
    Decimal(f64),
    String(Vec<u8>),
    Token(Vec<u8>),
    ByteSequence(Vec<u8>),
    Boolean(bool),
    Date(i64),
    DisplayString(String),
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parameters>
pub type Parameters = OrderedMap<BareItem>;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub bare_item: BareItem,
    pub parameters: Parameters,
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-inner-lists>
#[derive(Clone, Debug, PartialEq)]
pub struct InnerList {
    pub items: Vec<Item>,
    pub parameters: Parameters,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemOrInnerList {
    Item(Item),
    InnerList(InnerList),
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-lists>
pub type List = Vec<ItemOrInnerList>;

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-dictionaries>
pub type Dictionary = OrderedMap<ItemOrInnerList>;

struct Lexer<'a> {
    input: &'a [u8],
    position: usize,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self { input, position: 0 }
    }

    fn is_eof(&self) -> bool {
        self.position >= self.input.len()
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.position).copied()
    }

    fn consume(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.position += 1;
        Some(byte)
    }

    fn consume_specific(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn next_is(&self, expected: u8) -> bool {
        self.peek() == Some(expected)
    }

    fn retreat(&mut self) {
        self.position -= 1;
    }

    fn ignore_while(&mut self, predicate: impl Fn(u8) -> bool) {
        while self.peek().is_some_and(&predicate) {
            self.position += 1;
        }
    }

    /// Consumes bytes while `predicate` is true, and returns what was consumed.
    fn consume_while(&mut self, predicate: impl Fn(u8) -> bool) -> &'a [u8] {
        let start = self.position;
        while self.peek().is_some_and(&predicate) {
            self.position += 1;
        }
        &self.input[start..self.position]
    }

    /// Returns the rest of the input, without consuming it.
    fn remaining(&self) -> &'a [u8] {
        self.input.get(self.position..).unwrap_or_default()
    }

    fn consume_until(&mut self, stop: u8) -> &'a [u8] {
        let start = self.position;
        while self.peek().is_some_and(|byte| byte != stop) {
            self.position += 1;
        }
        &self.input[start..self.position]
    }
}

fn is_sp(byte: u8) -> bool {
    byte == b' '
}

fn is_ows(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

fn is_tchar(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-key>
fn parse_a_key(lexer: &mut Lexer<'_>) -> Option<Vec<u8>> {
    // 1. If the first character of input_string is not lcalpha or "*", fail parsing.
    if !lexer.peek().is_some_and(|byte| byte.is_ascii_lowercase()) && !lexer.next_is(b'*') {
        return None;
    }

    // 2. Let output_string be an empty string.
    // 3. While input_string is not empty:
    //    1. If the first character of input_string is not one of lcalpha, DIGIT, "_", "-", ".", or "*", return
    //       output_string.
    //    2. Let char be the result of consuming the first character of input_string.
    //    3. Append char to output_string.
    // 4. Return output_string.
    Some(
        lexer
            .consume_while(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-.*".contains(&byte))
            .to_vec(),
    )
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-parameters>
fn parse_parameters(lexer: &mut Lexer<'_>) -> Option<Parameters> {
    // 1. Let parameters be an empty, ordered map.
    let mut parameters = Parameters::default();

    // 2. While input_string is not empty:
    while !lexer.is_eof() {
        // 1. If the first character of input_string is not ";", exit the loop.
        // 2. Consume the ";" character from the beginning of input_string.
        if !lexer.consume_specific(b';') {
            break;
        }

        // 3. Discard any leading SP characters from input_string.
        lexer.ignore_while(is_sp);

        // 4. Let param_key be the result of running Parsing a Key (Section 4.2.3.3) with input_string.
        let param_key = parse_a_key(lexer)?;

        // 5. Let param_value be Boolean true.
        // 6. If the first character of input_string is "=":
        //    1. Consume the "=" character at the beginning of input_string.
        //    2. Let param_value be the result of running Parsing a Bare Item (Section 4.2.3.1) with input_string.
        let param_value = if lexer.consume_specific(b'=') {
            parse_a_bare_item(lexer)?
        } else {
            BareItem::Boolean(true)
        };

        // 7. If parameters already contains a key param_key (comparing character for character), overwrite its value
        //    with param_value.
        // 8. Otherwise, append key param_key with value param_value to parameters.
        parameters.set(param_key, param_value);
    }

    // 3. Return parameters.
    Some(parameters)
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-an-integer-or-decim>
fn parse_an_integer_or_decimal(lexer: &mut Lexer<'_>) -> Option<BareItem> {
    // 1. Let type be "integer".
    let mut is_decimal = false;

    // 2. Let sign be 1.
    let mut sign: i64 = 1;

    // 3. Let input_number be an empty string.
    let mut input_number = Vec::new();

    // 4. If the first character of input_string is "-", consume it and set sign to -1.
    if lexer.consume_specific(b'-') {
        sign = -1;
    }

    // 5. If input_string is empty, there is an empty integer; fail parsing.
    if lexer.is_eof() {
        return None;
    }

    // 6. If the first character of input_string is not a DIGIT, fail parsing.
    if !lexer.peek().is_some_and(|byte| byte.is_ascii_digit()) {
        return None;
    }

    // 7. While input_string is not empty:
    while !lexer.is_eof() {
        // 1. Let char be the result of consuming the first character of input_string.
        let character = lexer.consume()?;

        // 2. If char is a DIGIT, append it to input_number.
        if character.is_ascii_digit() {
            input_number.push(character);
        }
        // 3. Else, if type is "integer" and char is ".":
        else if !is_decimal && character == b'.' {
            // 1. If input_number contains more than 12 characters, fail parsing.
            if input_number.len() > 12 {
                return None;
            }

            // 2. Otherwise, append char to input_number and set type to "decimal".
            input_number.push(character);
            is_decimal = true;
        }
        // 4. Otherwise, prepend char to input_string, and exit the loop.
        else {
            lexer.retreat();
            break;
        }

        // 5. If type is "integer" and input_number contains more than 15 characters, fail parsing.
        if !is_decimal && input_number.len() > 15 {
            return None;
        }

        // 6. If type is "decimal" and input_number contains more than 16 characters, fail parsing.
        if is_decimal && input_number.len() > 16 {
            return None;
        }
    }

    // 8. If type is "integer":
    if !is_decimal {
        // 1. Let output_number be an Integer that is the result of parsing input_number as an integer.
        let value = std::str::from_utf8(&input_number).ok()?.parse::<i64>().ok()?;
        // 10. Let output_number be the product of output_number and sign.
        // 11. Return output_number.
        return Some(BareItem::Integer(value * sign));
    }

    // 9. Otherwise:
    // 1. If the final character of input_number is ".", fail parsing.
    if input_number.ends_with(b".") {
        return None;
    }

    // 2. If the number of characters after "." in input_number is greater than three, fail parsing.
    let dot_index = input_number.iter().position(|&byte| byte == b'.')?;
    if input_number.len() - dot_index - 1 > 3 {
        return None;
    }

    // 3. Let output_number be a Decimal that is the result of parsing input_number as a decimal number.
    // 10. Let output_number be the product of output_number and sign.
    // 11. Return output_number.
    let value = std::str::from_utf8(&input_number).ok()?.parse::<f64>().ok()?;
    Some(BareItem::Decimal(value * sign as f64))
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-string>
fn parse_a_string(lexer: &mut Lexer<'_>) -> Option<Vec<u8>> {
    // 1. Let output_string be an empty string.
    let mut output_string = Vec::new();

    // 2. If the first character of input_string is not DQUOTE, fail parsing.
    // 3. Discard the first character of input_string.
    if !lexer.consume_specific(b'"') {
        return None;
    }

    // 4. While input_string is not empty:
    while !lexer.is_eof() {
        // 1. Let char be the result of consuming the first character of input_string.
        let character = lexer.consume()?;

        // 2. If char is a backslash ("\"):
        if character == b'\\' {
            // 1. If input_string is now empty, fail parsing.
            if lexer.is_eof() {
                return None;
            }

            // 2. Let next_char be the result of consuming the first character of input_string.
            let next_character = lexer.consume()?;

            // 3. If next_char is not DQUOTE or "\", fail parsing.
            if next_character != b'"' && next_character != b'\\' {
                return None;
            }

            // 4. Append next_char to output_string.
            output_string.push(next_character);
        }
        // 3. Else, if char is DQUOTE, return output_string.
        else if character == b'"' {
            return Some(output_string);
        }
        // 4. Else, if char is in the range %x00-1f or %x7f-ff (i.e., it is not in VCHAR or SP), fail parsing.
        else if !character.is_ascii_graphic() && character != b' ' {
            return None;
        }
        // 5. Else, append char to output_string.
        else {
            output_string.push(character);
        }
    }

    // 5. Reached the end of input_string without finding a closing DQUOTE; fail parsing.
    None
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-token>
fn parse_a_token(lexer: &mut Lexer<'_>) -> Option<Vec<u8>> {
    // 1. If the first character of input_string is not ALPHA or "*", fail parsing.
    if !lexer.peek().is_some_and(|byte| byte.is_ascii_alphabetic()) && !lexer.next_is(b'*') {
        return None;
    }

    // 2. Let output_string be an empty string.
    // 3. While input_string is not empty:
    //    1. If the first character of input_string is not in tchar, ":", or "/", return output_string.
    //    2. Let char be the result of consuming the first character of input_string.
    //    3. Append char to output_string.
    // 4. Return output_string.
    Some(
        lexer
            .consume_while(|byte| is_tchar(byte) || byte == b':' || byte == b'/')
            .to_vec(),
    )
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Decodes base64 the loose way: padding is optional, the last chunk may hold extra bits, and any "=" must be at
/// the end in a count that completes a four-character chunk.
fn decode_base64_loose(input: &[u8]) -> Option<Vec<u8>> {
    let padding_start = input.iter().position(|&byte| byte == b'=');
    let (data, padding) = match padding_start {
        Some(index) => (&input[..index], input.len() - index),
        None => (input, 0),
    };

    if padding > 2 {
        return None;
    }
    if padding > 0 && (data.len() + padding) % 4 != 0 {
        return None;
    }
    if padding > 0 && data.len() % 4 == 0 {
        return None;
    }
    if data.len() % 4 == 1 {
        return None;
    }

    let mut output = Vec::with_capacity(data.len() * 3 / 4);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in data {
        let value = base64_value(byte)?;
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    // The caller's loose decoding accepts non-zero bits after the last whole byte, so they are dropped here.
    // Anything else in the last chunk was already refused by the length checks above.
    let _ = buffer;
    Some(output)
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-byte-sequence>
fn parse_a_byte_sequence(lexer: &mut Lexer<'_>) -> Option<Vec<u8>> {
    // 1. If the first character of input_string is not ":", fail parsing.
    // 2. Discard the first character of input_string.
    if !lexer.consume_specific(b':') {
        return None;
    }

    // 3. If there is not a ":" character before the end of input_string, fail parsing.
    if !lexer.remaining().contains(&b':') {
        return None;
    }

    // 4. Let b64_content be the result of consuming content of input_string up to but not including the first
    //    instance of the character ":".
    let b64_content = lexer.consume_until(b':');

    // 5. Consume the ":" character at the beginning of input_string.
    lexer.consume();

    // 6. If b64_content contains a character not included in ALPHA, DIGIT, "+", "/", and "=", fail parsing.
    for &byte in b64_content {
        if !(byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/' || byte == b'=') {
            return None;
        }
    }

    // 7. Let binary_content be the result of base64-decoding [RFC4648] b64_content, synthesizing padding if necessary
    //    (note the requirements about recipient behavior below). If base64 decoding fails, parsing fails.
    decode_base64_loose(b64_content)
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-boolean>
fn parse_a_boolean(lexer: &mut Lexer<'_>) -> Option<bool> {
    // 1. If the first character of input_string is not "?", fail parsing.
    // 2. Discard the first character of input_string.
    if !lexer.consume_specific(b'?') {
        return None;
    }

    // 3. If the first character of input_string matches "1", discard the first character, and return true.
    if lexer.consume_specific(b'1') {
        return Some(true);
    }

    // 4. If the first character of input_string matches "0", discard the first character, and return false.
    if lexer.consume_specific(b'0') {
        return Some(false);
    }

    // 5. No value has matched; fail parsing.
    None
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-date>
fn parse_a_date(lexer: &mut Lexer<'_>) -> Option<i64> {
    // 1. If the first character of input_string is not "@", fail parsing.
    // 2. Discard the first character of input_string.
    if !lexer.consume_specific(b'@') {
        return None;
    }

    // 3. Let output_date be the result of running Parsing an Integer or Decimal (Section 4.2.4) with input_string.
    let output_date = parse_an_integer_or_decimal(lexer)?;

    // 4. If output_date is a Decimal, fail parsing.
    match output_date {
        // 5. Return output_date.
        BareItem::Integer(value) => Some(value),
        _ => None,
    }
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-display-string>
fn parse_a_display_string(lexer: &mut Lexer<'_>) -> Option<String> {
    // 1. If the first two characters of input_string are not "%" followed by DQUOTE, fail parsing.
    // 2. Discard the first two characters of input_string.
    if !lexer.consume_specific(b'%') || !lexer.consume_specific(b'"') {
        return None;
    }

    // 3. Let byte_array be an empty byte array.
    let mut byte_array = Vec::new();

    // 4. While input_string is not empty:
    while !lexer.is_eof() {
        // 1. Let char be the result of consuming the first character of input_string.
        let character = lexer.consume()?;

        // 2. If char is in the range %x00-1f or %x7f-ff (i.e., it is not in VCHAR or SP), fail parsing.
        if !character.is_ascii_graphic() && character != b' ' {
            return None;
        }

        // 3. If char is "%":
        if character == b'%' {
            // 1. Let octet_hex be the result of consuming two characters from input_string. If there are not two
            //    characters, fail parsing.
            if lexer.remaining().len() < 2 {
                return None;
            }
            let high = lexer.consume()?;
            let low = lexer.consume()?;

            // 2. If octet_hex contains characters outside the range %x30-39 or %x61-66 (i.e., it is not in 0-9 or
            //    lowercase a-f), fail parsing.
            let is_lowercase_hex_digit = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
            if !is_lowercase_hex_digit(high) || !is_lowercase_hex_digit(low) {
                return None;
            }

            // 3. Let octet be the result of hex decoding octet_hex (Section 8 of [RFC4648]).
            let hex_value = |byte: u8| match byte {
                b'0'..=b'9' => byte - b'0',
                _ => byte - b'a' + 10,
            };
            let octet = (hex_value(high) << 4) | hex_value(low);

            // 4. Append octet to byte_array.
            byte_array.push(octet);
        }
        // 4. If char is DQUOTE:
        else if character == b'"' {
            // 1. Let unicode_sequence be the result of decoding byte_array as a UTF-8 string (Section 3 of [UTF8]).
            //    Fail parsing if decoding fails.
            // 2. Return unicode_sequence.
            return String::from_utf8(byte_array).ok();
        }
        // 5. Otherwise, if char is not "%" or DQUOTE:
        else {
            // 1. Let byte be the result of applying ASCII encoding to char.
            // 2. Append byte to byte_array.
            byte_array.push(character);
        }
    }

    // 5. Reached the end of input_string without finding a closing DQUOTE; fail parsing.
    None
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-bare-item>
fn parse_a_bare_item(lexer: &mut Lexer<'_>) -> Option<BareItem> {
    let first_character = lexer.peek()?;

    // 1. If the first character of input_string is a "-" or a DIGIT, return the result of running Parsing an Integer
    //    or Decimal (Section 4.2.4) with input_string.
    if first_character == b'-' || first_character.is_ascii_digit() {
        return parse_an_integer_or_decimal(lexer);
    }

    // 2. If the first character of input_string is a DQUOTE, return the result of running Parsing a String
    //    (Section 4.2.5) with input_string.
    if first_character == b'"' {
        return parse_a_string(lexer).map(BareItem::String);
    }

    // 3. If the first character of input_string is an ALPHA or "*", return the result of running Parsing a Token
    //    (Section 4.2.6) with input_string.
    if first_character.is_ascii_alphabetic() || first_character == b'*' {
        return parse_a_token(lexer).map(BareItem::Token);
    }

    // 4. If the first character of input_string is ":", return the result of running Parsing a Byte Sequence
    //    (Section 4.2.7) with input_string.
    if first_character == b':' {
        return parse_a_byte_sequence(lexer).map(BareItem::ByteSequence);
    }

    // 5. If the first character of input_string is "?", return the result of running Parsing a Boolean
    //    (Section 4.2.8) with input_string.
    if first_character == b'?' {
        return parse_a_boolean(lexer).map(BareItem::Boolean);
    }

    // 6. If the first character of input_string is "@", return the result of running Parsing a Date (Section 4.2.9)
    //    with input_string.
    if first_character == b'@' {
        return parse_a_date(lexer).map(BareItem::Date);
    }

    // 7. If the first character of input_string is "%", return the result of running Parsing a Display String
    //    (Section 4.2.10) with input_string.
    if first_character == b'%' {
        return parse_a_display_string(lexer).map(BareItem::DisplayString);
    }

    // 8. Otherwise, the item type is unrecognized; fail parsing.
    None
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-an-item>
fn parse_an_item(lexer: &mut Lexer<'_>) -> Option<Item> {
    // 1. Let bare_item be the result of running Parsing a Bare Item (Section 4.2.3.1) with input_string.
    let bare_item = parse_a_bare_item(lexer)?;

    // 2. Let parameters be the result of running Parsing Parameters (Section 4.2.3.2) with input_string.
    let parameters = parse_parameters(lexer)?;

    // 3. Return the tuple (bare_item, parameters).
    Some(Item { bare_item, parameters })
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-an-inner-list>
fn parse_an_inner_list(lexer: &mut Lexer<'_>) -> Option<InnerList> {
    // 1. Consume the first character of input_string; if it is not "(", fail parsing.
    if !lexer.consume_specific(b'(') {
        return None;
    }

    // 2. Let inner_list be an empty array.
    let mut inner_list = Vec::new();

    // 3. While input_string is not empty:
    while !lexer.is_eof() {
        // 1. Discard any leading SP characters from input_string.
        lexer.ignore_while(is_sp);

        // 2. If the first character of input_string is ")":
        //    1. Consume the first character of input_string.
        if lexer.consume_specific(b')') {
            // 2. Let parameters be the result of running Parsing Parameters (Section 4.2.3.2) with input_string.
            let parameters = parse_parameters(lexer)?;

            // 3. Return the tuple (inner_list, parameters).
            return Some(InnerList {
                items: inner_list,
                parameters,
            });
        }

        // 3. Let item be the result of running Parsing an Item (Section 4.2.3) with input_string.
        let item = parse_an_item(lexer)?;

        // 4. Append item to inner_list.
        inner_list.push(item);

        // 5. If the first character of input_string is not SP or ")", fail parsing.
        if !lexer.next_is(b' ') && !lexer.next_is(b')') {
            return None;
        }
    }

    // 4. The end of the Inner List was not found; fail parsing.
    None
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-an-item-or-inner-li>
fn parse_an_item_or_inner_list(lexer: &mut Lexer<'_>) -> Option<ItemOrInnerList> {
    // 1. If the first character of input_string is "(", return the result of running Parsing an Inner List
    //    (Section 4.2.1.2) with input_string.
    if lexer.next_is(b'(') {
        return parse_an_inner_list(lexer).map(ItemOrInnerList::InnerList);
    }

    // 2. Return the result of running Parsing an Item (Section 4.2.3) with input_string.
    parse_an_item(lexer).map(ItemOrInnerList::Item)
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-list>
fn parse_a_list(lexer: &mut Lexer<'_>) -> Option<List> {
    // 1. Let members be an empty array.
    let mut members = Vec::new();

    // 2. While input_string is not empty:
    while !lexer.is_eof() {
        // 1. Append the result of running Parsing an Item or Inner List (Section 4.2.1.1) with input_string to
        //    members.
        members.push(parse_an_item_or_inner_list(lexer)?);

        // 2. Discard any leading OWS characters from input_string.
        lexer.ignore_while(is_ows);

        // 3. If input_string is empty, return members.
        if lexer.is_eof() {
            return Some(members);
        }

        // 4. Consume the first character of input_string; if it is not ",", fail parsing.
        if !lexer.consume_specific(b',') {
            return None;
        }

        // 5. Discard any leading OWS characters from input_string.
        lexer.ignore_while(is_ows);

        // 6. If input_string is empty, there is a trailing comma; fail parsing.
        if lexer.is_eof() {
            return None;
        }
    }

    // 3. No structured data has been found; return members (which is empty).
    Some(members)
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-a-dictionary>
fn parse_a_dictionary(lexer: &mut Lexer<'_>) -> Option<Dictionary> {
    // 1. Let dictionary be an empty, ordered map.
    let mut dictionary = Dictionary::default();

    // 2. While input_string is not empty:
    while !lexer.is_eof() {
        // 1. Let this_key be the result of running Parsing a Key (Section 4.2.3.3) with input_string.
        let this_key = parse_a_key(lexer)?;

        // 2. If the first character of input_string is "=":
        //    1. Consume the first character of input_string.
        //    2. Let member be the result of running Parsing an Item or Inner List (Section 4.2.1.1) with
        //       input_string.
        // 3. Otherwise:
        //    1. Let value be Boolean true.
        //    2. Let parameters be the result of running Parsing Parameters (Section 4.2.3.2) with input_string.
        //    3. Let member be the tuple (value, parameters).
        let member = if lexer.consume_specific(b'=') {
            parse_an_item_or_inner_list(lexer)?
        } else {
            let parameters = parse_parameters(lexer)?;
            ItemOrInnerList::Item(Item {
                bare_item: BareItem::Boolean(true),
                parameters,
            })
        };

        // 4. If dictionary already contains a key this_key (comparing character for character), overwrite its value
        //    with member.
        // 5. Otherwise, append key this_key with value member to dictionary.
        dictionary.set(this_key, member);

        // 6. Discard any leading OWS characters from input_string.
        lexer.ignore_while(is_ows);

        // 7. If input_string is empty, return dictionary.
        if lexer.is_eof() {
            return Some(dictionary);
        }

        // 8. Consume the first character of input_string; if it is not ",", fail parsing.
        if !lexer.consume_specific(b',') {
            return None;
        }

        // 9. Discard any leading OWS characters from input_string.
        lexer.ignore_while(is_ows);

        // 10. If input_string is empty, there is a trailing comma; fail parsing.
        if lexer.is_eof() {
            return None;
        }
    }

    // 3. No structured data has been found; return dictionary (which is empty).
    Some(dictionary)
}

/// <https://www.rfc-editor.org/rfc/rfc9651.html#name-parsing-structured-fields>
fn parse_with<T>(input_bytes: &[u8], parse: impl FnOnce(&mut Lexer<'_>) -> Option<T>) -> Option<T> {
    // 1. Convert input_bytes into an ASCII string input_string; if conversion fails, fail parsing.
    if !input_bytes.is_ascii() {
        return None;
    }
    let mut lexer = Lexer::new(input_bytes);

    // 2. Discard any leading SP characters from input_string.
    lexer.ignore_while(is_sp);

    // 3. If field_type is "list", let output be the result of running Parsing a List (Section 4.2.1) with
    //    input_string.
    // 4. If field_type is "dictionary", let output be the result of running Parsing a Dictionary (Section 4.2.2)
    //    with input_string.
    // 5. If field_type is "item", let output be the result of running Parsing an Item (Section 4.2.3) with
    //    input_string.
    let output = parse(&mut lexer)?;

    // 6. Discard any leading SP characters from input_string.
    lexer.ignore_while(is_sp);

    // 7. If input_string is not empty, fail parsing.
    if !lexer.is_eof() {
        return None;
    }

    // 8. Otherwise, return output.
    Some(output)
}

pub fn parse_list(input_bytes: &[u8]) -> Option<List> {
    parse_with(input_bytes, parse_a_list)
}

pub fn parse_dictionary(input_bytes: &[u8]) -> Option<Dictionary> {
    parse_with(input_bytes, parse_a_dictionary)
}

pub fn parse_item(input_bytes: &[u8]) -> Option<Item> {
    parse_with(input_bytes, parse_an_item)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_bare_item(input: &[u8]) -> BareItem {
        let item = parse_item(input).expect("item should parse");
        assert!(item.parameters.0.is_empty());
        item.bare_item
    }

    #[test]
    fn parses_integers() {
        assert_eq!(parse_bare_item(b"42"), BareItem::Integer(42));
        assert_eq!(parse_bare_item(b"-42"), BareItem::Integer(-42));
        assert_eq!(parse_bare_item(b"0042"), BareItem::Integer(42));
        assert_eq!(
            parse_bare_item(b"999999999999999"),
            BareItem::Integer(999_999_999_999_999)
        );
        assert_eq!(
            parse_bare_item(b"-999999999999999"),
            BareItem::Integer(-999_999_999_999_999)
        );

        assert!(parse_item(b"1000000000000000").is_none());
        assert!(parse_item(b"-").is_none());
        assert!(parse_item(b"-a").is_none());
        assert!(parse_item(b"- 1").is_none());
    }

    #[test]
    fn parses_decimals() {
        assert_eq!(parse_bare_item(b"1.5"), BareItem::Decimal(1.5));
        assert_eq!(parse_bare_item(b"-0.25"), BareItem::Decimal(-0.25));
        assert_eq!(
            parse_bare_item(b"123456789012.125"),
            BareItem::Decimal(123456789012.125)
        );

        assert!(parse_item(b"1234567890123.0").is_none());
        assert!(parse_item(b"1.2345").is_none());
        assert!(parse_item(b"1.").is_none());
        assert!(parse_item(b"1.2.3").is_none());
    }

    #[test]
    fn parses_strings() {
        assert_eq!(parse_bare_item(b"\"foo bar\""), BareItem::String(b"foo bar".to_vec()));
        assert_eq!(parse_bare_item(b"\"\""), BareItem::String(Vec::new()));
        assert_eq!(
            parse_bare_item(b"\"a \\\"quoted\\\" \\\\ string\""),
            BareItem::String(b"a \"quoted\" \\ string".to_vec())
        );

        assert!(parse_item(b"\"foo").is_none());
        assert!(parse_item(b"\"\\a\"").is_none());
        assert!(parse_item(b"\"\\").is_none());
        assert!(parse_item(b"\"foo\tbar\"").is_none());
        assert!(parse_item(b"\"foo\x7f\"").is_none());
    }

    #[test]
    fn parses_tokens() {
        assert_eq!(
            parse_bare_item(b"same-origin"),
            BareItem::Token(b"same-origin".to_vec())
        );
        assert_eq!(parse_bare_item(b"*foo"), BareItem::Token(b"*foo".to_vec()));
        assert_eq!(
            parse_bare_item(b"text/html:x!#$%&'*+-.^_`|~"),
            BareItem::Token(b"text/html:x!#$%&'*+-.^_`|~".to_vec())
        );
        assert_eq!(
            parse_bare_item(b"SAME-ORIGIN"),
            BareItem::Token(b"SAME-ORIGIN".to_vec())
        );

        assert!(parse_item(b"$same-origin").is_none());
        assert!(parse_item(b"same-origin same-origin").is_none());
        assert!(parse_item(b"same(origin").is_none());
    }

    #[test]
    fn parses_byte_sequences() {
        assert_eq!(
            parse_bare_item(b":aGVsbG8=:"),
            BareItem::ByteSequence(b"hello".to_vec())
        );
        assert_eq!(parse_bare_item(b"::"), BareItem::ByteSequence(Vec::new()));

        // Recipients should neither require "=" padding nor reject non-zero pad bits.
        assert_eq!(parse_bare_item(b":aGVsbG8:"), BareItem::ByteSequence(b"hello".to_vec()));
        assert!(parse_item(b":iZ==:").is_some());

        assert!(parse_item(b":aGVsbG8=").is_none());
        assert!(parse_item(b":aGVs bG8=:").is_none());
        assert!(parse_item(b":aGVsbG8_:").is_none());
    }

    #[test]
    fn parses_booleans() {
        assert_eq!(parse_bare_item(b"?1"), BareItem::Boolean(true));
        assert_eq!(parse_bare_item(b"?0"), BareItem::Boolean(false));

        assert!(parse_item(b"?").is_none());
        assert!(parse_item(b"?2").is_none());
        assert!(parse_item(b"?true").is_none());
    }

    #[test]
    fn parses_dates() {
        assert_eq!(parse_bare_item(b"@1659578233"), BareItem::Date(1659578233));
        assert_eq!(parse_bare_item(b"@-1659578233"), BareItem::Date(-1659578233));

        assert!(parse_item(b"@1659578233.12").is_none());
        assert!(parse_item(b"@").is_none());
        assert!(parse_item(b"@foo").is_none());
    }

    #[test]
    fn parses_display_strings() {
        assert_eq!(
            parse_bare_item(b"%\"f%c3%bc%c3%bc\""),
            BareItem::DisplayString("füü".to_string())
        );
        assert_eq!(parse_bare_item(b"%\"\""), BareItem::DisplayString(String::new()));

        assert!(parse_item(b"%\"f%C3%BC\"").is_none());
        assert!(parse_item(b"%\"%c3%28\"").is_none());
        assert!(parse_item(b"%\"%ed%a0%80\"").is_none());
        assert!(parse_item(b"%\"%c3\"").is_none());
        assert!(parse_item(b"%\"%\"").is_none());
        assert!(parse_item(b"%\"foo").is_none());
        assert!(parse_item(b"%foo").is_none());
    }

    #[test]
    fn parses_parameters() {
        let item = parse_item(b"same-origin; report-to=\"endpoint\";a;b=?0;c=1").unwrap();
        assert_eq!(item.bare_item, BareItem::Token(b"same-origin".to_vec()));
        let keys: Vec<&[u8]> = item.parameters.0.iter().map(|(key, _)| key.as_slice()).collect();
        assert_eq!(keys, vec![&b"report-to"[..], b"a", b"b", b"c"]);
        assert_eq!(item.parameters.0[0].1, BareItem::String(b"endpoint".to_vec()));
        assert_eq!(item.parameters.0[1].1, BareItem::Boolean(true));
        assert_eq!(item.parameters.0[2].1, BareItem::Boolean(false));
        assert_eq!(item.parameters.0[3].1, BareItem::Integer(1));

        // A duplicate key overwrites the earlier value, but keeps its position.
        let duplicate = parse_item(b"foo;a=1;b=2;a=3").unwrap();
        let keys: Vec<&[u8]> = duplicate.parameters.0.iter().map(|(key, _)| key.as_slice()).collect();
        assert_eq!(keys, vec![&b"a"[..], b"b"]);
        assert_eq!(duplicate.parameters.0[0].1, BareItem::Integer(3));

        assert!(parse_item(b"same-origin;").is_none());
        assert!(parse_item(b"same-origin;\tfoo=bar").is_none());
        assert!(parse_item(b"same-origin ;foo=bar").is_none());
        assert!(parse_item(b"same-origin;Foo=bar").is_none());
        assert!(parse_item(b"same-origin;foo=(bar)").is_none());
    }

    #[test]
    fn parses_lists() {
        assert!(parse_list(b"").unwrap().is_empty());
        assert!(parse_list(b"   ").unwrap().is_empty());

        let list = parse_list(b"1, \"two\",\t three;x, (a b);y=?1, ()").unwrap();
        assert_eq!(list.len(), 5);

        let ItemOrInnerList::Item(first) = &list[0] else {
            panic!("expected item")
        };
        assert_eq!(first.bare_item, BareItem::Integer(1));
        let ItemOrInnerList::Item(second) = &list[1] else {
            panic!("expected item")
        };
        assert_eq!(second.bare_item, BareItem::String(b"two".to_vec()));
        let ItemOrInnerList::Item(third) = &list[2] else {
            panic!("expected item")
        };
        assert_eq!(third.bare_item, BareItem::Token(b"three".to_vec()));
        assert_eq!(third.parameters.0[0].1, BareItem::Boolean(true));

        let ItemOrInnerList::InnerList(inner) = &list[3] else {
            panic!("expected inner list")
        };
        assert_eq!(inner.items.len(), 2);
        assert_eq!(inner.items[0].bare_item, BareItem::Token(b"a".to_vec()));
        assert_eq!(inner.items[1].bare_item, BareItem::Token(b"b".to_vec()));
        assert_eq!(inner.parameters.0[0].1, BareItem::Boolean(true));

        let ItemOrInnerList::InnerList(empty) = &list[4] else {
            panic!("expected inner list")
        };
        assert!(empty.items.is_empty());

        assert!(parse_list(b"1,").is_none());
        assert!(parse_list(b",1").is_none());
        assert!(parse_list(b"1,,2").is_none());
        assert!(parse_list(b"1 2").is_none());
        assert!(parse_list(b"(a b").is_none());
        assert!(parse_list(b"(a,b)").is_none());
    }

    #[test]
    fn parses_dictionaries() {
        assert!(parse_dictionary(b"").unwrap().0.is_empty());

        let dictionary = parse_dictionary(b"a=1, b, c;x=?0, d=(1 2), *e=\"f\"").unwrap();
        let keys: Vec<&[u8]> = dictionary.0.iter().map(|(key, _)| key.as_slice()).collect();
        assert_eq!(keys, vec![&b"a"[..], b"b", b"c", b"d", b"*e"]);

        let ItemOrInnerList::Item(a) = &dictionary.0[0].1 else {
            panic!("expected item")
        };
        assert_eq!(a.bare_item, BareItem::Integer(1));
        let ItemOrInnerList::Item(b) = &dictionary.0[1].1 else {
            panic!("expected item")
        };
        assert_eq!(b.bare_item, BareItem::Boolean(true));
        let ItemOrInnerList::Item(c) = &dictionary.0[2].1 else {
            panic!("expected item")
        };
        assert_eq!(c.bare_item, BareItem::Boolean(true));
        assert_eq!(c.parameters.0[0].1, BareItem::Boolean(false));
        let ItemOrInnerList::InnerList(d) = &dictionary.0[3].1 else {
            panic!("expected inner list")
        };
        assert_eq!(d.items.len(), 2);
        let ItemOrInnerList::Item(e) = &dictionary.0[4].1 else {
            panic!("expected item")
        };
        assert_eq!(e.bare_item, BareItem::String(b"f".to_vec()));

        // A duplicate key overwrites the earlier member, but keeps its position.
        let duplicate = parse_dictionary(b"a=1, b=2, a=3").unwrap();
        let keys: Vec<&[u8]> = duplicate.0.iter().map(|(key, _)| key.as_slice()).collect();
        assert_eq!(keys, vec![&b"a"[..], b"b"]);
        let ItemOrInnerList::Item(a) = &duplicate.0[0].1 else {
            panic!("expected item")
        };
        assert_eq!(a.bare_item, BareItem::Integer(3));

        assert!(parse_dictionary(b"a=1,").is_none());
        assert!(parse_dictionary(b"A=1").is_none());
        assert!(parse_dictionary(b"a = 1").is_none());
        assert!(parse_dictionary(b"a=1 b=2").is_none());
    }

    #[test]
    fn parses_field_values() {
        assert_eq!(
            parse_bare_item(b"  same-origin  "),
            BareItem::Token(b"same-origin".to_vec())
        );

        assert!(parse_item(b"").is_none());
        assert!(parse_item(b"\tsame-origin").is_none());
        assert!(parse_item(b"same-origin\t").is_none());
        assert!(parse_item(b"same-origin, same-origin").is_none());
        assert!(parse_item(b"\"f\xc3\xbc\"").is_none());
        assert!(parse_list(b"a, b\xff").is_none());
    }
}
