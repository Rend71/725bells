// Benchmark grid besar sintetis (logika murni, tanpa DOM):
//   node app/tests/benchmark-grid.mjs
// Angka adalah ukuran mesin pengembangan ini, bukan perangkat kelas
// bawah/Poco X6. Render DOM diukur benchmark-grid.html di peramban.
import {
  buatDokumen,
  buatIndeksBentrok,
  buatKasusBesarSintetis,
  buatMesinPerintah,
  deteksiBentrok,
  hashDokumen,
  kunciUnit,
  pratinjauPindah,
  proyeksiTampilan,
  terapkanPerintah,
  urungkanPerintah,
} from "../ui/logic.mjs";

function ukur(nama, fn, ulangan = 5) {
  const waktu = [];
  let hasil;
  for (let i = 0; i < ulangan; i++) {
    const mulai = performance.now();
    hasil = fn();
    waktu.push(performance.now() - mulai);
  }
  waktu.sort((a, b) => a - b);
  console.log(`${nama}: median ${waktu[Math.floor(ulangan / 2)].toFixed(1)} ms (min ${waktu[0].toFixed(1)}, maks ${waktu[ulangan - 1].toFixed(1)})`);
  return hasil;
}

for (const rombel of [50, 84]) {
  const { data, penempatan } = buatKasusBesarSintetis(rombel);
  console.log(`\n== ${penempatan.length} kartu (${rombel} rombel sintetis) ==`);
  const indeks = ukur("buat indeks bentrok", () => buatIndeksBentrok(data, penempatan));
  const bentrok = ukur("deteksi bentrok (indeks)", () => deteksiBentrok(data, penempatan, indeks));
  console.log(`   bentrok ditemukan: ${bentrok.length}`);
  ukur("proyeksi tampilan", () => proyeksiTampilan(data, penempatan));
  const kunci = kunciUnit(penempatan[0]);
  ukur("pratinjau pindah x100", () => {
    for (let i = 0; i < 100; i++) pratinjauPindah(data, penempatan, kunci, "H3", 6, indeks);
  });
  ukur("perintah pindah + urungkan x100", () => {
    const mesin = buatMesinPerintah(buatDokumen(data, penempatan));
    for (let i = 0; i < 100; i++) {
      terapkanPerintah(mesin, { jenis: "pindah", kunci, hari_id: "H3", urutan: 6 });
      urungkanPerintah(mesin);
    }
  });
  ukur("hash dokumen", () => hashDokumen(buatDokumen(data, penempatan)));
}
