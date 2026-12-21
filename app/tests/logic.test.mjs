// Uji logika antarmuka: node --test app/tests/
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  buatDokumen,
  buatKasusBesarSintetis,
  csvPenempatan,
  deteksiBentrok,
  dokumenDariTeks,
  dokumenKeTeks,
  hashDokumen,
  indeksBentrok,
  buatIndeksBentrok,
  buatMesinPerintah,
  kunciUnit,
  nilaiAlamatServer,
  pesertaBentrok,
  pratinjauPindah,
  polaBlok,
  proyeksiTampilan,
  rencanaPindah,
  statusValidatorLokal,
  terapkanPerintah,
  ulangiPerintah,
  urungkanPerintah,
} from "../ui/logic.mjs";

// Muat data dummy generik yang sama dengan yang dipakai mode peramban.
const sumber = readFileSync(new URL("../ui/dummy-data.js", import.meta.url), "utf8");
const jendela = {};
new Function("window", sumber)(jendela);
const data = jendela.DUMMY_725;
const hasil = jendela.HASIL_DEMO_725;

test("hasil demo solver bebas bentrok menurut detektor antarmuka", () => {
  assert.equal(hasil.status, "berhasil");
  assert.deepEqual(deteksiBentrok(data, hasil.penempatan), []);
});

test("memindah kartu ke slot guru yang sama terdeteksi bentrok", () => {
  const penempatan = structuredClone(hasil.penempatan);
  // Dua sesi Matematika guru sama: paksa sesi kedua menimpa sesi pertama.
  const mat = penempatan
    .map((p, i) => [p, i])
    .filter(([p]) => p.guru_ids.includes("G-MAT"));
  assert.ok(mat.length >= 2);
  const [pertama] = mat[0];
  const [, indeksKedua] = mat[1];
  const slotPertama = data.slot.find((s) => s.id === pertama.slot_mulai_id);
  const rencana = rencanaPindah(
    data,
    penempatan[indeksKedua],
    pertama.hari_id,
    slotPertama.urutan,
  );
  assert.equal(rencana.ok, true);
  penempatan[indeksKedua] = rencana.kartuBaru;
  const bentrok = deteksiBentrok(data, penempatan);
  assert.ok(bentrok.some((b) => b.jenis === "guru"));
  assert.ok(indeksBentrok(bentrok).has(indeksKedua));
});

test("blok tidak boleh melintasi istirahat atau keluar hari", () => {
  const kartuBlok = hasil.penempatan.find((p) => p.panjang >= 2);
  assert.ok(kartuBlok);
  // Urutan 3 adalah belajar terakhir sebelum istirahat urutan 4 pada dummy.
  const lintas = rencanaPindah(data, kartuBlok, "H1", 3);
  assert.equal(lintas.ok, false);
  assert.match(lintas.alasan, /istirahat/);
  const keluar = rencanaPindah(data, kartuBlok, "H1", 10);
  assert.equal(keluar.ok, false);
  const sah = rencanaPindah(data, kartuBlok, "H2", 5);
  assert.equal(sah.ok, true);
  assert.equal(sah.kartuBaru.slot_ids.length, kartuBlok.panjang);
});

test("semantik peserta: partisi sejenis sejajar, beda jenis bentrok", () => {
  assert.equal(pesertaBentrok(data, ["AGM-A"], ["AGM-B"]), false);
  assert.equal(pesertaBentrok(data, ["AGM-A"], ["MIN-1"]), true);
  assert.equal(pesertaBentrok(data, ["AGM-A"], ["X-1"]), true);
  assert.equal(pesertaBentrok(data, ["X-1"], ["X-2"]), false);
});

test("pola blok", () => {
  assert.equal(polaBlok(15, 4), "4+4+4+3");
  assert.equal(polaBlok(5, 2), "2+2+1");
  assert.equal(polaBlok(3, 0), "1+1+1");
  assert.equal(polaBlok(3, 3), "3");
});

