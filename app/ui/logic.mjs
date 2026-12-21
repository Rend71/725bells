// Logika murni antarmuka 725Bells: tanpa DOM, diuji dengan node --test.
// Semantik bentrok peserta meniru bells725-core (model.rs): kelompok
// berjenis sama adalah partisi saling lepas; kelompok beda jenis yang
// berbagi rombel asal bentrok; rombel bentrok dengan kelompok asalnya.
//
// Fase 0+1: dokumen kanonis (data + penempatan + revisi + hash),
// kunci unit stabil, indeks bentrok per slot, pratinjau pindah tiga
// keadaan, satu mesin perintah untuk semua jalur interaksi, dan satu
// proyeksi tampilan bersama untuk grid/detail/ekspor. Bentuk dokumen
// dan hash adalah kontrak lintas bahasa dengan bells725-core
// (dokumen.rs): byte kanonis JS dan Rust wajib identik.

export function petaId(daftar) {
  return new Map((daftar || []).map((x) => [x.id, x]));
}

export function hariTerurut(data) {
  return [...(data.hari || [])].sort((a, b) => a.urutan - b.urutan || String(a.id).localeCompare(String(b.id)));
}

export function slotHari(data, hariId) {
  return (data.slot || [])
    .filter((s) => s.hari_id === hariId)
    .sort((a, b) => a.urutan - b.urutan || String(a.id).localeCompare(String(b.id)));
}

