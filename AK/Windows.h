/*
 * Copyright (c) 2024, stasoid <stasoid@yahoo.com>
 * Copyright (c) 2025, ayeteadoe <ayeteadoe@gmail.com>
 * Copyright (c) 2025, Ryszard Goc <ryszardgoc@gmail.com>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// This header should be included only in cpp files.
// It should be included after all other files and should be separated from them by a non-#include line to prevent clang-format from changing header order.

#pragma once

#include <AK/Assertions.h>
#include <AK/ByteString.h>
#include <AK/Diagnostics.h>
#include <AK/Error.h>
#include <AK/Platform.h>
#include <AK/Utf16View.h>
#include <AK/Vector.h>

#ifdef AK_OS_WINDOWS
#    define timeval dummy_timeval
#    include <ntstatus.h>
#    include <winsock2.h>
#    include <winternl.h>

extern "C" {
// NOTE: These are documented here: https://learn.microsoft.com/en-us/windows/win32/devnotes/-win32-misclowlevelclientsupport
// If the function signature changes, we should catch it with GetProcAddress failing in most cases.
// None of these are marked deprecated and they seem to be used internally in the kernel.

NTAPI NTSTATUS NtAssociateWaitCompletionPacket(
    _In_ HANDLE WaitCompletionPacketHandle,
    _In_ HANDLE IoCompletionHandle,
    _In_ HANDLE TargetObjectHandle,
    _In_opt_ PVOID KeyContext,
    _In_opt_ PVOID ApcContext,
    _In_ NTSTATUS IoStatus,
    _In_ ULONG_PTR IoStatusInformation,
    _Out_opt_ PBOOLEAN AlreadySignaled);

NTAPI NTSTATUS NtCancelWaitCompletionPacket(
    _In_ HANDLE WaitCompletionPacketHandle,
    _In_ BOOLEAN RemoveSignaledPacket);

NTAPI NTSTATUS NtCreateWaitCompletionPacket(
    _Out_ PHANDLE WaitCompletionPacketHandle,
    _In_ ACCESS_MASK DesiredAccess,
    _In_opt_ POBJECT_ATTRIBUTES ObjectAttributes);

// https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/nf-ntifs-ntqueryinformationfile
NTAPI NTSTATUS NtQueryInformationFile(
    _In_ HANDLE FileHandle,
    _Out_ PIO_STATUS_BLOCK IoStatusBlock,
    _Out_ PVOID FileInformation,
    _In_ ULONG Length,
    // winternl.h's FILE_INFORMATION_CLASS lacks most of the classes, so the class is taken as its value.
    _In_ ULONG FileInformationClass);

// https://learn.microsoft.com/en-us/windows/win32/seccng/processprng
BOOL WINAPI ProcessPrng(PBYTE pbData, SIZE_T cbData);

NTAPI BOOLEAN RtlDllShutdownInProgress();
}

using PFN_NtCreateWaitCompletionPacket = decltype(&NtCreateWaitCompletionPacket);
using PFN_NtCancelWaitCompletionPacket = decltype(&NtCancelWaitCompletionPacket);
using PFN_NtAssociateWaitCompletionPacket = decltype(&NtAssociateWaitCompletionPacket);
using PFN_NtCreateFile = decltype(&NtCreateFile);
using PFN_NtQueryInformationFile = decltype(&NtQueryInformationFile);
using PFN_ProcessPrng = decltype(&ProcessPrng);

inline struct SystemApi {
    PFN_NtAssociateWaitCompletionPacket NtAssociateWaitCompletionPacket = NULL;
    PFN_NtCancelWaitCompletionPacket NtCancelWaitCompletionPacket = NULL;
    PFN_NtCreateWaitCompletionPacket NtCreateWaitCompletionPacket = NULL;
    PFN_NtCreateFile NtCreateFile = NULL;
    PFN_NtQueryInformationFile NtQueryInformationFile = NULL;
    PFN_ProcessPrng ProcessPrng = NULL;

    SystemApi()
    {
        HMODULE hBcryptprimitives = LoadLibraryW(L"bcryptprimitives.dll");
        HMODULE hNtdll = GetModuleHandleW(L"ntdll.dll");
        VERIFY(hBcryptprimitives);
        VERIFY(hNtdll);
        AK_IGNORE_DIAGNOSTIC("-Wcast-function-type-mismatch",
            NtAssociateWaitCompletionPacket = (PFN_NtAssociateWaitCompletionPacket)GetProcAddress(hNtdll, "NtAssociateWaitCompletionPacket");
            NtCancelWaitCompletionPacket = (PFN_NtCancelWaitCompletionPacket)GetProcAddress(hNtdll, "NtCancelWaitCompletionPacket");
            NtCreateWaitCompletionPacket = (PFN_NtCreateWaitCompletionPacket)GetProcAddress(hNtdll, "NtCreateWaitCompletionPacket");
            NtCreateFile = (PFN_NtCreateFile)GetProcAddress(hNtdll, "NtCreateFile");
            NtQueryInformationFile = (PFN_NtQueryInformationFile)GetProcAddress(hNtdll, "NtQueryInformationFile");
            ProcessPrng = (PFN_ProcessPrng)GetProcAddress(hBcryptprimitives, "ProcessPrng");)
        VERIFY(NtAssociateWaitCompletionPacket);
        VERIFY(NtCancelWaitCompletionPacket);
        VERIFY(NtCreateWaitCompletionPacket);
        VERIFY(NtCreateFile);
        VERIFY(NtQueryInformationFile);
        VERIFY(ProcessPrng);
    }
} g_system;

#    undef timeval
#    undef IN
#    pragma comment(lib, "ws2_32.lib")
#    include <io.h>
#    include <stdlib.h>

// Converts UTF-8 text to a null-terminated UTF-16 string for use with wide-char Win32 APIs.
inline ErrorOr<Vector<wchar_t>> to_wide_string(StringView utf8)
{
    int length = 0;
    if (!utf8.is_empty()) {
        length = MultiByteToWideChar(CP_UTF8, 0, utf8.characters_without_null_termination(), static_cast<int>(utf8.length()), nullptr, 0);
        if (length == 0)
            return Error::from_windows_error();
    }

    Vector<wchar_t> result;
    TRY(result.try_resize(length + 1));
    if (length > 0)
        MultiByteToWideChar(CP_UTF8, 0, utf8.characters_without_null_termination(), static_cast<int>(utf8.length()), result.data(), length);
    return result;
}

// Adds the prefix that makes Win32 take an absolute path literally, so that the system does not refuse it for its
// length. The path is on a drive ("C:\\...") or on a share ("\\\\server\\share\\..."). The result has no terminator.
inline ErrorOr<Vector<wchar_t>> to_literal_wide_path(Vector<wchar_t> const& absolute_path)
{
    Vector<wchar_t> literal_path;
    if (absolute_path.size() >= 2 && absolute_path[0] == L'\\' && absolute_path[1] == L'\\') {
        TRY(literal_path.try_append(L"\\\\?\\UNC\\", 8));
        TRY(literal_path.try_append(absolute_path.data() + 2, absolute_path.size() - 2));
    } else {
        TRY(literal_path.try_append(L"\\\\?\\", 4));
        TRY(literal_path.try_append(absolute_path.data(), absolute_path.size()));
    }
    return literal_path;
}

// Converts UTF-8 text to a null-terminated UTF-16 path for a Win32 file API. A path that is longer than
// `maximum_unprefixed_length` characters is made absolute and given the prefix that makes Win32 take it literally,
// so that the system does not refuse it for its length.
inline ErrorOr<Vector<wchar_t>> to_wide_path(StringView utf8, size_t maximum_unprefixed_length = MAX_PATH - 1)
{
    auto wide_path = TRY(to_wide_string(utf8));
    if (wide_path.size() - 1 <= maximum_unprefixed_length)
        return wide_path;

    if (wide_path.size() >= 4 && wide_path[0] == L'\\' && wide_path[1] == L'\\' && (wide_path[2] == L'?' || wide_path[2] == L'.') && wide_path[3] == L'\\')
        return wide_path;

    // Resolve the path so that it is absolute and has the separators that a literal path needs.
    Vector<wchar_t> absolute_path;
    TRY(absolute_path.try_resize(wide_path.size()));
    for (;;) {
        auto length = GetFullPathNameW(wide_path.data(), static_cast<DWORD>(absolute_path.size()), absolute_path.data(), nullptr);
        if (length == 0)
            return Error::from_windows_error();
        if (length < absolute_path.size()) {
            absolute_path.shrink(length);
            break;
        }
        TRY(absolute_path.try_resize(length));
    }

    auto literal_path = TRY(to_literal_wide_path(absolute_path));
    TRY(literal_path.try_append(L'\0'));
    return literal_path;
}

// The path as UTF-8 text that makes Win32 take it literally, for an API that takes a UTF-8 path and passes it to
// Win32, such as SQLite.
inline ErrorOr<ByteString> to_literal_utf8_path(StringView utf8, size_t maximum_unprefixed_length = MAX_PATH - 1)
{
    auto wide_path = TRY(to_wide_path(utf8, maximum_unprefixed_length));
    if (wide_path.size() - 1 <= maximum_unprefixed_length)
        return ByteString { utf8 };
    Utf16View view { reinterpret_cast<char16_t const*>(wide_path.data()), wide_path.size() - 1 };
    return view.to_byte_string();
}

// Cached SYSTEM_INFO::dwAllocationGranularity — the required alignment for MapViewOfFile offsets.
inline size_t system_allocation_granularity()
{
    static size_t granularity = [] {
        SYSTEM_INFO system_info {};
        GetSystemInfo(&system_info);
        return static_cast<size_t>(system_info.dwAllocationGranularity);
    }();
    return granularity;
}

inline void initiate_wsa()
{
    WSADATA wsa;
    WORD version = MAKEWORD(2, 2);
    int rc = WSAStartup(version, &wsa);
    VERIFY(rc == 0 && wsa.wVersion == version);
}

inline void terminate_wsa()
{
    int rc = WSACleanup();
    VERIFY(rc == 0);
}

static void invalid_parameter_handler(wchar_t const*, wchar_t const*, wchar_t const*, unsigned int, uintptr_t)
{
}

inline void override_crt_invalid_parameter_handler()
{
    // Make _get_osfhandle return -1 instead of crashing on invalid fd in release (debug still __debugbreak's)
    _set_invalid_parameter_handler(invalid_parameter_handler);
}

inline UINT& saved_console_output_code_page()
{
    static UINT code_page = 0;
    return code_page;
}

inline void use_utf8_console_output()
{
    // All Ladybird output is UTF-8; make consoles interpret it as such. The code page is a property of the console
    // itself and outlives this process, so the original one is restored in windows_shutdown(). Save it only once:
    // this runs both from AK/Format.cpp's static initializer and from windows_init(), and a later run would
    // overwrite the saved value with the already-switched CP_UTF8.
    if (saved_console_output_code_page() == 0)
        saved_console_output_code_page() = GetConsoleOutputCP();
    if (saved_console_output_code_page() != 0)
        SetConsoleOutputCP(CP_UTF8);
}

inline void windows_init()
{
    initiate_wsa();
    override_crt_invalid_parameter_handler();
    use_utf8_console_output();
}

inline void windows_shutdown()
{
    if (saved_console_output_code_page() != 0 && saved_console_output_code_page() != CP_UTF8)
        SetConsoleOutputCP(saved_console_output_code_page());
    terminate_wsa();
}
#endif
