// Uji logika antarmuka: node --test app/tests/
// EN: Interface-logic tests: node --test app/tests/
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  buatDokumen,
  buatKasusBesarSintetis,
  hariTerurut,
  serialisasiKanonis,
  sha256Hex,
  slotHari,
  unitDiharapkan,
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
// EN: Load the same generic dummy data browser mode uses.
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
  // EN: Two Mathematics sessions with the same teacher: force the second onto the first.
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
  // EN: Order 3 is the last learning slot before the order-4 break in the dummy data.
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
  // EN: Shared vector with bells725-core dokumen.rs over the same dummy data.
  assert.equal(
    hashDokumen(dokumen),
    "f137d57c5f66b952ca2f6dbc47743365a86cc495b9ad41d3c3ee242c44ba8244",
  );
  assert.equal(
    hashDokumen(buatDokumen(data, [])),
    "6218db89eb5d916e4e2b8db063a511e5587ca84068ebae2548ef253df0925136",
  );
  const dimuat = dokumenDariTeks(dokumenKeTeks(dokumen));
  assert.equal(dimuat.penempatan.length, hasil.penempatan.length);
  assert.equal(dimuat.revisi, 3);
  assert.equal(hashDokumen(dimuat), hashDokumen(dokumen));
  // Data polos lama dimigrasikan tanpa penempatan.
  // EN: Legacy plain data migrates without placements.
  const lama = dokumenDariTeks(JSON.stringify(data));
  assert.equal(lama.revisi, 0);
  assert.deepEqual(lama.penempatan, []);
  // Hash rusak ditolak jujur.
  // EN: A damaged hash is rejected honestly.
  const rusak = JSON.parse(dokumenKeTeks(dokumen));
  rusak.penempatan[0].hari_id = rusak.penempatan[0].hari_id === "H1" ? "H2" : "H1";
  assert.throws(() => dokumenDariTeks(JSON.stringify(rusak)), /hashTidakCocok/);
  // Bentuk rusak tidak menjadi jadwal kosong diam-diam (simulasi bug 3).
  // EN: Malformed shapes never silently become an empty timetable.
  for (const teks of ["null", "[]", "42", "\"x\"", "{}", "{\"asing\":1}", "{\"data\":null}"]) {
    assert.throws(() => dokumenDariTeks(teks), /bentukTidakSah/, teks);
  }
});

test("perintah sama dari jalur berbeda menghasilkan hash sama; undo/redo", () => {
  const kartu = hasil.penempatan.find((p) => p.panjang === 1);
  const kunci = kunciUnit(kartu);
  const slotAsal = data.slot.find((s) => s.id === kartu.slot_mulai_id);
  const hariLain = data.hari.find((h) => h.id !== kartu.hari_id).id;
  // Tiga "jalur" (seret/ketuk/keyboard/formulir) semuanya membuat
  // objek perintah yang sama; hash hasil wajib identik.
  // EN: Three paths (drag/tap/keyboard/form) all build the same command object; result hashes must be identical.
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
  // EN: Hard commands are rejected without changing the document.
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
  // EN: Onto the same teacher's slot: soft with a reason and a swap offer.
  const lunak = pratinjauPindah(data, hasil.penempatan, kunciUnit(kedua), pertama.hari_id, slotPertama.urutan, indeks);
  assert.equal(lunak.keadaan, "lunak");
  assert.ok(lunak.alasan.some((a) => a.kode === "bentrok.guru"));
  // Melintasi istirahat: keras.
  // EN: Crossing a break: hard.
  const blok = hasil.penempatan.find((p) => p.panjang >= 2);
  const keras = pratinjauPindah(data, hasil.penempatan, kunciUnit(blok), "H1", 3, indeks);
  assert.equal(keras.keadaan, "keras");
  assert.equal(keras.kode, "pindah.lintasIstirahat");
  // Posisi sendiri: bersih sama (batal bersih).
  // EN: Own position: clean and identical (clean cancel).
  const sama = pratinjauPindah(data, hasil.penempatan, kunciUnit(pertama), pertama.hari_id, slotPertama.urutan, indeks);
  assert.equal(sama.keadaan, "bersih");
  assert.equal(sama.sama, true);
  // Tukar eksplisit lewat perintah, lalu undo mengembalikan.
  // EN: Explicit swap via command, then undo restores it.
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
  // EN: Every reported conflict truly shares a slot.
  for (const b of bentrok.slice(0, 50)) {
    const [a, c] = [besar.penempatan[b.indeks[0]], besar.penempatan[b.indeks[1]]];
    assert.ok(a.slot_ids.some((s) => c.slot_ids.includes(s)));
  }
});

