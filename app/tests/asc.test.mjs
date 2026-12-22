// Uji impor aSc dengan dummy fiktif berbentuk format aSc.
// EN: aSc import tests with fictional aSc-shaped dummies.
import test from "node:test";
import assert from "node:assert/strict";
import { deflateRawSync, deflateSync } from "node:zlib";
import {
  deteksiAsc, rencanaImporAsc, uraiBerkasAsc, uraiTeksAsc, uraiXmlAsc,
} from "../ui/asc.mjs";

const dataDasar = {
  versi_skema: 1,
  hari: ["Senin", "Selasa"].map((nama, i) => ({
    id: `H${i + 1}`, nama, urutan: i + 1, tanggal: null,
  })),
  slot: [1, 2].flatMap((h) => [1, 2, 3, 4].map((u) => ({
    id: `H${h}-S${u}`, hari_id: `H${h}`, urutan: u,
    mulai: `0${6 + u}:00`, selesai: `0${6 + u}:45`,
    jenis: u === 3 ? "istirahat" : "belajar",
  }))),
  guru: [], mapel: [], rombel: [], kelompok: [], ruang: [],
  alokasi: [], aturan: [], pengecualian: [],
};

const tsvPanjang = [
  "hari\tjam\trombel\tmapel\tguru\truang\tpanjang",
  "Senin\t1\tKelas A\tMatematika\tGuru Satu\tRuang 1\t2",
  "Senin\t4\tKelas A\tBahasa\tGuru Dua\tRuang 1\t1",
  "Selasa\t1\tKelas B\tMatematika\tGuru Satu\tRuang 2\t1",
].join("\n");

test("aSc TSV panjang + rencana ganti semua terkunci", () => {
  const hasil = uraiTeksAsc(tsvPanjang);
  assert.equal(hasil.kartuMentah.length, 3);
  const rencana = rencanaImporAsc(dataDasar, [], hasil, { gantiSemua: true });
  assert.equal(rencana.adaGalat, false, JSON.stringify(rencana.galat));
  assert.equal(rencana.penempatanBaru.length, 3);
  assert.equal(rencana.kunciBaru.length, 3);
  assert.equal(rencana.diff.bentrok, 0);
  assert.deepEqual(rencana.dataBaru.rombel.map((r) => r.nama), ["Kelas A", "Kelas B"]);
  const blok = rencana.penempatanBaru.find((p) => p.panjang === 2);
  assert.deepEqual(blok.slot_ids, ["H1-S1", "H1-S2"]);
});

test("aSc grid tempel: sel dobel digabung, label rombel-hari", () => {
  const grid = [
    "\t1\t2\t4",
    "Kelas A - Senin\tMAT|Guru Satu|Ruang 1\tMAT|Guru Satu|Ruang 1\tBHS|Guru Dua|Ruang 1",
    "Kelas B - Selasa\tMAT|Guru Satu|Ruang 2\t\t",
  ].join("\n");
  const hasil = uraiTeksAsc(grid);
  assert.equal(hasil.kartuMentah.length, 3);
  assert.equal(hasil.kartuMentah[0].panjang, 2);
  const rencana = rencanaImporAsc(dataDasar, [], hasil, { gantiSemua: true });
  assert.equal(rencana.penempatanBaru.length, 3);
});

test("aSc CSV titik koma kepala Inggris", () => {
  const csv = "day;period;class;subject;teacher;classroom;duration\n" +
    "Monday;1;Class A;Mathematics;Teacher One;Room 1;1\n";
  const hasil = uraiTeksAsc(csv);
  assert.equal(hasil.kartuMentah[0].hari, 1);
  assert.equal(hasil.kartuMentah[0].mapel, "Mathematics");
});

