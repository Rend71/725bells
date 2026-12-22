# Changelog

**Bahasa Indonesia** | [English](CHANGELOG.en.md)

## Belum dirilis — ponsel + impor aSc (22 Desember 2026)

- Menu Sekolah setara aSc School: identitas (nama, semester, tahun
  ajaran, kop tabel jadwal) dan jam pelajaran (hari aktif, JP per
  hari boleh beda, durasi JP, jam mulai, apel pagi/siang,
  istirahat sesudah jam ke berapa, kegiatan tetap mis. Kewiraan
  Jumat). Tersimpan di dokumen; grid, solver, cetak/Excel/PDF
  mengikuti. Tombol collapse menu pindah ke sebelah logo 725Bells;
  saat ciut sidebar jadi rel ramping dan tombol tetap terlihat.

- Tabel jadwal dinamis mengikuti data: JP per hari tidak dikunci
  (mis. 10 JP), tiap hari boleh beda, dan X/XI/XII boleh beda JP
  dalam hari sama; kelompok yang selesai lebih awal selnya kosong
  teal. Opsi isi sel Excel/PDF/cetak: Nama mapel, Kode
  guru/pengawas, atau Keduanya; kode guru diisi di editor guru
  (kosong = inisial nama, tidak pernah kosong).
- Konversi kartu ke tabel jadwal matriks kelompok seperti contoh
  Excel jadi: kop JADWAL PELAJARAN, band KELAS X/XI/XII, kolom
  ALOKASI WAKTU (HARI/JAM/WAKTU) lalu kelompok, baris apel
  pagi/istirahat/apel siang, blok digabung, warna mapel, sel
  kosong teal. Excel lembar pertama "Matriks Kelompok"; PDF mode
  cetak "Tabel jadwal per kelompok" dua hari per halaman
  landscape. Jam mengikuti slot dokumen.
- Nama dokumen/file yang sedang diedit tampil dan dapat ditulis
  di kepala halaman (web + aplikasi), ikut tersimpan di
  dokumen/draf/server, tampil bersama revisi/hash dan tanda
  belum tersimpan. Nama bawaan dari draf/impor/ID dokumen server;
  ekspor dokumen memakai nama itu sebagai nama berkas.
- Skema blok per alokasi di editor, berikon: Harus (must),
  Usahakan (if possible; solver hanya memecah blok bila tidak ada
  jadwal lain dan melaporkannya sebagai pelanggaran lunak), Bagi
  rata (split even; sesi seimbang, mis. 7 JP blok 3 = 3+2+2), dan
  Auto (solver bebas), plus kotak angka ukuran blok. Data lama
  blok angka terbaca sebagai Harus; JSON/CSV lama tetap sah.
- Tombol bahasa ID/EN dipindah dari kepala halaman ke kaki
  sidebar (ponsel/menu ciut: pojok atas ringkas) berbentuk
  sakelar semi on-off ID⇄EN; pilihan tersimpan.

- Tanggal dihapus dari kepala kolom hari grid, cetak, dan PDF
  (cukup Senin, Selasa, dst); tanggal pengecualian tetap di data.
- Tombol ciutkan/bentangkan menu sidebar di layar lebar (Ctrl+\\),
  pilihan diingat selama sesi, agar jadwal memakai lebar penuh.
- Scroll sentuh area jadwal tidak terkunci lagi: ketuk-pindah pola
  utama ponsel, seret sentuh hanya dari pegangan kartu ≥44px
  (`touch-action:none` di pegangan saja), tekan-tahan sentuh dicabut,
  mouse/pena desktop tetap. Header ringkas dengan safe-area status
  bar, subtab Editor/Susun/Data di ponsel, detail kartu ringkas
  menempel di atas nav, tabel min-width + kolom pertama sticky,
  benchmark ponsel sebagai kartu.
- Impor aSc tanpa XML: Excel Contracts (sheet Teachers/Subjects/
  Classes/Classrooms/Lessons/Contracts), tempel/berkas TSV-CSV
  panjang dan grid, PDF cetak berlapis teks berbentuk tabel, dan
  XML aSc 2012 untuk lisensi/versi online. Dry-run diff +
  konfirmasi manusia; kartu hasil impor terkunci secara bawaan.
  Berkas `.roz` dideteksi dan ditolak dengan pesan jujur + petunjuk
  jalur Excel/PDF, tidak ditebak.
