# Rustacean Windows PGO build

This page describes the profile-guided optimization (PGO) build of the Windows desktop engine.
The PGO build script `rustacean-pgo-build.bat` is in this repository, in the `ladybird-fork` root.
The other desktop helpers are in the workspace root, one level above `ladybird-fork`.

## Files and folders

- `Build/release` - normal (non-PGO) shared build. Keep it as the reference build.
- `Build/pgo-profile/rustacean.profdata` - merged profile. It was recorded from the Google sign-in page,
  the eBay search results page and example.com. It holds counters for C++ code (LibWeb, LibWebView, ...) and Rust
  code (libweb_rust, ...).
- `Build/pgo-use` - static PGO build. Clang and rustc compile it with `-fprofile-use` and `-Cprofile-use`
  from that profile.

Keep `Build/pgo-profile/rustacean.profdata`. The build scripts use it to keep the PGO engine installed.
The profile file is not versioned; only the scripts and this page are.

## Scripts

Run the scripts from any folder. They set up the Visual Studio x64 tools, LLVM, Ninja, CMake and Rust themselves.

### `ladybird-fork/rustacean-pgo-build.bat`

Repeats the PGO build and install:

1. Configures `Build/pgo-use` when `build.ninja` is missing. The configure line uses the `Release` preset with a
   static build (`BUILD_SHARED_LIBS=OFF`), `BUILD_TESTING=OFF`, `LADYBIRD_ENABLE_LTO=OFF` and
   `-DLADYBIRD_PGO_PROFILE=.../Build/pgo-profile/rustacean.profdata`. It reuses the vcpkg packages in
   `Build/release/vcpkg_installed`.
2. Builds `Build/pgo-use` with Ninja.
3. Installs the result to `rustacean-windows-x64` (clean install), renames the engine to
   `bin\rustacean-engine.exe`, builds the iced UI (`rustacean-ui-iced`, `cargo build --release --offline`) and
   copies it to `bin\rustacean.exe`.
4. Writes `rustacean-pgo-build.log` in the workspace root. On success it writes `PGO_BUILD_OK` and then
   runs the workspace-root `rustacean-sync-portable.bat` to refresh the portable folder and zip. It logs the
   sync output, `SYNC_EXIT=<code>`, and `SYNC_PORTABLE_OK` or
   `SYNC_PORTABLE_FAILED (build is kept; portable package is stale)`. A sync failure does not fail the build:
   the script still exits with 0. On failure it writes `PGO_BUILD_FAILED` and exits with 1.

The script finds the repository and the workspace root from its own folder.

The workspace-root `rustacean-pgo-build.bat` is a small wrapper that calls this script. Use it, or
`ladybird-fork\rustacean-pgo-build.bat` directly, from any folder.

### `rustacean-rebuild.bat`

Normal rebuild in the workspace root. When `Build/pgo-profile/rustacean.profdata` exists, it runs the root
`rustacean-pgo-build.bat`, so a normal rebuild does not replace the PGO engine with the `Build/release` engine.
Without the profile, it builds and installs `Build/release` as before.

### `rustacean-install.bat`

Installs the engine to `rustacean-windows-x64` without compiling. When the profile exists, it installs
`Build/pgo-use` and stops with an error if `Build/pgo-use` is not built yet. Without the profile, it installs
`Build/release`. It puts the engine in `bin\rustacean-engine.exe` and copies the iced UI to `bin\rustacean.exe`.
The log is `rustacean-install.log`. After a good install it runs the workspace-root
`rustacean-sync-portable.bat` and logs the sync result. A sync failure does not fail the install: the log
shows `SYNC_PORTABLE_FAILED (install is kept; portable package is stale)` and the install exits with 0.

`cmake --install` needs `objdump` on Windows to read the import tables of the installed programs. The scripts put
a copy of `llvm-objdump.exe` named `objdump.exe` in `%TEMP%\rustacean-objdump` and add that folder to `PATH`.

`ladybird-build.bat` builds only the non-PGO `Build/release` build. It does not install, so it does not replace
the installed engine.

## Manual commands

Run these commands from `ladybird-fork` with the Visual Studio x64 environment, LLVM, Ninja, CMake and Rust in
`PATH`, `RUSTUP_TOOLCHAIN=1.98.0`, and `LADYBIRD_SOURCE_DIR`, `LADYBIRD_MAIN_SOURCE_DIR` and `VCPKG_ROOT` set.

