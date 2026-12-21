# Changelog

## Belum dirilis — Fase 0+1: fondasi dokumen dan interaksi satu perintah

- Dokumen kanonis berversi skema di `bells725-core::dokumen`: data
  induk + penempatan + revisi + label parsial + status validator +
  hash isi SHA-256 atas serialisasi kanonis yang byte-identik dengan
  antarmuka (vektor uji bersama). Kunci unit stabil
  alokasi+peserta+sesi menggantikan indeks larik. Draf, ekspor, dan
  impor JSON membawa penempatan hasil solver dan pindahan manual;
  berkas data polos lama tetap terbaca.
- Satu proyeksi tampilan untuk grid/detail/tooltip/ekspor CSV
  penempatan; indeks bentrok ember guru/peserta/ruang per slot.
- Satu mesin perintah untuk seret Pointer Events (tekan-tahan sentuh
  380 ms), ketuk-pindah, keyboard penuh, dialog "Pindah ke…", tukar
  eksplisit, pakai hasil solver, dan terapkan impor — dengan undo/redo
  perintah. Ghost kustom, snap sepanjang blok, pratinjau bentrok tiga
  keadaan berpola + label teks beralasan, tooltip hover/fokus/peek,
  toast ber-Urungkan, animasi transform/opacity + reduced-motion,
  tema terjangkau ponsel.
- Progres solver berfase bernama tanpa persen palsu; hasil solver
  sebagai pratinjau Pakai/Buang. Benchmark grid sintetis 1.200/2.016
  kartu terukur di mesin pengembangan (docs/benchmark.md); APK,
  Windows, dan Poco X6 belum terverifikasi.

## Belum dirilis — prototipe Tauri lokal

- Kulit aplikasi Tauri 2 di `app/`: frontend vanilla tanpa dependensi
  npm, crate aplikasi terpisah agar inti tetap nol dependensi.
- Grid jadwal lima hari terang/gelap responsif desktop/tablet/ponsel,
  jalur kartu paralel, blok sebagai kesatuan, ketuk-pindah dan
  seret-dan-letakkan, urungkan, penandaan bentrok ikon + label teks.
- Solver dan benchmark berjalan di perangkat lewat perintah Tauri
  (utas pekerja, progres, batas waktu, pembatalan, validator independen).
- Draf lokal offline, impor JSON/CSV dry-run diff dengan konfirmasi
  manusia, ekspor eksplisit.
- Setup profil server dummy yang aman: hanya HTTPS, peringatan alamat
  lokal/privat, layar konfirmasi identitas sebelum kredensial; belum
  ada koneksi atau login jaringan.

## Belum dirilis — tahap bukti solver

- Kapasitas ruang ditegakkan sebagai aturan keras dari jumlah peserta
  rombel/kelompok; jumlah tak diketahui tidak dianggap muat.
- Hari dapat bertanggal konkret dan pengecualian bertanggal menyatakan
  libur/ketidaktersediaan subjek pada tanggal itu. Tambahan opsional
  skema JSON/CSV v1; berkas lama tetap terbaca.
- Solver: batas waktu, token pembatalan kooperatif, callback progres,
  status `batas_waktu`/`dibatalkan`, hasil parsial berlabel diagnosis.
- Validator independen hasil solver dan generator/benchmark dummy
  deterministik (kecil, menengah, besar, sangat terkendala, mustahil)
  lewat perintah CLI `benchmark`.
- Parser JSON/CSV: batas payload/kedalaman/panjang, penolakan duplikat
  dan angka tak berhingga, uji mutasi acak deterministik.

## 0.1.0 — fondasi clean-room

- Model: hari/slot dinamis (belajar/istirahat), guru, mapel, rombel,
  kelompok peserta generik berjenis (partisi sejenis saling lepas),
  ruang, alokasi terpisah vs gabungan paralel lintas rombel, blok
  0/2/3/4/… yang tidak melintasi istirahat.
- Aturan keras/lunak: larangan, batas hari, batas jam, preferensi,
  tidak hari sama, berurutan, mulai bersamaan, distribusi, maks JP.
- Solver deterministik backtracking + pemeriksaan maju, laporan
  pelanggaran lunak dan alasan gagal yang jujur, batas node eksplisit.
- Impor/ekspor JSON skema v1 dan CSV ber-seksi (parser/serializer
  mandiri, round-trip teruji), ekspor penempatan CSV datar, contoh dummy.
- Perencana sinkronisasi tiga arah (hash SHA-256 mandiri, ETag/revisi,
  konflik tidak ditimpa, dry-run/diff, audit tanpa rahasia); belum ada
  koneksi akun/jaringan/kredensial.
- CLI `725bells`: demo, contoh-json/csv, validasi, solve, konversi, hash,
  diff, sinkron-rencana.
- Tanpa dependensi eksternal; lisensi MIT.
