@echo off
rem Rustacean Windows PGO build and install. See Documentation\RustaceanPGO.md.
setlocal
call "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
set "ENGINE_DIR=%~dp0"
if "%ENGINE_DIR:~-1%"=="\" set "ENGINE_DIR=%ENGINE_DIR:~0,-1%"
for %%I in ("%ENGINE_DIR%\..") do set "ROOT=%%~fI"
set "PATH=C:\Program Files\LLVM\bin;C:\Program Files\Microsoft Visual Studio\2022\Professional\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;C:\Program Files\CMake\bin;C:\ProgramData\chocolatey\bin;%ROOT%\tools\nasm-2.16.03;C:\Users\atom\.cargo\bin;%PATH%"
set "RUSTUP_TOOLCHAIN=1.98.0"
set "VCPKG_MAX_CONCURRENCY=16"
rem Profile-guided optimization reads its Rust flags from CMake, so Cargo must not get RUSTFLAGS from the environment.
set "RUSTFLAGS="
set "CARGO_ENCODED_RUSTFLAGS="
set "LADYBIRD_SOURCE_DIR=%ENGINE_DIR%"
set "LADYBIRD_MAIN_SOURCE_DIR=%ENGINE_DIR%"
set "VCPKG_ROOT=%ENGINE_DIR%\Build\vcpkg-release"
set "PGO_BUILD=%ENGINE_DIR%\Build\pgo-use"
set "PGO_PROFILE=%ENGINE_DIR:\=/%/Build/pgo-profile/rustacean.profdata"
set "PGO_PROFILE_WIN=%ENGINE_DIR%\Build\pgo-profile\rustacean.profdata"
set "VCPKG_INSTALLED_DIR=%ENGINE_DIR:\=/%/Build/release/vcpkg_installed"
set "INSTALL_DIR=%ROOT%\rustacean-windows-x64"
set "LOG=%ROOT%\rustacean-pgo-build.log"

rem cmake --install reads the import tables of the installed programs with objdump. LLVM ships llvm-objdump.
set "OBJDUMP_DIR=%TEMP%\rustacean-objdump"
if not exist "%OBJDUMP_DIR%\objdump.exe" (
    if not exist "%OBJDUMP_DIR%" mkdir "%OBJDUMP_DIR%"
    copy /Y "C:\Program Files\LLVM\bin\llvm-objdump.exe" "%OBJDUMP_DIR%\objdump.exe" >nul
)
set "PATH=%OBJDUMP_DIR%;%PATH%"

if not exist "%PGO_PROFILE_WIN%" (
    echo PGO_BUILD_FAILED: missing Build\pgo-profile\rustacean.profdata > "%LOG%"
    exit /b 1
)

cd /d "%ENGINE_DIR%"
if not exist "%PGO_BUILD%\build.ninja" (
    echo Configuring PGO build > "%LOG%"
    cmake --preset Release -S "%ENGINE_DIR%" -B "%PGO_BUILD%" -DCMAKE_C_COMPILER="C:/Program Files/LLVM/bin/clang-cl.exe" -DCMAKE_CXX_COMPILER="C:/Program Files/LLVM/bin/clang-cl.exe" -DLADYBIRD_BASELINE_CPU_TARGET=ON -DBUILD_SHARED_LIBS=OFF -DBUILD_TESTING=OFF -DLADYBIRD_PGO_PROFILE=%PGO_PROFILE% -DLADYBIRD_ENABLE_LTO=OFF -DVCPKG_MANIFEST_INSTALL=OFF -DVCPKG_INSTALLED_DIR=%VCPKG_INSTALLED_DIR% >> "%LOG%" 2>&1
    if errorlevel 1 goto :fail
    echo CONFIGURE_OK >> "%LOG%"
) else (
    echo Using existing PGO build in Build\pgo-use > "%LOG%"
)

echo Building PGO engine >> "%LOG%"
ninja -C "%PGO_BUILD%" >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
echo NINJA_OK >> "%LOG%"

echo Installing PGO engine >> "%LOG%"
if exist "%INSTALL_DIR%" rmdir /s /q "%INSTALL_DIR%"
cmake --install "%PGO_BUILD%" --prefix "%INSTALL_DIR%" >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
if not exist "%INSTALL_DIR%\bin\rustacean.exe" goto :fail
rem Keep the Rust UI as bin\rustacean.exe and the engine as bin\rustacean-engine.exe.
move /Y "%INSTALL_DIR%\bin\rustacean.exe" "%INSTALL_DIR%\bin\rustacean-engine.exe" >nul
if errorlevel 1 goto :fail
echo INSTALL_OK >> "%LOG%"

rem The main Rust UI is the iced crate (neon theme and PDF viewer).
cd /d "%ROOT%\rustacean-ui-iced"
cargo build --release --offline >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
copy /Y "%ROOT%\rustacean-ui-iced\target\release\rustacean-ui-iced.exe" "%INSTALL_DIR%\bin\rustacean.exe" >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
echo PGO_BUILD_OK >> "%LOG%"

rem Refresh the portable folder and zip after a good build. A sync failure does not undo the build.
echo Syncing portable package >> "%LOG%"
call "%ROOT%\rustacean-sync-portable.bat" >> "%LOG%" 2>&1
set "SYNC_EXIT=%ERRORLEVEL%"
echo SYNC_EXIT=%SYNC_EXIT% >> "%LOG%"
if not %SYNC_EXIT%==0 echo SYNC_PORTABLE_FAILED (build is kept; portable package is stale) >> "%LOG%"
exit /b 0

:fail
echo PGO_BUILD_FAILED >> "%LOG%"
exit /b 1
