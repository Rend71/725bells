# Arsitektur

**Bahasa Indonesia** | [English](arsitektur.en.md)

## Prinsip

- **Clean-room**: dibangun dari kebutuhan generik penjadwalan sekolah,
  bukan dari kode, format berkas, atau antarmuka produk lain. Bukan
  afiliasi merek mana pun; nama produk lain tidak dipakai.
- **Tanpa dependensi eksternal**: hanya pustaka standar Rust. Build
  offline, audit lisensi sederhana, permukaan serangan kecil. JSON, CSV,
  dan SHA-256 diimplementasikan mandiri dan diuji (SHA-256 terhadap
  vektor uji baku FIPS 180-4).
- **Deterministik**: data sama → hasil sama. Semua pengurutan punya kunci
  pemutus seri tetap; tidak ada keacakan.
- **Jujur soal kegagalan**: status `gagal` berarti terbukti mustahil dalam
  model; `batas_node` berarti pencarian dihentikan dan belum terbukti.
  Alasan penolakan tersering pada kedalaman terdalam selalu dilaporkan.

## Crate

| Crate | Isi |
| --- | --- |
| `bells725-core` | model, validasi, solver, validator independen, generator/benchmark dummy, JSON/CSV, contoh dummy, perencana sinkronisasi |
| `bells725-cli` | biner `725bells` (demo, validasi, solve, benchmark, konversi, hash, diff, sinkron-rencana) |

Inti tidak tahu apa-apa soal berkas, jaringan, atau antarmuka; CLI dan
calon aplikasi (lihat `docs/apk.md`) adalah kulit tipis di atasnya.

## Klien steril dan profil server

Build publik 725Bells bersifat steril untuk Android (APK), Windows
(EXE/MSI), dan Linux: tidak ada alamat server, kredensial, logo, nama
organisasi, tema khas, atau data pengguna yang tertanam. Pengguna memilih
mode lokal/offline atau membuat profil koneksi sendiri saat setup dengan
memasukkan alamat layanan yang ia kelola, lalu masuk dengan akunnya.

Sistem privat atau internal yang memakai 725Bells menyediakan layanan/API
sendiri di depan databasenya. Klien publik tidak mengakses database mentah
secara langsung. Koneksi memakai TLS, autentikasi, otorisasi per peran,
audit, dan token yang disimpan di penyimpanan aman platform. Tema dan
identitas sesudah masuk dapat berasal dari konfigurasi server pengguna;
tema itu tidak menjadi bagian build publik. Profil dapat diganti atau
dihapus tanpa mengubah aplikasi.

Setup profil harus aman: hanya HTTPS, endpoint identitas dan versi API
diverifikasi sebelum kredensial dikirim, nama layanan dan sidik
konfigurasi ditampilkan untuk dikonfirmasi pengguna, alamat lokal/privat
diberi peringatan, dan galat TLS tidak boleh dilewati. Tema dari server
hanya berupa token dan aset yang divalidasi, bukan CSS atau JavaScript
bebas. Sesi memakai token akses pendek dan refresh token berotasi yang
dapat dicabut per perangkat; otorisasi peran selalu ditegakkan server.

Backend referensi pertama yang dirancang adalah API tipis di Cloudflare
Workers dengan D1 untuk data relasional, R2 untuk ekspor/backup, KV hanya
untuk konfigurasi yang boleh berubah terlambat, Queues untuk pekerjaan
latar, dan Pages/Static Assets untuk web/unduhan. Ini bukan kunci mati:
API, skema, dan ekspor JSON/CSV/SQL harus tetap portabel ke Postgres atau
VPS. Paket gratis Workers hanya untuk prototipe; login produksi dengan
hash kata sandi yang layak tidak dirancang bergantung pada batas CPU
gratis. Solver utama tetap berjalan di perangkat.

## Model

- **Hari/Slot**: hari dan jam sepenuhnya dinamis. Slot berjenis `belajar`
  atau `istirahat`; `urutan` adalah posisi dalam hari termasuk istirahat.
  Hari dapat membawa `tanggal` konkret `YYYY-MM-DD` bila mewakili satu
  pekan nyata; tanpa tanggal berarti pola berulang.
- **Guru, Mapel, Rombel, Ruang**: entitas dasar. Rombel dan kelompok
  dapat membawa `jumlah_peserta`; ruang dapat membawa `kapasitas`.
  Kapasitas adalah aturan keras: peserta yang melebihi kapasitas tidak
  boleh ditempatkan, dan jumlah peserta yang tidak diketahui tidak
  boleh dianggap muat di ruang berkapasitas.
- **Pengecualian bertanggal**: ketidaktersediaan keras pada satu tanggal
  konkret — hari libur (tanpa subjek), guru/peserta/ruang/mapel/alokasi
  tertentu, sepanjang hari atau hanya slot yang disebut. Pengecualian
  hanya berpengaruh pada hari yang tanggalnya cocok persis.
- **Kelompok**: peserta generik dengan `jenis` teks bebas (peminatan,
  agama, pilihan, …) dan daftar rombel asal. Semantik bentrok peserta:
  - rombel vs rombel: hanya id sama;
  - rombel vs kelompok: bila rombel termasuk rombel asal kelompok;
  - kelompok vs kelompok: id sama, atau jenis berbeda dan berbagi rombel
    asal. Kelompok **berjenis sama adalah partisi** murid yang saling
    lepas, sehingga dapat berjalan sejajar (mis. dua kelompok agama dari
    rombel yang sama). Bila dua kelompok sejenis ternyata berbagi murid,
    beri jenis berbeda agar dianggap bentrok.