// --- Fase 2 ------------------------------------------------------------------
// EN: Phase 2.
import {
  csvMatriks,
  daftarBelumTerpasang,
  matriksBeban,
  matriksJadwal,
  periksaKelayakan,
  rencanaImporMassal,
  rujukanEntitas,
  uraiCsv,
  uraiCsvPenempatan,
  uraiImporMassal,
  xlsxMatriks,
} from "../ui/logic.mjs";

test("kunci sel: perintah kunci, pindah ditolak, undo/redo, tersimpan", () => {
  const mesin = buatMesinPerintah(buatDokumen(data, hasil.penempatan));
  const kunci = kunciUnit(hasil.penempatan[0]);
  assert.equal(terapkanPerintah(mesin, { jenis: "kunci", kunci, terkunci: true }).ok, true);
  assert.deepEqual(mesin.dokumen.kunci, [kunci]);
  const kartu = mesin.dokumen.penempatan[0];
  const hariLain = data.hari.find((h) => h.id !== kartu.hari_id);
  const pindah = terapkanPerintah(mesin, { jenis: "pindah", kunci, hari_id: hariLain.id, urutan: 1 });
  assert.equal(pindah.ok, false);
  assert.equal(pindah.kode, "kunci.terkunci");
  const pratinjau = pratinjauPindah(data, mesin.dokumen.penempatan, kunci, hariLain.id, 1,
    buatIndeksBentrok(data, mesin.dokumen.penempatan), new Set([kunci]));
  assert.equal(pratinjau.keadaan, "keras");
  assert.equal(pratinjau.kode, "kunci.terkunci");
  // Tersimpan di dokumen v2 dan termuat utuh.
  // EN: Stored in document v2 and loaded intact.
  const dimuat = dokumenDariTeks(dokumenKeTeks(mesin.dokumen));
  assert.deepEqual(dimuat.kunci, [kunci]);
  assert.equal(hashDokumen(dimuat), hashDokumen(mesin.dokumen));
  // Undo membuka kunci, redo mengunci lagi.
  // EN: Undo unlocks, redo locks again.
  assert.equal(urungkanPerintah(mesin).ok, true);
  assert.deepEqual(mesin.dokumen.kunci, []);
  assert.equal(ulangiPerintah(mesin).ok, true);
  assert.deepEqual(mesin.dokumen.kunci, [kunci]);
});

test("sunting-data: ganti nama mempertahankan kartu, ubah alokasi menggugurkan", () => {
  const mesin = buatMesinPerintah(buatDokumen(data, hasil.penempatan));
  const dataBaru = structuredClone(data);
  dataBaru.guru[0].nama = "Guru Contoh Baru";
  const r1 = terapkanPerintah(mesin, { jenis: "sunting-data", data: dataBaru });
  assert.equal(r1.ok, true);
  assert.equal(r1.dibuang, 0);
  assert.equal(mesin.dokumen.penempatan.length, hasil.penempatan.length);
  // Ubah total JP satu alokasi: sesi berlebih gugur dan dilaporkan.
  // EN: Change one allocation's total periods: excess sessions drop and are reported.
  const dataBaru2 = structuredClone(mesin.dokumen.data);
  const alokasi = dataBaru2.alokasi[0];
  alokasi.total_jp = Math.max(1, alokasi.total_jp - 1);
  const r2 = terapkanPerintah(mesin, { jenis: "sunting-data", data: dataBaru2 });
  assert.equal(r2.ok, true);
  assert.ok(r2.dibuang >= 1, `dibuang=${r2.dibuang}`);
  assert.equal(mesin.dokumen.parsial, true);
  assert.equal(urungkanPerintah(mesin).ok, true);
  assert.equal(mesin.dokumen.penempatan.length, hasil.penempatan.length);
});