test("validasi alamat server cermin Rust", () => {
  assert.equal(nilaiAlamatServer("https://jadwal.contoh.org").diterima, true);
  assert.equal(nilaiAlamatServer("http://jadwal.contoh.org").diterima, false);
  assert.equal(nilaiAlamatServer("https://a:b@jadwal.contoh.org").diterima, false);
  const lokal = nilaiAlamatServer("https://192.168.1.10:8443");
  assert.equal(lokal.diterima, true);
  assert.equal(lokal.peringatan.length, 1);
  assert.equal(nilaiAlamatServer("jadwal.contoh.org").diterima, false);
});

test("dokumen: penempatan tersimpan dan termuat, hash cocok dengan Rust", () => {
  const dokumen = buatDokumen(data, hasil.penempatan, { revisi: 3 });
  // Vektor bersama dengan bells725-core dokumen.rs atas dummy yang sama.
  assert.equal(
    hashDokumen(dokumen),
    "33162d5cfc06660ce587037f661bf9966f00bacebf4eff1c2bba3a4d950858c0",
  );
  assert.equal(
    hashDokumen(buatDokumen(data, [])),
    "b378942b43ae88e9a0220e3413914ed825914471da52b3312d9c70268d77cf59",
  );
  const dimuat = dokumenDariTeks(dokumenKeTeks(dokumen));
  assert.equal(dimuat.penempatan.length, hasil.penempatan.length);
  assert.equal(dimuat.revisi, 3);
  assert.equal(hashDokumen(dimuat), hashDokumen(dokumen));
  // Data polos lama dimigrasikan tanpa penempatan.
  const lama = dokumenDariTeks(JSON.stringify(data));
  assert.equal(lama.revisi, 0);
  assert.deepEqual(lama.penempatan, []);
  // Hash rusak ditolak jujur.
  const rusak = JSON.parse(dokumenKeTeks(dokumen));
  rusak.penempatan[0].hari_id = rusak.penempatan[0].hari_id === "H1" ? "H2" : "H1";
  assert.throws(() => dokumenDariTeks(JSON.stringify(rusak)), /hashTidakCocok/);
});

test("perintah sama dari jalur berbeda menghasilkan hash sama; undo/redo", () => {
  const kartu = hasil.penempatan.find((p) => p.panjang === 1);
  const kunci = kunciUnit(kartu);
  const slotAsal = data.slot.find((s) => s.id === kartu.slot_mulai_id);
  const hariLain = data.hari.find((h) => h.id !== kartu.hari_id).id;
  // Tiga "jalur" (seret/ketuk/keyboard/formulir) semuanya membuat
  // objek perintah yang sama; hash hasil wajib identik.
  const hashJalur = ["seret", "ketuk", "keyboard"].map(() => {
    const mesin = buatMesinPerintah(buatDokumen(data, hasil.penempatan));
    const perintah = { jenis: "pindah", kunci, hari_id: hariLain, urutan: slotAsal.urutan };
    assert.equal(terapkanPerintah(mesin, perintah).ok, true);
    return hashDokumen(mesin.dokumen);
  });
  assert.equal(new Set(hashJalur).size, 1);

  const mesin = buatMesinPerintah(buatDokumen(data, hasil.penempatan));
  const hashAwal = hashDokumen(mesin.dokumen);
  terapkanPerintah(mesin, { jenis: "pindah", kunci, hari_id: hariLain, urutan: slotAsal.urutan });
  assert.notEqual(hashDokumen(mesin.dokumen), hashAwal);
  assert.equal(mesin.dokumen.revisi, 1);
  assert.equal(urungkanPerintah(mesin).ok, true);
  assert.equal(hashDokumen(mesin.dokumen), hashAwal, "undo mengembalikan isi persis");
  assert.equal(mesin.dokumen.revisi, 2, "revisi tetap naik pada undo");
  assert.equal(ulangiPerintah(mesin).ok, true);
  assert.equal(hashDokumen(mesin.dokumen), hashJalur[0]);
  // Perintah keras ditolak tanpa mengubah dokumen.
  const blok = hasil.penempatan.find((p) => p.panjang >= 2);
  const sebelum = hashDokumen(mesin.dokumen);
  const tolak = terapkanPerintah(mesin, {
    jenis: "pindah", kunci: kunciUnit(blok), hari_id: "H1", urutan: 3,
  });
  assert.equal(tolak.ok, false);
  assert.equal(hashDokumen(mesin.dokumen), sebelum);
});

