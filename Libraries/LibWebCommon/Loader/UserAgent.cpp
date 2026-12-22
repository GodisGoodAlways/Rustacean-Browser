/*
 * Copyright (c) 2026-present, the Rustacean developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibWebCommon/Loader/UserAgent.h>

#if defined(AK_OS_WINDOWS)
#    include <AK/Windows.h>
#endif

namespace Web {

ByteString chrome_platform_version_for_client_hints()
{
#if defined(AK_OS_WINDOWS)
    // Chrome reports the Windows platform version as the UniversalApiContract version from the registry, not the
    // Windows version number. For example, Windows 11 24H2/25H2 with contract version 19 reports "19.0.0".
    HKEY key = nullptr;
    if (RegOpenKeyExW(HKEY_LOCAL_MACHINE, L"SOFTWARE\\Microsoft\\WindowsRuntime\\WellKnownContracts", 0, KEY_QUERY_VALUE | KEY_WOW64_64KEY, &key) == ERROR_SUCCESS) {
        DWORD value = 0;
        DWORD size = sizeof(value);
        DWORD type = 0;
        auto result = RegQueryValueExW(key, L"Windows.Foundation.UniversalApiContract", nullptr, &type, reinterpret_cast<BYTE*>(&value), &size);
        RegCloseKey(key);
        if (result == ERROR_SUCCESS && type == REG_DWORD && size == sizeof(value))
            return ByteString::formatted("{}.{}.0", HIWORD(value), LOWORD(value));
    }

    // Chromium uses the highest UniversalApiContract version it knows when the registry read fails.
    return ByteString { "19.0.0"sv };
#elif defined(AK_OS_MACOS)
    return ByteString { "10.15.7"sv };
#elif defined(AK_OS_ANDROID)
    return ByteString { "10"sv };
#elif defined(AK_OS_IOS)
    return ByteString { "27.3"sv };
#elif defined(AK_OS_LINUX)
    return ByteString { "6.1.0"sv };
#else
    return {};
#endif
}

}
