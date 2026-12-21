# Benchmark Solver

**Bahasa Indonesia** | [English](benchmark.en.md)

Suite benchmark membuktikan solver pada data dummy generik yang
deterministik, sebelum jaringan dan antarmuka grafis dibangun. Seed dan
ukuran yang sama selalu menghasilkan data yang sama persis.

## Menjalankan

```sh
cargo run --release -p bells725-cli -- benchmark --seed 725
cargo run --release -p bells725-cli -- benchmark --seed 725 --ukuran besar
```

Ukuran yang tersedia: `kecil`, `menengah`, `besar`,
`sangat_terkendala`, dan `mustahil`. Mode `--release` disarankan agar
waktu yang tercatat mewakili biner rilis; mode debug jauh lebih lambat.

## Kasus

Semua kasus memakai lima hari bertanggal konkret, delapan slot belajar
per hari, istirahat yang tidak boleh dilintasi blok, ruang berkapasitas,
dan aturan keras/lunak. Kasus menengah ke atas menambah dua kelompok
peserta sejajar yang mulai bersamaan. Kasus sangat terkendala memakai
lebih sedikit guru, lebih banyak blok dan kebutuhan ruang khusus,
pengecualian bertanggal untuk guru dan ruang, serta batas jam pagi.
Kasus mustahil memaksa empat rombel berebut satu laboratorium pada hari
yang sama, sehingga solver harus membuktikan `gagal`, bukan menggantung.

| Ukuran | Rombel | Guru | Alokasi | Unit sesi |
| --- | ---: | ---: | ---: | ---: |
| kecil | 3 | 6 | 12 | 31 |
| menengah | 6 | 12 | 32 | 85 |
| besar | 12 | 24 | 74 | 178 |
| sangat_terkendala | 8 | 12 | 50 | 139 |
| mustahil | 4 | 4 | 4 | 12 |

Jumlah unit dapat berubah bila parameter generator berubah; tabel hasil
di bawah adalah catatan lari yang benar-benar diverifikasi, bukan janji.

## Arti status dan validator

- `berhasil`: semua unit terpasang dan validator independen menyatakan
  sah dan lengkap.
- `gagal`: terbukti tidak ada penempatan yang memenuhi aturan keras
  dalam model.
- `batas_node`, `batas_waktu`, `dibatalkan`: pencarian dihentikan dan
  **belum terbukti mustahil**. Penempatan yang menyertainya adalah
  parsial untuk diagnosis, bukan jadwal jadi.

Validator independen (`bells725-core::pemeriksa`) mengembangkan ulang
unit yang diharapkan dari alokasi, lalu memeriksa kelengkapan, medan
penempatan, blok, bentrok guru/peserta/ruang, kapasitas ruang,
pengecualian bertanggal, aturan keras, dan hitung ulang bobot lunak.
Ia tidak memakai fungsi penolakan solver, sehingga kesalahan solver
tidak otomatis ikut disahkan.

Waktu jalan adalah laporan mesin saat benchmark dijalankan, bukan
asersi. Yang mengikat adalah batas node dan batas waktu tiap kasus
(lihat `konfigurasi_benchmark`).

## Hasil terverifikasi terakhir

Lari resmi Fase 3 (performa), seed 725, biner `--release`, mesin
pengembangan lokal. Status, node, backtrack, dan bobot sama persis
dengan lari tahap bukti solver; yang berubah hanya waktunya
(besar 2.328,9 → 67,7 ms, sangat_terkendala 1.260,9 → 44,2 ms). Waktu akan berbeda di mesin lain; status, node,
backtrack, dan bobot deterministik.

| Ukuran | Unit | Total JP | Status | Node | Backtrack | Bobot lunak | Waktu | Validator |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: | --- |
| kecil | 31 | 33 | berhasil | 89 | 0 | 0 | 5,4 ms | sah+lengkap |
| menengah | 85 | 92 | berhasil | 505 | 0 | 4 | 21,8 ms | sah+lengkap |
| besar | 178 | 218 | berhasil | 1.616 | 0 | 6 | 67,7 ms | sah+lengkap |
| sangat_terkendala | 139 | 173 | berhasil | 2.121 | 0 | 18 | 44,2 ms | sah+lengkap |
| mustahil | 12 | 24 | gagal | 25 | 5 | 0 | 1,2 ms | sah-parsial |

Varian sangat terkendala yang lebih keras (kebutuhan ruang khusus
55–70% alokasi) dulu mencapai `batas_waktu` 30 detik. Sejak Fase 3
solver berjalan tiga fase dalam satu anggaran pengguna: pencarian
eksak statis, perbaikan lokal min-conflicts deterministik ber-seed,
lalu pencarian eksak MRV dinamis yang tetap bisa membuktikan
`gagal`. Terukur seed 725: 65% berhasil 736,7 ms (dulu batas waktu
30 detik), 70% terbukti `gagal` 33,1 ms lewat pangkas kapasitas
ruang agregat. Kasus yang selesai di fase pertama hasilnya persis
seperti solver lama, termasuk bobot lunaknya.

## Benchmark grid besar (Fase 1, diperbarui Fase 3)

Kasus sintetis deterministik dari `buatKasusBesarSintetis` di
`app/ui/logic.mjs` (data dummy generik, bukan data nyata): 5 hari,
10 slot belajar + istirahat, guru/ruang dipakai bersama sehingga
bentrok sungguhan terjadi. Jalankan:

```sh
node app/tests/benchmark-grid.mjs
# render DOM: buka app/tests/benchmark-grid.html lewat server statis
```

Terukur 21 Desember 2026 di mesin pengembangan ini (Node 24, Chromium
headless shell; **bukan** perangkat Android kelas bawah dan bukan WebView Android):

| Ukuran | 1.200 kartu | 2.016 kartu |
| --- | ---: | ---: |
| Buat indeks bentrok | 1,6 ms | 3,8 ms |
| Deteksi bentrok terindeks (642 / 2.355 bentrok) | 3,3 ms | 3,9 ms |
| Proyeksi tampilan | 6,1 ms | 10,0 ms |
| Pratinjau pindah ×100 | 1,4 ms | 1,9 ms |
| Perintah pindah + urungkan ×100 | 30,1 ms | 49,2 ms |
| Hash dokumen penuh | 50,2 ms | 47,1 ms |
| Render DOM (proyeksi + 1.200 kartu, peramban) | 112,8 ms | — |
| Pindah + proyeksi + render ulang (peramban) | 86,2 ms | — |
| Pilih kartu (peramban) | 0,7 ms | — |

Fase 3 membuat render grid inkremental: simpul kartu dipakai ulang,
panel di luar grid dirender seperlunya, fokus dan animasi FLIP
ditunda satu frame. Terukur di aplikasi nyata Chromium (mesin
pengembangan yang sedang sibuk, jadi angka absolut kasar; yang
mengikat adalah perbandingannya): pilih+lepas kartu 1.200 kartu
992,2 → 2,7 ms, keyboard Enter+Escape 2.522,5 → 5,7 ms,
ketuk-pindah+undo 1.696,8 → 280,7 ms, muat draf besar
1.191,6 → 674,5 ms. `content-visibility` diuji dan tidak diadopsi:
kemenangannya tidak konsisten dan tinggi kartu berubah.
Virtualisasi belum terbukti perlu; gerbangnya tetap pengukuran di
perangkat Android kelas bawah.
