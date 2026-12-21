# Prototipe Tauri 725Bells

Status: prototipe kulit aplikasi lintas platform untuk membuktikan Tauri
sebagai antarmuka 725Bells di atas `bells725-core`. Bukan aplikasi final:
belum ada login jaringan, sinkronisasi lembar kerja, editor data induk
lengkap, atau rilis bertanda tangan.

Build publik tetap steril: tanpa alamat server, identitas organisasi,
logo/palet khas, data pengguna, atau kredensial tertanam. Semua data pada
prototipe adalah dummy generik dari `bells725-core::contoh`.

## Struktur

```
app/ui/            frontend vanilla HTML/CSS/JS (tanpa dependensi npm)
  index.html       kerangka lima tampilan: Jadwal, Alokasi, Susun, Data, Profil
  styles.css       token Institutional terang/gelap (docs/palet.md)
  app.js           keadaan antarmuka + pemanggilan perintah Tauri
  logic.mjs        logika murni: bentrok, rencana pindah, pola blok, alamat
  i18n.mjs         kamus lokal ID/EN + pemetaan pesan Rust (tanpa pustaka)
  dummy-data.js    data dummy + hasil demo untuk mode peramban cadangan
app/src-tauri/     crate aplikasi (workspace terpisah dari inti)
  src/main.rs      pembungkus perintah Tauri + keadaan pembatalan solver
  src/layanan.rs   logika layanan bebas Tauri, teruji unit
  tauri.conf.json  jendela, CSP, bundel Linux
  capabilities/    izin minimal (event progres saja)
app/tests/         uji logika antarmuka (node --test)
```

Crate aplikasi sengaja berada di workspace terpisah: `bells725-core` dan
CLI tetap nol dependensi eksternal dan dapat dibangun offline. Dependensi
Tauri hanya hidup di `app/src-tauri` dan dikunci `Cargo.lock` aplikasi.
Pertukaran data antarmuka ↔ Rust berupa teks JSON skema inti yang sama
dengan berkas contoh/CLI, jadi tidak ada dependensi serialisasi baru.

## Menjalankan

Prasyarat Linux (Ubuntu 24.04): Rust stabil, Node untuk uji frontend,
dan pustaka sistem WebKitGTK:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
  libayatana-appindicator3-dev libxdo-dev libssl-dev build-essential pkg-config
```

```sh
# Aplikasi desktop (frontend tertanam, tanpa server dev)
cd app/src-tauri && cargo run --release

