// Impor aSc Timetables clean-room untuk 725Bells.
//
// Jalur yang bekerja tanpa ekspor XML berlisensi: Excel Contracts
// (entitas + alokasi), tempel/berkas TSV-CSV panjang dan grid, dan
// PDF cetak berlapis teks berbentuk tabel. Parser XML aSc 2012
// disiapkan untuk lisensi/versi online resmi. Berkas .roz hanya
// dideteksi dan ditolak dengan pesan jujur: format biner internalnya
// tidak terdokumentasi, menebak isinya berisiko jadwal salah diam-diam.
// Semua parse lokal di perangkat; tidak ada unggahan ke mana pun.
// Tidak ada kode pihak ketiga di berkas ini.
//
// EN: Clean-room aSc Timetables import for 725Bells. Working paths
// without licensed XML export: Excel Contracts (entities +
// allocations), pasted/file TSV-CSV long format and grids, and
// text-layer print PDFs in table form. An aSc 2012 XML parser is
// ready for a licence/official online version. .roz files are only
// detected and honestly refused: the undocumented binary layout
// would risk silently wrong timetables. All parsing is local; no
// third-party code lives in this file.

import { deteksiBentrok, kunciUnit, normalisasiData } from "./logic.mjs";

const NAMA_HARI = [
  ["senin", "monday"], ["selasa", "tuesday"], ["rabu", "wednesday"],
  ["kamis", "thursday"], ["jumat", "friday"], ["sabtu", "saturday"],
  ["minggu", "sunday"],
];
const bersih = (x) => String(x ?? "").trim().replace(/\s+/g, " ");
const kunciNama = (x) => bersih(x).toLowerCase();

export function indeksHari(nama) {
  const n = kunciNama(nama).replace(/[^a-z0-9]/g, "");
  for (let i = 0; i < NAMA_HARI.length; i++) {
    if (NAMA_HARI[i].some((h) => n === h || n === h.slice(0, 3))) return i + 1;
  }
  const m = n.match(/^(?:h|hari|day)?([1-7])$/);
  return m ? Number(m[1]) : null;
}

// Nama hari saja (bukan angka): kepala kolom jam "1","2" bukan hari.
// EN: Day names only (not numbers): period column headers "1","2" are not days.
function indeksNamaHari(nama) {
  const n = kunciNama(nama).replace(/[^a-z]/g, "");
  for (let i = 0; i < NAMA_HARI.length; i++) {
    if (NAMA_HARI[i].some((h) => n === h || n === h.slice(0, 3))) return i + 1;
  }
  return null;
}
// Byte <-> teks latin1 manual: TextDecoder("latin1") sebenarnya
// windows-1252 dan merusak byte biner PDF/.roz.
// EN: Manual byte<->latin1 text: TextDecoder("latin1") is really
// windows-1252 and corrupts PDF/.roz binary bytes.
function byteKeLatin(byte) {
  let hasil = "";
  for (let i = 0; i < byte.length; i += 8192) {
    hasil += String.fromCharCode(...byte.subarray(i, i + 8192));
  }
  return hasil;
}
const latinKeByte = (teks) =>
  new Uint8Array([...teks].map((c) => c.charCodeAt(0) & 0xff));

function hasilKosong(sumber) {
  return {
    sumber, guru: [], mapel: [], rombel: [], ruang: [], kelompok: [],
    alokasiMentah: [], kartuMentah: [], hariSlot: null, peringatan: [],
  };
}

function tambahEntitas(hasil, jenis, nama, singkat = "", extra = {}) {
  nama = bersih(nama); singkat = bersih(singkat);
  if (!nama && !singkat) return;
  const daftar = hasil[jenis];
  const ada = daftar.find((e) =>
    (nama && kunciNama(e.nama) === kunciNama(nama)) ||
    (singkat && e.singkat && kunciNama(e.singkat) === kunciNama(singkat)));
  if (ada) {
    if (singkat && ada.singkat && kunciNama(ada.singkat) === kunciNama(singkat) &&
        nama && kunciNama(ada.nama) !== kunciNama(nama)) {
      hasil.peringatan.push("asc.singkatanGanda");
    }
    if (!ada.singkat && singkat) ada.singkat = singkat;
    Object.assign(ada, Object.fromEntries(
      Object.entries(extra).filter(([, v]) => v != null && v !== "")));
    return;
  }
  daftar.push({ nama: nama || singkat, singkat, ...extra });
}

const pisahNama = (teks) => String(teks ?? "")
  .split(/\s*(?:\+|&|\/)\s*/).map(bersih).filter(Boolean);

// --- Deteksi format dari isi, bukan ekstensi saja ---------------------------
// EN: Format detection from content, not extension alone.
export function deteksiAsc(byte, namaBerkas = "") {
  const b = byte instanceof Uint8Array ? byte : new Uint8Array(byte || []);
  const kepala = byteKeLatin(b.slice(0, 512));
  const ekor = byteKeLatin(b.slice(Math.max(0, b.length - 512)));
  if (kepala.includes("ASCTT") || ekor.includes("ASCTT_END") ||
      /\.roz$/i.test(namaBerkas)) return "roz";
  if (b[0] === 0x50 && b[1] === 0x4b) return "xlsx";
  if (kepala.startsWith("%PDF")) return "pdf";
  const teks = kepala.replace(/^\uFEFF/, "").trimStart();
  if (teks.startsWith("<")) return "xml";
  if (teks) return "teks";
  return "tidak-dikenal";
}