test("kelayakan cermin: dummy layak, beban berlebih mustahil", () => {
  assert.ok(periksaKelayakan(data).every((t) => t.tingkat !== "mustahil"));
  const rusak = structuredClone(data);
  rusak.alokasi[0].total_jp = 999;
  rusak.alokasi[0].blok = 1;
  const temuan = periksaKelayakan(rusak);
  assert.ok(temuan.some((t) => t.kode === "kelayakan.guruPenuh" && t.kebutuhan > t.kapasitas));
  assert.ok(temuan.some((t) => t.kode === "kelayakan.pesertaPenuh"));
  // Tanpa peserta + rujukan hantu: mustahil, bukan diam (bug 1+4).
  // EN: No participants plus ghost references: impossible, not silent.
  const hantu = structuredClone(data);
  hantu.alokasi[0].peserta = [];
  hantu.alokasi[1].guru_ids = ["GURU-HANTU"];
  const temuanHantu = periksaKelayakan(hantu);
  assert.ok(temuanHantu.some((t) => t.kode === "kelayakan.tanpaPeserta"));
  assert.ok(temuanHantu.some((t) => t.kode === "kelayakan.rujukanHantu"));
});

test("matriks beban, belum terpasang, dan rujukan hapus", () => {
  const matriks = matriksBeban(data);
  assert.equal(matriks.guru.length, data.guru.length);
  assert.ok(matriks.kapasitas > 0);
  const totalSel = matriks.guru.reduce(
    (n, g) => n + matriks.peserta.reduce((m, p) => m + matriks.sel(g.id, p.id), 0), 0);
  assert.ok(totalSel > 0);
  assert.deepEqual(daftarBelumTerpasang(data, hasil.penempatan), []);
  const kurang = daftarBelumTerpasang(data, hasil.penempatan.slice(1));
  assert.equal(kurang.length, 1);
  assert.ok(rujukanEntitas(data, "guru", data.alokasi[0].guru_ids[0]).length >= 1);
  assert.deepEqual(rujukanEntitas(data, "guru", "G-TIDAK-ADA"), []);
});

test("impor massal CSV/JSON: dry-run diff tambah/ubah/tetap/galat", () => {
  const csv = "id,nama\nG-BARU,Guru Baru\n" +
    `${data.guru[0].id},${data.guru[0].nama}\n` +
    `${data.guru[1].id},Nama Berubah\n` +
    ",Tanpa Id\n";
  const baris = uraiImporMassal("guru", "csv", csv);
  const rencana = rencanaImporMassal(data, "guru", baris);
  assert.deepEqual(rencana.diff.map((d) => d.aksi), ["tambah", "tetap", "ubah", "galat"]);
  assert.equal(rencana.adaGalat, true);
  assert.equal(rencana.dataBaru.guru.length, data.guru.length + 1);
  const json = uraiImporMassal("alokasi", "json", JSON.stringify([{
    id: "A-BARU", mapel_id: data.mapel[0].id, guru_ids: [data.guru[0].id],
    peserta: [data.rombel[0].id], ruang_ids: [], total_jp: 4, blok: 2,
    mode: "gabungan", grup_paralel: null,
  }]));
  assert.equal(json[0].galat.length, 0);
  assert.equal(json[0].entitas.mode, "gabungan");
  assert.throws(() => uraiImporMassal("guru", "csv", "nama,id\nX,Y\n"), /kepalaTidakCocok/);
  // Rujukan hantu ditolak di dry-run, tidak masuk dataBaru (bug 1).
  // EN: Ghost references are rejected in the dry run and never enter the new data.
  const barisHantu = uraiImporMassal("alokasi", "json", JSON.stringify([{
    id: "A-HANTU", mapel_id: "TIDAK-ADA", guru_ids: ["TIDAK-ADA"],
    peserta: ["TIDAK-ADA"], ruang_ids: ["TIDAK-ADA"], total_jp: 2, blok: 1,
    mode: "terpisah", grup_paralel: null,
  }]));
  const rencanaHantu = rencanaImporMassal(data, "alokasi", barisHantu);
  assert.equal(rencanaHantu.adaGalat, true);
  assert.equal(rencanaHantu.diff[0].aksi, "galat");
  assert.deepEqual(rencanaHantu.diff[0].galat, ["impor.rujukanHantu"]);
  assert.equal(rencanaHantu.dataBaru.alokasi.length, data.alokasi.length);
  const barisKelompok = uraiImporMassal("kelompok", "json", JSON.stringify([{
    id: "K-HANTU", nama: "Kelompok Hantu", jenis: "agama",
    rombel_ids: ["ROMBEL-HANTU"], jumlah_peserta: null,
  }]));
  assert.equal(rencanaImporMassal(data, "kelompok", barisKelompok).adaGalat, true);
});

