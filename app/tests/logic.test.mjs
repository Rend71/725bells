// Uji logika antarmuka: node --test app/tests/
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  deteksiBentrok,
  indeksBentrok,
  nilaiAlamatServer,
  pesertaBentrok,
  polaBlok,
  rencanaPindah,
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