// --- Tabel terpisah (CSV/TSV/titik koma, kutip RFC) -------------------------
// EN: Delimited tables (CSV/TSV/semicolon, RFC quoting).
export function uraiTerpisah(teks, pemisah) {
  const baris = [];
  let sel = "", barisIni = [], dalamKutip = false;
  const s = String(teks ?? "").replace(/^\uFEFF/, "");
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (dalamKutip) {
      if (c === '"') {
        if (s[i + 1] === '"') { sel += '"'; i++; } else dalamKutip = false;
      } else sel += c;
    } else if (c === '"' && sel === "") dalamKutip = true;
    else if (c === pemisah) { barisIni.push(sel); sel = ""; }
    else if (c === "\n" || c === "\r") {
      if (c === "\r" && s[i + 1] === "\n") i++;
      barisIni.push(sel); sel = "";
      if (barisIni.some((x) => x.trim() !== "")) baris.push(barisIni);
      barisIni = [];
    } else sel += c;
  }
  if (dalamKutip) throw new Error("impor.csvKutip");
  barisIni.push(sel);
  if (barisIni.some((x) => x.trim() !== "")) baris.push(barisIni);
  return baris;
}

function tebakPemisah(barisPertama) {
  const hitung = (c) => barisPertama.split(c).length - 1;
  const kandidat = [["\t", hitung("\t")], [";", hitung(";")], [",", hitung(",")], ["|", hitung("|")]];
  kandidat.sort((a, b) => b[1] - a[1]);
  return kandidat[0][1] > 0 ? kandidat[0][0] : "\t";
}

const ALIAS_KOLOM = {
  hari: ["hari", "day", "days"],
  jam: ["jam", "jam ke", "period", "periode", "slot", "hour"],
  rombel: ["rombel", "kelas", "class", "classes", "peserta", "group", "kelompok"],
  mapel: ["mapel", "mata pelajaran", "subject", "subjects", "lesson"],
  guru: ["guru", "teacher", "teachers"],
  ruang: ["ruang", "classroom", "classrooms", "room"],
  panjang: ["panjang", "durasi", "duration", "periods", "jp", "blok"],
  total: ["total", "total jp", "periods per week", "jp/minggu", "jumlah", "lessons per week"],
};
function kolomDariKepala(kepala) {
  const peta = {};
  kepala.forEach((sel, i) => {
    const n = kunciNama(sel);
    for (const [medan, alias] of Object.entries(ALIAS_KOLOM)) {
      if (alias.includes(n) && peta[medan] === undefined) peta[medan] = i;
    }
  });
  return peta;
}

function kartuDariSel(hasil, { hari, jam, peserta, isi }) {
  const teks = bersih(isi);
  if (!teks || teks === "-" || teks === "—") return null;
  let mapel = teks, guru = [], ruang = "";
  if (teks.includes("|")) {
    const bagian = teks.split("|").map(bersih);
    [mapel] = bagian;
    guru = pisahNama(bagian[1] || "");
    ruang = bagian[2] || "";
  } else {
    const m = teks.match(/^(.+?)\s*\(([^)]*)\)\s*$/);
    if (m) {
      mapel = bersih(m[1]);
      const dalam = m[2].split(",").map(bersih).filter(Boolean);
      guru = pisahNama(dalam[0] || "");
      ruang = dalam[1] || "";
    }
  }
  if (!mapel) return null;
  return {
    hari, jam, mapel, guru, peserta: pisahNama(peserta), ruang, panjang: 1,
  };
}

// Grid: baris = rombel-hari (atau rombel, hari dari judul), kolom = jam.
// Sel berurutan yang sama digabung jadi blok. Juga grid per rombel:
// kolom = hari, baris = jam, rombel dari baris judul/sheet.
// EN: Grid: rows are class-day, columns are periods; identical adjacent
// cells merge into a block. Also per-class grids: day columns, period rows.
export function uraiGridAsc(baris, opsi = {}) {
  const hasil = opsi.hasil || hasilKosong(opsi.sumber || "grid");
  const rows = baris.map((r) => r.map((c) => String(c ?? "")));
  let judulRombel = opsi.rombel || "";
  let judulHari = opsi.hari || "";
  let i = 0;
  while (i < rows.length) {
    const sel = rows[i].map(bersih).filter(Boolean);
    if (sel.length === 1) {
      const m = sel[0].match(/^(?:kelas|rombel|class)\s*[:\-]\s*(.+)$/i);
      if (m) judulRombel = bersih(m[1]);
      else if (indeksNamaHari(sel[0])) judulHari = sel[0];
      else if (!judulRombel && rows.length > i + 1) judulRombel = sel[0];
      i++;
    } else break;
  }
  if (i >= rows.length) return hasil;
  const kepala = rows[i].map(bersih);
  const kepalaHari = kepala.slice(1).map((h) => indeksNamaHari(h));
  const gridPerRombel = kepalaHari.filter(Boolean).length >= 2;
  const jamKolom = kepala.slice(1).map((h, j) => {
    const m = h.match(/(\d+)/);
    return m ? Number(m[1]) : j + 1;
  });
  for (let r = i + 1; r < rows.length; r++) {
    const label = bersih(rows[r][0]);
    if (!label) continue;
    if (gridPerRombel) {
      const mJam = label.match(/(\d+)/);
      const jam = mJam ? Number(mJam[1]) : r - i;
      kepalaHari.forEach((hariIdx, j) => {
        if (!hariIdx) return;
        const kartu = kartuDariSel(hasil, {
          hari: hariIdx, jam, peserta: judulRombel, isi: rows[r][j + 1],
        });
        if (kartu && judulRombel) hasil.kartuMentah.push(kartu);
      });
      continue;
    }
    // Label "Rombel - Senin", "Senin / Rombel", "Rombel|Senin", atau rombel saja.
    let peserta = label, hari = judulHari ? indeksHari(judulHari) : null;
    const bagian = label.split(/\s*(?:\||\/| - | – )\s*/).map(bersih).filter(Boolean);
    if (bagian.length >= 2) {
      const idxHari = bagian.findIndex((b) => indeksNamaHari(b));
      if (idxHari >= 0) {
        hari = indeksNamaHari(bagian[idxHari]);
        peserta = bagian.filter((_, j) => j !== idxHari).join(" ");
      }
    } else if (indeksNamaHari(label) && judulRombel) {
      hari = indeksNamaHari(label); peserta = judulRombel;
    }
    if (!hari || !peserta) {
      hasil.peringatan.push("asc.gridTanpaHari");
      continue;
    }
    let terakhir = null;
    for (let j = 1; j < rows[r].length; j++) {
      const kartu = kartuDariSel(hasil, {
        hari, jam: jamKolom[j - 1], peserta, isi: rows[r][j],
      });
      if (!kartu) { terakhir = null; continue; }
      const sidik = JSON.stringify([kartu.mapel, kartu.guru, kartu.ruang, kartu.peserta]);
      if (terakhir && terakhir.sidik === sidik &&
          kartu.jam === terakhir.kartu.jam + terakhir.kartu.panjang) {
        terakhir.kartu.panjang++;
      } else {
        hasil.kartuMentah.push(kartu);
        terakhir = { sidik, kartu };
      }
    }
  }
  return hasil;
}

