/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

//! NavigatorUAData, https://wicg.github.io/ua-client-hints/#interface
//!
//! The low-entropy brands, mobile flag and platform follow the User-Agent string, so that they agree with the
//! `Sec-CH-UA`, `Sec-CH-UA-Mobile` and `Sec-CH-UA-Platform` request headers of LibFetch.

use ak::Utf16String;
use libjs_rust::api::{Gc, Must, Object, Realm, ThrowCompletionOr, Trace, Value, Vm};

use crate::bindings::WebIdlResult;
use crate::bindings::conversions::frozen_array_to_js;
#[cfg(web_idl_bindings)]
use crate::bindings::conversions::{ToJs, sequence_to_js};
use crate::bindings::environment_settings_object::relevant_settings_object;
use crate::bindings::interface::{Ref, Wrappable, allocate};
use crate::bindings::setlike::WorldEntries;
use crate::bindings::world::{BrandedCallContext, StoredPromise, with_call_context};
use crate::html::navigator_mixins;

/// The dictionary NavigatorUABrandVersion of HTML/NavigatorUAData.idl.
#[derive(Clone)]
pub(crate) struct NavigatorUABrandVersion {
    pub(crate) brand: Option<Utf16String>,
    pub(crate) version: Option<Utf16String>,
}

/// The dictionary UADataValues of HTML/NavigatorUAData.idl.
pub(crate) struct UADataValues {
    pub(crate) brands: Option<Vec<NavigatorUABrandVersion>>,
    pub(crate) mobile: Option<bool>,
    pub(crate) platform: Option<Utf16String>,
    pub(crate) full_version_list: Option<Vec<NavigatorUABrandVersion>>,
    pub(crate) architecture: Option<Utf16String>,
    pub(crate) bitness: Option<Utf16String>,
    pub(crate) form_factors: Option<Vec<Utf16String>>,
    pub(crate) model: Option<Utf16String>,
    pub(crate) platform_version: Option<Utf16String>,
    pub(crate) ua_full_version: Option<Utf16String>,
    pub(crate) wow64: Option<bool>,
}

/// The characters of the GREASE brand name, in the order of Blink GetGreasedUserAgentBrandVersion.
const GREASE_CHARS: [&str; 11] = [" ", "(", ":", "-", ".", "/", ")", ";", "=", "?", "_"];
const GREASE_VERSIONS: [&str; 3] = ["8", "99", "24"];
const CHROME_MAJOR_VERSION: u32 = 159;
const CHROME_FULL_VERSION: &str = "159.0.8154.110";

#[derive(Clone, Copy)]
struct UserAgentFacts {
    chrome_major: Option<u32>,
    mobile: bool,
    platform: &'static str,
}

#[derive(Trace)]
pub(crate) struct NavigatorUAData {
    /// The frozen brands array of each wrapper world, which [SameObject] returns again.
    brands_arrays: WorldEntries<Object>,
}

impl Wrappable for NavigatorUAData {}

impl NavigatorUAData {
    pub(crate) fn create(vm: &Vm, _realm: Gc<Realm>) -> Ref<Self> {
        allocate(vm, |_| Self {
            brands_arrays: WorldEntries::default(),
        })
    }

    fn facts(cx: &BrandedCallContext<'_>) -> UserAgentFacts {
        let settings = relevant_settings_object(cx.realm().global_object());
        let user_agent = navigator_mixins::environment_default_user_agent_value(&settings);
        let user_agent = String::from_utf8_lossy(&user_agent);
        let platform = if user_agent.contains("Android") {
            "Android"
        } else if user_agent.contains("iPhone") || user_agent.contains("iPad") {
            "iOS"
        } else if user_agent.contains("Macintosh") {
            "macOS"
        } else if user_agent.contains("Windows") {
            "Windows"
        } else if user_agent.contains("X11") || user_agent.contains("Linux") {
            "Linux"
        } else {
            "Unknown"
        };
        UserAgentFacts {
            chrome_major: product_major_version(&user_agent, "Chrome/"),
            mobile: user_agent.contains("Mobile"),
            platform,
        }
    }