/// Loloskan teks pengguna sebelum masuk innerHTML.
export function lolosHtml(teks) {
  return String(teks ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

// --- Peserta dan bentrok ---------------------------------------------------

export function rombelAsal(data, pesertaId) {
  if ((data.rombel || []).some((r) => r.id === pesertaId)) return [pesertaId];
  const kelompok = (data.kelompok || []).find((k) => k.id === pesertaId);
  if (!kelompok) return [pesertaId];
  return kelompok.rombel_ids.length ? [...kelompok.rombel_ids] : [kelompok.id];
}

export function pesertaSatuanBentrok(data, a, b) {
  if (a === b) return true;
  const ka = (data.kelompok || []).find((k) => k.id === a);
  const kb = (data.kelompok || []).find((k) => k.id === b);
  if (ka && kb && ka.jenis === kb.jenis) return false; // partisi sejenis
  const asalA = new Set(rombelAsal(data, a));
  return rombelAsal(data, b).some((r) => asalA.has(r));
}

export function pesertaBentrok(data, daftarA, daftarB) {
  return daftarA.some((a) => daftarB.some((b) => pesertaSatuanBentrok(data, a, b)));
}

/// Konteks peserta terindeks agar pemeriksaan bentrok tidak memindai
/// daftar kelompok/rombel berulang kali pada grid besar.
function buatKonteksPeserta(data) {
  const kelompok = petaId(data.kelompok);
  const rombel = new Set((data.rombel || []).map((r) => r.id));
  const asalCache = new Map();
  const asal = (id) => {
    if (!asalCache.has(id)) {
      let hasil;
      if (rombel.has(id)) hasil = [id];
      else if (kelompok.has(id)) {
        const k = kelompok.get(id);
        hasil = k.rombel_ids.length ? [...k.rombel_ids] : [k.id];
      } else hasil = [id];
      asalCache.set(id, hasil);
    }
    return asalCache.get(id);
  };
  const satuanBentrok = (a, b) => {
    if (a === b) return true;
    const ka = kelompok.get(a);
    const kb = kelompok.get(b);
    if (ka && kb && ka.jenis === kb.jenis) return false;
    const asalA = new Set(asal(a));
    return asal(b).some((r) => asalA.has(r));
  };
  return {
    asal,
    bentrok: (daftarA, daftarB) =>
      daftarA.some((a) => daftarB.some((b) => satuanBentrok(a, b))),
  };
}

function irisan(a, b) {
  const set = new Set(b);
  return a.filter((x) => set.has(x));
}

/// Kunci unit stabil satu kartu: alokasi + peserta + sesi. Bukan
/// indeks larik; sama persis dengan bells725-core dokumen::kunci_unit.
export function kunciUnit(kartu) {
  const peserta = [...(kartu.peserta || [])].sort();
  return `${kartu.alokasi_id}\u0001${peserta.join("\u0001")}\u0001${kartu.sesi_ke}`;
}

/// Indeks bentrok: ember guru/peserta/ruang per slot. Deteksi penuh
/// dan pratinjau pindah hanya memeriksa pasangan yang berbagi ember,
/// bukan seluruh pasangan O(n²) pada grid 1.000+ kartu.
export function buatIndeksBentrok(data, penempatan) {
  const konteks = buatKonteksPeserta(data);
  const perGuruSlot = new Map();
  const perRuangSlot = new Map();
  const perPesertaSlot = new Map();
  const tambah = (peta, kunci, indeks) => {
    const daftar = peta.get(kunci);
    if (daftar) daftar.push(indeks);
    else peta.set(kunci, [indeks]);
  };
  penempatan.forEach((kartu, indeks) => {
    const asal = new Set();
    for (const p of kartu.peserta) {
      asal.add(p);
      for (const r of konteks.asal(p)) asal.add(r);
    }
    for (const slotId of kartu.slot_ids) {
      for (const g of kartu.guru_ids) tambah(perGuruSlot, `${g}\u0001${slotId}`, indeks);
      if (kartu.ruang_id) tambah(perRuangSlot, `${kartu.ruang_id}\u0001${slotId}`, indeks);
      for (const a of asal) tambah(perPesertaSlot, `${a}\u0001${slotId}`, indeks);
    }
  });
  return { konteks, perGuruSlot, perRuangSlot, perPesertaSlot, namaGuru: petaId(data.guru), namaRuang: petaId(data.ruang) };
}

function bentrokPasangan(indeks, a, b, indeksA, indeksB) {
  const hasil = [];
  if (irisan(a.slot_ids, b.slot_ids).length === 0) return hasil;
  const { konteks, namaGuru, namaRuang } = indeks;
  const guruSama = irisan(a.guru_ids, b.guru_ids);
  if (guruSama.length) {
    hasil.push({
      indeks: [indeksA, indeksB],
      kunci: [kunciUnit(a), kunciUnit(b)],
      jenis: "guru",
      kode: "bentrok.guru",
      parameter: { nama: guruSama.map((g) => namaGuru.get(g)?.nama || g).join(", ") },
      pesan: `Bentrok guru ${guruSama.map((g) => namaGuru.get(g)?.nama || g).join(", ")}`,
    });
  }
  if (konteks.bentrok(a.peserta, b.peserta)) {
    hasil.push({
      indeks: [indeksA, indeksB],
      kunci: [kunciUnit(a), kunciUnit(b)],
      jenis: "peserta",
      kode: "bentrok.peserta",
      parameter: { a: a.peserta.join("+"), b: b.peserta.join("+") },
      pesan: `Bentrok peserta ${a.peserta.join("+")} × ${b.peserta.join("+")}`,
    });
  }
  if (a.ruang_id && a.ruang_id === b.ruang_id) {
    hasil.push({
      indeks: [indeksA, indeksB],
      kunci: [kunciUnit(a), kunciUnit(b)],
      jenis: "ruang",
      kode: "bentrok.ruang",
      parameter: { nama: namaRuang.get(a.ruang_id)?.nama || a.ruang_id },
      pesan: `Bentrok ruang ${namaRuang.get(a.ruang_id)?.nama || a.ruang_id}`,
    });
  }
  return hasil;
}

const URUTAN_JENIS = { guru: 0, peserta: 1, ruang: 2 };

/// Deteksi bentrok antarpenempatan lewat indeks ember per slot.
/// Hasil terurut deterministik (indeks pasangan, lalu jenis).
export function deteksiBentrok(data, penempatan, indeks = buatIndeksBentrok(data, penempatan)) {
  const pasangan = new Set();
  for (const peta of [indeks.perGuruSlot, indeks.perRuangSlot, indeks.perPesertaSlot]) {
    for (const daftar of peta.values()) {
      for (let x = 0; x < daftar.length; x++) {
        for (let y = x + 1; y < daftar.length; y++) {
          const i = Math.min(daftar[x], daftar[y]);
          const j = Math.max(daftar[x], daftar[y]);
          if (i !== j) pasangan.add(i * 1000003 + j);
        }
      }
    }
  }
  const hasil = [];
  for (const kode of pasangan) {
    const i = Math.floor(kode / 1000003);
    const j = kode % 1000003;
    hasil.push(...bentrokPasangan(indeks, penempatan[i], penempatan[j], i, j));
  }
  hasil.sort(
    (a, b) =>
      a.indeks[0] - b.indeks[0] ||
      a.indeks[1] - b.indeks[1] ||
      URUTAN_JENIS[a.jenis] - URUTAN_JENIS[b.jenis],
  );
  return hasil;
}

export function indeksBentrok(bentrok) {
  const set = new Set();
  for (const b of bentrok) for (const i of b.indeks) set.add(i);
  return set;
}

export function kunciBentrok(bentrok) {
  const set = new Set();
  for (const b of bentrok) for (const k of b.kunci || []) set.add(k);
  return set;
}

/// Bentrok yang akan ditimbulkan satu kartu pada posisi barunya,
/// diperiksa hanya terhadap ember slot/guru/ruang/peserta terkait.
/// Kartu dengan kunci pada `abaikanKunci` tidak dihitung (dirinya
/// sendiri, dan pasangan tukar bila ada).
export function bentrokKartuBaru(data, penempatan, indeks, kartuBaru, abaikanKunci = new Set()) {
  const kandidat = new Set();
  const asal = new Set();
  for (const p of kartuBaru.peserta) {
    asal.add(p);
    for (const r of indeks.konteks.asal(p)) asal.add(r);
  }
  const kumpulkan = (peta, kunci) => {
    for (const i of peta.get(kunci) || []) kandidat.add(i);
  };
  for (const slotId of kartuBaru.slot_ids) {
    for (const g of kartuBaru.guru_ids) kumpulkan(indeks.perGuruSlot, `${g}\u0001${slotId}`);
    if (kartuBaru.ruang_id) kumpulkan(indeks.perRuangSlot, `${kartuBaru.ruang_id}\u0001${slotId}`);
    for (const a of asal) kumpulkan(indeks.perPesertaSlot, `${a}\u0001${slotId}`);
  }
  const hasil = [];
  for (const i of [...kandidat].sort((a, b) => a - b)) {
    const lain = penempatan[i];
    if (abaikanKunci.has(kunciUnit(lain))) continue;
    hasil.push(...bentrokPasangan(indeks, kartuBaru, lain, -1, i));
  }
  return hasil;
}

/// Rencanakan pemindahan satu kartu ke hari/urutan mulai baru.
/// Blok tidak boleh melintasi istirahat atau keluar hari; penolakan
/// dikembalikan sebagai {ok:false, kode, alasan} agar antarmuka jujur.
export function rencanaPindah(data, kartu, hariId, urutanMulai) {
  const slot = slotHari(data, hariId);
  const mulai = slot.findIndex((s) => s.urutan === urutanMulai);
  if (mulai < 0) return { ok: false, kode: "pindah.slotTidakAda", alasan: "Slot tujuan tidak ditemukan." };
  const rentang = slot.slice(mulai, mulai + kartu.panjang);
  if (rentang.length < kartu.panjang) {
    return { ok: false, kode: "pindah.keluarHari", alasan: "Blok keluar dari hari tujuan." };
  }
  if (rentang.some((s) => s.jenis !== "belajar")) {
    return { ok: false, kode: "pindah.lintasIstirahat", alasan: "Blok tidak boleh melintasi istirahat." };
  }
  return {
    ok: true,
    kartuBaru: {
      ...kartu,
      hari_id: hariId,
      slot_mulai_id: rentang[0].id,
      slot_ids: rentang.map((s) => s.id),
    },
  };
}

/// Pratinjau pindah sebelum perintah diterapkan, tiga keadaan:
/// - "bersih": boleh, tanpa bentrok;
/// - "lunak": menimbulkan bentrok guru/peserta/ruang, boleh sesudah
///   konfirmasi eksplisit yang menyebut alasannya (tawaran tukar
///   disertakan bila tepat satu kartu lain yang bentrok dan tukar
///   posisinya sah secara geometri);
/// - "keras": ditolak (melintasi istirahat, keluar hari, slot tidak
///   ada, kartu tidak dikenal) dengan alasan tertulis.
/// Slot terisi dapat dituju: kartu sejajar yang tidak bentrok adalah
/// "bersih", kartu yang bentrok adalah "lunak" — tidak pernah tukar
/// diam-diam.
export function pratinjauPindah(data, penempatan, kunci, hariId, urutan, indeks = buatIndeksBentrok(data, penempatan)) {
  const kartu = penempatan.find((k) => kunciUnit(k) === kunci);
  if (!kartu) {
    return { keadaan: "keras", kode: "pindah.kartuTidakAda", alasan: [{ kode: "pindah.kartuTidakAda" }], bentrok: [] };
  }
  const slotAsal = (data.slot || []).find((s) => s.id === kartu.slot_mulai_id);
  if (kartu.hari_id === hariId && slotAsal && slotAsal.urutan === urutan) {
    return { keadaan: "bersih", sama: true, kartu, kartuBaru: kartu, bentrok: [], alasan: [] };
  }
  const rencana = rencanaPindah(data, kartu, hariId, urutan);
  if (!rencana.ok) {
    return { keadaan: "keras", kode: rencana.kode, kartu, alasan: [{ kode: rencana.kode }], bentrok: [] };
  }
  const bentrok = bentrokKartuBaru(data, penempatan, indeks, rencana.kartuBaru, new Set([kunci]));
  if (!bentrok.length) {
    return { keadaan: "bersih", kartu, kartuBaru: rencana.kartuBaru, bentrok, alasan: [] };
  }
  const hasil = {
    keadaan: "lunak",
    kartu,
    kartuBaru: rencana.kartuBaru,
    bentrok,
    alasan: bentrok.map((b) => ({ kode: b.kode, parameter: b.parameter })),
  };
  const kunciLain = [...new Set(bentrok.map((b) => b.kunci[1]))];
  if (kunciLain.length === 1 && slotAsal) {
    const lain = penempatan.find((k) => kunciUnit(k) === kunciLain[0]);
    const rencanaLain = lain && rencanaPindah(data, lain, kartu.hari_id, slotAsal.urutan);
    if (lain && rencanaLain.ok) {
      const abaikan = new Set([kunci, kunciLain[0]]);
      const sesudah = [
        ...bentrokKartuBaru(data, penempatan, indeks, rencana.kartuBaru, abaikan),
        ...bentrokKartuBaru(data, penempatan, indeks, rencanaLain.kartuBaru, abaikan),
        ...bentrokPasangan(indeks, rencana.kartuBaru, rencanaLain.kartuBaru, -1, -2),
      ];
      hasil.tawaranTukar = { kunciLain: kunciLain[0], bentrokSesudah: sesudah.length };
    }
  }
  return hasil;
}

/// Label pola blok alokasi, mis. 15 JP blok 4 → "4+4+4+3".
export function polaBlok(totalJp, blok) {
  const ukuran = !blok || blok < 1 ? 1 : blok;
  const bagian = [];
  let sisa = totalJp;
  while (sisa > 0) {
    const ambil = Math.min(ukuran, sisa);
    bagian.push(ambil);
    sisa -= ambil;
  }
  return bagian.join("+");
}

/// Cermin validasi alamat server di Rust untuk umpan balik seketika.
/// Keputusan akhir tetap dari perintah Rust `periksa_alamat_server`.
export function nilaiAlamatServer(alamat) {
  const mentah = String(alamat || "").trim();
  const galat = [];
  const peringatan = [];
  const cocok = mentah.match(/^([a-z][a-z0-9+.-]*):\/\/([^/?#\s]+)([^?#\s]*)$/i);
  if (!cocok) {
    return { diterima: false, galat: ["alamat.harusHttps"], peringatan };
  }
  const [, skema, otoritas] = cocok;
  if (skema.toLowerCase() !== "https") galat.push("alamat.hanyaHttps");
  if (otoritas.includes("@")) galat.push("alamat.kredensial");
  const host = otoritas.replace(/:\d+$/, "").replace(/^\[|\]$/g, "").toLowerCase();
  if (
    host === "localhost" ||
    host.endsWith(".local") ||
    host === "::1" ||
    /^127\./.test(host) ||
    /^10\./.test(host) ||
    /^192\.168\./.test(host) ||
    /^172\.(1[6-9]|2\d|3[01])\./.test(host) ||
    /^169\.254\./.test(host)
  ) {
    peringatan.push("alamat.lokal");
  }
  return { diterima: galat.length === 0, galat, peringatan, host };
}

/// Ringkasan beban guru dari alokasi (JP/minggu, gabungan dihitung sekali).
export function bebanGuru(data) {
  const beban = new Map();
  for (const a of data.alokasi || []) {
    const kali = a.mode === "gabungan" ? 1 : Math.max(1, a.peserta.length);
    for (const g of a.guru_ids) beban.set(g, (beban.get(g) || 0) + a.total_jp * kali);
  }
  return beban;
}

// --- Dokumen kanonis ---------------------------------------------------------

export const VERSI_SKEMA_DOKUMEN = 1;

const ATURAN_MEDAN = {
  larangan: ["subjek", "hari_id", "slot_id"],
  preferensi: ["subjek", "hari_id", "slot_id"],
  batas_hari: ["subjek", "hari_ids"],
  batas_jam: ["subjek", "urutan_min", "urutan_maks"],
  tidak_hari_sama: ["alokasi_ids"],
  mulai_bersamaan: ["alokasi_ids"],
  berurutan: ["sebelum", "sesudah"],
  distribusi: ["alokasi_id", "maks_jp_per_hari"],
  maks_jp: ["subjek", "maks_per_hari", "maks_per_minggu"],
};

/// Normalisasi data induk ke bentuk persis yang ditulis
/// bells725-core data_ke_json (medan null eksplisit, tanpa medan
/// asing), agar hash JS dan Rust atas isi yang sama identik.
export function normalisasiData(data) {
  const d = data || {};
  return {
    versi_skema: 1,
    hari: (d.hari || []).map((h) => ({ id: h.id, nama: h.nama, urutan: h.urutan, tanggal: h.tanggal ?? null })),
    slot: (d.slot || []).map((s) => ({
      id: s.id, hari_id: s.hari_id, urutan: s.urutan, mulai: s.mulai, selesai: s.selesai, jenis: s.jenis,
    })),
    guru: (d.guru || []).map((g) => ({ id: g.id, nama: g.nama })),
    mapel: (d.mapel || []).map((m) => ({ id: m.id, nama: m.nama })),
    rombel: (d.rombel || []).map((r) => ({ id: r.id, nama: r.nama, jumlah_peserta: r.jumlah_peserta ?? null })),
    kelompok: (d.kelompok || []).map((k) => ({
      id: k.id, nama: k.nama, jenis: k.jenis, rombel_ids: [...(k.rombel_ids || [])],
      jumlah_peserta: k.jumlah_peserta ?? null,
    })),
    ruang: (d.ruang || []).map((r) => ({ id: r.id, nama: r.nama, kapasitas: r.kapasitas ?? null })),
    alokasi: (d.alokasi || []).map((a) => ({
      id: a.id, mapel_id: a.mapel_id, guru_ids: [...(a.guru_ids || [])], peserta: [...(a.peserta || [])],
      ruang_ids: [...(a.ruang_ids || [])], total_jp: a.total_jp, blok: a.blok, mode: a.mode,
      grup_paralel: a.grup_paralel ?? null,
    })),
    aturan: (d.aturan || []).map((a) => {
      const hasil = { id: a.id, kekuatan: a.kekuatan, bobot: a.bobot, jenis: a.jenis };
      for (const medan of ATURAN_MEDAN[a.jenis] || []) {
        hasil[medan] = Array.isArray(a[medan]) ? [...a[medan]] : a[medan] ?? null;
      }
      return hasil;
    }),
    pengecualian: (d.pengecualian || []).map((p) => ({
      id: p.id, tanggal: p.tanggal, subjek: p.subjek ?? null,
      slot_ids: [...(p.slot_ids || [])], keterangan: p.keterangan ?? null,
    })),
  };
}

export function normalisasiPenempatan(kartu) {
  return {
    alokasi_id: kartu.alokasi_id,
    mapel_id: kartu.mapel_id,
    guru_ids: [...(kartu.guru_ids || [])],
    peserta: [...(kartu.peserta || [])],
    ruang_id: kartu.ruang_id ?? null,
    hari_id: kartu.hari_id,
    slot_mulai_id: kartu.slot_mulai_id,
    slot_ids: [...(kartu.slot_ids || [])],
    sesi_ke: kartu.sesi_ke,
    panjang: kartu.panjang,
  };
}

export function buatDokumen(data, penempatan = [], opsi = {}) {
  return {
    revisi: opsi.revisi ?? 0,
    data: normalisasiData(data),
    penempatan: penempatan.map(normalisasiPenempatan),
    parsial: Boolean(opsi.parsial),
    statusValidator: opsi.statusValidator ?? null,
  };
}

function lolosTeksKanonis(s) {
  let hasil = '"';
  for (const c of String(s)) {
    if (c === '"') hasil += '\\"';
    else if (c === "\\") hasil += "\\\\";
    else if (c === "\n") hasil += "\\n";
    else if (c === "\r") hasil += "\\r";
    else if (c === "\t") hasil += "\\t";
    else if (c.codePointAt(0) < 0x20) hasil += `\\u${c.codePointAt(0).toString(16).padStart(4, "0")}`;
    else hasil += c;
  }
  return hasil + '"';
}

/// Serialisasi kanonis: kompak, kunci objek terurut, pelolosan sama
/// dengan bells725-core json::serialisasi_kanonis.
export function serialisasiKanonis(nilai) {
  if (nilai === null || nilai === undefined) return "null";
  if (typeof nilai === "boolean") return nilai ? "true" : "false";
  if (typeof nilai === "number") {
    return Number.isInteger(nilai) && Math.abs(nilai) < 1e15 ? String(nilai) : String(nilai);
  }
  if (typeof nilai === "string") return lolosTeksKanonis(nilai);
  if (Array.isArray(nilai)) return `[${nilai.map(serialisasiKanonis).join(",")}]`;
  const kunci = Object.keys(nilai).sort();
  return `{${kunci.map((k) => `${lolosTeksKanonis(k)}:${serialisasiKanonis(nilai[k])}`).join(",")}}`;
}

const K_SHA256 = [
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 hex atas byte UTF-8 teks (implementasi mandiri, tanpa
/// dependensi; cocok dengan bells725-core hash::sha256_hex).
export function sha256Hex(teks) {
  const byte = new TextEncoder().encode(String(teks));
  const panjangBit = byte.length * 8;
  const total = (((byte.length + 9 + 63) >> 6) << 6);
  const pesan = new Uint8Array(total);
  pesan.set(byte);
  pesan[byte.length] = 0x80;
  const pandang = new DataView(pesan.buffer);
  pandang.setUint32(total - 4, panjangBit >>> 0);
  pandang.setUint32(total - 8, Math.floor(panjangBit / 0x100000000));
  let h = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
  const w = new Uint32Array(64);
  const putar = (x, n) => (x >>> n) | (x << (32 - n));
  for (let blok = 0; blok < total; blok += 64) {
    for (let i = 0; i < 16; i++) w[i] = pandang.getUint32(blok + i * 4);
    for (let i = 16; i < 64; i++) {
      const s0 = putar(w[i - 15], 7) ^ putar(w[i - 15], 18) ^ (w[i - 15] >>> 3);
      const s1 = putar(w[i - 2], 17) ^ putar(w[i - 2], 19) ^ (w[i - 2] >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
    }
    let [a, b, c, d, e, f, g, hh] = h;
    for (let i = 0; i < 64; i++) {
      const s1 = putar(e, 6) ^ putar(e, 11) ^ putar(e, 25);
      const ch = (e & f) ^ (~e & g);
      const t1 = (hh + s1 + ch + K_SHA256[i] + w[i]) >>> 0;
      const s0 = putar(a, 2) ^ putar(a, 13) ^ putar(a, 22);
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (s0 + maj) >>> 0;
      hh = g; g = f; f = e; e = (d + t1) >>> 0;
      d = c; c = b; b = a; a = (t1 + t2) >>> 0;
    }
    h = h.map((nilai, i) => (nilai + [a, b, c, d, e, f, g, hh][i]) >>> 0);
  }
  return h.map((nilai) => nilai.toString(16).padStart(8, "0")).join("");
}

/// Hash isi dokumen: SHA-256 atas serialisasi kanonis
/// {data, parsial, penempatan terurut kunci unit}. Revisi dan status
/// validator tidak ikut, sama dengan bells725-core.
export function hashDokumen(dokumen) {
  const isi = {
    data: normalisasiData(dokumen.data),
    parsial: Boolean(dokumen.parsial),
    penempatan: [...dokumen.penempatan]
      .map(normalisasiPenempatan)
      .sort((a, b) => (kunciUnit(a) < kunciUnit(b) ? -1 : kunciUnit(a) > kunciUnit(b) ? 1 : 0)),
  };
  return sha256Hex(serialisasiKanonis(isi));
}

/// Dokumen sebagai teks JSON kanonis yang dapat disimpan/diekspor.
export function dokumenKeTeks(dokumen) {
  const penempatan = [...dokumen.penempatan]
    .map(normalisasiPenempatan)
    .sort((a, b) => (kunciUnit(a) < kunciUnit(b) ? -1 : 1));
  return JSON.stringify(
    {
      versi_skema_dokumen: VERSI_SKEMA_DOKUMEN,
      revisi: dokumen.revisi,
      parsial: Boolean(dokumen.parsial),
      status_validator: dokumen.statusValidator
        ? {
            sah: Boolean(dokumen.statusValidator.sah),
            lengkap: Boolean(dokumen.statusValidator.lengkap),
            jumlah_masalah: dokumen.statusValidator.jumlah_masalah ?? dokumen.statusValidator.jumlahMasalah ?? 0,
          }
        : null,
      data: normalisasiData(dokumen.data),
      penempatan,
      hash: hashDokumen(dokumen),
    },
    null,
    2,
  ) + "\n";
}

/// Baca dokumen dari teks JSON. Data polos lama dimigrasikan menjadi
/// dokumen revisi 0 tanpa penempatan. Hash yang ada wajib cocok;
/// ketidakcocokan melempar galat berkode "dokumen.hashTidakCocok".
export function dokumenDariTeks(teks) {
  const nilai = JSON.parse(teks);
  if (!nilai || typeof nilai !== "object" || !("data" in nilai)) {
    return buatDokumen(nilai, []);
  }
  if (
    nilai.versi_skema_dokumen !== undefined &&
    nilai.versi_skema_dokumen !== VERSI_SKEMA_DOKUMEN
  ) {
    throw new Error("dokumen.versiTidakDidukung");
  }
  const penempatan = (nilai.penempatan || []).map(normalisasiPenempatan);
  const terlihat = new Set();
  for (const kartu of penempatan) {
    const kunci = kunciUnit(kartu);
    if (terlihat.has(kunci)) throw new Error("dokumen.unitDuplikat");
    terlihat.add(kunci);
  }
  const dokumen = buatDokumen(nilai.data, penempatan, {
    revisi: nilai.revisi ?? 0,
    parsial: nilai.parsial,
    statusValidator: nilai.status_validator
      ? {
          sah: Boolean(nilai.status_validator.sah),
          lengkap: Boolean(nilai.status_validator.lengkap),
          jumlah_masalah: nilai.status_validator.jumlah_masalah ?? 0,
        }
      : null,
  });
  if (nilai.hash && nilai.hash !== hashDokumen(dokumen)) {
    throw new Error("dokumen.hashTidakCocok");
  }
  return dokumen;
}

/// Unit yang diharapkan dari alokasi (cermin validator independen):
/// mode gabungan satu unit per sesi, terpisah satu per peserta.
export function unitDiharapkan(data) {
  const hasil = [];
  for (const a of data.alokasi || []) {
    const blok = !a.blok || a.blok < 1 ? 1 : a.blok;
    const panjangSesi = [];
    let sisa = a.total_jp;
    while (sisa > 0) {
      const ambil = Math.min(blok, sisa);
      panjangSesi.push(ambil);
      sisa -= ambil;
    }
    const daftarPeserta =
      a.mode === "gabungan" ? [a.peserta] : a.peserta.map((p) => [p]);
    for (const peserta of daftarPeserta) {
      panjangSesi.forEach((panjang, sesiKe) => {
        hasil.push({
          kunci: kunciUnit({ alokasi_id: a.id, peserta, sesi_ke: sesiKe }),
          alokasi_id: a.id,
          peserta: [...peserta],
          sesi_ke: sesiKe,
          panjang,
        });
      });
    }
  }
  return hasil;
}

/// Status validator lokal: tanpa bentrok, tanpa unit duplikat/asing,
/// dan kelengkapan terhadap unit yang diharapkan. Ini subset jujur
/// dari validator Rust (aturan keras/lunak dan kapasitas ruang hanya
/// diputus Rust); antarmuka melabeli sumbernya.
export function statusValidatorLokal(data, penempatan, bentrok = deteksiBentrok(data, penempatan)) {
  const diharapkan = new Set(unitDiharapkan(data).map((u) => u.kunci));
  const terlihat = new Set();
  let asing = 0;
  let duplikat = 0;
  for (const kartu of penempatan) {
    const kunci = kunciUnit(kartu);
    if (terlihat.has(kunci)) duplikat++;
    terlihat.add(kunci);
    if (!diharapkan.has(kunci)) asing++;
  }
  const hilang = [...diharapkan].filter((k) => !terlihat.has(k)).length;
  const jumlahMasalah = bentrok.length + duplikat + asing;
  return {
    sah: jumlahMasalah === 0,
    lengkap: hilang === 0 && asing === 0 && duplikat === 0,
    jumlah_masalah: jumlahMasalah,
    hilang,
    sumber: "lokal",
  };
}

// --- Satu mesin perintah -----------------------------------------------------
//
// Semua jalur interaksi (seret Pointer Events, ketuk-pindah, keyboard,
// formulir "Pindah ke…", tukar eksplisit, pakai hasil solver, terapkan
// impor) menghasilkan perintah yang sama dan melewati
// terapkanPerintah. Urungkan/ulangi bekerja atas perintah, bukan
// potret bebas: pindah/tukar dibalik dengan perintah lawannya,
// terapkan-penempatan/ganti-data menyimpan penempatan sebelum/sesudah
// di dalam catatan perintahnya.

export function buatMesinPerintah(dokumen) {
  return { dokumen, tumpukanUrung: [], tumpukanUlang: [] };
}

function posisiKartu(data, kartu) {
  const slot = (data.slot || []).find((s) => s.id === kartu.slot_mulai_id);
  return { hari_id: kartu.hari_id, urutan: slot ? slot.urutan : null };
}

function gantiKartu(penempatan, kunci, kartuBaru) {
  return penempatan.map((k) => (kunciUnit(k) === kunci ? kartuBaru : k));
}

/// Terapkan satu perintah. Mengembalikan {ok:true, perintah} atau
/// {ok:false, kode} tanpa mengubah dokumen bila ditolak keras.
/// Bentrok lunak tidak ditolak di sini: konfirmasi adalah urusan
/// lapisan interaksi sebelum perintah dibuat.
export function terapkanPerintah(mesin, perintah) {
  const dokumen = mesin.dokumen;
  let catatan = null;
  if (perintah.jenis === "pindah") {
    const kartu = dokumen.penempatan.find((k) => kunciUnit(k) === perintah.kunci);
    if (!kartu) return { ok: false, kode: "pindah.kartuTidakAda" };
    const rencana = rencanaPindah(dokumen.data, kartu, perintah.hari_id, perintah.urutan);
    if (!rencana.ok) return { ok: false, kode: rencana.kode };
    catatan = {
      perintah,
      lawan: { jenis: "pindah", kunci: perintah.kunci, ...posisiKartu(dokumen.data, kartu) },
    };
    mesin.dokumen = {
      ...dokumen,
      penempatan: gantiKartu(dokumen.penempatan, perintah.kunci, rencana.kartuBaru),
    };
  } else if (perintah.jenis === "tukar") {
    const a = dokumen.penempatan.find((k) => kunciUnit(k) === perintah.kunci);
    const b = dokumen.penempatan.find((k) => kunciUnit(k) === perintah.kunciLain);
    if (!a || !b) return { ok: false, kode: "pindah.kartuTidakAda" };
    const posA = posisiKartu(dokumen.data, a);
    const posB = posisiKartu(dokumen.data, b);
    const rencanaA = rencanaPindah(dokumen.data, a, posB.hari_id, posB.urutan);
    const rencanaB = rencanaPindah(dokumen.data, b, posA.hari_id, posA.urutan);
    if (!rencanaA.ok) return { ok: false, kode: rencanaA.kode };
    if (!rencanaB.ok) return { ok: false, kode: rencanaB.kode };
    catatan = { perintah, lawan: { ...perintah } };
    mesin.dokumen = {
      ...dokumen,
      penempatan: gantiKartu(
        gantiKartu(dokumen.penempatan, perintah.kunci, rencanaA.kartuBaru),
        perintah.kunciLain,
        rencanaB.kartuBaru,
      ),
    };
  } else if (perintah.jenis === "terapkan-penempatan") {
    catatan = {
      perintah,
      sebelum: { penempatan: dokumen.penempatan, parsial: dokumen.parsial },
      sesudah: {
        penempatan: perintah.penempatan.map(normalisasiPenempatan),
        parsial: Boolean(perintah.parsial),
      },
    };
    mesin.dokumen = { ...dokumen, ...catatan.sesudah };
  } else if (perintah.jenis === "ganti-data") {
    catatan = {
      perintah,
      sebelum: { data: dokumen.data, penempatan: dokumen.penempatan, parsial: dokumen.parsial },
      sesudah: {
        data: normalisasiData(perintah.data),
        penempatan: (perintah.penempatan || []).map(normalisasiPenempatan),
        parsial: Boolean(perintah.parsial),
      },
    };
    mesin.dokumen = { ...dokumen, ...catatan.sesudah };
  } else {
    return { ok: false, kode: "perintah.tidakDikenal" };
  }
  mesin.dokumen = {
    ...mesin.dokumen,
    revisi: dokumen.revisi + 1,
    statusValidator: null,
  };
  mesin.tumpukanUrung.push(catatan);
  if (mesin.tumpukanUrung.length > 100) mesin.tumpukanUrung.shift();
  mesin.tumpukanUlang = [];
  return { ok: true, perintah };
}

function jalankanCatatan(mesin, catatan, arah) {
  const dokumen = mesin.dokumen;
  if (catatan.lawan) {
    // Perintah lawan pindah/tukar diterapkan tanpa catatan baru.
    const perintah = arah === "urung" ? catatan.lawan : catatan.perintah;
    if (perintah.jenis === "pindah") {
      const kartu = dokumen.penempatan.find((k) => kunciUnit(k) === perintah.kunci);
      const rencana = rencanaPindah(dokumen.data, kartu, perintah.hari_id, perintah.urutan);
      if (!rencana.ok) return false;
      mesin.dokumen = { ...dokumen, penempatan: gantiKartu(dokumen.penempatan, perintah.kunci, rencana.kartuBaru) };
    } else {
      const a = dokumen.penempatan.find((k) => kunciUnit(k) === perintah.kunci);
      const b = dokumen.penempatan.find((k) => kunciUnit(k) === perintah.kunciLain);
      const posA = posisiKartu(dokumen.data, a);
      const posB = posisiKartu(dokumen.data, b);
      const rencanaA = rencanaPindah(dokumen.data, a, posB.hari_id, posB.urutan);
      const rencanaB = rencanaPindah(dokumen.data, b, posA.hari_id, posA.urutan);
      if (!rencanaA.ok || !rencanaB.ok) return false;
      mesin.dokumen = {
        ...dokumen,
        penempatan: gantiKartu(
          gantiKartu(dokumen.penempatan, perintah.kunci, rencanaA.kartuBaru),
          perintah.kunciLain,
          rencanaB.kartuBaru,
        ),
      };
    }
  } else {
    const isi = arah === "urung" ? catatan.sebelum : catatan.sesudah;
    mesin.dokumen = { ...dokumen, ...isi };
  }
  mesin.dokumen = { ...mesin.dokumen, revisi: dokumen.revisi + 1, statusValidator: null };
  return true;
}

export function urungkanPerintah(mesin) {
  const catatan = mesin.tumpukanUrung.pop();
  if (!catatan) return { ok: false };
  if (!jalankanCatatan(mesin, catatan, "urung")) {
    mesin.tumpukanUrung.push(catatan);
    return { ok: false };
  }
  mesin.tumpukanUlang.push(catatan);
  return { ok: true, perintah: catatan.perintah };
}

export function ulangiPerintah(mesin) {
  const catatan = mesin.tumpukanUlang.pop();
  if (!catatan) return { ok: false };
  if (!jalankanCatatan(mesin, catatan, "ulang")) {
    mesin.tumpukanUlang.push(catatan);
    return { ok: false };
  }
  mesin.tumpukanUrung.push(catatan);
  return { ok: true, perintah: catatan.perintah };
}

// --- Proyeksi tampilan bersama -----------------------------------------------
//
// Satu fungsi proyeksi dipakai grid, panel detail, tooltip, dan
// ekspor CSV penempatan, agar jalur-jalur itu tidak menyimpang.
// Nama dikembalikan mentah; pelabelan dummy/bahasa adalah urusan
// lapisan tampilan, isi data pengguna tidak diterjemahkan di sini.

export function proyeksiTampilan(data, penempatan, opsi = {}) {
  const indeks = buatIndeksBentrok(data, penempatan);
  const bentrok = deteksiBentrok(data, penempatan, indeks);
  const rusak = kunciBentrok(bentrok);
  const mapel = petaId(data.mapel);
  const guru = petaId(data.guru);
  const ruang = petaId(data.ruang);
  const rombel = petaId(data.rombel);
  const kelompok = petaId(data.kelompok);
  const alokasi = petaId(data.alokasi);
  const slotPeta = petaId(data.slot);
  const namaPeserta = (id) => rombel.get(id)?.nama || kelompok.get(id)?.nama || id;
  const terlihat = (kartu) =>
    !opsi.filterPeserta || indeks.konteks.bentrok(kartu.peserta, [opsi.filterPeserta]);

  const hari = hariTerurut(data).map((h) => {
    const slot = slotHari(data, h.id);
    const kartuHari = penempatan
      .filter((k) => k.hari_id === h.id && terlihat(k))
      .map((k) => ({ kartu: k, urutanMulai: slotPeta.get(k.slot_mulai_id)?.urutan ?? 1 }))
      .sort((a, b) => a.urutanMulai - b.urutanMulai || b.kartu.panjang - a.kartu.panjang);
    const akhirJalur = [];
    const kartu = kartuHari.map(({ kartu: k, urutanMulai }) => {
      const akhir = urutanMulai + k.panjang - 1;
      let jalur = akhirJalur.findIndex((akhirLama) => akhirLama < urutanMulai);
      if (jalur < 0) {
        jalur = akhirJalur.length;
        akhirJalur.push(akhir);
      } else {
        akhirJalur[jalur] = akhir;
      }
      const slotMulai = slotPeta.get(k.slot_mulai_id);
      const slotAkhir = slotPeta.get(k.slot_ids[k.slot_ids.length - 1]);
      return {
        kunci: kunciUnit(k),
        alokasi_id: k.alokasi_id,
        mapel_id: k.mapel_id,
        mapelNama: mapel.get(k.mapel_id)?.nama || k.mapel_id,
        guru_ids: [...k.guru_ids],
        guruNama: k.guru_ids.map((g) => guru.get(g)?.nama || g),
        peserta: [...k.peserta],
        pesertaNama: k.peserta.map(namaPeserta),
        ruang_id: k.ruang_id,
        ruangNama: k.ruang_id ? ruang.get(k.ruang_id)?.nama || k.ruang_id : null,
        hari_id: k.hari_id,
        hariNama: h.nama,
        urutanMulai,
        panjang: k.panjang,
        sesi_ke: k.sesi_ke,
        jalur,
        gabungan: alokasi.get(k.alokasi_id)?.mode === "gabungan",
        bentrok: rusak.has(kunciUnit(k)),
        mulai: slotMulai?.mulai || "",
        selesai: slotAkhir?.selesai || "",
      };
    });
    return {
      id: h.id,
      nama: h.nama,
      tanggal: h.tanggal ?? null,
      slot: slot.map((s) => ({ ...s })),
      jumlahJalur: Math.max(1, akhirJalur.length),
      kartu,
    };
  });
  return { hari, bentrok, kunciBentrok: rusak, totalKartu: penempatan.length };
}

/// CSV penempatan dari proyeksi yang sama dengan grid/detail.
export function csvPenempatan(proyeksi) {
  const sel = (nilai) => {
    const teks = String(nilai ?? "");
    return /[",\n]/.test(teks) ? `"${teks.replaceAll('"', '""')}"` : teks;
  };
  const baris = ["hari,urutan_mulai,mulai,selesai,panjang,mapel,peserta,guru,ruang,alokasi_id,sesi_ke"];
  for (const hari of proyeksi.hari) {
    for (const k of hari.kartu) {
      baris.push(
        [
          hari.nama, k.urutanMulai, k.mulai, k.selesai, k.panjang, k.mapelNama,
          k.pesertaNama.join(" + "), k.guruNama.join(", "), k.ruangNama || "",
          k.alokasi_id, k.sesi_ke,
        ].map(sel).join(","),
      );
    }
  }
  return baris.join("\n") + "\n";
}

// --- Kasus besar sintetis untuk pengukuran grid ------------------------------
//
// Data dummy generik deterministik (bukan data nyata) untuk mengukur
// render/deteksi/pindah pada 1.000+ kartu. Guru dan ruang dipakai
// bersama agar bentrok sungguhan terjadi dan indeks bekerja nyata.

export function buatKasusBesarSintetis(jumlahRombel = 50) {
  const hari = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat"].map((nama, i) => ({
    id: `H${i + 1}`, nama, urutan: i + 1, tanggal: null,
  }));
  const slot = [];
  for (const h of hari) {
    for (let urutan = 1; urutan <= 11; urutan++) {
      const jam = 7 + urutan - 1;
      slot.push({
        id: `${h.id}-S${urutan}`, hari_id: h.id, urutan,
        mulai: `${String(jam).padStart(2, "0")}:00`,
        selesai: `${String(jam).padStart(2, "0")}:45`,
        jenis: urutan === 5 ? "istirahat" : "belajar",
      });
    }
  }
  const slotBelajar = slot.filter((s) => s.jenis === "belajar");
  const mapel = Array.from({ length: 8 }, (_, i) => ({ id: `M${i + 1}`, nama: `Mapel ${i + 1}` }));
  const guru = [];
  for (let m = 0; m < 8; m++) {
    for (let g = 0; g < 10; g++) guru.push({ id: `G${m + 1}-${g + 1}`, nama: `Guru ${m + 1}.${g + 1}` });
  }
  const rombel = Array.from({ length: jumlahRombel }, (_, i) => ({
    id: `R${i + 1}`, nama: `Rombel ${i + 1}`, jumlah_peserta: 30,
  }));
  const ruang = Array.from({ length: 5 }, (_, i) => ({
    id: `LAB${i + 1}`, nama: `Laboratorium ${i + 1}`, kapasitas: 40,
  }));
  const alokasi = [];
  const penempatan = [];
  for (let r = 0; r < jumlahRombel; r++) {
    let sesiRombel = 0;
    for (let m = 0; m < 8; m++) {
      const alokasiId = `A${r + 1}-${m + 1}`;
      const guruId = `G${m + 1}-${(r % 10) + 1}`;
      const ruangIds = m === 0 ? [`LAB${(r % 5) + 1}`] : [];
      alokasi.push({
        id: alokasiId, mapel_id: `M${m + 1}`, guru_ids: [guruId],
        peserta: [`R${r + 1}`], ruang_ids: ruangIds, total_jp: 3, blok: 1,
        mode: "terpisah", grup_paralel: null,
      });
      for (let sesi = 0; sesi < 3; sesi++) {
        const slotTujuan = slotBelajar[(sesiRombel * 2 + (r % 7)) % slotBelajar.length];
        sesiRombel++;
        penempatan.push({
          alokasi_id: alokasiId, mapel_id: `M${m + 1}`, guru_ids: [guruId],
          peserta: [`R${r + 1}`], ruang_id: ruangIds[0] ?? null,
          hari_id: slotTujuan.hari_id, slot_mulai_id: slotTujuan.id,
          slot_ids: [slotTujuan.id], sesi_ke: sesi, panjang: 1,
        });
      }
    }
  }
  const data = {
    versi_skema: 1, hari, slot, guru, mapel, rombel,
    kelompok: [], ruang, alokasi, aturan: [], pengecualian: [],
  };
  return { data, penempatan };
}