# Uji
cargo test                      # di root: inti + CLI
cd app/src-tauri && cargo test  # layanan aplikasi
node --test app/tests/logic.test.mjs app/tests/i18n.test.mjs
```

Mode peramban cadangan (tanpa Tauri) untuk menilai tampilan saja:

```sh
cd app/ui && python3 -m http.server 8931 --bind 127.0.0.1
# buka http://127.0.0.1:8931/index.html  (tambah ?tema=gelap untuk mode gelap)
```

Pada mode peramban, grid menampilkan hasil demo dummy tertanam dan
solver/benchmark/impor CSV dinyatakan tidak tersedia secara jujur;
tidak ada klaim solver berjalan di peramban.

## Perintah Tauri

| Perintah | Fungsi |
| --- | --- |
| `info_aplikasi` | nama/versi, penanda prototipe tanpa jaringan |
| `muat_dummy` | data dummy generik + ringkasan hitungan |
| `selesaikan` | solver di utas pekerja; event `progres-solver`; hasil + putusan validator independen |
| `batalkan_solver` | pembatalan kooperatif token solver yang berjalan |
| `benchmark` | kasus dummy kecil/menengah/besar/mustahil seed tertentu |
| `validasi_teks` | validasi JSON/CSV tanpa mengubah keadaan |
| `impor_dry_run` | parse + validasi + diff; tidak menerapkan apa pun |
| `ekspor_teks` | ekspor JSON/CSV eksplisit |
| `simpan_draf`/`muat_draf`/`daftar_draf` | draf JSON lokal di folder data aplikasi |
| `periksa_alamat_server` | validasi bentuk alamat HTTPS + sidik konfigurasi, tanpa koneksi |

## Gerbang bukti

- **Grid padat**: lima hari, jalur paralel per hari agar kartu sejajar
  (mis. dua kelompok agama) tidak saling menimpa, blok merentang baris
  dan bergerak sebagai kesatuan, istirahat menjadi pemisah.
- **Bahasa ID/EN**: pengalih ID | EN di bilah atas terlihat di desktop
  dan ponsel, pilihan tersimpan lokal, atribut `lang` dokumen berubah,
  dan seluruh teks antarmuka berganti seketika tanpa memuat ulang atau
  menghilangkan pilihan kartu/filter/draf yang sedang tampil. Kamusnya
  lokal dan ringan (`app/ui/i18n.mjs`), tanpa pustaka i18n, tanpa API
  terjemahan jaringan. Label data dummy bawaan ikut diterjemahkan;
  isi data pengguna tidak diterjemahkan otomatis. Pesan solver,
  validator, impor, draf, dan alamat dari Rust dipetakan polanya di
  frontend; teks asing yang tidak dikenal dibiarkan apa adanya.
- **Tombol berlapis**: tombol primer memakai gradien sewarna sangat
  lembut, highlight inset atas, bevel inset bawah, contact shadow
  rapat, dan halo warna sendiri sangat tipis. Tombol sekunder lebih
  tenang; pengalih bahasa dan tab terpilih memakai lapisan yang sama.
  Hover terangkat 1 px, active turun 1–2 px dengan bayangan mengempis,
  fokus keyboard jelas, dan `prefers-reduced-motion` mematikan gerak.
  CSS murni tanpa gambar/pustaka, hanya pada kontrol, bukan kartu grid.
  Inspirasi material dipelajari dari tulisan Kyle Monti tentang tombol
  empat bayangan, Pure CSS tentang tombol taktil, dan Sean Geng tentang
  tombol candy/hardware; CSS 725Bells ditulis sendiri dan ditahan pada
  rasa institusional, bukan skeuomorfisme perangkat keras.
- **Interaksi**: ketuk kartu lalu ketuk slot tujuan, seret-dan-letakkan
  HTML5, urungkan, filter peserta, detail kartu. Bentrok guru/peserta/
  ruang ditandai ikon ⚠ + label teks + daftar pesan, bukan hanya warna.
  Blok yang melintasi istirahat ditolak dengan alasan.
- **Solver di perangkat**: perintah Tauri memanggil `bells725-core` di
  utas pekerja, progres berkala, batas waktu, pembatalan kooperatif,
  status/node/backtrack/bobot/waktu, putusan validator independen.
  Hasil parsial berlabel diagnosis, bukan jadwal jadi.
- **Offline**: data dummy, solver, benchmark, impor/ekspor, dan draf
  lokal bekerja tanpa jaringan. Nama draf disaring ketat dan penulisan
  atomik (berkas sementara lalu ganti nama).
- **Setup profil aman (dummy)**: mode lokal vs alamat server HTTPS
  masukan pengguna; skema non-HTTPS, kredensial tertanam di URL, query/
  fragmen, dan port tidak sah ditolak; alamat lokal/privat diperingatkan;
  layar konfirmasi menampilkan alamat ternormalisasi + sidik konfigurasi
  sebelum kredensial apa pun. Prototipe tidak membuka koneksi dan login
  nonaktif: identitas layanan/versi API belum terverifikasi.
- **Impor/ekspor eksplisit**: dry-run diff per entitas, terapkan hanya
  atas konfirmasi manusia, galat validasi menolak impor. Tidak ada
  OAuth/lembar kerja jaringan pada prototipe.

## Keamanan dependensi

Satu-satunya dependensi langsung aplikasi adalah `tauri` 2.x dan
`tauri-build` 2.x (MIT/Apache-2.0) dari crates.io, dikunci `Cargo.lock`.
Frontend tidak memakai paket npm apa pun. CSP membatasi sumber ke
`'self'` dan IPC Tauri; izin capability hanya event progres. Token
kelak disimpan di penyimpanan aman platform (Keychain/Keystore/
Credential Manager), tidak pernah sebagai teks biasa di draf/repo/log.

Audit dependensi lari prototipe: `Cargo.lock` aplikasi memuat 379 paket
(semua platform); 377 crate terunduh diperiksa medan lisensinya dan
semuanya permisif (mayoritas MIT/Apache-2.0; lima crate MPL-2.0 tingkat
berkas dari ekosistem CSS Tauri; tidak ada GPL murni). Versi terverifikasi
saat build: Tauri 2.13.1, tauri-build 2.8.1, Wry 0.58.2, WebKitGTK sistem
2.52.6, GTK 3.24.41, Rust 1.100.1, Node 24.22.1. Biner rilis Linux
7,8 MB dan bundel `.deb` 2,56 MiB (frontend tertanam, tanpa server dev).

## Batas yang belum terverifikasi

- Android APK, Windows EXE/MSI, dan bundel Linux rilis belum dibangun
  pada tahap ini; yang dibuktikan adalah aplikasi desktop Linux lokal.
- WebView perangkat kelas bawah (Android lama, RAM kecil) belum diuji:
  grid sangat besar (1.000+ kartu) masih dirender penuh tanpa
  virtualisasi, dan perilaku seret sentuh di WebView Android belum
  terbukti. Jalur ketuk-pindah adalah cadangan yang sudah teruji logikanya.
- Font Plus Jakarta Sans belum dibundel (lisensi OFL; bundel menyusul
  agar offline penuh); sementara memakai tumpukan font sistem.
- Penyimpanan token aman platform baru berupa desain/abstraksi; belum
  ada plugin keyring yang dipasang.
- Identitas layanan, versi API, login, dan sinkronisasi adalah
  pekerjaan backend referensi berikutnya.

## Langkah berikut

1. Uji grid 1.000+ kartu dan virtualisasi; ukur di perangkat kelas bawah.
2. Bundel font, ikon multiukuran, dan paket Linux; lalu Tauri Android
   dengan gerbang sentuh/offline/token yang sama.
3. Editor data induk sederhana di atas validasi inti.
4. Backend referensi + setup profil nyata (verifikasi identitas layanan
   sebelum kredensial), token di penyimpanan aman platform.
5. Impor XML resmi dan ekspor lembar kerja eksplisit; sinkronisasi
   mengikuti `docs/sinkronisasi.md`.
