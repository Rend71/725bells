# Changelog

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
