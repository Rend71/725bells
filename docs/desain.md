# Desain Antarmuka Responsif 725Bells

**Bahasa Indonesia** | [English](desain.en.md)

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

- Bahasa visual bawaan **Institutional**: Plus Jakarta Sans, sidebar pucat
  pada mode terang, permukaan dongker pekat pada mode gelap, menu aktif
  berupa blok kontras, aksen teal, kartu putih/dongker radius 12px, kontrol
  radius 8px, garis halus, dan bayangan hemat.
- Kartu jadwal memakai tint lembut pada mode terang dan tint gelap pada
  mode gelap, selalu dengan garis aksen kiri dan label teks untuk blok,
  gabungan, peringatan, dan konflik. Status tidak boleh hanya dibedakan
  oleh warna.
- Angka jam tabular, ikon garis terbaca, cincin fokus terlihat, dan target
  sentuh minimal 44 px pada ponsel/tablet.
- Token terang/gelap dan hasil uji kontrasnya ada di
  [palet.md](palet.md).
- Antarmuka tersedia dalam Bahasa Indonesia dan English lewat pengalih
  ID | EN yang selalu terjangkau. Pergantian bahasa tidak memuat ulang
  aplikasi dan tidak mengubah isi data pengguna.
- Tombol memakai lapisan cahaya yang hemat: highlight atas, bevel
  bawah, contact shadow, dan halo sangat tipis pada aksi primer;
  kontrol sekunder lebih tenang. Keadaan terpilih tetap terbaca dari
  label dan kontras, bukan hanya glow. Sumber inspirasi dan batas
  adaptasinya dicatat di [tauri-prototipe.md](tauri-prototipe.md).
- Inti terbuka 725Bells dapat dipakai ulang oleh sistem internal atau
  privat dengan tema dan data sendiri. Tema, logo, identitas, dan data
  pemakai ulang tidak masuk repo publik ini.

## Batas implementasi

Inti Rust tidak bergantung pada UI. Keadaan tampilan yang sama dipakai
untuk web, desktop, dan Android: filter, hari/kelompok terpilih, zoom,
panel kartu, status solver, dan status sinkronisasi. Pilihan kulit
aplikasi (misalnya Tauri atau pembungkus web) diputuskan dari bukti
kebutuhan offline dan solver, bukan dari gambar semata.