test("ekspor setara: CSV matriks, XLSX sel per sel, CSV penempatan bolak-balik", () => {
  const matriks = matriksJadwal(data, hasil.penempatan);
  const csv = csvMatriks(data, hasil.penempatan);
  const barisCsv = uraiCsv(csv);
  assert.equal(barisCsv[0][4], matriks.hari[0].nama);
  assert.equal(barisCsv.length, matriks.baris.length + 1);
  for (let i = 0; i < matriks.baris.length; i++) {
    assert.deepEqual(barisCsv[i + 1].slice(4), matriks.baris[i].sel);
  }
  // XLSX: baca ZIP simpan + XML lembar, bandingkan sel per sel.
  // EN: XLSX: read the stored ZIP plus sheet XML and compare cell by cell.
  const xlsx = xlsxMatriks(data, hasil.penempatan);
  assert.equal(String.fromCharCode(xlsx[0], xlsx[1]), "PK");
  const teksZip = new TextDecoder("utf-8", { fatal: false }).decode(xlsx);
  const lembar = teksZip.slice(teksZip.indexOf("<sheetData>"), teksZip.indexOf("</sheetData>"));
  const selXlsx = [...lembar.matchAll(/<t[^>]*>([^<]*)<\/t>/g)].map((m) => m[1]
    .replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&quot;", '"').replaceAll("&amp;", "&"));
  const selCsvDatar = barisCsv.flat().filter((s) => s !== "");
  assert.deepEqual(selXlsx, selCsvDatar);
  // CSV penempatan ekspor -> urai balik: jumlah dan isi sama.
  // EN: Placement CSV export parsed back: same count and content.
  const proyeksi = proyeksiTampilan(data, hasil.penempatan);
  const balik = uraiCsvPenempatan(csvPenempatan(proyeksi));
  assert.equal(balik.length, hasil.penempatan.length);
  assert.ok(balik.every((b) => b.mapel && b.hari && b.urutan_mulai));
});

test("performa Fase 3: serialisasi/SHA/kunci/proyeksi setara jalur lama", () => {
  // Vektor SHA-256 baku + pelolosan kanonis karakter kontrol/kutip.
  // EN: Standard SHA-256 vectors plus canonical escaping of control/quote characters.
  assert.equal(sha256Hex(""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
  assert.equal(sha256Hex("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
  assert.equal(
    serialisasiKanonis({ b: 'a"b\\c\nd\u0001e', a: [1, null, true] }),
    '{"a":[1,null,true],"b":"a\\"b\\\\c\\nd\\u0001e"}',
  );
  // Kunci unit: peserta tak terurut dan tunggal menghasilkan kunci sama.
  // EN: Unit key: unsorted and single participants produce the same key.
  assert.equal(
    kunciUnit({ alokasi_id: "A", peserta: ["R2", "R1"], sesi_ke: 0 }),
    kunciUnit({ alokasi_id: "A", peserta: ["R1", "R2"], sesi_ke: 0 }),
  );
  assert.equal(kunciUnit({ alokasi_id: "A", peserta: ["R1"], sesi_ke: 2 }), "A\u0001R1\u00012");
  // Proyeksi dengan indeks/bentrok serahan sama persis dengan hitung sendiri.
  // EN: Projection with handed-in index/conflicts equals computing its own.
  const besar = buatKasusBesarSintetis(12);
  const indeks = buatIndeksBentrok(besar.data, besar.penempatan);
  const bentrok = deteksiBentrok(besar.data, besar.penempatan, indeks);
  assert.deepEqual(
    proyeksiTampilan(besar.data, besar.penempatan, { indeks, bentrok }),
    proyeksiTampilan(besar.data, besar.penempatan),
  );
  // Cache per data mengembalikan salinan: mutasi hasil tidak meracuni cache.
  // EN: Per-data caches return copies: mutating a result does not poison the cache.
  const hari = hariTerurut(data);
  hari.length = 0;
  assert.ok(hariTerurut(data).length > 0);
  const slot = slotHari(data, data.hari[0].id);
  slot.length = 0;
  assert.ok(slotHari(data, data.hari[0].id).length > 0);
  const unit = unitDiharapkan(data);
  const jumlahUnit = unit.length;
  unit.length = 0;
  assert.equal(unitDiharapkan(data).length, jumlahUnit);
});

// --- Fase 4 ------------------------------------------------------------------
// EN: Phase 4.
import {
  halamanCetak,
  pdfJadwal,
  ringkasanTeks,
  xlsxJadwal,
} from "../ui/logic.mjs";

test("Fase 4 halaman cetak: semua/kelompok/guru, pilihan hari, target tunggal", () => {
  const semua = halamanCetak(data, hasil.penempatan);
  assert.equal(semua.length, 1);
  assert.equal(semua[0].hari.length, data.hari.length);
  const guru = halamanCetak(data, hasil.penempatan, { mode: "guru" });
  assert.equal(guru.length, data.guru.length);
  const satuGuru = halamanCetak(data, hasil.penempatan, {
    mode: "guru", targetIds: [data.guru[0].id], hariIds: [data.hari[0].id],
  });
  assert.equal(satuGuru.length, 1);
  assert.equal(satuGuru[0].hari.length, 1);
  assert.equal(satuGuru[0].judul, data.guru[0].nama);
  const kelompok = halamanCetak(data, hasil.penempatan, { mode: "kelompok" });
  assert.equal(kelompok.length, data.rombel.length + data.kelompok.length);
  // Sel halaman guru hanya memuat sesi guru itu.
  // EN: Teacher-page cells only contain that teacher's sessions.
  const namaGuruLain = data.guru[1].nama;
  assert.ok(!satuGuru[0].baris.some((b) => b.sel.join(" ").includes(namaGuruLain)));
});

test("Fase 4 ringkasan teks dan XLSX multi-lembar bergaya", () => {
  const ringkasan = ringkasanTeks(data, hasil.penempatan, {
    judul: "Jadwal pelajaran", meta: "Revisi 1 · hash abc",
    teks: { totalSesi: "Total sesi" },
  });
  assert.ok(ringkasan.startsWith("Jadwal pelajaran\nRevisi 1"));
  assert.ok(ringkasan.includes(`Total sesi: ${hasil.penempatan.length}`));
  const xlsx = xlsxJadwal(data, hasil.penempatan);
  assert.equal(String.fromCharCode(xlsx[0], xlsx[1]), "PK");
  const teksZip = new TextDecoder("utf-8", { fatal: false }).decode(xlsx);
  for (const wajib of ["xl/styles.xml", "sheet1.xml", "sheet2.xml", "sheet3.xml",
    "fitToPage", "frozen", "&amp;C&amp;P / &amp;N", "Matriks", "Per Guru", "Penempatan"]) {
    assert.ok(teksZip.includes(wajib), wajib);
  }
});

test("Fase 4 PDF: kop, footer halaman, A4/F4, hitam-putih dan warna", () => {
  const pdf = pdfJadwal(data, hasil.penempatan, {
    judul: "Jadwal pelajaran", meta: "Revisi 1 · hash abc",
    teks: { halaman: "Halaman", jam: "Jam" },
  });
  const teksPdf = new TextDecoder("latin1").decode(pdf);
  assert.ok(teksPdf.startsWith("%PDF-1.4"));
  assert.ok(teksPdf.includes("(Jadwal pelajaran)"));
  assert.ok(teksPdf.includes("(Halaman 1 / 1)"));
  assert.ok(teksPdf.includes("/MediaBox [0 0 841.89 595.28]"));
  const pdfGuru = pdfJadwal(data, hasil.penempatan, {
    mode: "guru", kertas: "F4", orientasi: "portrait", hitamPutih: false,
    judul: "Jadwal per guru", teks: { halaman: "Page", jam: "Time" },
  });
  const teksGuru = new TextDecoder("latin1").decode(pdfGuru);
  assert.ok(teksGuru.includes(`/Count ${data.guru.length}`));
  assert.ok(teksGuru.includes("/MediaBox [0 0 609.45 935.43]"));
  assert.ok(teksGuru.includes(`(Page ${data.guru.length} / ${data.guru.length})`));
});

// --- Fase 6 ------------------------------------------------------------------
// EN: Phase 6.
import { klienServer, rencanaSinkronServer } from "../ui/logic.mjs";

test("Fase 6 klien server: header token, konflik 409, alamat non-HTTPS ditolak", async () => {
  const panggilan = [];
  const fetchPalsu = async (url, opsi) => {
    panggilan.push({ url, opsi });
    if (url.endsWith("/version")) {
      return { ok: true, status: 200, json: async () => ({ service: "contoh", version: "0.2.0", environment: "dev" }) };
    }
    return { ok: false, status: 409, json: async () => ({ error: "revision_conflict" }) };
  };
  const klien = klienServer({ alamat: "https://jadwal.contoh.org/", token: "rahasia-uji", fetchImpl: fetchPalsu });
  assert.equal((await klien.version()).service, "contoh");
  await assert.rejects(() => klien.simpanDokumen("jadwal-utama", "Jadwal", {}, 1),
    (e) => e.status === 409);
  assert.equal(panggilan[1].opsi.headers.authorization, "Bearer rahasia-uji");
  assert.equal(JSON.parse(panggilan[1].opsi.body).base_revision, 1);
  assert.throws(() => klienServer({ alamat: "http://jadwal.contoh.org" }), /alamat\.hanyaHttps/);
});

test("Fase 6 rencana sinkron tiga arah: sama/unggah/unduh/konflik", () => {
  assert.equal(rencanaSinkronServer({ dasar: null, lokal: { hash: "a" }, jauh: null }).aksi, "buat-baru");
  assert.equal(rencanaSinkronServer({ dasar: { hash: "a", revisi: 1 }, lokal: { hash: "a" }, jauh: { hash: "a", revisi: 1 } }).aksi, "sama");
  assert.equal(rencanaSinkronServer({ dasar: { hash: "a", revisi: 1 }, lokal: { hash: "b" }, jauh: { hash: "a", revisi: 1 } }).aksi, "unggah");
  assert.equal(rencanaSinkronServer({ dasar: { hash: "a", revisi: 1 }, lokal: { hash: "a" }, jauh: { hash: "c", revisi: 2 } }).aksi, "unduh");
  assert.equal(rencanaSinkronServer({ dasar: { hash: "a", revisi: 1 }, lokal: { hash: "b" }, jauh: { hash: "c", revisi: 2 } }).aksi, "konflik");
  assert.equal(rencanaSinkronServer({ dasar: null, lokal: { hash: "b" }, jauh: { hash: "c", revisi: 2 } }).aksi, "konflik");
});

// --- Fase 7 ------------------------------------------------------------------
// EN: Phase 7.
import {
  diffCerminMatriks,
  pasanganPkce,
  payloadCerminSheets,
  urlOtorisasiSheets,
} from "../ui/logic.mjs";

test("Fase 7 PKCE dan URL otorisasi scope drive.file", () => {
  const { challenge, metode } = pasanganPkce("verifier-uji-725bells-verifier-uji-725bells");
  assert.equal(metode, "S256");
  assert.match(challenge, /^[A-Za-z0-9_-]+$/);
  const url = new URL(urlOtorisasiSheets({
    clientId: "contoh.apps.googleusercontent.com",
    redirectUri: "https://contoh.org/",
    challenge, state: "uji",
  }));
  assert.equal(url.searchParams.get("scope"), "https://www.googleapis.com/auth/drive.file");
  assert.equal(url.searchParams.get("code_challenge_method"), "S256");
  assert.throws(() => urlOtorisasiSheets({ redirectUri: "https://contoh.org/", challenge }), /sheets\.clientIdPerlu/);
});

test("Fase 7 payload cermin dan diff konflik berhenti", () => {
  const payload = payloadCerminSheets(data, hasil.penempatan);
  assert.equal(payload.majorDimension, "ROWS");
  assert.equal(payload.values[0][4], data.hari[0].nama);
  const dasar = payload.values.slice(1);
  const jauh = structuredClone(dasar);
  jauh[0][4] = "Berubah di Sheets";
  const aman = diffCerminMatriks(dasar, dasar, jauh);
  assert.equal(aman.hanyaJauh.length, 1);
  assert.equal(aman.amanDiterapkan, true);
  const lokal = structuredClone(dasar);
  lokal[0][4] = "Berubah lokal";
  const konflik = diffCerminMatriks(dasar, lokal, jauh);
  assert.equal(konflik.konflik.length, 1);
  assert.equal(konflik.amanDiterapkan, false);
});

test("skema blok: pola harus/usahakan/bagi rata/auto dan data lama = harus", () => {
  assert.equal(polaBlok(7, 3), "3+3+1"); // lama tanpa skema
  assert.equal(polaBlok(7, 3, "harus"), "3+3+1");
  assert.equal(polaBlok(7, 3, "usahakan"), "3+3+1");
  assert.equal(polaBlok(7, 3, "bagi_rata"), "3+2+2");
  assert.equal(polaBlok(10, 3, "bagi_rata"), "3+3+2+2");
  assert.equal(polaBlok(4, 3, "auto"), "1+1+1+1");
});

test("skema blok: normalisasi omits harus, keeps others; impor massal old/new header", async () => {
  const { uraiImporMassal: urai } = await import("../ui/logic.mjs");
  const kepalaBaru = "id,mapel_id,guru_ids,peserta,ruang_ids,total_jp,blok,skema_blok,mode,grup_paralel";
  const baru = urai("alokasi", "csv", `${kepalaBaru}\nA9,M1,G1,R1,,7,3,bagi_rata,terpisah,`);
  assert.equal(baru[0].entitas.skema_blok, "bagi_rata");
  const kepalaLama = "id,mapel_id,guru_ids,peserta,ruang_ids,total_jp,blok,mode,grup_paralel";
  const lama = urai("alokasi", "csv", `${kepalaLama}\nA9,M1,G1,R1,,7,3,terpisah,`);
  assert.equal(lama[0].entitas.skema_blok, undefined); // harus tersirat
  const jelek = urai("alokasi", "csv", `${kepalaBaru}\nA9,M1,G1,R1,,7,3,aneh,terpisah,`);
  assert.ok(jelek[0].galat.includes("impor.skemaBlokTidakSah"));
});

test("nama dokumen: simpan-muat, hash, ganti-nama dapat diurungkan", () => {
  const dok = buatDokumen(data, hasil.penempatan, { nama: "Jadwal Genap" });
  const teks = dokumenKeTeks(dok);
  assert.match(teks, /"nama": "Jadwal Genap"/);
  const dimuat = dokumenDariTeks(teks);
  assert.equal(dimuat.nama, "Jadwal Genap");
  assert.equal(hashDokumen(dimuat), hashDokumen(dok));
  const tanpaNama = buatDokumen(data, hasil.penempatan);
  assert.notEqual(hashDokumen(tanpaNama), hashDokumen(dok));
  assert.equal(dokumenDariTeks(dokumenKeTeks(tanpaNama)).nama, null);
});

test("matriks kelompok: kolom peserta, blok lanjutan, Excel merge, PDF 2 hari/halaman", async () => {
  const { matriksKelompok, xlsxJadwal, pdfJadwal } = await import("../ui/logic.mjs");
  const mk = matriksKelompok(data, hasil.penempatan);
  assert.ok(mk.peserta.length > 0);
  assert.ok(mk.grup.length >= 1);
  const terisi = mk.baris.reduce((n, b) => n + b.sel.filter((s) => s.mapel_id).length, 0);
  const jp = hasil.penempatan.reduce((n, p) => n + p.panjang, 0);
  assert.ok(terisi >= jp, `sel terisi ${terisi} >= JP kartu ${jp}`);
  const xlsx = new TextDecoder().decode(xlsxJadwal(data, hasil.penempatan, {
    judulDokumen: "JADWAL PELAJARAN", subjudulDokumen: "Dummy",
  }));
  assert.match(xlsx, /Matriks Kelompok/);
  assert.match(xlsx, /APEL PAGI/);
  assert.match(xlsx, /mergeCell/);
  const pdf = new TextDecoder().decode(pdfJadwal(data, hasil.penempatan, {
    mode: "matriks-kelompok", hitamPutih: false, judulDokumen: "JADWAL PELAJARAN",
  }));
  assert.match(pdf, /^%PDF-1\.4/);
  assert.match(pdf, /APEL PAGI/);
  assert.match(pdf, /ALOKASI WAKTU/);
});

test("matriks kelompok dinamis + isi sel kode guru", async () => {
  const { matriksKelompok } = await import("../ui/logic.mjs");
  const kode = matriksKelompok(data, hasil.penempatan, { isiSel: "kode" });
  const selKode = kode.baris.flatMap((b) => b.sel).find((s) => s.teks);
  assert.ok(selKode.teks.length > 0 && !selKode.teks.includes("("));
  const keduanya = matriksKelompok(data, hasil.penempatan, { isiSel: "keduanya" });
  assert.match(keduanya.baris.flatMap((b) => b.sel).find((s) => s.teks).teks, /\(.+\)/);
});

test("menu Sekolah: setting tersimpan, slot/grid/ekspor mengikuti", async () => {
  const { normalisasiSekolah, terapkanSekolahKeData, sekolahDariData,
    kopSekolah, matriksKelompok } = await import("../ui/logic.mjs");
  const sekolah = normalisasiSekolah({
    nama: "Sekolah Contoh", semester: "Semester Genap", tahun_ajaran: "2026/2027",
    jam_mulai: "07:30", durasi_jp: 40, apel_pagi_menit: 30,
    hari: [
      { id: "H1", nama: "Senin", aktif: true, jp: 10 },
      { id: "H2", nama: "Selasa", aktif: true, jp: 8 },
      { id: "H3", nama: "Rabu", aktif: false, jp: 10 },
      { id: "H4", nama: "Kamis", aktif: true, jp: 10 },
      { id: "H5", nama: "Jumat", aktif: true, jp: 7 },
    ],
    istirahat: [{ sesudah_jam: 3, durasi: 15 }, { sesudah_jam: 6, durasi: 15 }],
    kewiraan: { aktif: true, hari_id: "H5", jam_mulai: 1, jumlah_jp: 3, label: "Kewiraan" },
  });
  const { data: dataBaru } = terapkanSekolahKeData(data, sekolah);
  assert.deepEqual(dataBaru.hari.map((h) => h.id), ["H1", "H2", "H4", "H5"]);
  const jumat = dataBaru.slot.filter((s) => s.hari_id === "H5");
  assert.equal(jumat.filter((s) => s.jenis === "kegiatan").length, 3);
  assert.equal(jumat.filter((s) => s.jenis === "belajar").length, 4);
  assert.equal(jumat[0].mulai, "07:30");
  assert.equal(dataBaru.slot.find((s) => s.hari_id === "H1" && s.urutan === 5).mulai, "09:45");
  assert.equal(kopSekolah(sekolah), "Sekolah Contoh — Semester Genap 2026/2027");
  // Dokumen round-trip membawa sekolah; hash berubah karenanya.
  const dok = buatDokumen(dataBaru, [], { sekolah });
  const dimuat = dokumenDariTeks(dokumenKeTeks(dok));
  assert.equal(dimuat.sekolah.nama, "Sekolah Contoh");
  assert.equal(hashDokumen(dimuat), hashDokumen(dok));
  assert.notEqual(hashDokumen(buatDokumen(dataBaru, [])), hashDokumen(dok));
  // Perintah ganti-sekolah memetakan kartu menurut peringkat JP.
  const mesin = buatMesinPerintah(buatDokumen(data, hasil.penempatan));
  const perintah = terapkanPerintah(mesin, { jenis: "ganti-sekolah", sekolah });
  assert.equal(perintah.ok, true);
  assert.equal(mesin.dokumen.sekolah.nama, "Sekolah Contoh");
  assert.ok(mesin.dokumen.penempatan.every((k) =>
    mesin.dokumen.data.slot.some((s) => s.id === k.slot_mulai_id && s.jenis === "belajar")));
  const matriks = matriksKelompok(mesin.dokumen.data, mesin.dokumen.penempatan);
  assert.ok(matriks.baris.some((b) => b.jenis === "kegiatan"));
  assert.equal(sekolahDariData(dataBaru).durasi_jp, 40);
});
