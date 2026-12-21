# Prototipe Tauri 725Bells

**Bahasa Indonesia** | [English](tauri-prototipe.en.md)

Status: prototipe kulit aplikasi lintas platform untuk membuktikan Tauri
sebagai antarmuka 725Bells di atas `bells725-core`. Fase 0+1 (dokumen
kanonis, interaksi satu perintah) dan Fase 2 (editor data induk +
alokasi, kunci sel, autosave, cetak/ekspor multi-jalur) selesai di
mesin pengembangan. Bukan aplikasi final: belum ada login jaringan,
sinkronisasi lembar kerja, atau rilis bertanda tangan.

Build publik tetap steril: tanpa alamat server, identitas organisasi,
logo/palet khas, data pengguna, atau kredensial tertanam. Semua data pada
prototipe adalah dummy generik dari `bells725-core::contoh`.

## Struktur

```
app/ui/            frontend vanilla HTML/CSS/JS (tanpa dependensi npm)
  index.html       kerangka lima tampilan: Jadwal, Alokasi, Susun, Data, Profil
  styles.css       token Institutional terang/gelap (docs/palet.md)
  app.js           keadaan antarmuka + pemanggilan perintah Tauri
  logic.mjs        logika murni: dokumen kanonis + hash, indeks bentrok,
                   pratinjau pindah, mesin perintah, proyeksi bersama
  i18n.mjs         kamus lokal ID/EN + pemetaan pesan Rust (tanpa pustaka)
  dummy-data.js    data dummy + hasil demo untuk mode peramban cadangan
app/src-tauri/     crate aplikasi (workspace terpisah dari inti)
  src/main.rs      pembungkus perintah Tauri + keadaan pembatalan solver
  src/layanan.rs   logika layanan bebas Tauri, teruji unit
  tauri.conf.json  jendela, CSP, bundel Linux
  capabilities/    izin minimal (event progres saja)
app/tests/         uji logika antarmuka (node --test) + benchmark grid
                   besar sintetis (benchmark-grid.mjs/.html)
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
| `ekspor_teks` | ekspor dokumen kanonis/JSON/CSV eksplisit |
| `validasi_dokumen` | putusan validator independen atas penempatan dokumen |
| `simpan_draf`/`muat_draf`/`daftar_draf` | draf dokumen kanonis lokal (data + penempatan + revisi) |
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
- **Dokumen kanonis (Fase 0)**: keadaan jadwal adalah dokumen berversi
  skema berisi data induk **dan** penempatan, revisi, label parsial,
  status validator, dan hash isi SHA-256 atas serialisasi kanonis yang
  byte-identik antara Rust (`bells725-core::dokumen`) dan antarmuka
  (vektor uji bersama atas dummy). Identitas kartu adalah kunci unit
  stabil alokasi+peserta+sesi, bukan indeks larik. Draf, ekspor dokumen,
  dan impor JSON dokumen membawa penempatan; draf data polos lama tetap
  terbaca dan dimigrasikan. Satu proyeksi tampilan (`proyeksiTampilan`)
  memberi makan grid, panel detail, tooltip, dan ekspor CSV penempatan.
  Indeks bentrok ember guru/peserta/ruang per slot menggantikan scan
  pasangan O(n²).
- **Interaksi satu perintah (Fase 1)**: seret Pointer Events
  (mouse/sentuh/pena satu jalur; tekan-tahan sentuh 380 ms agar gulir
  bebas, ambang mouse 4 px, Esc/`pointercancel` batal bersih),
  ketuk-pindah permanen, keyboard penuh (roving tabindex, panah, Enter
  ambil/letakkan, Esc, Ctrl+Z/Ctrl+Shift+Z/Ctrl+Y), dan dialog
  "Pindah ke…" hari+jam semuanya menghasilkan perintah yang sama
  (`pindah`/`tukar`/`terapkan-penempatan`/`ganti-data`) dengan
  undo/redo perintah. Ghost kustom mengikuti pointer, snap preview
  merentang sepanjang blok, dan chip status membedakan tiga keadaan
  pratinjau — bersih, bentrok lunak boleh dengan konfirmasi eksplisit
  beralasan tertulis, invalid keras ditolak beralasan — dengan pola
  arsir + label teks, bukan warna saja. Slot terisi dapat dituju;
  tukar posisi hanya ditawarkan eksplisit, tidak pernah diam-diam.
  Tooltip hover berjeda (450 ms, hangat 80 ms), fokus keyboard dengan
  `aria-describedby`, dan peek tekan-tahan ponsel; informasi yang sama
  ada di panel detail. Toast membawa tombol Urungkan. Animasi hanya
  transform/opacity 120–280 ms dan `prefers-reduced-motion`
  mematikannya. Tombol tema terjangkau dari ponsel.
- **Solver di perangkat**: perintah Tauri memanggil `bells725-core` di
  utas pekerja, progres berfase bernama (Menyiapkan/Mencari/
  Memvalidasi/Selesai/Parsial) dengan node/backtrack/kedalaman/
  terdalam/waktu/batas dan tombol Berhenti — tanpa persen palsu;
  batang menunjukkan kedalaman pencarian, bukan persen selesai. Hasil
  masuk sebagai pratinjau Pakai hasil/Buang hasil dan tidak menimpa
  draf diam-diam (pengecualian jujur: grid kosong saat muat awal,
  hasil diterapkan sebagai perintah yang dapat diurungkan). Hasil
  parsial berlabel diagnosis, bukan jadwal jadi.
- **Offline**: data dummy, solver, benchmark, impor/ekspor, dan draf
  dokumen lokal bekerja tanpa jaringan; penempatan hasil solver dan
  pindahan manual ikut tersimpan dan termuat. Nama draf disaring ketat,
  penulisan atomik, hash dokumen diverifikasi saat muat.
- **Setup profil aman (dummy)**: mode lokal vs alamat server HTTPS
  masukan pengguna; skema non-HTTPS, kredensial tertanam di URL, query/
  fragmen, dan port tidak sah ditolak; alamat lokal/privat diperingatkan;
  layar konfirmasi menampilkan alamat ternormalisasi + sidik konfigurasi
  sebelum kredensial apa pun. Prototipe tidak membuka koneksi dan login
  nonaktif: identitas layanan/versi API belum terverifikasi.
- **Impor/ekspor eksplisit**: dry-run diff per entitas, terapkan hanya
  atas konfirmasi manusia, galat validasi menolak impor. Tidak ada
  OAuth/lembar kerja jaringan pada prototipe.
- **Editor data induk + alokasi (Fase 2)**: tab Editor berisi CRUD
  guru/mapel/rombel/kelompok peserta/ruang/alokasi (mode terpisah vs
  gabungan paralel, blok angka berpola sesi langsung), impor massal
  CSV/JSON per jenis data dengan dry-run diff tambah/ubah/tetap/galat
  per baris, matriks beban guru × peserta, beban peserta melawan
  kapasitas slot, dan pemeriksaan kelayakan syarat-perlu
  (`bells725-core::kelayakan`, cermin antarmuka berkode sama). Hapus
  entitas berujukan ditolak beralasan; kartu yang gugur karena data
  berubah dihitung, dilaporkan, dan masuk daftar belum terpasang.
  Semua suntingan melewati mesin perintah yang sama dengan
  pindah/tukar/solver/impor, jadi undo/redo dan autosave tidak
  bercabang. Autosave ber-debounce sesudah perintah pengguna; muat
  awal dummy tidak menimpa autosave lama dan autosave ditawarkan,
  tidak dimuat diam-diam.
- **Kunci sel (Fase 2)**: dokumen kanonis skema v2 membawa daftar
  kunci unit (v1 terbaca dan dimigrasikan). Solver menyaring
  kandidat unit terkunci menjadi posisinya persis dan menolak kunci
  asing beralasan tertulis; seret, ketuk-pindah, keyboard, dan dialog
  menolak memindah kartu terkunci. Kunci ikut draf, ekspor, dan impor.
- **Cetak/bagikan/ekspor multi-jalur (Fase 2)**: satu matriks dari
  proyeksi yang sama memberi makan cetak HTML (dialog cetak adalah
  jalur PDF), CSV matriks, Excel .xlsx SpreadsheetML tanpa pustaka,
  CSV penempatan, dan JSON dokumen; tombol Bagikan memakai lembar
  bagikan platform bila ada dan jatuh ke unduh berkas bila tidak.
  Uji kesetaraan sel per sel CSV↔XLSX↔matriks dan ekspor→urai balik
  berjalan di uji logika; XLSX juga dibaca LibreOffice dan
  dibandingkan tanpa beda sel. PDF mandiri di luar dialog cetak dan
  share sheet perangkat nyata belum terverifikasi.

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

- Android APK dan Windows EXE/MSI belum terverifikasi: mesin
  pengembangan tahap ini tidak punya Android SDK/NDK, target Rust
  Android/Windows, maupun mingw, jadi smoke build keduanya tidak
  dijalankan dan tidak dikarang. Yang dibuktikan adalah frontend di
  peramban headless dan logika layanan Rust teruji unit; crate Tauri
  penuh juga tidak terkompilasi di mesin ini karena `gdk-3.0` sistem
  tidak ada (layanan diuji lewat crate uji mandiri di atas
  `bells725-core`).
- WebView perangkat kelas bawah dan perangkat Android kelas bawah belum diuji: grid 1.200
  kartu terukur di mesin pengembangan (lihat `docs/benchmark.md`),
  masih dirender penuh tanpa virtualisasi, dan seret sentuh di WebView
  Android belum terbukti. Ketuk-pindah dan keyboard adalah jalur
  cadangan yang teruji.
- Font Plus Jakarta Sans belum dibundel (lisensi OFL; bundel menyusul
  agar offline penuh); sementara memakai tumpukan font sistem.
- Penyimpanan token aman platform baru berupa desain/abstraksi; belum
  ada plugin keyring yang dipasang.
- Identitas layanan, versi API, login, dan sinkronisasi adalah
  pekerjaan backend referensi berikutnya.

## Langkah berikut

1. Ukur grid 1.000+ kartu di perangkat Android kelas bawah; virtualisasi
   hanya bila angka membuktikannya (Fase 3 bergerbang ukur).
2. Smoke APK debug dan build Windows di mesin ber-toolchain; bundel
   font dan ikon multiukuran; gerbang sentuh/offline/token yang sama.
3. Backend referensi + setup profil nyata (verifikasi identitas layanan
   sebelum kredensial), token di penyimpanan aman platform.
4. Impor XML resmi; sinkronisasi mengikuti `docs/sinkronisasi.md`.
5. PDF mandiri deterministik dan share sheet perangkat nyata sesudah
   smoke build platform (Fase 4 lanjutan).