```bat
cmake --preset Release -S . -B Build/pgo-use ^
  -DCMAKE_C_COMPILER="C:/Program Files/LLVM/bin/clang-cl.exe" ^
  -DCMAKE_CXX_COMPILER="C:/Program Files/LLVM/bin/clang-cl.exe" ^
  -DLADYBIRD_BASELINE_CPU_TARGET=ON ^
  -DBUILD_SHARED_LIBS=OFF ^
  -DBUILD_TESTING=OFF ^
  -DLADYBIRD_ENABLE_LTO=OFF ^
  -DLADYBIRD_PGO_PROFILE=G:/Apps/1_RustBrowser/ladybird-fork/Build/pgo-profile/rustacean.profdata ^
  -DVCPKG_MANIFEST_INSTALL=OFF ^
  -DVCPKG_INSTALLED_DIR=G:/Apps/1_RustBrowser/ladybird-fork/Build/release/vcpkg_installed
ninja -C Build/pgo-use
cmake --install Build/pgo-use --prefix G:/Apps/1_RustBrowser/rustacean-windows-x64
```

Then rename `rustacean-windows-x64\bin\rustacean.exe` to `rustacean-engine.exe` and copy
`rustacean-ui-iced\target\release\rustacean-ui-iced.exe` to `rustacean-windows-x64\bin\rustacean.exe`.

## Measuring

`python scripts\pgo-compare.py` (in the workspace root) runs the Google sign-in probe and the eBay search probe
with both the installed PGO engine (`rustacean-windows-x64\bin\rustacean-engine.exe`) and the `Build/release`
engine (`Build\release\bin\rustacean.exe`). It reports page load time, Google submit result time, total probe
time, and page-side JavaScript and DOM benchmark times. Warm profiles are measured for Google only, because eBay
serves its block page to reused profiles after repeated requests.

## Recording a new profile

For the upstream benchmark workloads (Speedometer 3 and JetStream 3), `Meta/record-pgo-profile.py` records a
profile with an instrumented build and the web-benchmarks checkout pinned in `.github/workflows/build-release.yml`.
The script passes `--disable-sandbox` to the browser, stops a timed-out run with `taskkill` on Windows, and
recognizes the MSVC-style C++ symbol names of `clang-cl`. The manual flow below records the Google, eBay and
example.com workloads used by the current profile.

The current profile uses the upstream three-step flow (see `Documentation/AdvancedBuildInstructions.md`,
"Profile-guided optimization"):

1. Configure and build an instrumented static engine in `Build/pgo-generate`:
   `cmake --preset Release -S . -B Build/pgo-generate ... -DBUILD_SHARED_LIBS=OFF -DBUILD_TESTING=OFF -DLADYBIRD_ENABLE_LTO=OFF -DLADYBIRD_PGO_GENERATE=ON`
   with the same vcpkg reuse flags, then `ninja -C Build/pgo-generate`.
2. Install that build to a temporary folder. Run the workloads with `--disable-sandbox` and
   `LLVM_PROFILE_FILE=<folder>/%p-%m.profraw`. The workloads were `https://accounts.google.com/` (type a fake
   email address and press Enter) twice, `https://www.ebay.com/sch/i.html?_nkw=usb+c+cable&_sacat=0` twice, and
   `https://example.com/` once, each in a fresh profile folder. Quit the engine cleanly (bridge Quit message or
   normal window close) so every process writes its counters on exit.
3. Merge the raw files:
   `"C:/Program Files/LLVM/bin/llvm-profdata.exe" merge -o Build/pgo-profile/rustacean-<date>.profdata Build/pgo-generate/profiles/*.profraw`

Give a new profile a new file path and update `PGO_PROFILE` in `rustacean-pgo-build.bat`. The build does
not notice when the file at the same path changes. After you change the script, delete `Build/pgo-use\build.ninja`
(or run the configure command with the new path) so CMake uses the new profile.

Requirements: clang-cl and rustc must use the same LLVM major version (22 here), rustc must be the release pinned
in `rust-toolchain.toml` (1.98.0), the build must be static, paths must not contain spaces, and `RUSTFLAGS` and
`CARGO_ENCODED_RUSTFLAGS` must be unset.
