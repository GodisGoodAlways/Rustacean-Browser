# Rustacean Browser

Rustacean is a fork of the [Ladybird](https://github.com/LadybirdBrowser/ladybird) web browser.
It keeps the Ladybird engine and adds a Rust user interface built with [iced](https://iced.rs).
It also moves engine code to Rust, one area at a time.
The current desktop target is Windows x64.

## Current status (2026-12-31)

- **Windows x64 snapshot:** The [windows-snapshot-2026-12-30](https://github.com/GodisGoodAlways/Rustacean-Browser/releases/tag/windows-snapshot-2026-12-30) pre-release holds `Rustacean-Windows-x64-Portable.zip`. The package has the profile-guided optimized (PGO) engine and Rust UI 0.4.0.
- **Engine Rust wave 3:** Complete. All 23 work items are verified. All 4 root gates passed: reverification, build, Rust and C++ tests, and final review.
  - Image decoding stack.
  - DOM core, events, elements, documents, Window, and workers.
  - Media elements and Web Audio.
  - LibWebView services: settings, permissions, downloads, profiles, reports, passkeys, and the terminal view.
  - Page services and test support: Internals, test reports, WebDriver, Content Security Policy, Trusted Types, links, forms, downloads, and View Page Source.
- **Rust UI 0.4.0 (iced):** Tabs, split view, bookmarks, history, settings, find in page, zoom, PDF viewer, password vault, downloads, content blocking, three themes (Neon, Code Rain, Bastion), and built-in tools (Weather, Bible, offline games, and Local AI).
- **Recent fixes:** Hidden tabs paint the latest frame when they are shown. `rustacean-driver.exe` starts the packaged `rustacean-engine.exe`, so WebDriver works without a separate `ladybird.exe`.
- **Checks:** The PGO build, install, and portable package sync pass. A smoke test opened `https://example.com` in the browser window. A WebDriver test loaded the same page in headless mode and saved a screenshot.

The active development branch is `wip-122`. The default branch is `master`.

## Download and run (Windows x64)

1. Download `Rustacean-Windows-x64-Portable.zip` from the [latest pre-release](https://github.com/GodisGoodAlways/Rustacean-Browser/releases/tag/windows-snapshot-2026-12-30).
2. Extract the zip.
3. Run `rustacean-windows-x64\bin\rustacean.exe` in the extracted folder. To open a page at once, pass its URL:
   `rustacean-windows-x64\bin\rustacean.exe https://example.com`

The zip also contains:
- `bin\rustacean-engine.exe`: the Ladybird engine and Qt interface.
- `bin\rustacean-driver.exe`: the WebDriver server. It starts the engine in the same folder.
- `bin\portable.txt`: puts user data in `bin\portable-data` (portable mode).
- `README.txt`: the menu, shortcut, and tool guide.

Run `bin\rustacean.exe --no-sandbox` to start the engine without the sandbox.

## Repository layout

- `Libraries/`, `Services/`, `UI/`, `Tests/`: the Ladybird engine fork, its Rust ports, and its tests.
- `Documentation/RustaceanPGO.md`: Windows PGO build steps and profile notes.
- `Documentation/WebDriver.md`: how to run WebDriver sessions.
- `rustacean-pgo-build.bat`: the Windows PGO build script. It installs the engine and starts the portable sync in the desktop workspace.
- `LICENSE`: BSD-2-Clause license.

The Rust iced UI source (`rustacean-ui-iced`) and the portable packaging scripts live in the desktop workspace around this repository. They are not in this Git repository.

## Build from source

The current build is Windows x64 only. It uses Visual Studio 2022, LLVM/Clang, CMake, Ninja, vcpkg, and Rust 1.98.0.
Run `rustacean-pgo-build.bat` from a Visual Studio x64 environment with the desktop workspace layout described in [Documentation/RustaceanPGO.md](Documentation/RustaceanPGO.md). The build reads `Build/pgo-profile/rustacean.profdata`.

## Upstream and license

Rustacean is based on [Ladybird](https://github.com/LadybirdBrowser/ladybird). The engine keeps the Ladybird BSD-2-Clause license. See [LICENSE](LICENSE).
This fork is independent. It is not an official Ladybird release.
