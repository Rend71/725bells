import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  bahasaSah,
  buatPenerjemah,
  KAMUS,
  KUNCI_BAHASA,
  labelDummy,
  labelDummyTeks,
  terjemahkanPesanRust,
} from "../ui/i18n.mjs";

test("kamus ID dan EN mempunyai kunci yang sama persis", () => {
  assert.deepEqual(Object.keys(KAMUS.en).sort(), Object.keys(KAMUS.id).sort());
  for (const bahasa of ["id", "en"]) {
    for (const [kunci, teks] of Object.entries(KAMUS[bahasa])) {
      assert.ok(teks.trim(), `${bahasa}:${kunci} kosong`);
    }
  }
});

test("toggle bahasa mengubah teks kunci, parameter, dan fallback aman", () => {
  const id = buatPenerjemah("id");
  const en = buatPenerjemah("en");
  assert.equal(id("nav.jadwal"), "Jadwal");
  assert.equal(en("nav.jadwal"), "Timetable");
  assert.equal(en("pindah.berhasilBentrok", { jumlah: 2 }).includes("2 conflicts"), true);
  assert.equal(buatPenerjemah("xx")("nav.jadwal"), "Jadwal");
  assert.equal(bahasaSah("en"), "en");
  assert.equal(KUNCI_BAHASA, "725bells-bahasa");
});

test("semua kunci statis HTML tersedia dan tombol ID/EN ada", () => {
  const html = readFileSync(new URL("../ui/index.html", import.meta.url), "utf8");
  const kunci = [...html.matchAll(/data-i18n(?:-aria|-placeholder|-content)?="([^"]+)"/g)].map((m) => m[1]);
  assert.ok(kunci.length > 80);
  for (const k of kunci) {
    assert.ok(KAMUS.id[k], `kunci ID hilang: ${k}`);
    assert.ok(KAMUS.en[k], `kunci EN hilang: ${k}`);
  }
  assert.match(html, /data-bahasa="id"[^>]*aria-pressed="true"/);
  assert.match(html, /data-bahasa="en"[^>]*aria-pressed="false"/);
  assert.match(html, /class="pemilih-bahasa" role="group"/);
});

test("pesan dinamis dan pesan Rust utama tersedia dua bahasa", () => {
  const en = buatPenerjemah("en");
  assert.match(en("bentrok.guru", { nama: "A" }), /Teacher conflict/);
  assert.match(en("susun.parsialPesan", { status: "failed", alasan: "x" }), /partial placement/);
  assert.equal(
    terjemahkanPesanRust("tidak ada penempatan yang memenuhi semua aturan keras", "en"),
    "no placement satisfies all hard rules",
  );
  assert.match(
    terjemahkanPesanRust("alokasi 'A1': guru 'G1' tidak dikenal", "en"),
    /unknown teacher/,
  );
  assert.match(terjemahkanPesanRust("guru +G1", "en"), /^teacher \+G1$/);
  assert.equal(terjemahkanPesanRust("teks data pengguna", "id"), "teks data pengguna");
});

test("label dummy diterjemahkan hanya untuk data dummy", () => {
  assert.equal(labelDummy("Senin", "en", true), "Monday");
  assert.equal(labelDummy("Rombel X-1", "en", true), "Class Group X-1");
  assert.equal(labelDummy("Senin", "en", false), "Senin");
  assert.equal(labelDummy("Nama Pengguna", "en", true), "Nama Pengguna");
});

// EN: Placeholder parity, example labels, and service messages.
test("parameter placeholder ID dan EN sama persis / placeholder parity", () => {
  const parameter = (teks) => [...teks.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
  for (const kunci of Object.keys(KAMUS.id)) {
    assert.deepEqual(parameter(KAMUS.en[kunci]), parameter(KAMUS.id[kunci]), kunci);
  }
});

test("semua label contoh dummy punya Inggris / every dummy example label has English", () => {
  const contoh = JSON.parse(readFileSync(new URL("../../contoh/dummy.json", import.meta.url), "utf8"));
  const csv = readFileSync(new URL("../../contoh/dummy.csv", import.meta.url), "utf8");
  const label = new Set();
  for (const daftar of Object.values(contoh)) {
    if (!Array.isArray(daftar)) continue;
    for (const e of daftar) {
      if (e.nama) label.add(e.nama);
      if (e.jenis && ["agama", "peminatan"].includes(e.jenis)) label.add(e.jenis);
      if (e.keterangan) label.add(e.keterangan);
    }
  }
  for (const nama of label) {
    assert.notEqual(labelDummy(nama, "en", true), nama, `label EN hilang: ${nama}`);
    assert.ok(csv.includes(nama) || ["agama", "peminatan"].includes(nama) || nama.startsWith("Pengajar"), nama);
  }
  assert.equal(
    labelDummyTeks("Matematika (Rombel X-1; Guru Matematika; Laboratorium 1)", "en", true),
    "Mathematics (Class Group X-1; Mathematics Teacher; Laboratory 1)",
  );
  assert.equal(labelDummyTeks("Matematika", "en", false), "Matematika");
});

test("pesan layanan Rust app/ diterjemahkan / app Rust service messages translate", () => {
  const kasus = [
    ["format tidak dikenal: xml (pakai json atau csv)", /unknown format: xml \(use json or csv\)/],
    ["format tidak dikenal: xml (pakai dokumen, json, csv, atau csv-matriks)", /unknown format/],
    ["ukuran benchmark tidak dikenal: raksasa", /unknown benchmark size/],
    ["nama draf harus 1–64 karakter", /draft name must be/],
    ["draf tidak ditemukan: contoh", /draft not found/],
    ["keadaan solver terkunci", /solver state is locked/],
    ["folder data aplikasi tidak tersedia: x", /app data folder is unavailable/],
    ["utas solver gagal: x", /solver thread failed/],
    ["utas benchmark gagal: x", /benchmark thread failed/],
    ["solver sedang berjalan; batalkan dulu sebelum menjalankan lagi", /already running/],
    ["draf lokal \"contoh\"", /local draft "contoh"/],
  ];
  for (const [pesan, pola] of kasus) assert.match(terjemahkanPesanRust(pesan, "en"), pola, pesan);
});