// Teks panjang (hari, jam, rombel, mapel, guru, ruang, panjang) atau grid.
// EN: Long-format text (day, period, class, subject, teacher, room,
// length) or a grid.
export function uraiTeksAsc(teks, opsi = {}) {
  const bersihTeks = String(teks ?? "").replace(/^\uFEFF/, "");
  if (bersihTeks.trimStart().startsWith("<")) return uraiXmlAsc(bersihTeks);
  const barisPertama = bersihTeks.split(/\r?\n/).find((b) => b.trim()) || "";
  const pemisah = tebakPemisah(barisPertama);
  const rows = uraiTerpisah(bersihTeks, pemisah);
  if (!rows.length) throw new Error("asc.kosong");
  const kolom = kolomDariKepala(rows[0]);
  const panjangFormat = kolom.hari !== undefined && kolom.jam !== undefined &&
    kolom.mapel !== undefined && kolom.rombel !== undefined;
  if (!panjangFormat) {
    const hasil = uraiGridAsc(rows, { sumber: pemisah === "\t" ? "tsv-grid" : "csv-grid" });
    if (!hasil.kartuMentah.length) throw new Error("asc.tidakTerbaca");
    return hasil;
  }
  const hasil = hasilKosong(pemisah === "\t" ? "tsv" : "csv");
  for (const row of rows.slice(1)) {
    const ambil = (medan) => (kolom[medan] === undefined ? "" : bersih(row[kolom[medan]]));
    const hari = indeksHari(ambil("hari"));
    const jam = Number(ambil("jam").match(/\d+/)?.[0]);
    if (!hari || !jam || !ambil("mapel") || !ambil("rombel")) {
      hasil.peringatan.push("asc.barisDilewati");
      continue;
    }
    hasil.kartuMentah.push({
      hari, jam, mapel: ambil("mapel"), guru: pisahNama(ambil("guru")),
      peserta: pisahNama(ambil("rombel")), ruang: ambil("ruang"),
      panjang: Math.max(1, Number(ambil("panjang")) || 1),
    });
  }
  if (!hasil.kartuMentah.length) throw new Error("asc.tidakTerbaca");
  return hasil;
}

// --- XML aSc 2012 -------------------------------------------------------------
// EN: aSc 2012 XML.
const lolosXmlBalik = (s) => String(s ?? "")
  .replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"')
  .replace(/&apos;/g, "'").replace(/&#(\d+);/g, (_, n) => String.fromCodePoint(Number(n)))
  .replace(/&amp;/g, "&");
function atributXml(teksAtribut) {
  const hasil = {};
  for (const m of teksAtribut.matchAll(/([\w:.-]+)\s*=\s*"([^"]*)"|([\w:.-]+)\s*=\s*'([^']*)'/g)) {
    hasil[(m[1] || m[3]).toLowerCase()] = lolosXmlBalik(m[2] ?? m[4] ?? "");
  }
  return hasil;
}
function tabelXml(teks, wadah, butir) {
  const hasil = [];
  const polaWadah = new RegExp(`<${wadah}\\b[^>]*>([\\s\\S]*?)</${wadah}>`, "i");
  const isi = teks.match(polaWadah)?.[1] ?? teks;
  const pola = new RegExp(`<${butir}\\b([^>]*?)/?>`, "gi");
  for (const m of isi.matchAll(pola)) hasil.push(atributXml(m[1]));
  return hasil;
}

