# Rencana Aplikasi Android, Windows, dan Linux

**Bahasa Indonesia** | [English](apk.en.md)

Status: prototipe Tauri lokal ada di `app/` (lihat
`docs/tauri-prototipe.md`); rilis Android/Windows/Linux bertanda tangan
masih rencana. `bells725-core` dipakai ulang apa adanya oleh prototipe.

Sasaran distribusi publik adalah APK Android, EXE/MSI Windows, dan paket
Linux yang steril: tanpa alamat server, kredensial, logo organisasi, tema
khas, atau data pengguna tertanam. Saat setup pertama, pengguna memilih
mode lokal/offline atau memasukkan alamat layanan privat/internal yang ia
kelola sendiri, lalu masuk dengan akunnya. Layanan itu berada di depan
database; klien publik tidak pernah mengakses database mentah langsung.

## Pilihan jalur

1. **Inti Rust + kulit native tipis** (disarankan untuk jangka panjang):
   `bells725-core` dikompilasi sebagai pustaka Android (target
   `aarch64-linux-android` dan kawan-kawan), dijembatani UniFFI atau JNI
   tipis, antarmuka Kotlin/Jetpack Compose. Solver dan model tetap satu
   sumber kebenaran dengan CLI.
2. **Tauri mobile / webview**: antarmuka web di atas inti Rust yang sama.
   Prototipe desktop lokal sudah membuktikan grid, ketuk-pindah/seret,
   solver di perangkat, dan draf offline; ukuran dan perilaku webview
   Android kelas bawah masih wajib diuji sebelum diputuskan final.
3. **Flutter + FFI**: masuk akal hanya bila tim sudah memakai Flutter;
   jembatan FFI manual lebih banyak pekerjaan daripada UniFFI.

Keputusan diambil sesudah prototipe tampilan jadwal dinilai di perangkat
nyata; fondasi ini tidak mengunci pilihan.

## Syarat yang tidak boleh dilanggar

- **Offline-first**: data induk tersimpan lokal (berkas JSON kanonis di
  penyimpanan aplikasi); solver berjalan di perangkat; sinkronisasi
  mengikuti `docs/sinkronisasi.md` dan tidak menjadi syarat memakai
  aplikasi.
- **Tidak ada rahasia di APK**: tidak ada token, client secret, atau kunci
  API tertanam. OAuth memakai PKCE dan token refresh di Android Keystore.
- **Kunci penandatanganan** (keystore rilis) disimpan di luar repo,
  dicadangkan terenkripsi, dan tidak pernah dibagikan lewat chat.
- **Izin minimal**: tanpa izin yang tidak dibutuhkan fitur; akses berkas
  lewat pemilih berkas sistem, bukan izin penyimpanan luas.
- **Data dummy saja** di repo dan tangkapan layar; data nyata hanya di
  perangkat pemilik dan salinan sinkronisasinya.
- Ukuran dan kecepatan diuji di perangkat kelas bawah: solver dibatasi
  node dan waktu, dapat dibatalkan lewat token kooperatif, melaporkan
  progres berkala, pekerjaan berat di luar utas antarmuka, dan hasil
  parsial tidak pernah ditampilkan sebagai jadwal jadi.

## Langkah berikutnya yang masuk akal

1. Prototipe baca-saja: tampilkan hasil `725bells demo` sebagai tabel
   per rombel/guru dari JSON.
2. Jembatan UniFFI untuk `validasi` dan `selesaikan`, uji di perangkat.
3. Editor data induk sederhana (hari/slot/guru/alokasi/aturan) dengan
   validasi langsung dari inti.
4. Sinkronisasi sesuai desain, sesudah audit keamanan jalur OAuth.
