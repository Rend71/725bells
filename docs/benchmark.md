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

Lari resmi tahap bukti solver, seed 725, biner `--release`, mesin
pengembangan lokal. Waktu akan berbeda di mesin lain; status, node,
backtrack, dan bobot deterministik.

| Ukuran | Unit | Total JP | Status | Node | Backtrack | Bobot lunak | Waktu | Validator |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: | --- |
| kecil | 31 | 33 | berhasil | 89 | 0 | 0 | 10,8 ms | sah+lengkap |
| menengah | 85 | 92 | berhasil | 505 | 0 | 4 | 143,2 ms | sah+lengkap |
| besar | 178 | 218 | berhasil | 1.616 | 0 | 6 | 2.328,9 ms | sah+lengkap |
| sangat_terkendala | 139 | 173 | berhasil | 2.121 | 0 | 18 | 1.260,9 ms | sah+lengkap |
| mustahil | 12 | 24 | gagal | 25 | 5 | 0 | 0,5 ms | sah-parsial |

Catatan jujur: varian sangat terkendala yang lebih keras (peluang ruang
khusus 55–70%) mencapai `batas_waktu` 30–120 detik pada solver saat ini.
Itu batas pencarian eksak yang nyata, bukan kegagalan diam-diam: status
dan hasil parsialnya dilaporkan apa adanya. Perbaikan lokal deterministik
adalah pekerjaan berikutnya sebelum kasus sekeras itu dijanjikan.

## Benchmark grid besar (Fase 1)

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

Catatan jujur: deteksi lama O(n²) terukur ±100 ms pada 1.000 kartu di
mesin yang sama pada konsultasi Menara; indeks ember per slot
menurunkannya ke orde milidetik. Render penuh 1.200 kartu masih
±113 ms di mesin ini, jadi virtualisasi belum dikerjakan membabi
buta: gerbangnya adalah pengukuran di perangkat Android kelas bawah.
Hash dokumen di-cache per objek dokumen di antarmuka agar tidak
dihitung ulang tiap render.
