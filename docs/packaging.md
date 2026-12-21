# Packaging

**Bahasa Indonesia** | [English](packaging.en.md)

## Yang terbukti di mesin pengembangan ini

- `scripts/package-linux.sh` membangun binary CLI release Linux,
  mengemas UI statis, dan menulis `dist/SHA256SUMS`.
- Tes Rust workspace dan uji frontend berjalan lokal.

## Yang dibangun CI GitHub Actions

Workflow `.github/workflows/build.yml` berjalan pada push ke
`main`: CLI Linux/Windows/macOS, bundle desktop Tauri Linux
(deb/AppImage) dan Windows (MSI/NSIS), dan APK debug Android.
Artefaknya belum ditandatangani dan belum terverifikasi di
perangkat nyata sampai diunduh dan diuji manusia.

## Yang belum ada di mesin ini

GTK/WebKitGTK, Android SDK/Java, dan toolchain Windows tidak
terpasang di mesin pengembangan ini, jadi bundle Tauri lokal,
APK lokal, dan EXE/MSI lokal tidak bisa dibuktikan di sini.
Itu bukan klaim gagal produk; jalur buktinya adalah artefak CI
lalu uji perangkat nyata.

## Rilis

Belum ada rilis bertanda tangan, checksum rilis resmi, atau kanal
pembaruan. Versi aplikasi, tag git, dan CHANGELOG disamakan saat
rilis pertama dibuat manusia.