test("pratinjau bentrok tiga keadaan dan tawaran tukar eksplisit", () => {
  const indeks = buatIndeksBentrok(data, hasil.penempatan);
  const mat = hasil.penempatan.filter((p) => p.guru_ids.includes("G-MAT"));
  const [pertama, kedua] = mat;
  const slotPertama = data.slot.find((s) => s.id === pertama.slot_mulai_id);
  // Ke slot guru yang sama: lunak beralasan, dengan tawaran tukar.
  const lunak = pratinjauPindah(data, hasil.penempatan, kunciUnit(kedua), pertama.hari_id, slotPertama.urutan, indeks);
  assert.equal(lunak.keadaan, "lunak");
  assert.ok(lunak.alasan.some((a) => a.kode === "bentrok.guru"));
  // Melintasi istirahat: keras.
  const blok = hasil.penempatan.find((p) => p.panjang >= 2);
  const keras = pratinjauPindah(data, hasil.penempatan, kunciUnit(blok), "H1", 3, indeks);
  assert.equal(keras.keadaan, "keras");
  assert.equal(keras.kode, "pindah.lintasIstirahat");
  // Posisi sendiri: bersih sama (batal bersih).
  const sama = pratinjauPindah(data, hasil.penempatan, kunciUnit(pertama), pertama.hari_id, slotPertama.urutan, indeks);
  assert.equal(sama.keadaan, "bersih");
  assert.equal(sama.sama, true);
  // Tukar eksplisit lewat perintah, lalu undo mengembalikan.
  if (lunak.tawaranTukar) {
    const mesin = buatMesinPerintah(buatDokumen(data, hasil.penempatan));
    const hashAwal = hashDokumen(mesin.dokumen);
    const tukar = terapkanPerintah(mesin, {
      jenis: "tukar", kunci: kunciUnit(kedua), kunciLain: lunak.tawaranTukar.kunciLain,
    });
    assert.equal(tukar.ok, true);
    assert.equal(urungkanPerintah(mesin).ok, true);
    assert.equal(hashDokumen(mesin.dokumen), hashAwal);
  }
});

test("proyeksi bersama: grid, detail, dan CSV dari sumber yang sama", () => {
  const proyeksi = proyeksiTampilan(data, hasil.penempatan);
  const totalKartu = proyeksi.hari.reduce((n, h) => n + h.kartu.length, 0);
  assert.equal(totalKartu, hasil.penempatan.length);
  assert.deepEqual(proyeksi.bentrok, []);
  const csv = csvPenempatan(proyeksi);
  assert.equal(csv.trim().split("\n").length, hasil.penempatan.length + 1);
  const status = statusValidatorLokal(data, hasil.penempatan);
  assert.equal(status.sah, true);
  assert.equal(status.lengkap, true);
  const parsial = statusValidatorLokal(data, hasil.penempatan.slice(0, 3));
  assert.equal(parsial.lengkap, false);
  assert.ok(parsial.hilang > 0);
});

test("indeks bentrok grid besar sintetis menemukan bentrok yang sama", () => {
  const besar = buatKasusBesarSintetis(50);
  assert.ok(besar.penempatan.length >= 1000);
  const indeks = buatIndeksBentrok(besar.data, besar.penempatan);
  const bentrok = deteksiBentrok(besar.data, besar.penempatan, indeks);
  assert.ok(bentrok.length > 0, "kasus besar memang memuat bentrok");
  // Setiap bentrok yang dilaporkan benar-benar berbagi slot.
  for (const b of bentrok.slice(0, 50)) {
    const [a, c] = [besar.penempatan[b.indeks[0]], besar.penempatan[b.indeks[1]]];
    assert.ok(a.slot_ids.some((s) => c.slot_ids.includes(s)));
  }
});