- Perbaikan bug simulasi: impor massal menolak rujukan hantu,
  dokumen `null`/`[]` ditolak berkode (bukan jadwal kosong diam),
  alokasi tanpa peserta/rujukan hantu mustahil di kelayakan,
  kunci i18n `entitas.aturan` ditambah, galat muat server manusiawi.

## Belum dirilis — versi build debug Android

- Setiap build CI Android mendapat versionName terbedakan
  `0.1.0-debug.<tanggal>.<commit pendek>` dan versionCode naik
  monoton dari nomor run, jadi Android mengenalinya sebagai
  pembaruan. Nama berkas APK memuat versi itu;
  `725bells-debug.apk` tetap alias latest. Versi build tampil di
  kaki sidebar dan tab Profil.

## Belum dirilis — Fase 7: cermin Excel/Google Sheets

- Payload cermin Sheets dari matriks proyeksi yang sama; diff
  cermin tiga arah dengan konflik berhenti untuk manusia.
- OAuth PKCE S256 scope drive.file, client ID milik pengguna,
  berhenti di layar persetujuan akun Google. Tanpa client ID dan
  persetujuan pemilik akun, tidak ada koneksi Sheets live.
- Dry-run diff CSV matriks unduhan di tab Data; penerapan tidak
  pernah otomatis.

## Belum dirilis — Fase 6: backend dan sinkron server

- Klien layanan dokumen di logic.mjs: health/version, daftar/muat/
  buat/simpan dokumen dengan base_revision, konflik 409 berhenti
  untuk manusia. Profil server diatur pengguna, tanpa alamat atau
  kredensial tertanam; token hanya di memori sesi.
- UI Profil: token, ID dokumen, uji koneksi, simpan/muat server,
  sesudah pemeriksaan alamat dan konfirmasi identitas.
- Rencana sinkron tiga arah (sama/unggah/unduh/konflik) teruji
  tanpa jaringan. Layanan dev yang ada menjawab health/version;
  deploy CORS worker menunggu persetujuan, jadi panggilan browser
  lintas origin ke layanan itu belum terverifikasi live.

## Belum dirilis — Fase 5: packaging

- CI GitHub Actions: CLI Linux/Windows/macOS, bundle Tauri Linux
  deb/AppImage dan Windows MSI/NSIS, APK debug Android. Artefak
  belum ditandatangani.
- Paket Linux lokal terbukti: `scripts/package-linux.sh` membangun
  CLI release + UI statis + SHA256SUMS.
- Mesin pengembangan ini tidak punya GTK/Android SDK/Windows,
  jadi bundle lokal selain CLI Linux belum terbukti di sini.
  Rincian: docs/packaging.md.

## Belum dirilis — Fase 4: print/share/ekspor multi-jalur

- Model halaman cetak murni di logic.mjs: semua, per kelompok
  peserta, atau per guru, dengan pilihan hari dan target tunggal.
  Pratinjau HTML, dialog cetak, dan PDF unduhan menggambar halaman
  yang sama persis.
- Print: kop judul bebas, meta revisi/hash, peringatan parsial,
  footer nomor halaman, hitam-putih hemat tinta (bawaan) atau
  berwarna, kertas A4/F4, landscape/portrait.
- PDF unduhan tanpa library (Helvetica bawaan, tabel bergaris)
  sebagai jalur cadangan dialog cetak.
- Share: lembar bagikan platform untuk file JSON/XLSX/PDF/CSV,
  salin ringkasan teks, cadangan unduh file bila lembar bagikan
  tidak tersedia. Tanpa server, tidak ada data keluar diam-diam.
- Ekspor XLSX bergaya tiga lembar (Matriks, Per Guru, Penempatan):
  header tebal, border, wrap, freeze pane, lebar kolom, print
  setup landscape fit-to-page, footer nomor halaman. Terverifikasi
  LibreOffice membuka dan mengonversinya.