test("aSc XML 2012: lesson blok + team teaching + card", () => {
  const xml = `<?xml version="1.0"?><timetable>
    <periods><period period="1" name="1" starttime="07:00" endtime="07:45"/>
    <period period="2" name="2" starttime="08:00" endtime="08:45"/></periods>
    <daysdefs><daysdef id="D1" name="Senin-Jumat" short="SJ" days="11000"/></daysdefs>
    <teachers><teacher id="T1" name="Guru Satu" short="GS"/>
    <teacher id="T2" name="Guru Dua" short="GD"/></teachers>
    <subjects><subject id="S1" name="Matematika" short="MAT"/></subjects>
    <classes><class id="C1" name="Kelas A" short="KA"/></classes>
    <classrooms><classroom id="R1" name="Ruang 1" short="R1" capacity="32"/></classrooms>
    <groups><group id="G1" name="Kelompok A" classid="C1"/></groups>
    <lessons><lesson id="L1" subjectid="S1" classids="C1" groupids=""
      teacherids="T1,T2" classroomids="R1" periodspercard="2" periodsperweek="2"/></lessons>
    <cards><card lessonid="L1" classroomids="R1" days="10000" weeks="1" period="1"/></cards>
  </timetable>`;
  const hasil = uraiXmlAsc(xml);
  assert.equal(hasil.kartuMentah.length, 1);
  assert.deepEqual(hasil.kartuMentah[0].guru, ["Guru Satu", "Guru Dua"]);
  assert.equal(hasil.kartuMentah[0].panjang, 2);
  const rencana = rencanaImporAsc(dataDasar, [], hasil, { gantiSemua: true });
  assert.equal(rencana.adaGalat, false);
  assert.equal(rencana.dataBaru.slot.length, 10); // 5 hari x 2 period dari XML
  assert.throws(() => uraiXmlAsc("<!DOCTYPE x><timetable/>"), /xmlDoctype/);
  assert.throws(() => uraiXmlAsc("<html></html>"), /xmlBukanAsc/);
});

