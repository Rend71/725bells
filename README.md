# 725Bells — Fondasi Penjadwalan

**Bahasa Indonesia** | [English](README.en.md)

**725Bells** dibaca **“Seven to Five Bells”**: bel dari jam tujuh sampai
jam lima.

Perangkat lunak penjadwalan sumber terbuka, ditulis dalam Rust dan dibangun
secara **clean-room**. Nama **725Bells** adalah nama utama untuk semua
kegunaan: sekolah, kantor, pribadi, dan keperluan lain yang membutuhkan
jadwal beraturan tanpa bentrok. Penjadwalan pelajaran sekolah adalah kasus
pakai pertama yang dibangun dan diuji: hari dan jam belajar yang dinamis,
istirahat, guru, mata pelajaran, rombongan belajar (rombel), kelompok peserta
(misalnya peminatan atau kelompok agama), ruang, alokasi terpisah maupun
gabungan paralel lintas rombel, blok jam pelajaran, serta aturan keras dan
lunak. Model intinya tidak dikunci hanya untuk sekolah, sehingga profil
kantor dan pribadi dapat ditambahkan di atas fondasi yang sama.

725Bells adalah kontribusi terbuka untuk komunitas. Inti generiknya dapat
dipakai ulang oleh sistem privat atau internal dengan data, tema, dan
identitasnya sendiri; hal-hal privat itu tidak menjadi bagian repo ini.

Proyek ini **bukan** produk, salinan, atau afiliasi dari merek perangkat lunak
penjadwalan mana pun. Nama produk lain tidak dipakai sebagai nama proyek ini,
dan repo ini hanya memuat data dummy generik — bukan data nyata milik
pengguna mana pun.

## Status

Fondasi awal (versi 0.1.0): model data, validasi, solver deterministik
(backtracking dengan heuristik, batas node/waktu, pembatalan, progres),
validator independen, generator dan benchmark dummy berjenjang,
impor/ekspor JSON dan CSV dengan batas payload, contoh dummy, desain
sinkronisasi Excel/Google Sheets yang aman (baru berupa tipe, fungsi
perencana, dan dokumen — belum menghubungkan akun apa pun), serta
prototipe kulit aplikasi Tauri lokal di `app/` (grid jadwal responsif
terang/gelap ID/EN, editor data induk + alokasi, kunci sel, autosave,
cetak/ekspor CSV/Excel/JSON dari satu proyeksi, solver di perangkat,
draf offline, setup profil server dummy; belum login jaringan dan
belum rilis platform).

## Struktur

```
crates/bells725-core/   model + validasi + solver + validator + benchmark + JSON/CSV + sinkronisasi
crates/bells725-cli/    biner `725bells`
app/                  prototipe Tauri (frontend vanilla + crate aplikasi terpisah)
contoh/               data dummy generik (JSON dan CSV)
docs/                 arsitektur, sinkronisasi, rencana APK, prototipe Tauri
```

Inti dan CLI tanpa dependensi eksternal: hanya pustaka standar Rust,
sehingga build berjalan offline dan audit lisensi tetap sederhana.
Dependensi Tauri hanya hidup di crate aplikasi `app/src-tauri`.

## Menjalankan

```sh
cargo test
cargo run -p bells725-cli -- demo
cargo run -p bells725-cli -- validasi contoh/dummy.json
cargo run -p bells725-cli -- solve contoh/dummy.json
cargo run --release -p bells725-cli -- benchmark --seed 725
cargo run -p bells725-cli -- konversi contoh/dummy.json contoh/dummy.csv
cargo run -p bells725-cli -- hash contoh/dummy.json
cd app/src-tauri && cargo run --release   # prototipe Tauri lokal
node --test app/tests/logic.test.mjs      # uji logika antarmuka
```

## Model ringkas

- **Slot** adalah jam pada satu hari; jenisnya `belajar` atau `istirahat`.
  Blok pelajaran tidak pernah melintasi istirahat.
- **Alokasi** menyatakan kebutuhan satu mata pelajaran: guru, peserta
  (rombel dan/atau kelompok), kandidat ruang, total JP, dan ukuran blok
  (`0` atau `1` = tanpa blok; `2`, `3`, `4`, … = sesi berurutan sepanjang itu;
  sisa JP menjadi sesi terakhir yang lebih pendek).
- Mode **gabungan**: semua peserta belajar bersama dalam sesi yang sama
  (paralel lintas rombel). Mode **terpisah**: tiap peserta mendapat sesinya
  sendiri dan boleh berada pada waktu berbeda.
- **Aturan** berkekuatan `keras` (wajib) atau `lunak` (pelanggaran dilaporkan
  beserta bobotnya): larangan, batas hari, batas jam, preferensi,
  tidak hari sama, berurutan, mulai bersamaan, distribusi, dan maks JP.
- **Kapasitas ruang** ditegakkan dari `jumlah_peserta` rombel/kelompok.
  **Pengecualian bertanggal** menyatakan libur atau ketidaktersediaan
  guru/peserta/ruang pada tanggal konkret.
- Hasil yang dihentikan batas node/waktu atau pembatalan selalu
  berlabel parsial untuk diagnosis, bukan jadwal jadi. Benchmark dan
  validator independen: [docs/benchmark.md](docs/benchmark.md).

## Sinkronisasi

Data induk dan berkas Excel versi jadi adalah dua hal terpisah. Sinkronisasi
yang dirancang memakai OAuth akun pemilik dengan scope seminimal mungkin,
token tidak pernah masuk repo/chat/log, versi dikenali lewat hash SHA-256
dan ETag/revisi, konflik terdeteksi tiga arah dan tidak pernah ditimpa
diam-diam, serta selalu ada dry-run/diff dan audit log tanpa rahasia.
Rincian: [docs/sinkronisasi.md](docs/sinkronisasi.md).

## Lisensi

MIT — dipilih karena sederhana, permisif, dan mudah diaudit; cocok untuk
fondasi yang ingin dipakai ulang seluas mungkin. Kekurangannya dibanding
Apache-2.0 adalah tidak adanya pemberian hak paten yang eksplisit; bila
kebutuhan itu muncul, lisensi ganda MIT/Apache-2.0 dapat dipertimbangkan
sebelum rilis publik pertama. Lihat [LICENSE](LICENSE).
