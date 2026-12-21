// Benchmark grid besar sintetis (logika murni, tanpa DOM):
//   node app/tests/benchmark-grid.mjs
// Angka adalah ukuran mesin pengembangan ini, bukan perangkat Android kelas bawah. Render DOM diukur benchmark-grid.html dan aplikasi nyata di benchmark-aplikasi.html (peramban, waktu nyata — jangan pakai --virtual-time-budget, performance.now ikut virtual).
// EN: Large synthetic grid benchmark (pure logic, no DOM): node app/tests/benchmark-grid.mjs. Numbers are this development machine's, not a low-end Android device; DOM rendering is measured by benchmark-grid.html and the real app by benchmark-aplikasi.html (browser, real time — never --virtual-time-budget, performance.now goes virtual too).
import {
  buatDokumen,
  buatIndeksBentrok,
  buatKasusBesarSintetis,
  buatMesinPerintah,
  deteksiBentrok,
  dokumenDariTeks,
  dokumenKeTeks,
  hashDokumen,
  kunciUnit,
  pratinjauPindah,
  proyeksiTampilan,
  statusValidatorLokal,
  terapkanPerintah,
  urungkanPerintah,
} from "../ui/logic.mjs";

// Pemanasan sekali lalu median+min: min paling tahan gangguan mesin
// bersama, median menunjukkan keadaan lazim.
// EN: One warmup, then median+min: min resists shared-machine noise best, median shows the typical case.
function ukur(nama, fn, ulangan = 7) {
  let hasil = fn();
  const waktu = [];
  for (let i = 0; i < ulangan; i++) {
    const mulai = performance.now();
    hasil = fn();
    waktu.push(performance.now() - mulai);
  }
  waktu.sort((a, b) => a - b);
  console.log(`${nama}: median ${waktu[Math.floor(ulangan / 2)].toFixed(1)} ms (min ${waktu[0].toFixed(1)}, maks/max ${waktu[ulangan - 1].toFixed(1)})`);
  return hasil;
}

for (const rombel of [50, 84]) {
  const { data, penempatan } = buatKasusBesarSintetis(rombel);
  const dokumen = buatDokumen(data, penempatan);
  console.log(`\n== ${penempatan.length} kartu/cards (${rombel} rombel sintetis / synthetic class groups) ==`);
  const indeks = ukur("buat indeks bentrok / build conflict index", () => buatIndeksBentrok(data, penempatan));
  const bentrok = ukur("deteksi bentrok (indeks) / conflict detection (indexed)", () => deteksiBentrok(data, penempatan, indeks));
  console.log(`   bentrok ditemukan/conflicts found: ${bentrok.length}`);
  ukur("proyeksi tampilan / display projection", () => proyeksiTampilan(data, penempatan));
  ukur("status validator lokal / local validator status", () => statusValidatorLokal(data, penempatan, bentrok));
  const kunci = kunciUnit(penempatan[0]);
  ukur("pratinjau pindah x100 / move preview x100", () => {
    for (let i = 0; i < 100; i++) pratinjauPindah(data, penempatan, kunci, "H3", 6, indeks);
  });
  ukur("perintah pindah + urungkan x100 / move + undo command x100", () => {
    const mesin = buatMesinPerintah(buatDokumen(data, penempatan));
    for (let i = 0; i < 100; i++) {
      terapkanPerintah(mesin, { jenis: "pindah", kunci, hari_id: "H3", urutan: 6 });
      urungkanPerintah(mesin);
    }
  });
  ukur("hash dokumen / document hash", () => hashDokumen(dokumen));
  const teks = ukur("simpan: dokumen ke teks (autosave/draf) / save: document to text (autosave/draft)", () => dokumenKeTeks(dokumen), 5);
  console.log(`   ukuran teks/size: ${(teks.length / 1024).toFixed(0)} KiB`);
  ukur("muat: teks ke dokumen + verifikasi hash / load: text to document + hash check", () => dokumenDariTeks(teks), 5);
}
