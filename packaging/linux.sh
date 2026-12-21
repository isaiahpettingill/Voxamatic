#!/usr/bin/env bash
set -euo pipefail
app=target/Voxamatic.AppDir
install -Dm755 target/release/voxamatic "$app/usr/bin/voxamatic"
install -Dm755 target/release/node "$app/usr/bin/node"
install -Dm644 target/release/compiler.mjs "$app/usr/bin/compiler.mjs"
install -Dm644 target/release/Node-LICENSE.txt "$app/usr/share/licenses/voxamatic/Node-LICENSE.txt"
install -Dm644 LICENSE "$app/usr/share/licenses/voxamatic/LICENSE"
install -Dm644 packaging/voxamatic.desktop "$app/usr/share/applications/voxamatic.desktop"
install -Dm644 packaging/voxamatic.svg "$app/usr/share/icons/hicolor/scalable/apps/voxamatic.svg"
install -Dm644 packaging/vxgame.xml "$app/usr/share/mime/packages/vxgame.xml"
install -Dm644 packaging/*.metainfo.xml -t "$app/usr/share/metainfo/"
ln -sfn usr/bin/voxamatic "$app/AppRun"
ln -sfn usr/share/applications/voxamatic.desktop "$app/voxamatic.desktop"
ln -sfn usr/share/icons/hicolor/scalable/apps/voxamatic.svg "$app/voxamatic.svg"
mkdir -p "$app/usr/share/icons/hicolor/256x256/apps"
convert -background none -density 384 packaging/voxamatic.svg -resize 256x256 "$app/usr/share/icons/hicolor/256x256/apps/voxamatic.png"
ln -sfn usr/share/icons/hicolor/256x256/apps/voxamatic.png "$app/voxamatic.png"
ln -sfn voxamatic.png "$app/.DirIcon"
desktop-file-validate "$app/voxamatic.desktop"
if [[ -z "${APPIMAGETOOL:-}" ]]; then
  APPIMAGETOOL=target/appimagetool
  curl -fL --retry 3 https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage -o "$APPIMAGETOOL"
  chmod +x "$APPIMAGETOOL"
fi
if [[ -z "${RUNTIME:-}" ]]; then
  RUNTIME=target/runtime
  curl -fL --retry 3 https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 -o "$RUNTIME"
fi
ARCH=x86_64 "$APPIMAGETOOL" --appimage-extract-and-run --runtime-file "$RUNTIME" -n "$app" target/Voxamatic-x86_64.AppImage
target/Voxamatic-x86_64.AppImage --appimage-extract-and-run --check examples/pier.wasm