export function uraiXmlAsc(teks) {
  const s = String(teks ?? "");
  if (/<!DOCTYPE/i.test(s)) throw new Error("asc.xmlDoctype");
  if (!/<timetable\b/i.test(s) && !/<teachers\b/i.test(s) && !/<lessons\b/i.test(s)) {
    throw new Error("asc.xmlBukanAsc");
  }
  const hasil = hasilKosong("xml-asc");
  const peta = {};
  const daftar = [
    ["teachers", "teacher", "guru"], ["subjects", "subject", "mapel"],
    ["classes", "class", "rombel"], ["classrooms", "classroom", "ruang"],
  ];
  for (const [wadah, butir, jenis] of daftar) {
    peta[jenis] = new Map();
    for (const a of tabelXml(s, wadah, butir)) {
      const nama = a.name || a.short || a.id;
      if (!nama) continue;
      tambahEntitas(hasil, jenis, nama, a.short || "", {
        kapasitas: a.capacity ? Number(a.capacity) || null : undefined,
        jumlah_peserta: a.students ? Number(a.students) || null : undefined,
      });
      if (a.id) peta[jenis].set(a.id, nama);
    }
  }
  const kelompok = new Map();
  for (const a of tabelXml(s, "groups", "group")) {
    const nama = a.name || a.short || a.id;
    if (!nama) continue;
    const rombelNama = peta.rombel.get(a.classid) || "";
    hasil.kelompok.push({ nama, singkat: a.short || "", rombelNama });
    if (a.id) kelompok.set(a.id, nama);
  }
  const namaDari = (jenis, ids) => String(ids || "").split(",").map((id) => id.trim())
    .filter(Boolean).map((id) => peta[jenis].get(id) || kelompok.get(id) || id);
  const lessons = new Map();
  for (const a of tabelXml(s, "lessons", "lesson")) {
    const peserta = [
      ...namaDari("rombel", a.classids),
      ...String(a.groupids || "").split(",").map((id) => kelompok.get(id.trim())).filter(Boolean),
    ];
    const alokasi = {
      mapel: namaDari("mapel", a.subjectid)[0] || "",
      guru: namaDari("guru", a.teacherids),
      peserta,
      ruang: namaDari("ruang", a.classroomids),
      total_jp: Number(a.periodsperweek) || 0,
      blok: Number(a.periodspercard) || 1,
    };
    if (a.id) lessons.set(a.id, alokasi);
    if (alokasi.mapel && alokasi.total_jp > 0) hasil.alokasiMentah.push(alokasi);
  }
  // Periods/days: bangun hari+slot bila waktunya ada.
  // EN: Periods/days: build days+slots when times are present.
  const periods = tabelXml(s, "periods", "period")
    .map((a) => ({
      nomor: Number(a.period ?? a.id),
      mulai: a.starttime || "", selesai: a.endtime || "",
      nama: a.name || "",
    }))
    .filter((p) => Number.isFinite(p.nomor))
    .sort((a, b) => a.nomor - b.nomor);
  const geserJam = periods.length && periods[0].nomor === 0 ? 1 : 0;
  const hariDefs = tabelXml(s, "daysdefs", "daysdef");
  const jumlahHari = Math.max(1, ...hariDefs.map((a) => (a.days || "").length), 5);
  if (periods.length && periods.some((p) => p.mulai)) {
    const hari = [], slot = [];
    for (let h = 1; h <= Math.min(7, jumlahHari); h++) {
      hari.push({ id: `H${h}`, nama: ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"][h - 1], urutan: h, tanggal: null });
      for (const p of periods) {
        const urutan = p.nomor + geserJam;
        slot.push({
          id: `H${h}-S${urutan}`, hari_id: `H${h}`, urutan,
          mulai: p.mulai || "00:00", selesai: p.selesai || p.mulai || "00:00",
          jenis: /break|istirahat/i.test(p.nama) ? "istirahat" : "belajar",
        });
      }
    }
    hasil.hariSlot = { hari, slot };
  }
  for (const a of tabelXml(s, "cards", "card")) {
    const lesson = lessons.get(a.lessonid);
    if (!lesson) { hasil.peringatan.push("asc.kartuTanpaLesson"); continue; }
    const weeks = String(a.weeks || "");
    if (weeks && !/^1+$/.test(weeks)) {
      hasil.peringatan.push("asc.mingguAB");
      if (!weeks.startsWith("1")) continue;
    }
    const days = String(a.days || "");
    const hariAktif = /^[01]+$/.test(days)
      ? [...days].map((c, i) => (c === "1" ? i + 1 : null)).filter(Boolean)
      : [indeksHari(days) || 1];
    for (const hari of hariAktif) {
      hasil.kartuMentah.push({
        hari, jam: Number(a.period) + geserJam, mapel: lesson.mapel,
        guru: lesson.guru, peserta: lesson.peserta,
        ruang: namaDari("ruang", a.classroomids)[0] || lesson.ruang[0] || "",
        panjang: lesson.blok || 1,
      });
    }
  }
  if (hasil.kartuMentah.length === 10) hasil.peringatan.push("asc.dugaanTerpotong10");
  if (!hasil.kartuMentah.length && !hasil.alokasiMentah.length) {
    throw new Error("asc.tidakTerbaca");
  }
  return hasil;
}

// --- XLSX (ZIP + SpreadsheetML, tanpa pustaka) --------------------------------
// EN: XLSX (ZIP + SpreadsheetML, no library).
async function kembangkan(byte, format) {
  if (typeof DecompressionStream === "undefined") throw new Error("asc.kompresiTidakDidukung");
  const aliran = new Blob([byte]).stream().pipeThrough(new DecompressionStream(format));
  return new Uint8Array(await new Response(aliran).arrayBuffer());
}
async function bacaZip(byte) {
  const dv = new DataView(byte.buffer, byte.byteOffset, byte.byteLength);
  let eocd = -1;
  for (let i = byte.length - 22; i >= Math.max(0, byte.length - 65557); i--) {
    if (dv.getUint32(i, true) === 0x06054b50) { eocd = i; break; }
  }
  if (eocd < 0) throw new Error("asc.xlsxRusak");
  const jumlah = dv.getUint16(eocd + 10, true);
  let pos = dv.getUint32(eocd + 16, true);
  const berkas = new Map();
  const dekoder = new TextDecoder();
  for (let n = 0; n < jumlah; n++) {
    if (dv.getUint32(pos, true) !== 0x02014b50) break;
    const metode = dv.getUint16(pos + 10, true);
    const ukuranPadat = dv.getUint32(pos + 20, true);
    const panjangNama = dv.getUint16(pos + 28, true);
    const panjangExtra = dv.getUint16(pos + 30, true);
    const panjangKomentar = dv.getUint16(pos + 32, true);
    const offsetLokal = dv.getUint32(pos + 42, true);
    const nama = dekoder.decode(byte.slice(pos + 46, pos + 46 + panjangNama));
    const namaLokal = dv.getUint16(offsetLokal + 26, true);
    const extraLokal = dv.getUint16(offsetLokal + 28, true);
    const awal = offsetLokal + 30 + namaLokal + extraLokal;
    const padat = byte.slice(awal, awal + ukuranPadat);
    let isi;
    if (metode === 0) isi = padat;
    else if (metode === 8) isi = await kembangkan(padat, "deflate-raw");
    else throw new Error("asc.xlsxRusak");
    berkas.set(nama, isi);
    pos += 46 + panjangNama + panjangExtra + panjangKomentar;
  }
  return berkas;
}
const teksXmlSel = (xml) => [...xml.matchAll(/<t[^>]*>([\s\S]*?)<\/t>/g)]
  .map((m) => lolosXmlBalik(m[1])).join("");
function lembarKeBaris(xml, stringBersama) {
  const rows = [];
  for (const mBaris of xml.matchAll(/<row\b[^>]*>([\s\S]*?)<\/row>/g)) {
    const row = [];
    for (const mSel of mBaris[1].matchAll(/<c\b([^>]*)>([\s\S]*?)<\/c>|<c\b([^>]*)\/>/g)) {
      const atribut = atributXml(mSel[1] || mSel[3] || "");
      const kolomHuruf = (atribut.r || "").match(/^[A-Z]+/)?.[0] || "";
      let kolom = 0;
      for (const ch of kolomHuruf) kolom = kolom * 26 + (ch.charCodeAt(0) - 64);
      kolom = Math.max(0, kolom - 1);
      const isi = mSel[2] || "";
      let nilai = "";
      if (atribut.t === "s") nilai = stringBersama[Number(isi.match(/<v>([\s\S]*?)<\/v>/)?.[1])] ?? "";
      else if (atribut.t === "inlineStr" || isi.includes("<is>")) nilai = teksXmlSel(isi);
      else nilai = lolosXmlBalik(isi.match(/<v>([\s\S]*?)<\/v>/)?.[1] ?? "");
      while (row.length < kolom) row.push("");
      row[kolom] = nilai;
    }
    rows.push(row);
  }
  return rows;
}

export async function uraiXlsxAsc(byte) {
  const berkas = await bacaZip(byte instanceof Uint8Array ? byte : new Uint8Array(byte));
  const dekoder = new TextDecoder();
  const ambil = (nama) => berkas.has(nama) ? dekoder.decode(berkas.get(nama)) : "";
  const stringBersama = [...ambil("xl/sharedStrings.xml").matchAll(/<si>([\s\S]*?)<\/si>/g)]
    .map((m) => teksXmlSel(m[1]));
  const rels = new Map([...ambil("xl/_rels/workbook.xml.rels")
    .matchAll(/<Relationship\b([^>]*)\/>/g)].map((m) => {
      const a = atributXml(m[1]);
      return [a.id, a.target];
    }));
  const lembar = [];
  for (const m of ambil("xl/workbook.xml").matchAll(/<sheet\b([^>]*)\/>/g)) {
    const a = atributXml(m[1]);
    let target = rels.get(a["r:id"]) || "";
    if (target.startsWith("/")) target = target.slice(1);
    else if (target && !target.startsWith("xl/")) target = `xl/${target}`;
    if (target && berkas.has(target)) {
      lembar.push({ nama: a.name || target, rows: lembarKeBaris(ambil(target), stringBersama) });
    }
  }
  if (!lembar.length) throw new Error("asc.xlsxRusak");
  const hasil = hasilKosong("xlsx-asc");
  const kenali = (nama) => {
    const n = kunciNama(nama);
    if (/teacher|guru/.test(n)) return "guru";
    if (/subject|mapel|mata pelajaran/.test(n)) return "mapel";
    if (/classroom|ruang/.test(n)) return "ruang";
    if (/contract.*class|kelas.*kontrak/.test(n)) return "contracts-classes";
    if (/contract|lesson|kontrak|alokasi/.test(n)) return "contracts";
    if (/^class|rombel|kelas/.test(n)) return "rombel";
    return null;
  };
  const objekBaris = (rows) => {
    if (!rows.length) return [];
    const kepala = rows[0].map((h) => kunciNama(h));
    return rows.slice(1).filter((r) => r.some((c) => bersih(c)))
      .map((r) => Object.fromEntries(kepala.map((h, i) => [h, bersih(r[i])])));
  };
  const ambilMedan = (objek, alias) => {
    for (const a of alias) if (objek[a]) return objek[a];
    return "";
  };
  let kelasKontrak = new Map();
  for (const { nama, rows } of lembar) {
    const jenis = kenali(nama);
    if (jenis === "contracts-classes") {
      for (const o of objekBaris(rows)) {
        const id = ambilMedan(o, ["contract id", "contract", "id", "lesson id"]);
        const kelas = ambilMedan(o, ["class", "classes", "kelas", "rombel", "group"]);
        if (id && kelas) kelasKontrak.set(id, [...(kelasKontrak.get(id) || []), kelas]);
      }
    }
  }
  let dikenali = 0;
  for (const { nama, rows } of lembar) {
    const jenis = kenali(nama);
    if (["guru", "mapel", "rombel", "ruang"].includes(jenis)) {
      dikenali++;
      for (const o of objekBaris(rows)) {
        tambahEntitas(hasil, jenis,
          ambilMedan(o, ["name", "nama", jenis]),
          ambilMedan(o, ["short", "singkatan", "code", "kode", "abbr"]),
          {
            kapasitas: Number(ambilMedan(o, ["capacity", "kapasitas"])) || undefined,
            jumlah_peserta: Number(ambilMedan(o, ["students", "jumlah peserta", "jumlah"])) || undefined,
          });
      }
    } else if (jenis === "contracts") {
      dikenali++;
      for (const o of objekBaris(rows)) {
        const id = ambilMedan(o, ["contract id", "id", "lesson id"]);
        const pesertaTeks = ambilMedan(o, ["class", "classes", "kelas", "rombel", "group", "groups"]) ||
          (kelasKontrak.get(id) || []).join("+");
        const alokasi = {
          mapel: ambilMedan(o, ["subject", "mapel", "mata pelajaran"]),
          guru: pisahNama(ambilMedan(o, ["teacher", "teachers", "guru"])),
          peserta: pisahNama(pesertaTeks),
          ruang: pisahNama(ambilMedan(o, ["classroom", "classrooms", "ruang", "room"])),
          total_jp: Number(ambilMedan(o, ["periods per week", "lessons per week", "total jp", "jp/minggu", "periods", "jumlah", "total"])) || 0,
          blok: Number(ambilMedan(o, ["periods per card", "blok", "duration", "durasi"])) || 1,
        };
        if (alokasi.mapel && alokasi.total_jp > 0) hasil.alokasiMentah.push(alokasi);
        else hasil.peringatan.push("asc.barisDilewati");
      }
    } else if (jenis !== "contracts-classes") {
      // Lembar lain dicoba sebagai grid jadwal (penempatan).
      // EN: Other sheets are tried as a timetable grid (placements).
      const sebelum = hasil.kartuMentah.length;
      uraiGridAsc(rows, { hasil, rombel: nama, sumber: "xlsx-grid" });
      if (hasil.kartuMentah.length > sebelum) dikenali++;
    }
  }
  if (!dikenali || (!hasil.alokasiMentah.length && !hasil.kartuMentah.length &&
      !hasil.guru.length && !hasil.rombel.length)) {
    throw new Error("asc.xlsxTidakDikenal");
  }
  if (hasil.alokasiMentah.length === 10 || hasil.kartuMentah.length === 10) {
    hasil.peringatan.push("asc.dugaanTerpotong10");
  }
  return hasil;
}

// --- PDF cetak berlapis teks ---------------------------------------------------
// EN: Text-layer print PDF.
function uraiStringPdf(mentah) {
  let hasil = "";
  for (let i = 0; i < mentah.length; i++) {
    const c = mentah[i];
    if (c === "\\") {
      const berikut = mentah[++i] || "";
      hasil += { n: "\n", r: "\r", t: "\t", "(": "(", ")": ")", "\\": "\\" }[berikut] ?? berikut;
    } else hasil += c;
  }
  return hasil;
}
export async function teksPdfAsc(byte) {
  const b = byte instanceof Uint8Array ? byte : new Uint8Array(byte);
  const latin = byteKeLatin(b);
  const baris = [];
  let kini = "";
  const dorong = () => { if (kini.trim()) baris.push(kini.trim()); kini = ""; };
  for (const m of latin.matchAll(/stream\r?\n([\s\S]*?)\r?\nendstream/g)) {
    let isi = latinKeByte(m[1]);
    try { isi = await kembangkan(isi, "deflate"); } catch { /* stream polos / plain stream */ }
    const teks = byteKeLatin(isi);
    if (!/(Tj|TJ|BT)/.test(teks)) continue;
    for (const token of teks.matchAll(/\((?:\\.|[^()\\])*\)\s*Tj|\[(?:[^\]])*\]\s*TJ|<([0-9A-Fa-f\s]+)>\s*Tj|\bT\*|\bTd\b|\bTD\b/g)) {
      const t = token[0];
      if (/T\*|Td|TD/.test(t) && !t.includes("Tj")) { dorong(); continue; }
      if (token[1]) {
        const hex = token[1].replace(/\s/g, "");
        const byteHex = new Uint8Array(hex.match(/../g)?.map((h) => parseInt(h, 16)) || []);
        kini += (byteHex[0] === 0xfe && byteHex[1] === 0xff
          ? new TextDecoder("utf-16be").decode(byteHex.slice(2))
          : byteKeLatin(byteHex)) + " ";
      } else if (t.startsWith("[")) {
        for (const s of t.matchAll(/\((?:\\.|[^()\\])*\)/g)) {
          kini += uraiStringPdf(s[0].slice(1, -1));
        }
        kini += " ";
      } else {
        kini += uraiStringPdf(t.slice(1, t.lastIndexOf(")"))) + " ";
      }
    }
    dorong();
  }
  return baris.filter((b2) => !/watermark|demo version|versi demo|aSc Timetables.*demo/i.test(b2));
}

export async function uraiPdfAsc(byte) {
  const baris = await teksPdfAsc(byte);
  if (!baris.length) throw new Error("asc.pdfTanpaTeks");
  // Bentuk tabel: pemisah tab/titik koma/pipe/koma atau 2+ spasi.
  // EN: Table form: tab/semicolon/pipe/comma separators or 2+ spaces.
  const teksTabel = baris.join("\n");
  try {
    const hasil = uraiTeksAsc(teksTabel);
    hasil.sumber = "pdf-asc";
    return hasil;
  } catch { /* coba token per baris / try per-line tokens */ }
  const hasil = hasilKosong("pdf-asc");
  for (const b of baris) {
    const token = b.split(/\s{2,}|\t/).map(bersih).filter(Boolean);
    const sel = token.length >= 3 ? token : b.split(/\s+/).map(bersih).filter(Boolean);
    const hari = indeksHari(sel[0]);
    const jam = Number(sel[1]);
    if (hari && jam && sel.length >= 4) {
      hasil.kartuMentah.push({
        hari, jam, peserta: pisahNama(sel[2]), mapel: sel[3],
        guru: pisahNama(sel[4] || ""), ruang: sel[5] || "", panjang: 1,
      });
    }
  }
  if (!hasil.kartuMentah.length) throw new Error("asc.pdfTidakTerbaca");
  return hasil;
}

export async function uraiBerkasAsc(byte, namaBerkas = "") {
  const jenis = deteksiAsc(byte, namaBerkas);
  if (jenis === "roz") throw new Error("asc.roz");
  if (jenis === "xlsx") return uraiXlsxAsc(byte);
  if (jenis === "pdf") return uraiPdfAsc(byte);
  const teks = new TextDecoder().decode(byte instanceof Uint8Array ? byte : new Uint8Array(byte));
  if (jenis === "xml") return uraiXmlAsc(teks);
  if (jenis === "teks") return uraiTeksAsc(teks);
  throw new Error("asc.tidakDikenal");
}

// --- Rencana impor: dry-run diff + konfirmasi manusia --------------------------
// EN: Import plan: dry-run diff plus human confirmation.
const AWALAN_ID = { guru: "G", mapel: "M", rombel: "R", kelompok: "K", ruang: "RG", alokasi: "A" };
function idDariNama(nama, singkat, awalan, dipakai) {
  const dasar = bersih(singkat || nama).toUpperCase().replace(/[^A-Z0-9]+/g, "-")
    .replace(/^-|-$/g, "").slice(0, 24) || awalan;
  let id = `${awalan}-${dasar}`;
  let n = 2;
  while (dipakai.has(id)) id = `${awalan}-${dasar}-${n++}`;
  dipakai.add(id);
  return id;
}

export function rencanaImporAsc(data, penempatan, hasilAsc, opsi = {}) {
  const gantiSemua = Boolean(opsi.gantiSemua);
  const kunciImpor = opsi.kunci !== false;
  const peringatan = [...new Set(hasilAsc.peringatan || [])];
  const galat = [];
  const dataBaru = normalisasiData(structuredClone(data));
  if (gantiSemua) {
    if (hasilAsc.hariSlot) {
      dataBaru.hari = structuredClone(hasilAsc.hariSlot.hari);
      dataBaru.slot = structuredClone(hasilAsc.hariSlot.slot);
    }
    dataBaru.guru = []; dataBaru.mapel = []; dataBaru.rombel = [];
    dataBaru.kelompok = []; dataBaru.ruang = []; dataBaru.alokasi = [];
    dataBaru.aturan = []; dataBaru.pengecualian = [];
  }
  const dipakai = new Set();
  for (const daftar of [dataBaru.hari, dataBaru.slot, dataBaru.guru, dataBaru.mapel,
    dataBaru.rombel, dataBaru.kelompok, dataBaru.ruang, dataBaru.alokasi]) {
    for (const x of daftar) dipakai.add(x.id);
  }
  const entitasBaru = { guru: [], mapel: [], rombel: [], kelompok: [], ruang: [] };
  const petaEntitas = {};
  const selesaikan = (jenis, namaAtauSingkat) => {
    const cari = bersih(namaAtauSingkat);
    if (!cari) return null;
    if (!petaEntitas[jenis]) petaEntitas[jenis] = new Map();
    const cache = petaEntitas[jenis];
    if (cache.has(kunciNama(cari))) return cache.get(kunciNama(cari));
    const daftar = dataBaru[jenis];
    let entitas = daftar.find((e) => e.id === cari || kunciNama(e.nama) === kunciNama(cari));
    if (!entitas) {
      const dariHasil = (hasilAsc[jenis] || []).find((e) =>
        kunciNama(e.nama) === kunciNama(cari) || kunciNama(e.singkat) === kunciNama(cari));
      const nama = dariHasil?.nama || cari;
      entitas = daftar.find((e) => kunciNama(e.nama) === kunciNama(nama));
      if (!entitas) {
        entitas = {
          id: idDariNama(nama, dariHasil?.singkat, AWALAN_ID[jenis], dipakai),
          nama,
          ...(jenis === "rombel" || jenis === "kelompok"
            ? { jumlah_peserta: dariHasil?.jumlah_peserta ?? null } : {}),
          ...(jenis === "kelompok"
            ? { jenis: "kelompok", rombel_ids: [] } : {}),
          ...(jenis === "ruang" ? { kapasitas: dariHasil?.kapasitas ?? null } : {}),
        };
        daftar.push(entitas);
        entitasBaru[jenis].push(nama);
      }
    }
    cache.set(kunciNama(cari), entitas.id);
    return entitas.id;
  };
  // Entitas dari sheet/XML dibuat walau belum dirujuk kartu.
  // EN: Entities from sheets/XML are created even if no card references them yet.
  for (const jenis of ["guru", "mapel", "rombel", "ruang"]) {
    for (const e of hasilAsc[jenis] || []) selesaikan(jenis, e.nama);
  }
  for (const k of hasilAsc.kelompok || []) {
    const id = selesaikan("kelompok", k.nama);
    const kelompok = dataBaru.kelompok.find((x) => x.id === id);
    if (kelompok && k.rombelNama) {
      const rombelId = selesaikan("rombel", k.rombelNama);
      if (rombelId && !kelompok.rombel_ids.includes(rombelId)) kelompok.rombel_ids.push(rombelId);
    }
  }
  const pesertaId = (nama) => {
    const rombel = dataBaru.rombel.find((e) => kunciNama(e.nama) === kunciNama(nama) || e.id === nama);
    if (rombel) return rombel.id;
    const kelompokAda = dataBaru.kelompok.find((e) => kunciNama(e.nama) === kunciNama(nama) || e.id === nama) ||
      (hasilAsc.kelompok || []).some((k) => kunciNama(k.nama) === kunciNama(nama));
    return selesaikan(kelompokAda ? "kelompok" : "rombel", nama);
  };

  // Alokasi: dari kartu (dikelompokkan per panjang agar sesi cocok)
  // atau dari Contracts/Lessons bila tidak ada kartu.
  // EN: Allocations come from cards (grouped by length so sessions
  // match) or from Contracts/Lessons when there are no cards.
  const alokasiImpor = [];
  const penempatanImpor = [];
  const hariTerurut = [...dataBaru.hari].sort((a, b) => a.urutan - b.urutan);
  const slotBelajarHari = (hariId) => dataBaru.slot
    .filter((s) => s.hari_id === hariId && s.jenis === "belajar")
    .sort((a, b) => a.urutan - b.urutan);
  const buatAlokasi = (mentah, total, blok) => {
    const alokasi = {
      id: idDariNama(`${mentah.mapel}-${mentah.peserta.join("-")}`, "",
        AWALAN_ID.alokasi, dipakai),
      mapel_id: selesaikan("mapel", mentah.mapel),
      guru_ids: (mentah.guru || []).map((g) => selesaikan("guru", g)).filter(Boolean),
      peserta: (mentah.peserta || []).map(pesertaId).filter(Boolean),
      ruang_ids: (mentah.ruangDaftar || (mentah.ruang ? [mentah.ruang] : []))
        .map((r) => selesaikan("ruang", r)).filter(Boolean),
      total_jp: total, blok,
      mode: (mentah.peserta || []).length > 1 ? "gabungan" : "terpisah",
      grup_paralel: null,
    };
    alokasiImpor.push(alokasi);
    return alokasi;
  };

  if (hasilAsc.kartuMentah.length) {
    const grup = new Map();
    for (const kartu of hasilAsc.kartuMentah) {
      const sidik = JSON.stringify([kartu.mapel, kartu.guru, kartu.peserta, kartu.ruang, kartu.panjang]);
      if (!grup.has(sidik)) grup.set(sidik, { kartu, daftar: [] });
      grup.get(sidik).daftar.push(kartu);
    }
    for (const { kartu, daftar } of grup.values()) {
      const alokasi = buatAlokasi(kartu, daftar.length * kartu.panjang, kartu.panjang);
      daftar.forEach((k, sesiKe) => {
        const hari = hariTerurut[k.hari - 1] ||
          hariTerurut.find((h) => indeksHari(h.nama) === k.hari);
        if (!hari) { galat.push("asc.hariDiLuarSlot"); return; }
        const belajar = slotBelajarHari(hari.id);
        let mulai = belajar.find((s) => s.urutan === k.jam);
        if (!mulai) mulai = belajar[k.jam - 1];
        if (!mulai) { galat.push("asc.jamDiLuarSlot"); return; }
        const slotIds = [];
        for (let n = 0; n < k.panjang; n++) {
          const slot = dataBaru.slot.find((s) =>
            s.hari_id === hari.id && s.urutan === mulai.urutan + n);
          if (!slot || slot.jenis !== "belajar") {
            galat.push("asc.kartuLintasIstirahat");
            return;
          }
          slotIds.push(slot.id);
        }
        penempatanImpor.push({
          alokasi_id: alokasi.id, mapel_id: alokasi.mapel_id,
          guru_ids: alokasi.guru_ids, peserta: alokasi.peserta,
          ruang_id: alokasi.ruang_ids[0] ?? null, hari_id: hari.id,
          slot_mulai_id: slotIds[0], slot_ids: slotIds,
          sesi_ke: sesiKe, panjang: k.panjang,
        });
      });
    }
  } else {
    for (const mentah of hasilAsc.alokasiMentah) {
      buatAlokasi(
        { ...mentah, ruangDaftar: mentah.ruang },
        mentah.total_jp, mentah.blok || 1);
    }
  }

  let penempatanBaru;
  if (gantiSemua) {
    dataBaru.alokasi = alokasiImpor;
    penempatanBaru = penempatanImpor;
  } else {
    // Ganti alokasi bersignature sama, pertahankan sisanya.
    // EN: Replace same-signature allocations, keep the rest.
    const sidikAlokasi = (a) => JSON.stringify(
      [a.mapel_id, a.guru_ids, a.peserta, a.ruang_ids, a.total_jp, a.blok, a.skema_blok || "harus"]);
    const sidikImpor = new Set(alokasiImpor.map(sidikAlokasi));
    const dipertahankan = dataBaru.alokasi.filter((a) => !sidikImpor.has(sidikAlokasi(a)));
    const idDipertahankan = new Set(dipertahankan.map((a) => a.id));
    dataBaru.alokasi = [...dipertahankan, ...alokasiImpor];
    penempatanBaru = [
      ...(penempatan || []).filter((p) => idDipertahankan.has(p.alokasi_id)),
      ...penempatanImpor,
    ];
  }
  const dataFinal = normalisasiData(dataBaru);
  const bentrok = deteksiBentrok(dataFinal, penempatanBaru);
  const sidikKartu = (data, p) => {
    const mapel = data.mapel.find((m) => m.id === p.mapel_id)?.nama || p.mapel_id;
    return JSON.stringify([mapel, p.peserta, p.hari_id, p.slot_mulai_id, p.panjang]);
  };
  const lama = new Set((penempatan || []).map((p) => sidikKartu(data, p)));
  const baru = new Set(penempatanBaru.map((p) => sidikKartu(dataFinal, p)));
  const diff = {
    sumber: hasilAsc.sumber,
    entitasBaru,
    alokasi: alokasiImpor.length,
    kartuImpor: hasilAsc.kartuMentah.length,
    penempatanTambah: [...baru].filter((x) => !lama.has(x)).length,
    penempatanHapus: [...lama].filter((x) => !baru.has(x)).length,
    penempatanSama: [...baru].filter((x) => lama.has(x)).length,
    bentrok: bentrok.length,
  };
  return {
    dataBaru: dataFinal,
    penempatanBaru,
    kunciBaru: kunciImpor ? penempatanImpor.map(kunciUnit) : [],
    diff, peringatan, galat: [...new Set(galat)],
    adaGalat: galat.length > 0,
  };
}
