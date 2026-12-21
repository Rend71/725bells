# Packaging

[Bahasa Indonesia](packaging.md) | **English**

## Proven on this development machine

- `scripts/package-linux.sh` builds the Linux release CLI binary,
  packages the static UI, and writes `dist/SHA256SUMS`.
- Rust workspace tests and frontend tests run locally.

## Built by GitHub Actions CI

`.github/workflows/build.yml` runs on pushes to `main`: CLI for
Linux/Windows/macOS, Tauri desktop bundles for Linux
(deb/AppImage) and Windows (MSI/NSIS), and an Android debug APK.
Artifacts are unsigned and unverified on real devices until a
human downloads and tests them.

## Not present on this machine

GTK/WebKitGTK, Android SDK/Java, and a Windows toolchain are not
installed here, so local Tauri bundles, a local APK, and local
EXE/MSI cannot be proven on this machine. That is not a product
failure claim; the evidence path is CI artifacts plus real-device
testing.

## Releases

There is no signed release, official release checksum, or update
channel yet. App version, git tag, and CHANGELOG are aligned when
a human cuts the first release.