    // https://wicg.github.io/ua-client-hints/#dom-navigatoruadata-brands
    pub(crate) fn brands(&self, cx: &BrandedCallContext<'_>) -> WebIdlResult<Value> {
        let array = self.brands_arrays.get_or_create(cx, || {
            let brands = brand_versions(Self::facts(cx));
            let array = brand_versions_to_js(cx, brands);
            frozen_array_to_js(cx, array).must().as_object()
        });
        Ok(Value::from_object(array))
    }

    // https://wicg.github.io/ua-client-hints/#dom-navigatoruadata-mobile
    pub(crate) fn mobile(&self, cx: &BrandedCallContext<'_>) -> WebIdlResult<bool> {
        Ok(Self::facts(cx).mobile)
    }

    // https://wicg.github.io/ua-client-hints/#dom-navigatoruadata-platform
    pub(crate) fn platform(&self, cx: &BrandedCallContext<'_>) -> WebIdlResult<Utf16String> {
        Ok(Utf16String::from_ascii(Self::facts(cx).platform.as_bytes()))
    }

    // https://wicg.github.io/ua-client-hints/#dom-navigatoruadata-gethighentropyvalues
    pub(crate) fn get_high_entropy_values(
        &self,
        cx: &BrandedCallContext<'_>,
        promise: StoredPromise,
        hints: Vec<Utf16String>,
    ) -> WebIdlResult<()> {
        let facts = Self::facts(cx);
        let mut values = UADataValues {
            brands: Some(brand_versions(facts)),
            mobile: Some(facts.mobile),
            platform: Some(Utf16String::from_ascii(facts.platform.as_bytes())),
            full_version_list: None,
            architecture: None,
            bitness: None,
            form_factors: None,
            model: None,
            platform_version: None,
            ua_full_version: None,
            wow64: None,
        };

        let (architecture, bitness) = architecture_and_bitness();
        let platform_version = navigator_mixins::platform_version();
        let full_version = chrome_full_version(facts);

        for hint in hints {
            if hint == "architecture" {
                values.architecture = Some(Utf16String::from_ascii(architecture.as_bytes()));
            } else if hint == "bitness" {
                values.bitness = Some(Utf16String::from_ascii(bitness.as_bytes()));
            } else if hint == "formFactors" {
                let form_factor = if facts.mobile { "Mobile" } else { "Desktop" };
                values.form_factors = Some(vec![Utf16String::from_ascii(form_factor.as_bytes())]);
            } else if hint == "fullVersionList" {
                values.full_version_list = Some(full_version_list(facts));
            } else if hint == "model" {
                values.model = Some(Utf16String::default());
            } else if hint == "platformVersion" {
                values.platform_version = Some(Utf16String::from_utf8(&platform_version));
            } else if hint == "uaFullVersion" {
                values.ua_full_version = Some(Utf16String::from_utf8(&full_version));
            } else if hint == "wow64" {
                values.wow64 = Some(false);
            }
        }

        let vm = cx.vm();
        let value = with_call_context(vm, promise.realm(), |cx| ua_data_values_to_js(cx, values));
        promise.resolve(vm, value);
        Ok(())
    }
}

fn product_major_version(user_agent: &str, product: &str) -> Option<u32> {
    let start = user_agent.find(product)? + product.len();
    let digits: String = user_agent[start..]
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse().ok()
}

fn greased_brand(major: u32) -> Utf16String {
    let seed = major as usize;
    let brand = format!(
        "Not{}A{}Brand",
        GREASE_CHARS[seed % GREASE_CHARS.len()],
        GREASE_CHARS[(seed + 1) % GREASE_CHARS.len()]
    );
    Utf16String::from_utf8(&brand)
}

fn greased_version(major: u32) -> &'static str {
    GREASE_VERSIONS[major as usize % GREASE_VERSIONS.len()]
}

