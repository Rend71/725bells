import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  bahasaSah,
  buatPenerjemah,
  KAMUS,
  KUNCI_BAHASA,
  labelDummy,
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
  const kunci = [...html.matchAll(/data-i18n(?:-aria|-placeholder)?="([^"]+)"/g)].map((m) => m[1]);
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