- **Alokasi**: kebutuhan satu mapel — guru (boleh lebih dari satu),
  peserta, kandidat ruang (kosong = tidak butuh ruang khusus), `total_jp`,
  `blok`, `mode`, `grup_paralel` opsional.
  - `blok` 0/1 = tanpa blok; 2/3/4/… = sesi berurutan sepanjang itu;
    sisa JP menjadi sesi terakhir lebih pendek (5 JP blok 2 → 2+2+1).
    Blok tidak pernah melintasi istirahat karena sesi harus menempati
    urutan berturutan yang semuanya belajar.
  - `mode: gabungan` = semua peserta bersama dalam sesi yang sama
    (paralel lintas rombel/kelompok).
  - `mode: terpisah` = tiap peserta mendapat sesinya sendiri, boleh beda
    waktu; guru yang sama tetap tidak dapat bentrok dengan dirinya.
- **Aturan**: `kekuatan` keras (wajib; menolak kandidat) atau lunak
  (pelanggaran dihitung berbobot dan dilaporkan). Jenisnya:
  `larangan`, `batas_hari`, `batas_jam` (rentang urutan slot),
  `preferensi` (hari dan/atau slot mulai yang disukai), `tidak_hari_sama`,
  `berurutan` (sesi ke-i `sesudah` tepat mengikuti sesi ke-i `sebelum`),
  `mulai_bersamaan` (sesi ke-i semua alokasi mulai pada slot sama),
  `distribusi` (maks JP satu alokasi per hari per peserta), dan `maks_jp`
  (maks JP subjek per hari/minggu). Subjek ditulis `guru:ID`,
  `peserta:ID`, `ruang:ID`, `mapel:ID`, atau `alokasi:ID`.

## Solver

1. Validasi struktural; galat menghentikan solver dengan alasan.
2. Alokasi dikembangkan menjadi unit sesi (mode terpisah per peserta).
3. Unit diurutkan: yang terikat `mulai_bersamaan`/`berurutan` lebih dulu,
   lalu kandidat statis tersedikit, sesi terpanjang, lalu id — semua
   deterministik.
4. Backtracking dengan pemeriksaan maju: sesudah satu unit ditempatkan,
   tiap unit tersisa harus masih punya kandidat yang tidak ditolak.
5. Kandidat diurutkan menurut tambahan bobot pelanggaran lunak, sebaran
   JP alokasi pada hari itu, lalu posisi waktu dan ruang.
6. Bentrok guru, peserta, dan ruang selalu keras, apa pun aturannya.
   Kapasitas ruang dan pengecualian bertanggal juga keras.
7. Pencarian dapat dihentikan batas node, batas waktu dinding, token
   pembatalan kooperatif dari pemanggil, atau callback progres yang
   mengembalikan `false`. Statusnya jujur: `batas_node`, `batas_waktu`,
   atau `dibatalkan` berarti belum terbukti mustahil, dan penempatan
   yang menyertainya berlabel parsial/diagnosis, bukan jadwal jadi.
   Callback progres menerima node, backtrack, kedalaman, penempatan
   terdalam, total unit, dan waktu berlalu.

Keterbatasan yang disadari: pencarian eksak dapat meledak pada data
besar dan sangat terkendala (batas node/waktu menjaga kejujuran status,
bukan kecepatan); optimasi lunak bersifat serakah per kandidat, bukan
optimal global. Jalur naik kelas yang wajar: heuristik perbaikan lokal
(min-conflicts / simulated annealing deterministik ber-seed tetap) di
atas penempatan awal, tanpa mengubah model. CP-SAT dipakai sebagai
pembanding desktop/server lebih dulu, bukan langsung ditanam ke
aplikasi ponsel.

Bukti solver memakai generator dummy deterministik berjenjang — kecil,
menengah, besar, sangat terkendala, dan mustahil — plus validator
independen yang memeriksa hasil dari nol. Cara menjalankan dan hasil
terverifikasi terakhir ada di [benchmark.md](benchmark.md).

## Format data

- **JSON** skema versi 1: objek dengan `hari`, `slot`, `guru`, `mapel`,
  `rombel`, `kelompok`, `ruang`, `alokasi`, `aturan`, `pengecualian`.
  Medan `tanggal` pada hari dan `jumlah_peserta` pada rombel/kelompok
  adalah tambahan opsional skema v1; berkas lama tanpa medan itu tetap
  terbaca. Contoh utuh: `contoh/dummy.json`.
- **CSV ber-seksi** satu berkas: seksi `#hari`, `#slot`, … `#aturan`,
  `#pengecualian`; daftar dalam sel dipisah `|`, parameter aturan
  `kunci=nilai;…`. Kepala kolom lama tanpa `tanggal`/`jumlah_peserta`
  tetap diterima. Contoh: `contoh/dummy.csv`. Hasil penempatan diekspor
  sebagai CSV datar satu baris per sesi, siap dibuka aplikasi lembar
  kerja.
- Keduanya round-trip teruji: JSON → model → JSON dan CSV → model → CSV
  menghasilkan model yang sama persis.
- Parser membatasi payload: ukuran berkas 10 MiB, kedalaman JSON,
  jumlah nilai, panjang teks/sel, baris, dan kolom CSV. Kunci JSON,
  seksi CSV, dan parameter aturan yang duplikat ditolak; angka JSON
  mengikuti tata bahasa ketat dan harus berhingga; medan opsional
  bertipe salah adalah galat, bukan diam-diam kosong. Uji mutasi acak
  deterministik memastikan parser rusak tidak panic.

## Keamanan data

Repo hanya memuat data dummy generik. `.gitignore` menutup rahasia,
kredensial, data nyata, dan hasil ekspor lembar kerja. Sinkronisasi
dengan layanan luar dirancang terpisah di `docs/sinkronisasi.md` dan
belum menghubungkan akun apa pun.