fn greased_brand_version(major: u32) -> NavigatorUABrandVersion {
    NavigatorUABrandVersion {
        brand: Some(greased_brand(major)),
        version: Some(Utf16String::from_ascii(greased_version(major).as_bytes())),
    }
}

/// The indices in which Blink GetRandomOrder/ShuffleBrandList places the brand list of the major version.
fn brand_list_order(major: u32, size: usize) -> Vec<usize> {
    const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let seed = major as usize;
    let order: Vec<usize> = if size == 2 {
        vec![seed % size, (seed + 1) % size]
    } else {
        ORDERS[seed % ORDERS.len()].to_vec()
    };
    let mut indices = vec![0; size];
    for (slot, index) in order.into_iter().enumerate() {
        indices[index] = slot;
    }
    indices
}

fn brand_versions(facts: UserAgentFacts) -> Vec<NavigatorUABrandVersion> {
    let Some(major) = facts.chrome_major else {
        return Vec::new();
    };
    let version = Utf16String::from_utf8(&major.to_string());
    let list = vec![
        greased_brand_version(major),
        NavigatorUABrandVersion {
            brand: Some(Utf16String::from_ascii(b"Chromium")),
            version: Some(version.clone()),
        },
        NavigatorUABrandVersion {
            brand: Some(Utf16String::from_ascii(b"Google Chrome")),
            version: Some(version),
        },
    ];
    brand_list_order(major, list.len())
        .into_iter()
        .map(|index| list[index].clone())
        .collect()
}

fn full_version_list(facts: UserAgentFacts) -> Vec<NavigatorUABrandVersion> {
    let Some(major) = facts.chrome_major else {
        return Vec::new();
    };
    let full_version = Utf16String::from_utf8(&chrome_full_version(facts));
    let grease_version = Utf16String::from_utf8(&format!("{}.0.0.0", greased_version(major)));
    let list = vec![
        NavigatorUABrandVersion {
            brand: Some(greased_brand(major)),
            version: Some(grease_version),
        },
        NavigatorUABrandVersion {
            brand: Some(Utf16String::from_ascii(b"Chromium")),
            version: Some(full_version.clone()),
        },
        NavigatorUABrandVersion {
            brand: Some(Utf16String::from_ascii(b"Google Chrome")),
            version: Some(full_version),
        },
    ];
    brand_list_order(major, list.len())
        .into_iter()
        .map(|index| list[index].clone())
        .collect()
}

fn architecture_and_bitness() -> (&'static str, &'static str) {
    #[cfg(target_arch = "x86_64")]
    {
        ("x86", "64")
    }
    #[cfg(target_arch = "aarch64")]
    {
        ("arm", "64")
    }
    #[cfg(target_arch = "x86")]
    {
        ("x86", "32")
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "x86")))]
    {
        ("", "")
    }
}

fn chrome_full_version(facts: UserAgentFacts) -> String {
    match facts.chrome_major {
        Some(major) if major == CHROME_MAJOR_VERSION => CHROME_FULL_VERSION.to_string(),
        Some(major) => format!("{major}.0.0.0"),
        None => String::new(),
    }
}

fn brand_versions_to_js(cx: &BrandedCallContext<'_>, brands: Vec<NavigatorUABrandVersion>) -> ThrowCompletionOr<Value> {
    #[cfg(web_idl_bindings)]
    return sequence_to_js(cx, brands, |brand| ToJs::to_js(brand, cx));
    #[cfg(not(web_idl_bindings))]
    {
        let _ = (cx, brands);
        unreachable!("converting brand versions requires the generated bindings")
    }
}

fn ua_data_values_to_js(cx: &BrandedCallContext<'_>, values: UADataValues) -> Value {
    #[cfg(web_idl_bindings)]
    return ToJs::to_js(values, cx).expect("UA data values convert to a JS value");
    #[cfg(not(web_idl_bindings))]
    {
        let _ = (cx, values);
        unreachable!("converting UA data values requires the generated bindings")
    }
}
