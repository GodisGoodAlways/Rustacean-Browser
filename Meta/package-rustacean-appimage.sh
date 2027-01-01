#!/usr/bin/env bash
# Packages the installed Rustacean Linux build and the iced UI as an AppImage.
#
# Usage: package-rustacean-appimage.sh BUILD_DIRECTORY UI_EXECUTABLE ICON_PNG OUTPUT_DIRECTORY
#
# BUILD_DIRECTORY is a configured and built Distribution build of the engine on Linux.
# UI_EXECUTABLE is the release build of rustacean-ui-iced (for example
# rustacean-ui-iced/target/release/rustacean-ui-iced), and ICON_PNG is its 256x256 icon.

set -euo pipefail

if [ "$#" -ne 4 ]; then
    echo "Usage: $0 BUILD_DIRECTORY UI_EXECUTABLE ICON_PNG OUTPUT_DIRECTORY" >&2
    exit 1
fi

build_directory=$(realpath "$1")
ui_executable=$(realpath "$2")
icon_png=$(realpath "$3")
mkdir -p "$4"
output_directory=$(realpath "$4")

LINUXDEPLOY_URL=https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1
APPIMAGETOOL_URL=https://github.com/AppImage/appimagetool/releases/download/1.9.1
RUNTIME_URL=https://github.com/AppImage/type2-runtime/releases/download/20251108
LINUXDEPLOY_SHA256=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
APPIMAGETOOL_SHA256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

name=Rustacean-Linux-x86_64.AppImage

work_directory=$(mktemp -d)
trap 'rm -rf "$work_directory"' EXIT

fetch() {
    local url=$1 sha256=$2 file=$3
    curl --fail --location --silent --show-error --output "$work_directory/$file" "$url"
    echo "$sha256  $work_directory/$file" | sha256sum --check --quiet
    chmod +x "$work_directory/$file"
}

fetch "$LINUXDEPLOY_URL/linuxdeploy-x86_64.AppImage" "$LINUXDEPLOY_SHA256" linuxdeploy
fetch "$APPIMAGETOOL_URL/appimagetool-x86_64.AppImage" "$APPIMAGETOOL_SHA256" appimagetool
fetch "$RUNTIME_URL/runtime-x86_64" "$RUNTIME_SHA256" runtime

# The AppImage tools are AppImages themselves, which run without FUSE in a container.
export APPIMAGE_EXTRACT_AND_RUN=1

appdir="$work_directory/AppDir"
for component in ladybird_Runtime ladybird_Freedesktop; do
    cmake --install "$build_directory" --prefix "$appdir/usr" --component "$component" --strip
done
echo AppImage >"$appdir/usr/share/Lagom/package-format"

# The iced UI takes the rustacean name in the AppImage; the engine runs under the name the Windows package uses.
mv "$appdir/usr/bin/rustacean" "$appdir/usr/bin/rustacean-engine"

# Rustacean desktop entry and icon.
install -Dm644 "$icon_png" "$appdir/usr/share/icons/hicolor/256x256/apps/rustacean.png"
rm -f "$appdir/usr/share/applications/org.ladybird.Ladybird.desktop"
cat >"$appdir/usr/share/applications/rustacean.desktop" <<'DESKTOP'
[Desktop Entry]
Name=Rustacean
GenericName=Web Browser
Exec=rustacean %U
Icon=rustacean
Type=Application
Categories=Network;WebBrowser;
MimeType=text/html;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;
StartupNotify=false
DESKTOP

# The iced UI runs the engine through its bridge, so it goes next to the engine binary.
install -Dm755 "$ui_executable" "$appdir/usr/bin/rustacean"

# linuxdeploy sets the runpath of every library in usr/lib, and for ICU's data library, whose data comes first in the
# file, that moves the data on aarch64 but leaves the symbol that ICU finds it by pointing at the old place. So ICU
# rejects its data, and every use of it fails. That library depends on nothing and needs no runpath, so put back the
# copy that was installed.
mapfile -d '' icu_data_libraries < <(find "$appdir/usr/lib" -maxdepth 1 -type f -name 'libicudata.so.*' -print0)
mkdir "$work_directory/icu-data"
for library in "${icu_data_libraries[@]}"; do
    cp -p "$library" "$work_directory/icu-data/"
done

"$work_directory/linuxdeploy" --appdir "$appdir" \
    --deploy-deps-only "$appdir/usr/lib" --deploy-deps-only "$appdir/usr/libexec" \
    --executable "$appdir/usr/bin/rustacean-engine" \
    --executable "$appdir/usr/bin/rustacean" \
    --desktop-file "$appdir/usr/share/applications/rustacean.desktop" \
    --icon-file "$appdir/usr/share/icons/hicolor/256x256/apps/rustacean.png"

for library in "${icu_data_libraries[@]}"; do
    cp -p "$work_directory/icu-data/$(basename "$library")" "$library"
done

# linuxdeploy gives every library the runpath of one in usr/lib, which the plugins in directories below it do not share.
while IFS= read -r library; do
    if patchelf --print-rpath "$library" >/dev/null 2>&1; then
        patchelf --set-rpath "\$ORIGIN:\$ORIGIN/$(realpath --relative-to="$(dirname "$library")" "$appdir/usr/lib")" "$library"
    fi
done < <(find "$appdir/usr/lib" -mindepth 2 -type f -name '*.so*')

# AppRun starts the iced UI and points it at the engine in the same AppImage.
rm -f "$appdir/AppRun"
cat >"$appdir/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export RUSTACEAN_BRIDGE_EXE="$HERE/usr/bin/rustacean-engine"
exec "$HERE/usr/bin/rustacean" "$@"
APPRUN
chmod +x "$appdir/AppRun"

ARCH=x86_64 "$work_directory/appimagetool" --no-appstream --runtime-file "$work_directory/runtime" \
    "$appdir" "$output_directory/$name"
