# Desain Antarmuka Responsif 725Bells

Dokumen ini merangkum arah visual clean-room untuk **725Bells**, dibaca
“Seven to Five Bells” — bel dari jam tujuh sampai jam lima. **725Bells**
adalah nama utama untuk penjadwalan sekolah, kantor, pribadi, dan keperluan
lain; rancangan layar awal ini memakai kasus sekolah sebagai contoh pertama.
Tidak ada logo, ikon, aset, atau tata letak persis produk lain yang disalin.

## Prinsip layar

- **Desktop/laptop:** navigasi enam bagian (Data, Alokasi, Aturan, Susun,
  Jadwal, Terbit), grid mingguan padat dengan header hari/jam lengket,
  panel kartu belum ditempatkan yang bisa dilipat, filter, peringatan
  konflik, progres solver, dan bilah status sinkronisasi.
- **Tablet:** tiga panel yang bisa dilipat untuk daftar alokasi, form
  alokasi, serta aturan dan jam belajar. Form menampilkan multi-pilih
  rombel, kelompok peserta, ukuran blok dengan nilai awal 0, mode gabungan
  paralel/terpisah, pratinjau pola kartu, dan beban guru.
- **Ponsel:** tampilan satu hari dengan pemilih hari lengket, chip kelompok,
  kartu besar yang mudah disentuh, bottom sheet untuk kartu belum
  ditempatkan dan konflik, serta navigasi bawah.

## Grid jadwal

- Gulir dan zoom terjadi di dalam area grid, bukan menggeser seluruh
  halaman.
- Kartu gabungan merentang kolom kelompok terkait; kartu blok merentang
  baris jam; istirahat menjadi pemisah yang tidak boleh dilintasi blok.
- Selain seret-dan-letakkan, wajib ada jalur ketuk kartu lalu ketuk slot
  tujuan, pratinjau bentrok, dan urungkan. Jalur ini penting untuk sentuh
  dan aksesibilitas.
- Grid besar perlu virtualisasi agar tetap ringan.

## Sistem visual

- Hijau hutan tua untuk navigasi dan aksi utama, amber hangat untuk
  perhatian, permukaan putih/abu sangat muda, garis grid tipis.
- Kartu mata pelajaran memakai tint lembut dan garis aksen kiri; teks tetap
  gelap dan kontras.
- Radius kecil, bayangan hemat, angka jam tabular, target sentuh minimal
  44 px pada ponsel/tablet.

## Batas implementasi

Inti Rust tidak bergantung pada UI. Keadaan tampilan yang sama dipakai
untuk web, desktop, dan Android: filter, hari/kelompok terpilih, zoom,
panel kartu, status solver, dan status sinkronisasi. Pilihan kulit
aplikasi (misalnya Tauri atau pembungkus web) diputuskan dari bukti
kebutuhan offline dan solver, bukan dari gambar semata.
