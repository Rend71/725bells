# Desain Sinkronisasi Excel / Google Sheets yang Aman

**Bahasa Indonesia** | [English](sinkronisasi.en.md)

Status: **desain + tipe/fungsi perencana teruji** (`bells725-core::sinkron`).
Belum ada koneksi akun, jaringan, atau kredensial apa pun di repo ini.
Dokumen ini adalah syarat yang harus dipenuhi implementasi berikutnya.

## Pemisahan data induk dan versi jadi

- **Data induk** adalah satu-satunya sumber kebenaran: model jadwal
  (JSON kanonis) yang diedit lewat aplikasi/CLI.
- **Excel versi jadi** adalah hasil ekspor satu arah untuk dibaca/dicetak
  pihak lain. Ia tidak pernah dibaca balik sebagai data induk tanpa
  proses impor eksplisit yang menampilkan diff dan meminta persetujuan.
- Spreadsheet jauh (Google Sheets) diperlakukan sama: cermin data induk,
  bukan tempat edit bebas yang diam-diam menang. Bila edit di Sheets
  memang diinginkan, ia masuk lewat jalur unduh → diff → persetujuan.

## Autentikasi dan token

- OAuth 2.0 **akun pemilik** data (bukan akun bersama, bukan kata sandi
  yang dititipkan), alur authorization code + PKCE untuk aplikasi
  desktop/ponsel; tidak ada client secret tertanam di biner/APK.
- Scope seminimal mungkin: mulai dari
  `https://www.googleapis.com/auth/drive.file` (hanya berkas yang
  dibuat/dibuka aplikasi ini). Scope
  `https://www.googleapis.com/auth/spreadsheets` yang lebih luas hanya
  bila benar-benar perlu membuka spreadsheet lama, dan keputusan itu
  dicatat. Lihat `scope_minimal()` di kode.
- Token akses berumur pendek; token refresh disimpan di penyimpanan aman
  sistem operasi (keychain/keystore) atau vault rahasia — **tidak pernah**
  di repo, berkas konfigurasi teks, chat, log, atau audit log.
- Token tidak dicetak untuk debugging; pesan galat jaringan disaring dari
  header `Authorization` sebelum ditampilkan/disimpan.
- Pencabutan akses harus mudah: satu tindakan menghapus token lokal dan
  mengarahkan pemilik mencabut izin di akunnya.

## Versi, hash, dan deteksi konflik

- Setiap versi dokumen dikenali `VersiDokumen`: hash SHA-256 atas isi
  kanonis, ditambah ETag dan/atau revisi dari layanan jauh bila tersedia.
- Sinkronisasi direncanakan **tiga arah** terhadap versi basis (versi
  terakhir yang disepakati kedua sisi), fungsi murni `rencanakan()`:
  - isi sama → tidak berubah;
  - hanya lokal berubah → unggah;
  - hanya jauh berubah → unduh;
  - keduanya berubah berbeda → **konflik: berhenti**, tampilkan diff,
    manusia memutuskan; tidak pernah menimpa diam-diam;
  - tanpa basis dan isi berbeda → perlu tinjau, arah tidak ditebak.
- Penulisan memakai optimistic concurrency: unggah hanya bila ETag/revisi
  jauh masih sama seperti saat dibaca (`wajib_etag_cocok`); bila berubah
  di tengah jalan, batalkan dan rencanakan ulang.
- Sesudah menulis, baca balik penanda versi dan verifikasi hash sebelum
  menyatakan berhasil; basis baru hanya disimpan sesudah verifikasi.

## Dry-run, diff, dan persetujuan

- Bawaan selalu **dry-run**: tampilkan rencana dan `ringkas_diff()`
  (entitas ditambah/dihapus/diubah) sebelum ada penulisan apa pun.
- Konflik dan keadaan tanpa basis selalu butuh konfirmasi manusia.
- Ekspor Excel versi jadi menulis berkas baru/versi baru, bukan menimpa
  berkas yang sedang dibagikan tanpa penanda versi pada nama/isi.

## Audit log tanpa rahasia

- Setiap sinkronisasi mencatat `EntriAudit`: waktu, aktor, aksi, hash
  sebelum/sesudah, hasil. Tipe ini sengaja tidak punya medan token.
- `samarkan()` menyaring kunci berbau rahasia (`token`, `secret`,
  `password`, `authorization`, `kunci`, `credential`) menjadi `***`
  sebelum baris log ditulis, sebagai pagar kedua.
- Audit log tidak memuat isi jadwal lengkap; hash cukup untuk menelusur.

## Yang belum dikerjakan

Klien HTTP/OAuth, pemetaan sel Sheets, dan pembangkit `.xlsx` belum ada.
Urutan yang disarankan: (1) ekspor CSV datar yang sudah ada dipakai
sebagai jembatan manual, (2) unggah/unduh berkas utuh dengan rencana tiga
arah di atas, (3) baru pemetaan sel bila kebutuhan nyata membuktikannya.
Setiap langkah diaudit lisensi dependensinya sebelum ditambahkan; fondasi
saat ini tanpa dependensi eksternal.