// ZIP simpan/deflate minimal untuk fixture XLSX dummy.
// EN: Minimal stored/deflate ZIP for the dummy XLSX fixture.
const CRC = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();
function crc32(byte) {
  let c = 0xffffffff;
  for (const b of byte) c = CRC[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function zipFixture(berkas, deflate = false) {
  const enk = new TextEncoder();
  const bagian = [], direktori = [];
  let offset = 0;
  for (const [nama, isiTeks] of berkas) {
    const isi = enk.encode(isiTeks);
    const padat = deflate ? deflateRawSync(isi) : isi;
    const namaByte = enk.encode(nama);
    const kepala = new DataView(new ArrayBuffer(30));
    kepala.setUint32(0, 0x04034b50, true);
    kepala.setUint16(8, deflate ? 8 : 0, true);
    kepala.setUint32(14, crc32(isi), true);
    kepala.setUint32(18, padat.length, true);
    kepala.setUint32(22, isi.length, true);
    kepala.setUint16(26, namaByte.length, true);
    bagian.push(new Uint8Array(kepala.buffer), namaByte, padat);
    const tengah = new DataView(new ArrayBuffer(46));
    tengah.setUint32(0, 0x02014b50, true);
    tengah.setUint16(10, deflate ? 8 : 0, true);
    tengah.setUint32(16, crc32(isi), true);
    tengah.setUint32(20, padat.length, true);
    tengah.setUint32(24, isi.length, true);
    tengah.setUint16(28, namaByte.length, true);
    tengah.setUint32(42, offset, true);
    direktori.push(new Uint8Array(tengah.buffer), namaByte);
    offset += 30 + namaByte.length + padat.length;
  }
  const ukuranDir = direktori.reduce((n, b) => n + b.length, 0);
  const eocd = new DataView(new ArrayBuffer(22));
  eocd.setUint32(0, 0x06054b50, true);
  eocd.setUint16(8, berkas.length, true);
  eocd.setUint16(10, berkas.length, true);
  eocd.setUint32(12, ukuranDir, true);
  eocd.setUint32(16, offset, true);
  const semua = [...bagian, ...direktori, new Uint8Array(eocd.buffer)];
  const total = semua.reduce((n, b) => n + b.length, 0);
  const hasil = new Uint8Array(total);
  let pos = 0;
  for (const b of semua) { hasil.set(b, pos); pos += b.length; }
  return hasil;
}
const lembarXml = (rows) => `<worksheet><sheetData>${rows.map((row, r) =>
  `<row r="${r + 1}">${row.map((sel, c) =>
    `<c r="${String.fromCharCode(65 + c)}${r + 1}" t="inlineStr"><is><t>${sel}</t></is></c>`).join("")}</row>`).join("")}</sheetData></worksheet>`;

test("aSc XLSX Contracts: entitas + alokasi, deflate", async () => {
  const sheets = [
    ["Teachers", [["name", "short"], ["Guru Satu", "GS"], ["Guru Dua", "GD"]]],
    ["Subjects", [["name", "short"], ["Matematika", "MAT"]]],
    ["Classes", [["name", "short", "students"], ["Kelas A", "KA", "30"]]],
    ["Classrooms", [["name", "short", "capacity"], ["Ruang 1", "R1", "32"]]],
    ["Contracts", [
      ["subject", "teacher", "class", "classroom", "periods per week", "periods per card"],
      ["MAT", "GS", "KA", "R1", "4", "2"],
    ]],
  ];
  const berkas = [
    ["xl/workbook.xml", `<workbook><sheets>${sheets.map(([nama], i) =>
      `<sheet name="${nama}" sheetId="${i + 1}" r:id="rId${i + 1}"/>`).join("")}</sheets></workbook>`],
    ["xl/_rels/workbook.xml.rels", `<Relationships>${sheets.map((_, i) =>
      `<Relationship Id="rId${i + 1}" Target="worksheets/sheet${i + 1}.xml"/>`).join("")}</Relationships>`],
    ...sheets.map(([, rows], i) => [`xl/worksheets/sheet${i + 1}.xml`, lembarXml(rows)]),
  ];
  const hasil = await uraiBerkasAsc(zipFixture(berkas, true), "dummy.xlsx");
  assert.equal(hasil.sumber, "xlsx-asc");
  assert.equal(hasil.guru.length, 2);
  assert.equal(hasil.alokasiMentah.length, 1);
  assert.equal(hasil.alokasiMentah[0].total_jp, 4);
  const rencana = rencanaImporAsc(dataDasar, [], hasil, { gantiSemua: true });
  assert.equal(rencana.dataBaru.alokasi.length, 1);
  assert.equal(rencana.dataBaru.alokasi[0].total_jp, 4);
  assert.equal(rencana.dataBaru.rombel[0].jumlah_peserta, 30);
  assert.equal(rencana.penempatanBaru.length, 0);
});

test("aSc PDF teks tabel + watermark disaring", async () => {
  const isi = [
    "BT (aSc Timetables demo version watermark) Tj T*",
    "(Senin) Tj (1) Tj (KelasA) Tj (Matematika) Tj (GuruSatu) Tj (Ruang1) Tj T*",
    "(Selasa) Tj (1) Tj (KelasB) Tj (Bahasa) Tj (GuruDua) Tj (Ruang2) Tj ET",
  ].join("\n");
  const padat = deflateSync(Buffer.from(isi, "latin1"));
  const pdf = Buffer.concat([
    Buffer.from(`%PDF-1.4\n1 0 obj<</Length ${padat.length}/Filter/FlateDecode>>stream\n`, "latin1"),
    padat,
    Buffer.from("\nendstream endobj\n%%EOF", "latin1"),
  ]);
  const hasil = await uraiBerkasAsc(new Uint8Array(pdf), "dummy.pdf");
  assert.equal(hasil.sumber, "pdf-asc");
  assert.equal(hasil.kartuMentah.length, 2);
});

test(".roz dideteksi dan ditolak jujur, bukan ditebak", async () => {
  const roz = new Uint8Array([
    0xb7, 0x03, 0x00, 0x00, 5, ...new TextEncoder().encode("ASCTT"),
    1, 2, 3, 9, ...new TextEncoder().encode("ASCTT_END"),
  ]);
  assert.equal(deteksiAsc(roz, "jadwal.roz"), "roz");
  await assert.rejects(() => uraiBerkasAsc(roz, "jadwal.roz"), /asc\.roz/);
});

test("rencana aSc: bentrok terdeteksi, jam di luar slot galat, 10 kartu diperingatkan", () => {
  const bentrok = uraiTeksAsc([
    "hari\tjam\trombel\tmapel\tguru\truang",
    "Senin\t1\tKelas A\tMatematika\tGuru Satu\tRuang 1",
    "Senin\t1\tKelas B\tBahasa\tGuru Satu\tRuang 2",
  ].join("\n"));
  assert.equal(rencanaImporAsc(dataDasar, [], bentrok, { gantiSemua: true }).diff.bentrok, 1);
  const luar = uraiTeksAsc("hari\tjam\trombel\tmapel\tguru\nSenin\t9\tKelas A\tMatematika\tGuru Satu");
  const rencanaLuar = rencanaImporAsc(dataDasar, [], luar, { gantiSemua: true });
  assert.equal(rencanaLuar.adaGalat, true);
  assert.ok(rencanaLuar.galat.includes("asc.jamDiLuarSlot"));
  const sepuluh = uraiXmlAsc(`<timetable><teachers><teacher id="T1" name="Guru Satu"/></teachers>
    <subjects><subject id="S1" name="Matematika"/></subjects>
    <classes><class id="C1" name="Kelas A"/></classes>
    <lessons><lesson id="L1" subjectid="S1" classids="C1" teacherids="T1" periodspercard="1" periodsperweek="10"/></lessons>
    <cards>${Array.from({ length: 10 }, (_, i) =>
      `<card lessonid="L1" days="10000" period="${i + 1}"/>`).join("")}</cards></timetable>`);
  assert.ok(sepuluh.peringatan.includes("asc.dugaanTerpotong10"));
});