- CSV matriks/penempatan dan JSON dokumen tetap dari proyeksi yang
  sama; round-trip hash dokumen tidak berubah.

## Belum dirilis — Fase 3: performa solver dan render

- Solver: jalur panas berbasis indeks dan penghitung bertahap,
  pangkas kapasitas ruang agregat, lalu tiga fase dalam satu
  anggaran pengguna (eksak statis, perbaikan lokal min-conflicts
  deterministik ber-seed, eksak MRV dinamis). Benchmark seed 725
  dengan status/node/backtrack/bobot identik: besar
  7.804,3 → 68,6 ms, sangat_terkendala 4.579,3 → 46,2 ms. Varian
  keras 65% yang dulu mencapai batas waktu 30 detik sekarang
  berhasil 736,7 ms; 70% terbukti gagal 33,1 ms.
- Render grid inkremental: simpul kartu dipakai ulang, panel luar
  grid seperlunya, fokus/FLIP satu frame kemudian. Pilih+lepas
  1.200 kartu 992,2 → 2,7 ms, keyboard 2.522,5 → 5,7 ms,
  ketuk-pindah+undo 1.696,8 → 280,7 ms (Chromium, mesin sibuk).
  `content-visibility` diuji, tidak diadopsi; virtualisasi belum
  terbukti perlu.
- Perbaikan bug: sesudah muat draf/impor, klik kartu selalu gagal
  "Kartu tidak ditemukan" karena daftar kunci sel terbaca sebagai
  kunci kartu terpilih. Ketuk-pindah kini bekerja lagi sesudah muat.
- APK, Windows, dan perangkat Android kelas bawah tetap belum
  terverifikasi.

## Belum dirilis — Fase 2: editor data induk + alokasi, kunci sel, cetak/ekspor

- Editor CRUD guru/mapel/rombel/kelompok peserta/ruang/alokasi di tab
  Editor: alokasi terpisah vs gabungan paralel, blok angka dengan pola
  sesi langsung, hapus berujukan ditolak beralasan, kartu yang tidak
  lagi cocok dengan data baru gugur terhitung dan dilaporkan. Semua
  suntingan adalah perintah `sunting-data` pada mesin perintah yang
  sama (undo/redo bersama pindah/tukar/solver/impor).
- Impor massal CSV/JSON per jenis data: dry-run diff
  tambah/ubah/tetap/galat per baris, terapkan hanya atas konfirmasi
  manusia, baris galat menghalangi penerapan.
- Matriks beban guru × peserta dan beban peserta melawan kapasitas
  slot; pemeriksaan kelayakan syarat-perlu (kapasitas slot vs JP,
  guru mustahil bentrok sesudah larangan/batas keras, ruang penuh/
  kecil, blok tidak muat) di `bells725-core::kelayakan` dengan cermin
  antarmuka berkode sama; daftar belum terpasang di tab Jadwal.
- Kunci sel: dokumen kanonis naik ke skema v2 membawa daftar kunci
  unit (v1 tetap terbaca); solver menyaring kandidat unit terkunci
  menjadi posisinya persis dan menolak kunci asing beralasan, pindah
  manual/seret/keyboard/dialog menghormati kunci, kunci ikut
  tersimpan di draf/ekspor/impor.
- Autosave draf dokumen kanonis ber-debounce sesudah perintah
  pengguna (muat awal dummy tidak menimpa autosave lama; autosave
  ditawarkan untuk dimuat, tidak dimuat diam-diam).
- Print/share/ekspor multi-jalur dari proyeksi yang sama: cetak HTML
  matriks (dialog cetak = jalur PDF), CSV matriks, Excel .xlsx
  SpreadsheetML tanpa pustaka, CSV penempatan, JSON dokumen, dan
  lembar bagikan platform dengan cadangan unduh berkas. Uji setara
  sel per sel CSV↔XLSX↔matriks dan ekspor→urai balik; XLSX juga
  dibaca LibreOffice dan dibandingkan sel per sel tanpa beda.
  Share sheet perangkat nyata, APK, Windows, dan perangkat Android kelas bawah belum
  terverifikasi.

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
  Windows, dan perangkat Android kelas bawah belum terverifikasi.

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
