/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! The parsing of Permissions Policy directives and the feature tables of the supported features.

pub mod ffi;

/// https://w3c.github.io/webappsec-permissions-policy/#policy-controlled-feature
/// NB: The variant values match `PolicyControlledFeature` in `PermissionsPolicy.h`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyControlledFeature {
    Autoplay = 0,
    Camera = 1,
    CrossOriginIsolated = 2,
    DisplayCapture = 3,
    EncryptedMedia = 4,
    FocusWithoutUserActivation = 5,
    Fullscreen = 6,
    Gamepad = 7,
    Geolocation = 8,
    Microphone = 9,
    PictureInPicture = 10,
    PublickeyCredentialsCreate = 11,
    PublickeyCredentialsGet = 12,
    WindowManagement = 13,
}

impl PolicyControlledFeature {
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0 => Self::Autoplay,
            1 => Self::Camera,
            2 => Self::CrossOriginIsolated,
            3 => Self::DisplayCapture,
            4 => Self::EncryptedMedia,
            5 => Self::FocusWithoutUserActivation,
            6 => Self::Fullscreen,
            7 => Self::Gamepad,
            8 => Self::Geolocation,
            9 => Self::Microphone,
            10 => Self::PictureInPicture,
            11 => Self::PublickeyCredentialsCreate,
            12 => Self::PublickeyCredentialsGet,
            13 => Self::WindowManagement,
            _ => return None,
        })
    }

    pub fn token(self) -> &'static str {
        match self {
            Self::Autoplay => "autoplay",
            Self::Camera => "camera",
            Self::CrossOriginIsolated => "cross-origin-isolated",
            Self::DisplayCapture => "display-capture",
            Self::EncryptedMedia => "encrypted-media",
            Self::FocusWithoutUserActivation => "focus-without-user-activation",
            Self::Fullscreen => "fullscreen",
            Self::Gamepad => "gamepad",
            Self::Geolocation => "geolocation",
            Self::Microphone => "microphone",
            Self::PictureInPicture => "picture-in-picture",
            Self::PublickeyCredentialsCreate => "publickey-credentials-create",
            Self::PublickeyCredentialsGet => "publickey-credentials-get",
            Self::WindowManagement => "window-management",
        }
    }

    pub fn from_token(token: &[u8]) -> Option<Self> {
        (0..=Self::WindowManagement as u8)
            .filter_map(Self::from_u8)
            .find(|feature| feature.token().as_bytes() == token)
    }

    /// https://w3c.github.io/webappsec-permissions-policy/#default-allowlist
    pub fn default_allowlist(self) -> DefaultAllowlist {
        match self {
            Self::Autoplay
            | Self::Camera
            | Self::CrossOriginIsolated
            | Self::DisplayCapture
            | Self::EncryptedMedia
            | Self::Fullscreen
            | Self::Geolocation
            | Self::Microphone
            | Self::PublickeyCredentialsCreate
            | Self::PublickeyCredentialsGet
            | Self::WindowManagement => DefaultAllowlist::Self_,
            // AD-HOC: Allow cross-origin script focus as in Chromium and Firefox; the specification's default is
            //         "self".
            Self::FocusWithoutUserActivation | Self::Gamepad | Self::PictureInPicture => DefaultAllowlist::Star,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultAllowlist {
    Star = 0,
    Self_ = 1,
}

/// One directive that the parser makes from a serialized policy. Each expression is a range of the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectiveEntry {
    pub feature: PolicyControlledFeature,
    pub is_the_special_value_star: bool,
    pub self_origin: bool,
    pub src_origin: bool,
    pub expressions: Vec<core::ops::Range<usize>>,
}

fn is_ascii_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

/// https://w3c.github.io/webappsec-permissions-policy/#algo-parse-policy-directive
///
/// `has_target_origin` tells whether a target origin was given.
pub fn parse_policy_directive(value: &[u8], has_target_origin: bool) -> Vec<DirectiveEntry> {
    let mut entries = Vec::new();
    let mut declaration_start = 0;
    loop {
        let declaration_end = value[declaration_start..]
            .iter()
            .position(|&byte| byte == b';')
            .map_or(value.len(), |offset| declaration_start + offset);

        // 1. Let tokens be the result of splitting serialized-declaration on ASCII whitespace.
        let mut tokens: Vec<(usize, usize)> = Vec::new();
        let mut index = declaration_start;
        while index < declaration_end {
            while index < declaration_end && is_ascii_space(value[index]) {
                index += 1;
            }
            let token_start = index;
            while index < declaration_end && !is_ascii_space(value[index]) {
                index += 1;
            }
            if index > token_start {
                tokens.push((token_start, index - token_start));
            }
        }

        // 2. If tokens is not empty, let feature-name be the first element of tokens.
        if let Some(&(feature_offset, feature_length)) = tokens.first() {
            let feature_name = &value[feature_offset..feature_offset + feature_length];

            // 3. If feature-name identifies a recognized policy-controlled feature, make its allowlist.
            if let Some(feature) = PolicyControlledFeature::from_token(feature_name) {
                // 4. Let targetlist be the remaining elements, if any, of tokens.
                let targetlist = &tokens[1..];

                // 5. If any element of targetlist is the string "*", set allowlist to the special value *.
                if targetlist
                    .iter()
                    .any(|&(offset, length)| &value[offset..offset + length] == b"*")
                {
                    entries.push(DirectiveEntry {
                        feature,
                        is_the_special_value_star: true,
                        self_origin: false,
                        src_origin: false,
                        expressions: Vec::new(),
                    });
                } else {
                    let mut self_origin = false;
                    let mut src_origin = targetlist.is_empty() && has_target_origin;
                    let mut expressions = Vec::new();

                    // 6. Otherwise, for each element in targetlist:
                    for &(offset, length) in targetlist {
                        let element = &value[offset..offset + length];

                        // 1. If element is an ASCII case-insensitive match for "'self'", set self-origin.
                        if element.eq_ignore_ascii_case(b"'self'") {
                            self_origin = true;
                        }
                        // 2. If target origin is given, and element is an ASCII case-insensitive match for
                        //    "'src'", set src-origin.
                        else if has_target_origin && element.eq_ignore_ascii_case(b"'src'") {
                            src_origin = true;
                        }
                        // 3. Otherwise, remember the element for the URL parser.
                        else {
                            expressions.push(offset..offset + length);
                        }
                    }

                    entries.push(DirectiveEntry {
                        feature,
                        is_the_special_value_star: false,
                        self_origin,
                        src_origin,
                        expressions,
                    });
                }
            }
        }

        if declaration_end == value.len() {
            break;
        }
        declaration_start = declaration_end + 1;
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(value: &str, feature: PolicyControlledFeature, has_target_origin: bool) -> Option<DirectiveEntry> {
        parse_policy_directive(value.as_bytes(), has_target_origin)
            .into_iter()
            .find(|entry| entry.feature == feature)
    }

    fn expressions<'a>(value: &'a str, entry: &DirectiveEntry) -> Vec<&'a str> {
        entry
            .expressions
            .iter()
            .map(|range| &value[range.start..range.end])
            .collect()
    }

    #[test]
    fn feature_tokens_and_default_allowlists() {
        for value in 0..=PolicyControlledFeature::WindowManagement as u8 {
            let feature = PolicyControlledFeature::from_u8(value).unwrap();
            assert_eq!(
                PolicyControlledFeature::from_token(feature.token().as_bytes()),
                Some(feature)
            );
        }
        assert_eq!(
            PolicyControlledFeature::from_token(b"camera"),
            Some(PolicyControlledFeature::Camera)
        );
        assert_eq!(PolicyControlledFeature::from_token(b"Camera"), None);
        assert_eq!(PolicyControlledFeature::from_token(b"unknown"), None);
        assert_eq!(
            PolicyControlledFeature::Camera.default_allowlist(),
            DefaultAllowlist::Self_
        );
        assert_eq!(
            PolicyControlledFeature::Gamepad.default_allowlist(),
            DefaultAllowlist::Star
        );
    }

    #[test]
    fn parses_directives_and_targetlists() {
        let value = "microphone https://child.example; camera 'self'; unknown *; fullscreen *";
        let entries = parse_policy_directive(value.as_bytes(), true);
        assert_eq!(entries.len(), 3);

        let microphone = &entries[0];
        assert_eq!(microphone.feature, PolicyControlledFeature::Microphone);
        assert!(!microphone.is_the_special_value_star);
        assert!(!microphone.self_origin);
        assert!(!microphone.src_origin);
        assert_eq!(expressions(value, microphone), vec!["https://child.example"]);

        let camera = &entries[1];
        assert_eq!(camera.feature, PolicyControlledFeature::Camera);
        assert!(camera.self_origin);
        assert!(!camera.src_origin);

        let fullscreen = &entries[2];
        assert_eq!(fullscreen.feature, PolicyControlledFeature::Fullscreen);
        assert!(fullscreen.is_the_special_value_star);
        assert!(!fullscreen.self_origin);
        assert!(fullscreen.expressions.is_empty());
    }

    #[test]
    fn parses_empty_and_src_targetlists() {
        let without_target = parse_policy_directive(b"microphone", false);
        assert_eq!(without_target.len(), 1);
        assert!(!without_target[0].src_origin);

        let with_target = parse_policy_directive(b"microphone", true);
        assert_eq!(with_target.len(), 1);
        assert!(with_target[0].src_origin);
        assert!(!with_target[0].self_origin);

        let explicit_src = entry(
            "microphone 'SRC' https://a.example",
            PolicyControlledFeature::Microphone,
            true,
        )
        .unwrap();
        assert!(explicit_src.src_origin);
        assert_eq!(explicit_src.expressions.len(), 1);

        let no_target_src = entry("microphone 'src'", PolicyControlledFeature::Microphone, false).unwrap();
        assert!(!no_target_src.src_origin);
        assert_eq!(no_target_src.expressions.len(), 1);
    }

    #[test]
    fn splits_on_semicolons_and_ascii_space() {
        let value = " ; camera\t'self'\r\n https://a.example ; ; microphone  'none' ";
        let entries = parse_policy_directive(value.as_bytes(), false);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].feature, PolicyControlledFeature::Camera);
        assert!(entries[0].self_origin);
        assert_eq!(expressions(value, &entries[0]), vec!["https://a.example"]);
        assert_eq!(entries[1].feature, PolicyControlledFeature::Microphone);
        assert_eq!(expressions(value, &entries[1]), vec!["'none'"]);
    }
}
