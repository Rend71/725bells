#!/usr/bin/env bash
# Paket Linux yang bisa dibuktikan di mesin tanpa GTK/Android SDK:
# binary CLI release + UI statis + checksum. Bundle Tauri (deb/
# AppImage/MSI/APK) dibangun CI di .github/workflows/build.yml.
# EN: Linux package provable without GTK/Android SDK: release CLI binary + static UI + checksums. Tauri bundles are built by CI.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release -p bells725-cli
rm -rf dist/725bells-linux-x86_64
mkdir -p dist/725bells-linux-x86_64/ui
cp target/release/725bells dist/725bells-linux-x86_64/725bells
cp -r app/ui/. dist/725bells-linux-x86_64/ui/
cp README.md README.en.md LICENSE CHANGELOG.md dist/725bells-linux-x86_64/
tar -czf dist/725bells-linux-x86_64.tar.gz -C dist 725bells-linux-x86_64
(cd dist && sha256sum 725bells-linux-x86_64.tar.gz > SHA256SUMS)
echo "dist/725bells-linux-x86_64.tar.gz"
cat dist/SHA256SUMS
