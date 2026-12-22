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
// EN: Pure interface logic without DOM, tested with node --test. Participant-conflict semantics mirror bells725-core; the canonical document, stable unit keys, per-slot conflict index, three-state move preview, one command engine, and one shared display projection live here. Document shape and hash are a cross-language contract with bells725-core: JS and Rust canonical bytes must be identical.

export function petaId(daftar) {
  return new Map((daftar || []).map((x) => [x.id, x]));
}

// Cache per objek data: data dokumen diperlakukan tak berubah (setiap
// perintah membuat data/penempatan baru), jadi urutan hari/slot, konteks
// peserta, dan unit diharapkan dapat dipakai ulang antar-render.
// EN: Per-data-object caches: document data is treated as immutable (every command creates new data/placements), so day/slot order, participant context, and expected units can be reused across renders.
const cacheData = new WeakMap();
function cacheUntukData(data) {
  if (!data || typeof data !== "object") return {};
  let cache = cacheData.get(data);
  if (!cache) {
    cache = {};
    cacheData.set(data, cache);
  }
  return cache;
}

export function hariTerurut(data) {
  const cache = cacheUntukData(data);
  if (!cache.hariTerurut) {
    cache.hariTerurut = [...(data.hari || [])].sort(
      (a, b) => a.urutan - b.urutan || String(a.id).localeCompare(String(b.id)),
    );
  }
  return [...cache.hariTerurut];
}

export function slotHari(data, hariId) {
  const cache = cacheUntukData(data);
  if (!cache.slotPerHari) {
    cache.slotPerHari = new Map();
    for (const s of data.slot || []) {
      const daftar = cache.slotPerHari.get(s.hari_id);
      if (daftar) daftar.push(s);
      else cache.slotPerHari.set(s.hari_id, [s]);
    }
    for (const daftar of cache.slotPerHari.values()) {
      daftar.sort((a, b) => a.urutan - b.urutan || String(a.id).localeCompare(String(b.id)));
    }
  }
  return [...(cache.slotPerHari.get(hariId) || [])];
}

const LOLOS_HTML = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
/// Loloskan teks pengguna sebelum masuk innerHTML.
/// EN: Escape user text before it enters innerHTML.
export function lolosHtml(teks) {
  const s = String(teks ?? "");
  return /[&<>"']/.test(s) ? s.replace(/[&<>"']/g, (c) => LOLOS_HTML[c]) : s;
}

// --- Peserta dan bentrok ---------------------------------------------------
// EN: Participants and conflicts.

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
  if (ka && kb && ka.jenis === kb.jenis) return false; // partisi sejenis / same-type partition
  const asalA = new Set(rombelAsal(data, a));
  return rombelAsal(data, b).some((r) => asalA.has(r));
}

export function pesertaBentrok(data, daftarA, daftarB) {
  return daftarA.some((a) => daftarB.some((b) => pesertaSatuanBentrok(data, a, b)));
}

/// Konteks peserta terindeks agar pemeriksaan bentrok tidak memindai
/// daftar kelompok/rombel berulang kali pada grid besar.
/// EN: Indexed participant context so conflict checks do not rescan group/class lists on large grids.
function buatKonteksPeserta(data) {
  const cache = cacheUntukData(data);
  if (cache.konteksPeserta) return cache.konteksPeserta;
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
  const asalSetCache = new Map();
  const asalSet = (id) => {
    if (!asalSetCache.has(id)) asalSetCache.set(id, new Set(asal(id)));
    return asalSetCache.get(id);
  };
  const satuanBentrok = (a, b) => {
    if (a === b) return true;
    const ka = kelompok.get(a);
    const kb = kelompok.get(b);
    if (ka && kb && ka.jenis === kb.jenis) return false;
    const setA = asalSet(a);
    return asal(b).some((r) => setA.has(r));
  };
  cache.konteksPeserta = {
    asal,
    bentrok: (daftarA, daftarB) =>
      daftarA.some((a) => daftarB.some((b) => satuanBentrok(a, b))),
  };
  return cache.konteksPeserta;
}

function irisan(a, b) {
  if (a.length <= 4 && b.length <= 4) return a.filter((x) => b.includes(x));
  const set = new Set(b);
  return a.filter((x) => set.has(x));
}

/// Kunci unit stabil satu kartu: alokasi + peserta + sesi. Bukan
/// indeks larik; sama persis dengan bells725-core dokumen::kunci_unit.
/// EN: Stable unit key for one card: allocation + participants + session, not an array index; identical to bells725-core dokumen::kunci_unit.
export function kunciUnit(kartu) {
  const peserta = kartu.peserta || [];
  if (peserta.length <= 1) {
    return `${kartu.alokasi_id}\u0001${peserta[0] ?? ""}\u0001${kartu.sesi_ke}`;
  }
  let terurut = true;
  for (let i = 1; i < peserta.length; i++) {
    if (peserta[i - 1] > peserta[i]) { terurut = false; break; }
  }
  const daftar = terurut ? peserta : [...peserta].sort();
  return `${kartu.alokasi_id}\u0001${daftar.join("\u0001")}\u0001${kartu.sesi_ke}`;
}

/// Indeks bentrok: ember guru/peserta/ruang per slot. Deteksi penuh
/// dan pratinjau pindah hanya memeriksa pasangan yang berbagi ember,
/// bukan seluruh pasangan O(n²) pada grid 1.000+ kartu.
/// EN: Conflict index: teacher/participant/room buckets per slot, so full detection and move preview check only pairs sharing a bucket, not all O(n²) pairs on 1,000+ card grids.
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
  // Asal peserta berulang antar-sesi alokasi yang sama; kunci unit
  // dihitung sekali di sini agar deteksi tidak menghitungnya berulang.
  // EN: Participant origins repeat across sessions of one allocation; unit keys are computed once here so detection does not recompute them.
  const asalPerPeserta = new Map();
  const kunci = new Array(penempatan.length);
  penempatan.forEach((kartu, indeks) => {
    kunci[indeks] = kunciUnit(kartu);
    const gabungan = kartu.peserta.join("\u0001");
    let asal = asalPerPeserta.get(gabungan);
    if (!asal) {
      asal = new Set();
      for (const p of kartu.peserta) {
        asal.add(p);
        for (const r of konteks.asal(p)) asal.add(r);
      }
      asalPerPeserta.set(gabungan, asal);
    }
    for (const slotId of kartu.slot_ids) {
      for (const g of kartu.guru_ids) tambah(perGuruSlot, `${g}\u0001${slotId}`, indeks);
      if (kartu.ruang_id) tambah(perRuangSlot, `${kartu.ruang_id}\u0001${slotId}`, indeks);
      for (const a of asal) tambah(perPesertaSlot, `${a}\u0001${slotId}`, indeks);
    }
  });
  return { konteks, perGuruSlot, perRuangSlot, perPesertaSlot, kunci, namaGuru: petaId(data.guru), namaRuang: petaId(data.ruang) };
}

function bentrokPasangan(indeks, a, b, indeksA, indeksB) {
  const hasil = [];
  if (irisan(a.slot_ids, b.slot_ids).length === 0) return hasil;
  const { konteks, namaGuru, namaRuang } = indeks;
  const kunciA = indeksA >= 0 && indeks.kunci ? indeks.kunci[indeksA] : kunciUnit(a);
  const kunciB = indeksB >= 0 && indeks.kunci ? indeks.kunci[indeksB] : kunciUnit(b);
  const guruSama = irisan(a.guru_ids, b.guru_ids);
  if (guruSama.length) {
    hasil.push({
      indeks: [indeksA, indeksB],
      kunci: [kunciA, kunciB],
      jenis: "guru",
      kode: "bentrok.guru",
      parameter: { nama: guruSama.map((g) => namaGuru.get(g)?.nama || g).join(", ") },
      pesan: `Bentrok guru ${guruSama.map((g) => namaGuru.get(g)?.nama || g).join(", ")}`,
      pesan_en: `Teacher conflict: ${guruSama.map((g) => namaGuru.get(g)?.nama || g).join(", ")}`,
    });
  }
  if (konteks.bentrok(a.peserta, b.peserta)) {
    hasil.push({
      indeks: [indeksA, indeksB],
      kunci: [kunciA, kunciB],
      jenis: "peserta",
      kode: "bentrok.peserta",
      parameter: { a: a.peserta.join("+"), b: b.peserta.join("+") },
      pesan: `Bentrok peserta ${a.peserta.join("+")} × ${b.peserta.join("+")}`,
      pesan_en: `Participant conflict: ${a.peserta.join("+")} × ${b.peserta.join("+")}`,
    });
  }
  if (a.ruang_id && a.ruang_id === b.ruang_id) {
    hasil.push({
      indeks: [indeksA, indeksB],
      kunci: [kunciA, kunciB],
      jenis: "ruang",
      kode: "bentrok.ruang",
      parameter: { nama: namaRuang.get(a.ruang_id)?.nama || a.ruang_id },
      pesan: `Bentrok ruang ${namaRuang.get(a.ruang_id)?.nama || a.ruang_id}`,
      pesan_en: `Room conflict: ${namaRuang.get(a.ruang_id)?.nama || a.ruang_id}`,
    });
  }
  return hasil;
}

const URUTAN_JENIS = { guru: 0, peserta: 1, ruang: 2 };

/// Deteksi bentrok antarpenempatan lewat indeks ember per slot.
/// Hasil terurut deterministik (indeks pasangan, lalu jenis).
/// EN: Conflict detection across placements via per-slot buckets; results are deterministically ordered.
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
/// EN: Conflicts a card would cause at its new position, checked only against related slot/teacher/room/participant buckets; ignored keys (itself, a swap partner) are not counted.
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
/// EN: Plan moving one card to a new day/start order; blocks may not cross breaks or leave the day, and rejections return {ok:false, code, reason} so the interface stays honest.
export function rencanaPindah(data, kartu, hariId, urutanMulai) {
  const slot = slotHari(data, hariId);
  const mulai = slot.findIndex((s) => s.urutan === urutanMulai);
  if (mulai < 0) return { ok: false, kode: "pindah.slotTidakAda", alasan: "Slot tujuan tidak ditemukan.", alasan_en: "The destination slot was not found." };
  const rentang = slot.slice(mulai, mulai + kartu.panjang);
  if (rentang.length < kartu.panjang) {
    return { ok: false, kode: "pindah.keluarHari", alasan: "Blok keluar dari hari tujuan.", alasan_en: "The block runs past the end of the destination day." };
  }
  if (rentang.some((s) => s.jenis !== "belajar")) {
    return { ok: false, kode: "pindah.lintasIstirahat", alasan: "Blok tidak boleh melintasi istirahat.", alasan_en: "A block cannot cross a break." };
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
/// EN: Move preview before a command applies, in three states: clean (allowed, no conflicts), soft (conflicts, allowed after explicit confirmation naming the reason, with a swap offer when exactly one other card conflicts and swapping is geometrically valid), hard (rejected with a written reason). Occupied slots can be targeted and are never swapped silently.
export function pratinjauPindah(data, penempatan, kunci, hariId, urutan, indeks = buatIndeksBentrok(data, penempatan), kunciTerkunci = new Set()) {
  const kartu = penempatan.find((k) => kunciUnit(k) === kunci);
  if (!kartu) {
    return { keadaan: "keras", kode: "pindah.kartuTidakAda", alasan: [{ kode: "pindah.kartuTidakAda" }], bentrok: [] };
  }
  const slotAsal = (data.slot || []).find((s) => s.id === kartu.slot_mulai_id);
  if (kartu.hari_id === hariId && slotAsal && slotAsal.urutan === urutan) {
    return { keadaan: "bersih", sama: true, kartu, kartuBaru: kartu, bentrok: [], alasan: [] };
  }
  if (kunciTerkunci.has(kunci)) {
    return { keadaan: "keras", kode: "kunci.terkunci", kartu, alasan: [{ kode: "kunci.terkunci" }], bentrok: [] };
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
  if (kunciLain.length === 1 && slotAsal && !kunciTerkunci.has(kunciLain[0])) {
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
/// EN: Allocation block-pattern label, e.g. 15 periods in blocks of 4 becomes "4+4+4+3".
export const SKEMA_BLOK = ["harus", "usahakan", "bagi_rata", "auto"];

/// Panjang sesi alokasi menurut skema blok (cermin Rust panjang_sesi):
/// harus/usahakan potongan blok, bagi_rata seimbang tidak melebihi
/// blok, auto satuan. Data lama tanpa skema = harus.
/// EN: Session lengths by block scheme (mirror of Rust panjang_sesi); legacy data without a scheme is harus/must.
export function panjangSesiAlokasi(a) {
  const total = a?.total_jp || 0;
  const blok = !a?.blok || a.blok < 1 ? 1 : a.blok;
  const skema = SKEMA_BLOK.includes(a?.skema_blok) ? a.skema_blok : "harus";
  if (skema === "auto") return Array.from({ length: total }, () => 1);
  if (skema === "bagi_rata") {
    if (!total) return [];
    const jumlahSesi = Math.max(1, Math.ceil(total / blok));
    const dasar = Math.floor(total / jumlahSesi);
    const lebih = total % jumlahSesi;
    return Array.from({ length: jumlahSesi }, (_, i) => dasar + (i < lebih ? 1 : 0));
  }
  const bagian = [];
  let sisa = total;
  while (sisa > 0) {
    const ambil = Math.min(blok, sisa);
    bagian.push(ambil);
    sisa -= ambil;
  }
  return bagian;
}

export function polaBlok(totalJp, blok, skema = "harus") {
  return panjangSesiAlokasi({ total_jp: totalJp, blok, skema_blok: skema }).join("+");
}

/// Cermin validasi alamat server di Rust untuk umpan balik seketika.
/// Keputusan akhir tetap dari perintah Rust `periksa_alamat_server`.
/// EN: Mirror of the Rust server-address validation for instant feedback; the Rust command makes the final decision.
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
/// EN: Teacher-load summary from allocations (periods/week, combined counted once).
export function bebanGuru(data) {
  const beban = new Map();
  for (const a of data.alokasi || []) {
    const kali = a.mode === "gabungan" ? 1 : Math.max(1, a.peserta.length);
    for (const g of a.guru_ids) beban.set(g, (beban.get(g) || 0) + a.total_jp * kali);
  }
  return beban;
}

// --- Dokumen kanonis ---------------------------------------------------------
// EN: Canonical document.

export const VERSI_SKEMA_DOKUMEN = 2;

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
/// EN: Normalize master data to exactly the shape bells725-core data_ke_json writes, so JS and Rust hashes over the same content are identical.
export function normalisasiData(data) {
  const d = data || {};
  return {
    versi_skema: 1,
    hari: (d.hari || []).map((h) => ({ id: h.id, nama: h.nama, urutan: h.urutan, tanggal: h.tanggal ?? null })),
    slot: (d.slot || []).map((s) => ({
      id: s.id, hari_id: s.hari_id, urutan: s.urutan, mulai: s.mulai, selesai: s.selesai, jenis: s.jenis,
    })),
    guru: (d.guru || []).map((g) => {
      const hasil = { id: g.id, nama: g.nama };
      if (typeof g.kode === "string" && g.kode.trim()) hasil.kode = g.kode.trim();
      return hasil;
    }),
    mapel: (d.mapel || []).map((m) => ({ id: m.id, nama: m.nama })),
    rombel: (d.rombel || []).map((r) => ({ id: r.id, nama: r.nama, jumlah_peserta: r.jumlah_peserta ?? null })),
    kelompok: (d.kelompok || []).map((k) => ({
      id: k.id, nama: k.nama, jenis: k.jenis, rombel_ids: [...(k.rombel_ids || [])],
      jumlah_peserta: k.jumlah_peserta ?? null,
    })),
    ruang: (d.ruang || []).map((r) => ({ id: r.id, nama: r.nama, kapasitas: r.kapasitas ?? null })),
    alokasi: (d.alokasi || []).map((a) => {
      // skema_blok "harus" is the legacy meaning of a bare blok
      // number; omit it so old documents keep their canonical hash
      // (mirror of the Rust serializer).
      const hasil = {
        id: a.id, mapel_id: a.mapel_id, guru_ids: [...(a.guru_ids || [])], peserta: [...(a.peserta || [])],
        ruang_ids: [...(a.ruang_ids || [])], total_jp: a.total_jp, blok: a.blok,
      };
      if (SKEMA_BLOK.includes(a.skema_blok) && a.skema_blok !== "harus") {
        hasil.skema_blok = a.skema_blok;
      }
      hasil.mode = a.mode;
      hasil.grup_paralel = a.grup_paralel ?? null;
      return hasil;
    }),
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


// --- Menu Sekolah (setara aSc School) ---------------------------------------
// EN: School menu (aSc School equivalent): identity + period setup stored
// in the document; applying it rebuilds days/slots so grid, solver, and
// exports all follow the same settings.
const teksBersih = (v, maks=120) => typeof v === "string" ? v.trim().slice(0, maks) : "";
const angkaBatas = (v, bawaan, min, maks) => {
  const n = Math.round(Number(v));
  return Number.isFinite(n) ? Math.min(maks, Math.max(min, n)) : bawaan;
};
export const HARI_SEKOLAH_BAWAAN = [
  ["H1","Senin"],["H2","Selasa"],["H3","Rabu"],["H4","Kamis"],["H5","Jumat"],["H6","Sabtu"],["H7","Minggu"],
];
export function normalisasiSekolah(s) {
  if (!s || typeof s !== "object" || Array.isArray(s)) return null;
  const hariMasuk = Array.isArray(s.hari) ? s.hari : [];
  const hari = HARI_SEKOLAH_BAWAAN.map(([id, nama], i) => {
    const h = hariMasuk.find((x) => x && x.id === id) || hariMasuk[i] || {};
    return { id, nama: teksBersih(h.nama, 40) || nama,
      aktif: h.aktif === undefined ? i < 5 : Boolean(h.aktif),
      jp: angkaBatas(h.jp, 10, 0, 16) };
  });
  if (!hari.some((h) => h.aktif && h.jp > 0)) hari[0].aktif = true;
  const istirahat = (Array.isArray(s.istirahat) ? s.istirahat : [])
    .map((x) => ({ sesudah_jam: angkaBatas(x?.sesudah_jam, 3, 1, 15),
      durasi: angkaBatas(x?.durasi, 15, 0, 120) }))
    .filter((x) => x.durasi > 0)
    .sort((a, b) => a.sesudah_jam - b.sesudah_jam)
    .filter((x, i, a) => i === 0 || x.sesudah_jam !== a[i-1].sesudah_jam);
  const k = (s.kewiraan && typeof s.kewiraan === "object") ? s.kewiraan : {};
  const jamMulai = /^\d{2}:\d{2}$/.test(s.jam_mulai || "") ? s.jam_mulai : "07:30";
  return {
    nama: teksBersih(s.nama), semester: teksBersih(s.semester, 60),
    tahun_ajaran: teksBersih(s.tahun_ajaran, 30), kop: teksBersih(s.kop),
    hari, durasi_jp: angkaBatas(s.durasi_jp, 40, 5, 120), jam_mulai: jamMulai,
    apel_pagi_menit: angkaBatas(s.apel_pagi_menit, 30, 0, 180),
    apel_siang_menit: angkaBatas(s.apel_siang_menit, 0, 0, 180),
    istirahat,
    kewiraan: { aktif: Boolean(k.aktif),
      hari_id: HARI_SEKOLAH_BAWAAN.some(([id]) => id === k.hari_id) ? k.hari_id : "H5",
      jam_mulai: angkaBatas(k.jam_mulai, 1, 1, 16),
      jumlah_jp: angkaBatas(k.jumlah_jp, 3, 1, 8),
      label: teksBersih(k.label, 40) || "Kewiraan" },
  };
}
const menitDariJam = (jam) => { const [j, m] = String(jam || "07:30").split(":").map(Number); return (j || 0) * 60 + (m || 0); };
const jamDariMenit = (total) => `${String(Math.floor(total / 60) % 24).padStart(2, "0")}:${String(total % 60).padStart(2, "0")}`;
// Turunkan setting Sekolah dari hari/slot dokumen lama agar menu terisi
// nilai yang sedang berlaku, bukan kosong.
// EN: Derive School settings from a legacy document's days/slots.
export function sekolahDariData(data) {
  const hariUrut = [...(data?.hari || [])].sort((a, b) => a.urutan - b.urutan);
  const slotHari = (id) => (data?.slot || []).filter((x) => x.hari_id === id).sort((a, b) => a.urutan - b.urutan);
  const pertama = hariUrut.map((h) => slotHari(h.id).find((x) => x.jenis === "belajar")).find(Boolean);
  const istirahat = [];
  for (const h of hariUrut) {
    let jp = 0;
    for (const slot of slotHari(h.id)) {
      if (slot.jenis === "belajar") jp++;
      else if (slot.jenis === "istirahat" && jp > 0 &&
          !istirahat.some((x) => x.sesudah_jam === jp)) {
        istirahat.push({ sesudah_jam: jp,
          durasi: Math.max(0, menitDariJam(slot.selesai) - menitDariJam(slot.mulai)) || 15 });
      }
    }
    if (istirahat.length) break;
  }
  return normalisasiSekolah({
    hari: HARI_SEKOLAH_BAWAAN.map(([id, nama], i) => {
      const h = hariUrut.find((x) => x.id === id) || hariUrut[i];
      return { id: h?.id || id, nama: h?.nama || nama, aktif: Boolean(h),
        jp: h ? slotHari(h.id).filter((x) => x.jenis === "belajar").length : 10 };
    }),
    durasi_jp: pertama ? Math.max(5, menitDariJam(pertama.selesai) - menitDariJam(pertama.mulai)) : 40,
    jam_mulai: pertama?.mulai || "07:30", istirahat,
  });
}
// Bangun ulang hari+slot dari setting Sekolah; data induk lain utuh.
// EN: Rebuild days+slots from School settings; other master data intact.
export function terapkanSekolahKeData(data, sekolahMasuk) {
  const sekolah = normalisasiSekolah(sekolahMasuk);
  const hari = []; const slot = [];
  sekolah.hari.filter((h) => h.aktif && h.jp > 0).forEach((h, indeksHari) => {
    hari.push({ id: h.id, nama: h.nama, urutan: indeksHari + 1, tanggal: null });
    let menit = menitDariJam(sekolah.jam_mulai); let urutan = 0;
    for (let jp = 1; jp <= h.jp; jp++) {
      const kewiraan = sekolah.kewiraan.aktif && sekolah.kewiraan.hari_id === h.id &&
        jp >= sekolah.kewiraan.jam_mulai &&
        jp < sekolah.kewiraan.jam_mulai + sekolah.kewiraan.jumlah_jp;
      urutan++;
      slot.push({ id: `${h.id}-S${urutan}`, hari_id: h.id, urutan,
        mulai: jamDariMenit(menit), selesai: jamDariMenit(menit + sekolah.durasi_jp),
        jenis: kewiraan ? "kegiatan" : "belajar" });
      menit += sekolah.durasi_jp;
      const rehat = sekolah.istirahat.find((x) => x.sesudah_jam === jp);
      if (rehat && jp < h.jp) {
        urutan++;
        slot.push({ id: `${h.id}-S${urutan}`, hari_id: h.id, urutan,
          mulai: jamDariMenit(menit), selesai: jamDariMenit(menit + rehat.durasi),
          jenis: "istirahat" });
        menit += rehat.durasi;
      }
    }
  });
  return { sekolah, data: normalisasiData({ ...data, hari, slot }) };
}
export function kopSekolah(sekolah, bawaan = "") {
  const s = normalisasiSekolah(sekolah);
  if (!s) return bawaan;
  if (s.kop) return s.kop;
  const baris = [s.nama, [s.semester, s.tahun_ajaran].filter(Boolean).join(" ")].filter(Boolean);
  return baris.length ? baris.join(" — ") : bawaan;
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
    // Nama dokumen/file yang ditulis pengguna; null untuk dokumen lama.
    nama: typeof opsi.nama === "string" && opsi.nama.trim() ? opsi.nama.trim() : null,
    sekolah: normalisasiSekolah(opsi.sekolah),
    revisi: opsi.revisi ?? 0,
    data: normalisasiData(data),
    penempatan: penempatan.map(normalisasiPenempatan),
    parsial: Boolean(opsi.parsial),
    statusValidator: opsi.statusValidator ?? null,
    // Kunci sel Fase 2: kunci unit terurut unik (dokumen v2).
    // EN: Phase 2 cell locks: sorted unique unit keys (document v2).
    kunci: [...new Set(opsi.kunci || [])].sort(),
  };
}

const LOLOS_KANONIS = { '"': '\\"', "\\": "\\\\", "\n": "\\n", "\r": "\\r", "\t": "\\t" };
function lolosTeksKanonis(s) {
  const teks = String(s);
  if (!/["\\\u0000-\u001f]/.test(teks)) return `"${teks}"`;
  return `"${teks.replace(/["\\\u0000-\u001f]/g, (c) =>
    LOLOS_KANONIS[c] || `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}`)}"`;
}

// Bentuk objek berulang ribuan kali dalam dokumen (kartu, alokasi):
// urutan kunci terurut + awalan kunci terlolos di-cache per bentuk.
// EN: Object shapes repeat thousands of times in a document (cards, allocations): sorted key order plus escaped key prefixes are cached per shape.
const cacheBentukKanonis = new Map();
function bentukKanonis(kunci) {
  const sidik = kunci.join("\u0000");
  let bentuk = cacheBentukKanonis.get(sidik);
  if (!bentuk || bentuk.kunciAsli.length !== kunci.length ||
      bentuk.kunciAsli.some((k, i) => k !== kunci[i])) {
    const terurut = [...kunci].sort();
    bentuk = {
      kunciAsli: kunci,
      terurut,
      awalan: terurut.map((k) => `${lolosTeksKanonis(k)}:`),
    };
    if (cacheBentukKanonis.size > 256) cacheBentukKanonis.clear();
    cacheBentukKanonis.set(sidik, bentuk);
  }
  return bentuk;
}

function tulisKanonis(nilai, bagian) {
  if (nilai === null || nilai === undefined) { bagian.push("null"); return; }
  const jenis = typeof nilai;
  if (jenis === "boolean") { bagian.push(nilai ? "true" : "false"); return; }
  if (jenis === "number") { bagian.push(String(nilai)); return; }
  if (jenis === "string") { bagian.push(lolosTeksKanonis(nilai)); return; }
  if (Array.isArray(nilai)) {
    bagian.push("[");
    for (let i = 0; i < nilai.length; i++) {
      if (i) bagian.push(",");
      tulisKanonis(nilai[i], bagian);
    }
    bagian.push("]");
    return;
  }
  const bentuk = bentukKanonis(Object.keys(nilai));
  bagian.push("{");
  for (let i = 0; i < bentuk.terurut.length; i++) {
    if (i) bagian.push(",");
    bagian.push(bentuk.awalan[i]);
    tulisKanonis(nilai[bentuk.terurut[i]], bagian);
  }
  bagian.push("}");
}

/// Serialisasi kanonis: kompak, kunci objek terurut, pelolosan sama
/// dengan bells725-core json::serialisasi_kanonis.
/// EN: Canonical serialization: compact, sorted object keys, escaping identical to bells725-core json::serialisasi_kanonis.
export function serialisasiKanonis(nilai) {
  const bagian = [];
  tulisKanonis(nilai, bagian);
  return bagian.join("");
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
/// EN: SHA-256 hex over UTF-8 bytes (self-contained implementation, no dependencies; matches bells725-core hash::sha256_hex).
export function sha256Hex(teks) {
  const byte = new TextEncoder().encode(String(teks));
  const panjangBit = byte.length * 8;
  const total = (((byte.length + 9 + 63) >> 6) << 6);
  const pesan = new Uint8Array(total);
  pesan.set(byte);
  pesan[byte.length] = 0x80;
  const bitRendah = panjangBit >>> 0;
  const bitTinggi = Math.floor(panjangBit / 0x100000000);
  pesan[total - 1] = bitRendah & 0xff;
  pesan[total - 2] = (bitRendah >>> 8) & 0xff;
  pesan[total - 3] = (bitRendah >>> 16) & 0xff;
  pesan[total - 4] = (bitRendah >>> 24) & 0xff;
  pesan[total - 5] = bitTinggi & 0xff;
  pesan[total - 6] = (bitTinggi >>> 8) & 0xff;
  pesan[total - 7] = (bitTinggi >>> 16) & 0xff;
  pesan[total - 8] = (bitTinggi >>> 24) & 0xff;
  // Rotasi ditulis sebaris dan keadaan di variabel lokal: hash dokumen
  // besar adalah jalur panas tiap perintah/simpan/muat.
  // EN: Rotations inlined and state in locals: hashing a large document is a hot path on every command/save/load.
  let h0 = 0x6a09e667, h1 = 0xbb67ae85, h2 = 0x3c6ef372, h3 = 0xa54ff53a;
  let h4 = 0x510e527f, h5 = 0x9b05688c, h6 = 0x1f83d9ab, h7 = 0x5be0cd19;
  const w = new Uint32Array(64);
  for (let blok = 0; blok < total; blok += 64) {
    for (let i = 0; i < 16; i++) {
      const j = blok + i * 4;
      w[i] = (pesan[j] << 24) | (pesan[j + 1] << 16) | (pesan[j + 2] << 8) | pesan[j + 3];
    }
    for (let i = 16; i < 64; i++) {
      const x = w[i - 15];
      const y = w[i - 2];
      const s0 = ((x >>> 7) | (x << 25)) ^ ((x >>> 18) | (x << 14)) ^ (x >>> 3);
      const s1 = ((y >>> 17) | (y << 15)) ^ ((y >>> 19) | (y << 13)) ^ (y >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
    }
    let a = h0, b = h1, c = h2, d = h3, e = h4, f = h5, g = h6, hh = h7;
    for (let i = 0; i < 64; i++) {
      const s1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
      const ch = (e & f) ^ (~e & g);
      const t1 = (hh + s1 + ch + K_SHA256[i] + w[i]) >>> 0;
      const s0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (s0 + maj) >>> 0;
      hh = g; g = f; f = e; e = (d + t1) >>> 0;
      d = c; c = b; b = a; a = (t1 + t2) >>> 0;
    }
    h0 = (h0 + a) >>> 0; h1 = (h1 + b) >>> 0; h2 = (h2 + c) >>> 0; h3 = (h3 + d) >>> 0;
    h4 = (h4 + e) >>> 0; h5 = (h5 + f) >>> 0; h6 = (h6 + g) >>> 0; h7 = (h7 + hh) >>> 0;
  }
  return [h0, h1, h2, h3, h4, h5, h6, h7]
    .map((nilai) => nilai.toString(16).padStart(8, "0")).join("");
}

/// Hash isi dokumen: SHA-256 atas serialisasi kanonis
/// {data, parsial, penempatan terurut kunci unit}. Revisi dan status
/// validator tidak ikut, sama dengan bells725-core.
/// EN: Document content hash: SHA-256 over the canonical serialization of {data, partial, placements sorted by unit key}; revision and validator status are excluded, as in bells725-core.
// Isi ternormalisasi sekali untuk hash dan teks simpan: keduanya atas
// data/penempatan ternormalisasi yang sama, penempatan terurut kunci
// unit (kunci dihitung sekali per kartu, bukan per perbandingan urut).
// EN: Normalized content once for hash and save text: both over the same normalized data/placements, placements sorted by unit key (key computed once per card, not per sort comparison).
function isiTernormalisasi(dokumen) {
  const penempatan = dokumen.penempatan
    .map((kartu) => {
      const ternormalisasi = normalisasiPenempatan(kartu);
      return { kunci: kunciUnit(ternormalisasi), kartu: ternormalisasi };
    })
    .sort((a, b) => (a.kunci < b.kunci ? -1 : a.kunci > b.kunci ? 1 : 0))
    .map((x) => x.kartu);
  const isi = {
    data: normalisasiData(dokumen.data),
    kunci: [...new Set(dokumen.kunci || [])].sort(),
    parsial: Boolean(dokumen.parsial),
    penempatan,
  };
  // Nama ikut hash hanya bila ada, agar hash dokumen lama tetap sah
  // (cermin Rust Dokumen::nilai_isi).
  if (typeof dokumen.nama === "string" && dokumen.nama.trim()) {
    isi.nama = dokumen.nama.trim();
  }
  const sekolah = normalisasiSekolah(dokumen.sekolah);
  if (sekolah) isi.sekolah = sekolah;
  return isi;
}

export function hashDokumen(dokumen) {
  return sha256Hex(serialisasiKanonis(isiTernormalisasi(dokumen)));
}

/// Dokumen sebagai teks JSON kanonis yang dapat disimpan/diekspor.
/// EN: The document as canonical JSON text that can be saved/exported.
export function dokumenKeTeks(dokumen) {
  const isi = isiTernormalisasi(dokumen);
  return JSON.stringify(
    {
      ...(isi.nama ? { nama: isi.nama } : {}),
      ...(isi.sekolah ? { sekolah: isi.sekolah } : {}),
      versi_skema_dokumen: VERSI_SKEMA_DOKUMEN,
      revisi: dokumen.revisi,
      parsial: isi.parsial,
      kunci: isi.kunci,
      status_validator: dokumen.statusValidator
        ? {
            sah: Boolean(dokumen.statusValidator.sah),
            lengkap: Boolean(dokumen.statusValidator.lengkap),
            jumlah_masalah: dokumen.statusValidator.jumlah_masalah ?? dokumen.statusValidator.jumlahMasalah ?? 0,
          }
        : null,
      data: isi.data,
      penempatan: isi.penempatan,
      hash: sha256Hex(serialisasiKanonis(isi)),
    },
    null,
    2,
  ) + "\n";
}

/// Baca dokumen dari teks JSON. Data polos lama dimigrasikan menjadi
/// dokumen revisi 0 tanpa penempatan. Hash yang ada wajib cocok;
/// ketidakcocokan melempar galat berkode "dokumen.hashTidakCocok".
/// EN: Read a document from JSON text; legacy plain data migrates to a revision-0 document without placements, and an existing hash must match.
export function dokumenDariTeks(teks) {
  const nilai = JSON.parse(teks);
  // Bentuk rusak (null, larik, skalar, objek asing) ditolak berkode,
  // tidak pernah menjadi jadwal kosong diam-diam. Data polos lama
  // hanya dimigrasikan bila kuncinya memang kunci data induk.
  // EN: Malformed shapes (null, array, scalar, foreign object) are rejected with a code, never silently become an empty timetable; legacy plain data migrates only when its keys really are master-data keys.
  if (!nilai || typeof nilai !== "object" || Array.isArray(nilai)) {
    throw new Error("dokumen.bentukTidakSah");
  }
  if (!("data" in nilai)) {
    const kunciData = ["versi_skema", "hari", "slot", "guru", "mapel", "rombel",
      "kelompok", "ruang", "alokasi", "aturan", "pengecualian"];
    const kunci = Object.keys(nilai);
    if (!kunci.length || kunci.some((k) => !kunciData.includes(k))) {
      throw new Error("dokumen.bentukTidakSah");
    }
    return buatDokumen(nilai, []);
  }
  if (!nilai.data || typeof nilai.data !== "object" || Array.isArray(nilai.data)) {
    throw new Error("dokumen.bentukTidakSah");
  }
  if (
    nilai.versi_skema_dokumen !== undefined &&
    nilai.versi_skema_dokumen !== 1 &&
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
  const kunciSel = [...new Set(nilai.kunci || [])].sort();
  for (const k of kunciSel) {
    if (!terlihat.has(k)) throw new Error("dokumen.kunciAsing");
  }
  const dokumen = buatDokumen(nilai.data, penempatan, {
    nama: typeof nilai.nama === "string" ? nilai.nama : null,
    sekolah: nilai.sekolah,
    revisi: nilai.revisi ?? 0,
    parsial: nilai.parsial,
    kunci: kunciSel,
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
/// EN: Expected units from allocations (mirror of the independent validator): combined mode is one unit per session, separate is one per participant.
export function unitDiharapkan(data) {
  const cache = cacheUntukData(data);
  if (cache.unitDiharapkan) return [...cache.unitDiharapkan];
  const hasil = [];
  for (const a of data.alokasi || []) {
    const panjangSesi = panjangSesiAlokasi(a);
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
  cache.unitDiharapkan = hasil;
  return [...hasil];
}

/// Status validator lokal: tanpa bentrok, tanpa unit duplikat/asing,
/// dan kelengkapan terhadap unit yang diharapkan. Ini subset jujur
/// dari validator Rust (aturan keras/lunak dan kapasitas ruang hanya
/// diputus Rust); antarmuka melabeli sumbernya.
/// EN: Local validator status: no conflicts, no duplicate/foreign units, completeness against expected units. An honest subset of the Rust validator; the interface labels its source.
export function statusValidatorLokal(data, penempatan, bentrok = deteksiBentrok(data, penempatan)) {
  const cache = cacheUntukData(data);
  if (!cache.kunciDiharapkan) {
    cache.kunciDiharapkan = new Set(unitDiharapkan(data).map((u) => u.kunci));
  }
  const diharapkan = cache.kunciDiharapkan;
  const terlihat = new Set();
  let asing = 0;
  let duplikat = 0;
  // Usahakan allocations may be split by the solver: completeness is
  // total periods per participant set, not exact session lengths.
  const usahakan = new Map(
    (data.alokasi || []).filter((a) => a.skema_blok === "usahakan").map((a) => [a.id, a]),
  );
  const jpUsahakan = new Map();
  for (const kartu of penempatan) {
    const kunci = kunciUnit(kartu);
    if (terlihat.has(kunci)) duplikat++;
    terlihat.add(kunci);
    const a = usahakan.get(kartu.alokasi_id);
    if (a) {
      const kunciJp = `${a.id}|${(kartu.peserta || []).join("+")}`;
      jpUsahakan.set(kunciJp, (jpUsahakan.get(kunciJp) || 0) + (kartu.panjang || 0));
    } else if (!diharapkan.has(kunci)) asing++;
  }
  let hilangUsahakan = 0;
  for (const a of usahakan.values()) {
    const daftarPeserta = a.mode === "gabungan" ? [a.peserta] : a.peserta.map((p) => [p]);
    for (const peserta of daftarPeserta) {
      const jp = jpUsahakan.get(`${a.id}|${peserta.join("+")}`) || 0;
      if (jp !== a.total_jp) hilangUsahakan++;
      if (jp > a.total_jp) asing++;
    }
  }
  const kunciUsahakan = new Set(
    unitDiharapkan(data).filter((u) => usahakan.has(u.alokasi_id)).map((u) => u.kunci),
  );
  const hilang =
    [...diharapkan].filter((k) => !kunciUsahakan.has(k) && !terlihat.has(k)).length +
    hilangUsahakan;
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
// EN: One command engine: every interaction path produces the same command through terapkanPerintah; undo/redo work on commands, not free snapshots.

export function buatMesinPerintah(dokumen) {
  return { dokumen, tumpukanUrung: [], tumpukanUlang: [] };
}

function posisiKartu(data, kartu) {
  const slot = (data.slot || []).find((s) => s.id === kartu.slot_mulai_id);
  return { hari_id: kartu.hari_id, urutan: slot ? slot.urutan : null };
}

function gantiKartu(penempatan, kunci, kartuBaru) {
  let hasil = null;
  for (let i = 0; i < penempatan.length; i++) {
    if (kunciUnit(penempatan[i]) === kunci) {
      if (!hasil) hasil = [...penempatan];
      hasil[i] = kartuBaru;
    }
  }
  return hasil || penempatan;
}

/// Terapkan satu perintah. Mengembalikan {ok:true, perintah} atau
/// {ok:false, kode} tanpa mengubah dokumen bila ditolak keras.
/// Bentrok lunak tidak ditolak di sini: konfirmasi adalah urusan
/// lapisan interaksi sebelum perintah dibuat.
/// EN: Apply one command, returning {ok:true, command} or {ok:false, code} without changing the document on hard rejection; soft conflicts are confirmed in the interaction layer first.

/// Penempatan yang masih sah terhadap data (baru): unitnya diharapkan,
/// panjang/mapel/guru cocok dengan alokasi, ruang masih kandidat.
/// Dipakai sesudah sunting data induk agar kartu basi tidak bertahan
/// diam-diam; jumlah yang dibuang dilaporkan ke pengguna.
/// EN: Placements still valid against (new) data, used after master-data edits so stale cards never survive silently; the dropped count is reported to the user.
export function saringPenempatanSah(data, penempatan) {
  const diharapkan = new Map(unitDiharapkan(data).map((u) => [u.kunci, u]));
  const alokasi = petaId(data.alokasi);
  const sah = [];
  let dibuang = 0;
  for (const kartu of penempatan) {
    const unit = diharapkan.get(kunciUnit(kartu));
    const a = alokasi.get(kartu.alokasi_id);
    const ruangSah = a && (a.ruang_ids.length === 0
      ? kartu.ruang_id == null
      : a.ruang_ids.includes(kartu.ruang_id));
    const usahakanSah = a?.skema_blok === "usahakan" &&
      kartu.panjang >= 1 && kartu.panjang <= a.total_jp &&
      kartu.sesi_ke >= 0 && kartu.sesi_ke < a.total_jp &&
      (a.mode === "gabungan"
        ? JSON.stringify(kartu.peserta) === JSON.stringify(a.peserta)
        : kartu.peserta?.length === 1 && a.peserta.includes(kartu.peserta[0]));
    if (
      ((unit && unit.panjang === kartu.panjang) || usahakanSah) && a &&
      kartu.mapel_id === a.mapel_id &&
      JSON.stringify(kartu.guru_ids) === JSON.stringify(a.guru_ids) &&
      ruangSah
    ) {
      sah.push(normalisasiPenempatan(kartu));
    } else {
      dibuang++;
    }
  }
  return { penempatan: sah, dibuang };
}

function potretDokumen(dokumen) {
  return {
    nama: dokumen.nama ?? null,
    sekolah: dokumen.sekolah ?? null,
    data: dokumen.data,
    penempatan: dokumen.penempatan,
    parsial: dokumen.parsial,
    kunci: [...(dokumen.kunci || [])],
  };
}

export function terapkanPerintah(mesin, perintah) {
  const dokumen = mesin.dokumen;
  let catatan = null;
  if (perintah.jenis === "pindah") {
    if ((dokumen.kunci || []).includes(perintah.kunci)) {
      return { ok: false, kode: "kunci.terkunci" };
    }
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
    if ((dokumen.kunci || []).includes(perintah.kunci) ||
        (dokumen.kunci || []).includes(perintah.kunciLain)) {
      return { ok: false, kode: "kunci.terkunci" };
    }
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
  } else if (perintah.jenis === "kunci") {
    // Kunci/buka kunci satu sel; hanya unit terpasang yang dapat dikunci.
    // EN: Lock/unlock one cell; only placed units can be locked.
    if (!dokumen.penempatan.some((k) => kunciUnit(k) === perintah.kunci)) {
      return { ok: false, kode: "pindah.kartuTidakAda" };
    }
    const kunciBaru = new Set(dokumen.kunci || []);
    if (perintah.terkunci) kunciBaru.add(perintah.kunci);
    else kunciBaru.delete(perintah.kunci);
    catatan = {
      perintah,
      sebelum: potretDokumen(dokumen),
      sesudah: { ...potretDokumen(dokumen), kunci: [...kunciBaru].sort() },
    };
    mesin.dokumen = { ...dokumen, kunci: catatan.sesudah.kunci };
  } else if (perintah.jenis === "terapkan-penempatan") {
    const penempatanBaru = perintah.penempatan.map(normalisasiPenempatan);
    const unitAda = new Set(penempatanBaru.map(kunciUnit));
    catatan = {
      perintah,
      sebelum: potretDokumen(dokumen),
      sesudah: {
        ...potretDokumen(dokumen),
        penempatan: penempatanBaru,
        parsial: Boolean(perintah.parsial),
        // Kunci hanya bertahan untuk unit yang masih terpasang.
        // EN: Locks survive only for units that remain placed.
        kunci: (dokumen.kunci || []).filter((k) => unitAda.has(k)),
      },
    };
    mesin.dokumen = { ...dokumen, ...catatan.sesudah };
  } else if (perintah.jenis === "ganti-data" || perintah.jenis === "sunting-data") {
    // ganti-data: impor/muat draf (penempatan dari berkas).
    // sunting-data: editor/impor massal; penempatan lama disaring
    // terhadap data baru dan yang gugur dihitung untuk dilaporkan.
    // EN: Replace-data: import/load draft. Edit-data: editor/bulk import, with old placements filtered against new data and drops counted for reporting.
    const dataBaru = normalisasiData(perintah.data);
    let penempatanBaru;
    let dibuang = 0;
    if (perintah.jenis === "sunting-data") {
      const saring = saringPenempatanSah(dataBaru, dokumen.penempatan);
      penempatanBaru = saring.penempatan;
      dibuang = saring.dibuang;
    } else {
      penempatanBaru = (perintah.penempatan || []).map(normalisasiPenempatan);
    }
    const unitAda = new Set(penempatanBaru.map(kunciUnit));
    const kunciSumber = perintah.kunci ?? dokumen.kunci ?? [];
    catatan = {
      perintah,
      sebelum: potretDokumen(dokumen),
      sesudah: {
        nama: typeof perintah.nama === "string" && perintah.nama.trim()
          ? perintah.nama.trim()
          : perintah.nama === null ? null : (dokumen.nama ?? null),
        sekolah: perintah.sekolah !== undefined
          ? normalisasiSekolah(perintah.sekolah) : (dokumen.sekolah ?? null),
        data: dataBaru,
        penempatan: penempatanBaru,
        parsial: perintah.jenis === "sunting-data"
          ? Boolean(dokumen.parsial || dibuang > 0)
          : Boolean(perintah.parsial),
        kunci: [...new Set(kunciSumber)].filter((k) => unitAda.has(k)).sort(),
      },
      dibuang,
    };
    mesin.dokumen = { ...dokumen, ...catatan.sesudah };
  } else if (perintah.jenis === "ganti-sekolah") {
    // Menu Sekolah: bangun ulang hari/slot; kartu dipetakan menurut
    // urutan JP belajar per hari, yang tidak muat gugur dan dihitung.
    // EN: School menu: rebuild days/slots; cards remap by learning-period
    // rank per day, overflow drops and is counted.
    const { sekolah, data: dataBaru } = terapkanSekolahKeData(dokumen.data, perintah.sekolah);
    const belajarPerHari = (data) => {
      const peta = new Map();
      for (const slot of [...data.slot].sort((a, b) => a.urutan - b.urutan)) {
        if (slot.jenis !== "belajar") continue;
        if (!peta.has(slot.hari_id)) peta.set(slot.hari_id, []);
        peta.get(slot.hari_id).push(slot);
      }
      return peta;
    };
    const lama = belajarPerHari(dokumen.data);
    const baru = belajarPerHari(dataBaru);
    const peringkatLama = new Map();
    for (const daftar of lama.values()) daftar.forEach((slot, i) => peringkatLama.set(slot.id, i));
    let dibuang = 0;
    const penempatanBaru = [];
    for (const kartu of dokumen.penempatan) {
      const peringkat = peringkatLama.get(kartu.slot_mulai_id);
      const tujuan = peringkat === undefined ? null : (baru.get(kartu.hari_id) || [])[peringkat];
      const rentang = tujuan ? (baru.get(kartu.hari_id) || []).slice(peringkat, peringkat + kartu.panjang) : [];
      const utuh = rentang.length === kartu.panjang &&
        rentang.every((slot, i) => i === 0 || slot.urutan === rentang[i-1].urutan + 1);
      if (!utuh) { dibuang++; continue; }
      penempatanBaru.push({ ...kartu, slot_mulai_id: tujuan.id, slot_ids: rentang.map((s) => s.id) });
    }
    const unitAda = new Set(penempatanBaru.map(kunciUnit));
    catatan = {
      perintah, sebelum: potretDokumen(dokumen),
      sesudah: { nama: dokumen.nama ?? null, sekolah, data: dataBaru,
        penempatan: penempatanBaru,
        parsial: Boolean(dokumen.parsial || dibuang > 0),
        kunci: (dokumen.kunci || []).filter((k) => unitAda.has(k)) },
      dibuang,
    };
    mesin.dokumen = { ...dokumen, ...catatan.sesudah };
  } else if (perintah.jenis === "ganti-nama") {
    catatan = {
      perintah,
      sebelum: potretDokumen(dokumen),
      sesudah: {
        ...potretDokumen(dokumen),
        nama: typeof perintah.nama === "string" && perintah.nama.trim()
          ? perintah.nama.trim()
          : null,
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
  return { ok: true, perintah, dibuang: catatan.dibuang || 0 };
}

function jalankanCatatan(mesin, catatan, arah) {
  const dokumen = mesin.dokumen;
  if (catatan.lawan) {
    // Perintah lawan pindah/tukar diterapkan tanpa catatan baru.
    // EN: Inverse move/swap commands apply without a new record.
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
// EN: Shared display projection: one function feeds grid, detail panel, tooltip, and placement CSV export so the paths cannot diverge. Names return raw; dummy/language labelling is the display layer's job.

export function proyeksiTampilan(data, penempatan, opsi = {}) {
  // Pemanggil yang sudah punya indeks/bentrok atas penempatan yang sama
  // (renderGrid) menyerahkannya agar tidak dihitung dua kali.
  // EN: Callers that already hold the index/conflicts for the same placements (renderGrid) pass them in so they are not computed twice.
  const indeks = opsi.indeks || buatIndeksBentrok(data, penempatan);
  const bentrok = opsi.bentrok || deteksiBentrok(data, penempatan, indeks);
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
      const kunci = kunciUnit(k);
      return {
        kunci,
        alokasi_id: k.alokasi_id,
        mapel_id: k.mapel_id,
        mapelNama: mapel.get(k.mapel_id)?.nama || k.mapel_id,
        guru_ids: [...k.guru_ids],
        guruNama: k.guru_ids.map((g) => guru.get(g)?.nama || g),
        guruKode: k.guru_ids.map((g) => {
          const entitas = guru.get(g);
          if (entitas?.kode?.trim()) return entitas.kode.trim();
          const nama = entitas?.nama || g;
          const inisial = nama.split(/\s+/).filter(Boolean).map((w) => w[0]).join("").toUpperCase();
          return inisial || g;
        }),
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
        terkunci: Boolean(opsi.kunciSet?.has(kunci)),
        bentrok: rusak.has(kunci),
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
/// EN: Placement CSV from the same projection as grid/detail.
export function csvPenempatan(proyeksi, opsi = {}) {
  const label = opsi.label || ((x) => x);
  const sel = (nilai) => {
    const teks = String(nilai ?? "");
    return /[",\n]/.test(teks) ? `"${teks.replaceAll('"', '""')}"` : teks;
  };
  const baris = ["hari,urutan_mulai,mulai,selesai,panjang,mapel,peserta,guru,ruang,alokasi_id,sesi_ke"];
  for (const hari of proyeksi.hari) {
    for (const k of hari.kartu) {
      baris.push(
        [
          label(hari.nama), k.urutanMulai, k.mulai, k.selesai, k.panjang, label(k.mapelNama),
          k.pesertaNama.map(label).join(" + "), k.guruNama.map(label).join(", "),
          k.ruangNama ? label(k.ruangNama) : "",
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
// EN: Large synthetic case for grid measurement: deterministic generic dummy data (not real data) for measuring render/detection/move on 1,000+ cards, with shared teachers and rooms so real conflicts occur.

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

// --- Fase 2: editor data induk, kelayakan, matriks, impor massal -----------
//
// Semua fungsi murni tanpa DOM. Pemeriksaan kelayakan adalah cermin
// bells725-core kelayakan.rs (kode temuan sama persis) untuk umpan
// balik seketika; putusan Rust tetap yang berwenang di layanan.
// EN: Phase 2: master-data and allocation editor, feasibility, matrix, bulk import.

export function kapasitasSlot(data) {
  return (data.slot || []).filter((s) => s.jenis === "belajar").length;
}

function rentangBelajarTerpanjang(data) {
  let terbaik = 0;
  for (const hari of data.hari || []) {
    let jalan = 0;
    let sebelum = null;
    for (const slot of slotHari(data, hari.id)) {
      if (slot.jenis === "belajar" && (sebelum === null || slot.urutan === sebelum + 1)) jalan++;
      else if (slot.jenis === "belajar") jalan = 1;
      else jalan = 0;
      sebelum = slot.urutan;
      terbaik = Math.max(terbaik, jalan);
    }
  }
  return terbaik;
}

export function kebutuhanPeserta(data) {
  const kebutuhan = new Map();
  for (const a of data.alokasi || []) {
    for (const p of a.peserta) kebutuhan.set(p, (kebutuhan.get(p) || 0) + a.total_jp);
  }
  return kebutuhan;
}

function ketersediaanGuru(data, guruId) {
  let tersedia = (data.slot || []).filter((s) => s.jenis === "belajar");
  let maksMinggu = null;
  for (const aturan of data.aturan || []) {
    if (aturan.kekuatan !== "keras") continue;
    if (aturan.jenis === "larangan" && aturan.subjek === `guru:${guruId}`) {
      tersedia = tersedia.filter((s) =>
        !((!aturan.hari_id || aturan.hari_id === s.hari_id) &&
          (!aturan.slot_id || aturan.slot_id === s.id)));
    } else if (aturan.jenis === "batas_hari" && aturan.subjek === `guru:${guruId}`) {
      tersedia = tersedia.filter((s) => aturan.hari_ids.includes(s.hari_id));
    } else if (aturan.jenis === "batas_jam" && aturan.subjek === `guru:${guruId}`) {
      tersedia = tersedia.filter((s) =>
        (aturan.urutan_min == null || s.urutan >= aturan.urutan_min) &&
        (aturan.urutan_maks == null || s.urutan <= aturan.urutan_maks));
    } else if (aturan.jenis === "maks_jp" && aturan.subjek === `guru:${guruId}` &&
        aturan.maks_per_minggu != null) {
      maksMinggu = maksMinggu === null ? aturan.maks_per_minggu
        : Math.min(maksMinggu, aturan.maks_per_minggu);
    }
  }
  return maksMinggu === null ? tersedia.length : Math.min(tersedia.length, maksMinggu);
}

function jumlahPesertaSatuan(data, id) {
  const r = (data.rombel || []).find((x) => x.id === id);
  if (r) return r.jumlah_peserta ?? null;
  const k = (data.kelompok || []).find((x) => x.id === id);
  return k ? (k.jumlah_peserta ?? null) : null;
}

/// Temuan kelayakan {tingkat: mustahil|peringatan, kode, subjek,
/// kebutuhan, kapasitas}. Syarat perlu saja: tanpa temuan mustahil
/// bukan jaminan jadwal ada.
/// EN: Feasibility findings {level, code, subject, need, capacity}; necessary conditions only — no impossible finding is not a guarantee a timetable exists.
export function periksaKelayakan(data) {
  const hasil = [];
  const kapasitas = kapasitasSlot(data);
  const rentang = rentangBelajarTerpanjang(data);
  const ruangPeta = petaId(data.ruang);
  const idGuru = new Set((data.guru || []).map((g) => g.id));
  const idMapel = new Set((data.mapel || []).map((m) => m.id));
  const idPeserta = new Set([...(data.rombel || []), ...(data.kelompok || [])].map((x) => x.id));
  const idRuang = new Set((data.ruang || []).map((r) => r.id));
  for (const a of data.alokasi || []) {
    // Alokasi tanpa peserta atau merujuk entitas hantu tidak akan
    // pernah terpasang: mustahil, bukan diam (bug simulasi 1+4).
    // EN: An allocation without participants or referencing ghost entities can never be placed: impossible, not silent.
    if (!a.peserta?.length) {
      hasil.push({ tingkat: "mustahil", kode: "kelayakan.tanpaPeserta", subjek: a.id, kebutuhan: 1, kapasitas: 0 });
    }
    const hantu = [
      ...(idMapel.has(a.mapel_id) ? [] : [a.mapel_id]),
      ...(a.guru_ids || []).filter((g) => !idGuru.has(g)),
      ...(a.peserta || []).filter((x) => !idPeserta.has(x)),
      ...(a.ruang_ids || []).filter((r) => !idRuang.has(r)),
    ];
    if (hantu.length) {
      hasil.push({ tingkat: "mustahil", kode: "kelayakan.rujukanHantu", subjek: `${a.id}: ${hantu.join(", ")}`, kebutuhan: hantu.length, kapasitas: 0 });
    }
    const sesiTerpanjang = Math.max(0, ...panjangSesiAlokasi(a));
    if (
      sesiTerpanjang > rentang &&
      (a.skema_blok === undefined || a.skema_blok === "harus" || a.skema_blok === "bagi_rata")
    ) {
      hasil.push({ tingkat: "mustahil", kode: "kelayakan.blokTidakMuat", subjek: a.id, kebutuhan: sesiTerpanjang, kapasitas: rentang });
    }
    if (a.ruang_ids.length) {
      const jumlah = a.peserta.reduce((n, p) => {
        const j = jumlahPesertaSatuan(data, p);
        return n === null || j === null ? null : n + j;
      }, 0);
      if (jumlah !== null) {
        const muat = a.ruang_ids.some((r) => {
          const ruang = ruangPeta.get(r);
          return ruang && (ruang.kapasitas == null || ruang.kapasitas >= jumlah);
        });
        if (!muat) {
          const terbesar = Math.max(0, ...a.ruang_ids.map((r) => ruangPeta.get(r)?.kapasitas || 0));
          hasil.push({ tingkat: "mustahil", kode: "kelayakan.ruangKecil", subjek: a.id, kebutuhan: jumlah, kapasitas: terbesar });
        }
      } else if (a.ruang_ids.some((r) => ruangPeta.get(r)?.kapasitas != null)) {
        hasil.push({ tingkat: "peringatan", kode: "kelayakan.jumlahPesertaBelumDiisi", subjek: a.id, kebutuhan: 0, kapasitas: 0 });
      }
    }
  }
  for (const [peserta, kebutuhan] of kebutuhanPeserta(data)) {
    if (kebutuhan > kapasitas) {
      hasil.push({ tingkat: "mustahil", kode: "kelayakan.pesertaPenuh", subjek: peserta, kebutuhan, kapasitas });
    }
  }
  const beban = bebanGuru(data);
  for (const guru of data.guru || []) {
    const b = beban.get(guru.id) || 0;
    const tersedia = ketersediaanGuru(data, guru.id);
    if (b > tersedia) {
      hasil.push({ tingkat: "mustahil", kode: "kelayakan.guruPenuh", subjek: guru.id, kebutuhan: b, kapasitas: tersedia });
    }
  }
  const kebutuhanRuang = new Map();
  for (const a of data.alokasi || []) {
    if (a.ruang_ids.length === 1) {
      const kali = a.mode === "gabungan" ? 1 : Math.max(1, a.peserta.length);
      kebutuhanRuang.set(a.ruang_ids[0], (kebutuhanRuang.get(a.ruang_ids[0]) || 0) + a.total_jp * kali);
    }
  }
  for (const [ruangId, kebutuhan] of kebutuhanRuang) {
    if (kebutuhan > kapasitas) {
      hasil.push({ tingkat: "mustahil", kode: "kelayakan.ruangPenuh", subjek: ruangId, kebutuhan, kapasitas });
    }
  }
  return hasil;
}

/// Matriks beban guru × peserta (JP/minggu) + total baris/kolom.
/// Gabungan: tiap peserta menghadiri total_jp, guru mengajar sekali —
/// sel guru×peserta tetap total_jp (kehadiran), total guru dari
/// bebanGuru yang menghitung gabungan sekali.
/// EN: Teacher × participant load matrix (periods/week) with row/column totals; combined allocations count once for the teacher total.
export function matriksBeban(data) {
  const peserta = [...(data.rombel || []), ...(data.kelompok || [])];
  const sel = new Map();
  for (const a of data.alokasi || []) {
    for (const g of a.guru_ids) {
      for (const p of a.peserta) {
        const kunci = `${g}\u0001${p}`;
        sel.set(kunci, (sel.get(kunci) || 0) + a.total_jp);
      }
    }
  }
  const beban = bebanGuru(data);
  const kebutuhan = kebutuhanPeserta(data);
  return {
    guru: (data.guru || []).map((g) => ({ id: g.id, nama: g.nama, total: beban.get(g.id) || 0 })),
    peserta: peserta.map((p) => ({ id: p.id, nama: p.nama, total: kebutuhan.get(p.id) || 0 })),
    sel: (guruId, pesertaId) => sel.get(`${guruId}\u0001${pesertaId}`) || 0,
    kapasitas: kapasitasSlot(data),
  };
}

/// Unit yang diharapkan tetapi belum terpasang, untuk daftar
/// "belum terpasang" (nama diselesaikan lapisan tampilan).
/// EN: Expected units from allocations (mirror of the independent validator): combined mode is one unit per session, separate is one per participant.
export function daftarBelumTerpasang(data, penempatan) {
  const terpasang = new Set(penempatan.map(kunciUnit));
  const alokasi = petaId(data.alokasi);
  return unitDiharapkan(data)
    .filter((u) => !terpasang.has(u.kunci))
    .map((u) => ({ ...u, mapel_id: alokasi.get(u.alokasi_id)?.mapel_id || null }));
}

/// Rujukan ke satu entitas yang menghalangi penghapusan: daftar
/// {jenis, id} alokasi/aturan/kelompok yang menyebutnya. Editor
/// menolak hapus berujukan dengan alasan, tidak menghapus diam-diam.
/// EN: References to an entity that block deletion; the editor refuses referenced deletions with a reason instead of deleting silently.
export function rujukanEntitas(data, jenis, id) {
  const hasil = [];
  const subjek = { guru: "guru", ruang: "ruang", mapel: "mapel", rombel: "peserta", kelompok: "peserta", alokasi: "alokasi" }[jenis];
  for (const a of data.alokasi || []) {
    if (jenis === "alokasi" && a.id === id) continue;
    const kena =
      (jenis === "guru" && a.guru_ids.includes(id)) ||
      (jenis === "mapel" && a.mapel_id === id) ||
      ((jenis === "rombel" || jenis === "kelompok") && a.peserta.includes(id)) ||
      (jenis === "ruang" && a.ruang_ids.includes(id));
    if (kena) hasil.push({ jenis: "alokasi", id: a.id });
  }
  if (jenis === "rombel") {
    for (const k of data.kelompok || []) {
      if (k.rombel_ids.includes(id)) hasil.push({ jenis: "kelompok", id: k.id });
    }
  }
  for (const aturan of data.aturan || []) {
    const kena =
      (subjek && aturan.subjek === `${subjek}:${id}`) ||
      (jenis === "alokasi" && (
        (aturan.alokasi_ids || []).includes(id) ||
        aturan.alokasi_id === id || aturan.sebelum === id || aturan.sesudah === id));
    if (kena) hasil.push({ jenis: "aturan", id: aturan.id });
  }
  for (const p of data.pengecualian || []) {
    if (subjek && p.subjek === `${subjek}:${id}`) hasil.push({ jenis: "pengecualian", id: p.id });
  }
  return hasil;
}

/// Id baru yang belum dipakai di semua daftar entitas.
/// EN: A new id unused across all entity lists.
export function idBaru(data, awalan) {
  const dipakai = new Set();
  for (const daftar of [data.hari, data.slot, data.guru, data.mapel, data.rombel, data.kelompok, data.ruang, data.alokasi, data.aturan]) {
    for (const x of daftar || []) dipakai.add(x.id);
  }
  let n = 1;
  while (dipakai.has(`${awalan}${n}`)) n++;
  return `${awalan}${n}`;
}

// --- CSV umum + impor massal per entitas -------------------------------------
// EN: General CSV plus per-entity bulk import.

/// Parser CSV RFC 4180 sederhana (kutip, koma, baris baru dalam kutip).
/// EN: Simple RFC 4180 CSV parser (quotes, commas, newlines inside quotes).
export function uraiCsv(teks) {
  const baris = [];
  let sel = "";
  let barisIni = [];
  let dalamKutip = false;
  const s = String(teks ?? "");
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (dalamKutip) {
      if (c === '"') {
        if (s[i + 1] === '"') { sel += '"'; i++; }
        else dalamKutip = false;
      } else sel += c;
    } else if (c === '"' && sel === "") {
      dalamKutip = true;
    } else if (c === ",") {
      barisIni.push(sel); sel = "";
    } else if (c === "\n" || c === "\r") {
      if (c === "\r" && s[i + 1] === "\n") i++;
      barisIni.push(sel); sel = "";
      if (barisIni.length > 1 || barisIni[0].trim() !== "") baris.push(barisIni);
      barisIni = [];
    } else sel += c;
  }
  if (dalamKutip) throw new Error("impor.csvKutip");
  barisIni.push(sel);
  if (barisIni.length > 1 || barisIni[0].trim() !== "") baris.push(barisIni);
  return baris;
}

export const KOLOM_IMPOR_MASSAL = {
  guru: ["id", "nama", "kode"],
  mapel: ["id", "nama"],
  rombel: ["id", "nama", "jumlah_peserta"],
  kelompok: ["id", "nama", "jenis", "rombel_ids", "jumlah_peserta"],
  ruang: ["id", "nama", "kapasitas"],
  alokasi: ["id", "mapel_id", "guru_ids", "peserta", "ruang_ids", "total_jp", "blok", "skema_blok", "mode", "grup_paralel"],
};

const pisahDaftar = (teks) =>
  String(teks ?? "").split(";").map((x) => x.trim()).filter(Boolean);
const angkaOpsional = (teks) => {
  const t = String(teks ?? "").trim();
  if (t === "") return null;
  const n = Number(t);
  return Number.isInteger(n) && n >= 0 ? n : undefined;
};

function entitasDariBaris(jenis, nilai) {
  const galat = [];
  const id = String(nilai.id ?? "").trim();
  if (!id) galat.push("impor.idKosong");
  if (jenis === "guru" || jenis === "mapel") {
    const nama = String(nilai.nama ?? "").trim();
    if (!nama) galat.push("impor.namaKosong");
    const kode = jenis === "guru" ? String(nilai.kode ?? "").trim() : "";
    return {
      entitas: galat.length ? null : { id, nama, ...(kode ? { kode } : {}) },
      galat,
    };
  }
  if (jenis === "rombel") {
    const nama = String(nilai.nama ?? "").trim();
    if (!nama) galat.push("impor.namaKosong");
    const jumlah = angkaOpsional(nilai.jumlah_peserta);
    if (jumlah === undefined) galat.push("impor.angkaTidakSah");
    return { entitas: galat.length ? null : { id, nama, jumlah_peserta: jumlah }, galat };
  }
  if (jenis === "ruang") {
    const nama = String(nilai.nama ?? "").trim();
    if (!nama) galat.push("impor.namaKosong");
    const kapasitas = angkaOpsional(nilai.kapasitas);
    if (kapasitas === undefined) galat.push("impor.angkaTidakSah");
    return { entitas: galat.length ? null : { id, nama, kapasitas }, galat };
  }
  if (jenis === "kelompok") {
    const nama = String(nilai.nama ?? "").trim();
    const jenisKelompok = String(nilai.jenis ?? "").trim();
    if (!nama) galat.push("impor.namaKosong");
    if (!jenisKelompok) galat.push("impor.jenisKosong");
    const jumlah = angkaOpsional(nilai.jumlah_peserta);
    if (jumlah === undefined) galat.push("impor.angkaTidakSah");
    return {
      entitas: galat.length ? null : {
        id, nama, jenis: jenisKelompok,
        rombel_ids: Array.isArray(nilai.rombel_ids) ? nilai.rombel_ids : pisahDaftar(nilai.rombel_ids),
        jumlah_peserta: jumlah,
      },
      galat,
    };
  }
  if (jenis === "alokasi") {
    const total = angkaOpsional(nilai.total_jp);
    const blok = angkaOpsional(nilai.blok ?? 0);
    if (!total) galat.push("impor.totalJp");
    if (blok === undefined) galat.push("impor.angkaTidakSah");
    const mode = String(nilai.mode ?? "terpisah").trim();
    if (mode !== "terpisah" && mode !== "gabungan") galat.push("impor.modeTidakSah");
    const skemaMentah = String(nilai.skema_blok ?? "").trim();
    const skemaPeta = { "": "harus", harus: "harus", must: "harus", usahakan: "usahakan", if_possible: "usahakan", bagi_rata: "bagi_rata", split_even: "bagi_rata", auto: "auto" };
    const skemaBlok = skemaPeta[skemaMentah];
    if (!skemaBlok) galat.push("impor.skemaBlokTidakSah");
    const daftar = (v) => (Array.isArray(v) ? v.map(String) : pisahDaftar(v));
    const guruIds = daftar(nilai.guru_ids);
    const peserta = daftar(nilai.peserta);
    if (!guruIds.length) galat.push("impor.tanpaGuru");
    if (!peserta.length) galat.push("impor.tanpaPeserta");
    if (!String(nilai.mapel_id ?? "").trim()) galat.push("impor.tanpaMapel");
    return {
      entitas: galat.length ? null : {
        id, mapel_id: String(nilai.mapel_id).trim(), guru_ids: guruIds,
        peserta, ruang_ids: daftar(nilai.ruang_ids),
        total_jp: total, blok: blok ?? 0,
        ...(skemaBlok && skemaBlok !== "harus" ? { skema_blok: skemaBlok } : {}),
        mode,
        grup_paralel: String(nilai.grup_paralel ?? "").trim() || null,
      },
      galat,
    };
  }
  return { entitas: null, galat: ["impor.jenisTidakDikenal"] };
}

/// Urai impor massal satu entitas dari CSV (baris kepala wajib sama
/// dengan KOLOM_IMPOR_MASSAL) atau JSON (larik objek). Hasil per baris
/// {nomor, entitas|null, galat:[kode]} — dry-run, belum diterapkan.
/// EN: Parse one entity's bulk import from CSV (header must match KOLOM_IMPOR_MASSAL) or JSON (array of objects); per-row dry-run results, not yet applied.
export function uraiImporMassal(jenis, format, teks) {
  const kolom = KOLOM_IMPOR_MASSAL[jenis];
  if (!kolom) throw new Error("impor.jenisTidakDikenal");
  let daftarNilai;
  if (format === "json") {
    const nilai = JSON.parse(teks);
    if (!Array.isArray(nilai)) throw new Error("impor.jsonHarusLarik");
    daftarNilai = nilai.map((objek, i) => ({ nomor: i + 1, nilai: objek || {} }));
  } else {
    const baris = uraiCsv(teks);
    if (!baris.length) throw new Error("impor.kosong");
    const kepala = baris[0].map((k) => k.trim());
    // Old alokasi header without skema_blok (= harus) stays readable.
    const kolomLama = jenis === "alokasi" ? kolom.filter((k) => k !== "skema_blok")
      : jenis === "guru" ? kolom.filter((k) => k !== "kode") : null;
    const kolomPakai =
      JSON.stringify(kepala) === JSON.stringify(kolom) ? kolom
      : kolomLama && JSON.stringify(kepala) === JSON.stringify(kolomLama) ? kolomLama
      : null;
    if (!kolomPakai) {
      throw new Error("impor.kepalaTidakCocok");
    }
    daftarNilai = baris.slice(1).map((sel, i) => ({
      nomor: i + 2,
      nilai: Object.fromEntries(kolomPakai.map((k, j) => [k, sel[j] ?? ""])),
    }));
  }
  const terlihat = new Set();
  return daftarNilai.map(({ nomor, nilai }) => {
    const { entitas, galat } = entitasDariBaris(jenis, nilai);
    if (entitas) {
      if (terlihat.has(entitas.id)) galat.push("impor.idDuplikat");
      terlihat.add(entitas.id);
    }
    return { nomor, entitas: galat.length ? null : entitas, galat };
  });
}

/// Rencana impor massal (dry-run diff): tiap baris sah ditandai
/// tambah/ubah/tetap terhadap data sekarang; dataBaru adalah hasil
/// bila diterapkan. Baris galat tidak masuk dataBaru dan menghalangi
/// penerapan di antarmuka sampai diperbaiki manusia.
/// EN: Bulk-import plan (dry-run diff): each valid row is marked add/change/unchanged against current data; error rows stay out and block applying until a human fixes them.
export function rencanaImporMassal(data, jenis, barisHasil) {
  const sekarang = petaId(data[jenis]);
  const diff = [];
  const daftarBaru = [...(data[jenis] || [])];
  // Rujukan wajib menunjuk entitas yang sudah ada (impor entitasnya
  // dulu); rujukan hantu adalah galat dry-run, tidak diterapkan.
  // EN: References must point at existing entities (import those first); ghost references are a dry-run error and are never applied.
  const idAda = {
    mapel: new Set((data.mapel || []).map((x) => x.id)),
    guru: new Set((data.guru || []).map((x) => x.id)),
    rombel: new Set((data.rombel || []).map((x) => x.id)),
    peserta: new Set([...(data.rombel || []), ...(data.kelompok || [])].map((x) => x.id)),
    ruang: new Set((data.ruang || []).map((x) => x.id)),
  };
  const rujukanHantu = (entitas) => {
    if (jenis === "kelompok") return entitas.rombel_ids.filter((id) => !idAda.rombel.has(id));
    if (jenis !== "alokasi") return [];
    return [
      ...(idAda.mapel.has(entitas.mapel_id) ? [] : [entitas.mapel_id]),
      ...entitas.guru_ids.filter((id) => !idAda.guru.has(id)),
      ...entitas.peserta.filter((id) => !idAda.peserta.has(id)),
      ...entitas.ruang_ids.filter((id) => !idAda.ruang.has(id)),
    ];
  };
  for (const baris of barisHasil) {
    if (!baris.entitas) {
      diff.push({ nomor: baris.nomor, aksi: "galat", id: null, galat: baris.galat });
      continue;
    }
    const hantu = rujukanHantu(baris.entitas);
    if (hantu.length) {
      diff.push({
        nomor: baris.nomor, aksi: "galat", id: baris.entitas.id,
        galat: ["impor.rujukanHantu"], rujukan: hantu,
      });
      continue;
    }
    const lama = sekarang.get(baris.entitas.id);
    if (!lama) {
      diff.push({ nomor: baris.nomor, aksi: "tambah", id: baris.entitas.id });
      daftarBaru.push(baris.entitas);
    } else if (JSON.stringify(normalisasiData({ [jenis]: [lama] })[jenis][0]) ===
        JSON.stringify(normalisasiData({ [jenis]: [baris.entitas] })[jenis][0])) {
      diff.push({ nomor: baris.nomor, aksi: "tetap", id: baris.entitas.id });
    } else {
      diff.push({ nomor: baris.nomor, aksi: "ubah", id: baris.entitas.id });
      daftarBaru[daftarBaru.findIndex((x) => x.id === baris.entitas.id)] = baris.entitas;
    }
  }
  return {
    diff,
    dataBaru: normalisasiData({ ...data, [jenis]: daftarBaru }),
    adaGalat: diff.some((d) => d.aksi === "galat"),
  };
}

// --- Matriks jadwal bersama: cetak / CSV / XLSX ------------------------------
//
// Satu matriks dari proyeksi yang sama dengan grid. Teks sel persis
// sama dengan bells725-core csv::matriks_ke_csv.
// EN: Shared timetable matrix for print/CSV/XLSX: one matrix from the same projection as the grid, cell text identical to bells725-core csv::matriks_ke_csv.

export function matriksJadwal(data, penempatan, opsi = {}) {
  const label = opsi.label || ((x) => x);
  const proyeksi = proyeksiTampilan(data, penempatan);
  const hariDipilih = opsi.hariIds?.length
    ? proyeksi.hari.filter((h) => opsi.hariIds.includes(h.id))
    : proyeksi.hari;
  const cocok = (k) =>
    (!opsi.pesertaId || k.peserta.includes(opsi.pesertaId) ||
      pesertaBentrok(data, k.peserta, [opsi.pesertaId])) &&
    (!opsi.guruId || k.guru_ids.includes(opsi.guruId));
  const urutanMaks = Math.max(0, ...(data.slot || []).map((s) => s.urutan));
  const baris = [];
  for (let urutan = 1; urutan <= urutanMaks; urutan++) {
    let acuan = null;
    const sel = hariDipilih.map((hari) => {
      const slot = hari.slot.find((s) => s.urutan === urutan);
      if (slot && !acuan) acuan = slot;
      if (!slot || slot.jenis !== "belajar") return "";
      return hari.kartu
        .filter((k) => k.urutanMulai === urutan && cocok(k))
        .map((k) => {
          const bagian = [k.pesertaNama.map(label).join(" + "), k.guruNama.map(label).join(", ")];
          if (k.ruangNama) bagian.push(label(k.ruangNama));
          return `${label(k.mapelNama)} (${bagian.join("; ")})`;
        })
        .sort()
        .join(" | ");
    });
    baris.push({
      urutan,
      mulai: acuan?.mulai || "",
      selesai: acuan?.selesai || "",
      jenis: acuan?.jenis || "",
      sel,
    });
  }
  return { hari: hariDipilih.map((h) => ({ id: h.id, nama: label(h.nama), tanggal: h.tanggal })), baris };
}

const selCsv = (nilai) => {
  const teks = String(nilai ?? "");
  return /[",\n]/.test(teks) ? `"${teks.replaceAll('"', '""')}"` : teks;
};

export function csvMatriks(data, penempatan, opsi = {}) {
  const matriks = matriksJadwal(data, penempatan, opsi);
  const baris = [["urutan", "mulai", "selesai", "jenis", ...matriks.hari.map((h) => h.nama)]];
  for (const b of matriks.baris) {
    baris.push([b.urutan, b.mulai, b.selesai, b.jenis, ...b.sel]);
  }
  return baris.map((r) => r.map(selCsv).join(",")).join("\n") + "\n";
}

/// Matriks jadwal per kelompok peserta (bentuk Excel jadwal jadi):
/// kolom = rombel/kelompok, baris = hari x jam ke, sel = mapel
/// (guru; ruang). Kartu blok ditandai panjang + lanjutan agar
/// ekspor dapat menggabung selnya. Jam mengikuti slot dokumen.
/// EN: Participant-group timetable matrix (finished-Excel shape): columns are class groups/groups, rows are day x period, cells are subject (teacher; room); block cards carry length + continuation so exports can merge cells. Times follow document slots.
export function matriksKelompok(data, penempatan, opsi = {}) {
  const label = opsi.label || ((x) => x);
  const proyeksi = proyeksiTampilan(data, penempatan);
  const tingkatDari = (nama) => {
    const m = String(nama).toUpperCase().match(/\b(XII|XI|X)\b/);
    return m ? `KELAS ${m[1]}` : null;
  };
  const peserta = [...(data.rombel || []), ...(data.kelompok || [])]
    .filter((p) => !opsi.targetIds?.length || opsi.targetIds.includes(p.id))
    .map((p) => ({ id: p.id, nama: label(p.nama), grup: tingkatDari(p.nama) }));
  const urutGrup = { "KELAS X": 0, "KELAS XI": 1, "KELAS XII": 2 };
  peserta.sort((a, b) =>
    (urutGrup[a.grup] ?? 3) - (urutGrup[b.grup] ?? 3) || a.nama.localeCompare(b.nama));
  const grup = [];
  for (const p of peserta) {
    const namaGrup = p.grup || (opsi.teksKelas || "KELAS");
    const akhir = grup[grup.length - 1];
    if (akhir && akhir.nama === namaGrup) akhir.jumlah++;
    else grup.push({ nama: namaGrup, jumlah: 1 });
  }
  const hariDipilih = opsi.hariIds?.length
    ? proyeksi.hari.filter((h) => opsi.hariIds.includes(h.id))
    : proyeksi.hari;
  const baris = [];
  for (const hari of hariDipilih) {
    const slotUrut = [...hari.slot].sort((a, b) => a.urutan - b.urutan);
    for (const slot of slotUrut) {
      const sel = peserta.map((p) => {
        if (slot.jenis !== "belajar") return { teks: "", mapel_id: null, panjang: 1, lanjutan: false };
        const kartu = hari.kartu.filter((k) =>
          (k.peserta.includes(p.id) || pesertaBentrok(data, k.peserta, [p.id])) &&
          slot.urutan >= k.urutanMulai && slot.urutan < k.urutanMulai + k.panjang);
        if (!kartu.length) return { teks: "", mapel_id: null, panjang: 1, lanjutan: false };
        const k = kartu[0];
        const lanjutan = slot.urutan > k.urutanMulai;
        const isiSel = opsi.isiSel || "mapel";
        const kode = k.guruKode.join(", ");
        const teksSel = isiSel === "kode"
          ? kode
          : isiSel === "keduanya"
            ? `${label(k.mapelNama)} (${kode})`
            : `${label(k.mapelNama)} (${[k.guruNama.map(label).join(", "), ...(k.ruangNama ? [label(k.ruangNama)] : [])].join("; ")})`;
        return {
          teks: lanjutan ? "" : teksSel,
          mapel_id: k.mapel_id,
          panjang: lanjutan ? 1 : k.panjang,
          lanjutan,
        };
      });
      baris.push({
        hari_id: hari.id, hari: label(hari.nama), urutan: slot.urutan,
        mulai: slot.mulai, selesai: slot.selesai, jenis: slot.jenis, sel,
      });
    }
  }
  return { peserta, grup, baris };
}

/// Urai balik CSV penempatan (ekspor csvPenempatan) untuk uji
/// kesetaraan ekspor→impor: himpunan baris terstruktur.
/// EN: Parse placement CSV back for export-to-import equivalence tests: a set of structured rows.
export function uraiCsvPenempatan(teks) {
  const baris = uraiCsv(teks);
  const kepala = baris[0];
  return baris.slice(1).map((sel) =>
    Object.fromEntries(kepala.map((k, i) => [k, sel[i] ?? ""])));
}

// XLSX minimal tanpa pustaka: ZIP metode simpan (tanpa kompresi) +
// XML SpreadsheetML. Cukup untuk matriks teks; dibaca Excel/LibreOffice.
// EN: Minimal XLSX without a library: stored-method ZIP plus SpreadsheetML XML, enough for a text matrix and readable by Excel/LibreOffice.
const TABEL_CRC32 = (() => {
  const tabel = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    tabel[n] = c >>> 0;
  }
  return tabel;
})();
function crc32(byte) {
  let c = 0xffffffff;
  for (const b of byte) c = TABEL_CRC32[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function zipSimpan(berkas) {
  // berkas: [{nama, isi: Uint8Array}]
  // EN: files: [{name, content: Uint8Array}]
  const enkoder = new TextEncoder();
  const bagian = [];
  const direktori = [];
  let offset = 0;
  for (const { nama, isi } of berkas) {
    const namaByte = enkoder.encode(nama);
    const crc = crc32(isi);
    const kepala = new DataView(new ArrayBuffer(30));
    kepala.setUint32(0, 0x04034b50, true);
    kepala.setUint16(4, 20, true);
    kepala.setUint16(8, 0, true); // metode simpan / stored method
    kepala.setUint32(14, crc, true);
    kepala.setUint32(18, isi.length, true);
    kepala.setUint32(22, isi.length, true);
    kepala.setUint16(26, namaByte.length, true);
    bagian.push(new Uint8Array(kepala.buffer), namaByte, isi);
    const entri = new DataView(new ArrayBuffer(46));
    entri.setUint32(0, 0x02014b50, true);
    entri.setUint16(4, 20, true);
    entri.setUint16(6, 20, true);
    entri.setUint32(16, crc, true);
    entri.setUint32(20, isi.length, true);
    entri.setUint32(24, isi.length, true);
    entri.setUint16(28, namaByte.length, true);
    entri.setUint32(42, offset, true);
    direktori.push(new Uint8Array(entri.buffer), namaByte);
    offset += 30 + namaByte.length + isi.length;
  }
  const ukuranDirektori = direktori.reduce((n, b) => n + b.length, 0);
  const akhir = new DataView(new ArrayBuffer(22));
  akhir.setUint32(0, 0x06054b50, true);
  akhir.setUint16(8, berkas.length, true);
  akhir.setUint16(10, berkas.length, true);
  akhir.setUint32(12, ukuranDirektori, true);
  akhir.setUint32(16, offset, true);
  const semua = [...bagian, ...direktori, new Uint8Array(akhir.buffer)];
  const hasil = new Uint8Array(semua.reduce((n, b) => n + b.length, 0));
  let posisi = 0;
  for (const b of semua) { hasil.set(b, posisi); posisi += b.length; }
  return hasil;
}

const lolosXml = (teks) => String(teks ?? "")
  .replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;")
  .replaceAll('"', "&quot;");
const kolomHuruf = (indeks) => {
  let hasil = "";
  let n = indeks + 1;
  while (n > 0) { const sisa = (n - 1) % 26; hasil = String.fromCharCode(65 + sisa) + hasil; n = Math.floor((n - 1) / 26); }
  return hasil;
};

/// XLSX matriks jadwal dari proyeksi yang sama (sel teks inline).
/// EN: Timetable-matrix XLSX from the same projection (inline text cells).
export function xlsxMatriks(data, penempatan, namaLembar = "Jadwal", opsi = {}) {
  const matriks = matriksJadwal(data, penempatan, opsi);
  const barisTeks = [
    ["urutan", "mulai", "selesai", "jenis", ...matriks.hari.map((h) => h.nama)],
    ...matriks.baris.map((b) => [String(b.urutan), b.mulai, b.selesai, b.jenis, ...b.sel]),
  ];
  const barisXml = barisTeks.map((sel, r) =>
    `<row r="${r + 1}">` + sel.map((nilai, c) =>
      nilai === "" ? "" : `<c r="${kolomHuruf(c)}${r + 1}" t="inlineStr"><is><t xml:space="preserve">${lolosXml(nilai)}</t></is></c>`,
    ).join("") + "</row>").join("");
  const enkoder = new TextEncoder();
  const berkas = [
    { nama: "[Content_Types].xml", isi: enkoder.encode(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>`) },
    { nama: "_rels/.rels", isi: enkoder.encode(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>`) },
    { nama: "xl/workbook.xml", isi: enkoder.encode(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="${lolosXml(namaLembar)}" sheetId="1" r:id="rId1"/></sheets></workbook>`) },
    { nama: "xl/_rels/workbook.xml.rels", isi: enkoder.encode(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>`) },
    { nama: "xl/worksheets/sheet1.xml", isi: enkoder.encode(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>${barisXml}</sheetData></worksheet>`) },
  ];
  return zipSimpan(berkas);
}

// --- Fase 4: print / share / ekspor multi-jalur ----------------------------
//
// Semua jalur membaca proyeksi yang sama. Halaman cetak adalah model
// murni (tanpa DOM): pratinjau HTML, dialog cetak, dan PDF unduhan
// menggambar halaman yang sama persis, jadi isinya tidak menyimpang.
// EN: Phase 4 print/share/export: every path reads the same projection. Print pages are a pure model (no DOM): HTML preview, print dialog, and downloadable PDF draw exactly the same pages, so content cannot diverge.

/// Halaman cetak: mode "semua" satu matriks utuh, "kelompok" satu
/// halaman per peserta terpilih (atau semua peserta), "guru" satu
/// halaman per guru terpilih (atau semua guru). hariIds membatasi kolom.
/// EN: Print pages: "semua" one full matrix, "kelompok" one page per selected participant (or all), "guru" one page per selected teacher (or all). hariIds limits columns.
export function halamanCetak(data, penempatan, opsi = {}) {
  const label = opsi.label || ((x) => x);
  const mode = opsi.mode || "semua";
  const dasar = { label, hariIds: opsi.hariIds };
  if (mode === "matriks-kelompok") {
    const mk = matriksKelompok(data, penempatan, { ...dasar, targetIds: opsi.targetIds });
    const perHari = new Map();
    for (const b of mk.baris) {
      if (!perHari.has(b.hari_id)) perHari.set(b.hari_id, { judul: b.hari, baris: [] });
      perHari.get(b.hari_id).baris.push({
        urutan: b.urutan, mulai: b.mulai, selesai: b.selesai, jenis: b.jenis,
        sel: b.sel.map((s) => s.teks), selDetail: b.sel,
      });
    }
    return [...perHari.values()].map((h) => ({
      judul: h.judul,
      hari: mk.peserta.map((p) => ({ id: p.id, nama: p.nama })),
      baris: h.baris,
      matriksKelompok: true,
    }));
  }
  if (mode === "kelompok") {
    const daftar = [...(data.rombel || []), ...(data.kelompok || [])]
      .filter((p) => !opsi.targetIds?.length || opsi.targetIds.includes(p.id));
    return daftar.map((p) => ({
      judul: label(p.nama),
      ...matriksJadwal(data, penempatan, { ...dasar, pesertaId: p.id }),
    }));
  }
  if (mode === "guru") {
    const daftar = (data.guru || [])
      .filter((g) => !opsi.targetIds?.length || opsi.targetIds.includes(g.id));
    return daftar.map((g) => ({
      judul: label(g.nama),
      ...matriksJadwal(data, penempatan, { ...dasar, guruId: g.id }),
    }));
  }
  return [{ judul: opsi.judul || "", ...matriksJadwal(data, penempatan, dasar) }];
}

/// Ringkasan teks untuk disalin/dibagikan: judul, revisi/hash, status,
/// hitungan sesi per hari. Tanpa tautan server; teks berdiri sendiri.
/// EN: Text summary to copy/share: title, revision/hash, status, session counts per day. No server link; the text stands alone.
export function ringkasanTeks(data, penempatan, opsi = {}) {
  const label = opsi.label || ((x) => x);
  const teks = opsi.teks || {};
  const proyeksi = proyeksiTampilan(data, penempatan);
  const baris = [opsi.judul || "725Bells"];
  if (opsi.meta) baris.push(opsi.meta);
  if (opsi.parsial) baris.push(teks.parsial || "Partial placement (diagnosis).");
  baris.push(`${teks.totalSesi || "Sessions"}: ${penempatan.length}`);
  for (const hari of proyeksi.hari) {
    if (opsi.hariIds?.length && !opsi.hariIds.includes(hari.id)) continue;
    const daftar = hari.kartu
      .map((k) => `${k.mulai} ${label(k.mapelNama)} (${k.pesertaNama.map(label).join(" + ")})`)
      .join("; ");
    baris.push(`${label(hari.nama)}: ${hari.kartu.length}${daftar ? ` — ${daftar}` : ""}`);
  }
  return baris.join("\n") + "\n";
}

// XLSX bergaya multi-lembar tanpa library: styles.xml (header tebal,
// border, wrap), freeze pane, lebar kolom, print setup landscape
// fit-to-page, dan footer nomor halaman di tiap lembar.
// EN: Styled multi-sheet XLSX without a library: styles.xml (bold header, borders, wrap), freeze pane, column widths, landscape fit-to-page print setup, and a page-number footer on every sheet.
function lembarXml(barisTeks, lebarKolom, opsiLembar = {}) {
  const cols = lebarKolom.map((w, i) =>
    `<col min="${i + 1}" max="${i + 1}" width="${w}" customWidth="1"/>`).join("");
  const rows = barisTeks.map((sel, r) =>
    `<row r="${r + 1}"${r === 0 ? ' ht="30" customHeight="1"' : ""}>` + sel.map((nilai, c) => {
      const gaya = opsiLembar.gayaSel?.get(`${r},${c}`) ?? (r === 0 ? 1 : 2);
      if (nilai === "" || nilai == null) {
        return gaya > 2 ? `<c r="${kolomHuruf(c)}${r + 1}" s="${gaya}"/>` : "";
      }
      return `<c r="${kolomHuruf(c)}${r + 1}" t="inlineStr" s="${gaya}"><is><t xml:space="preserve">${lolosXml(nilai)}</t></is></c>`;
    }).join("") + "</row>").join("");
  const merge = opsiLembar.merge?.length
    ? `<mergeCells count="${opsiLembar.merge.length}">${opsiLembar.merge.map((m) => `<mergeCell ref="${m}"/>`).join("")}</mergeCells>`
    : "";
  const bekuX = opsiLembar.bekuX || 0;
  const selAtas = `${kolomHuruf(bekuX)}2`;
  return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` +
    `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">` +
    `<sheetPr><pageSetUpPr fitToPage="1"/></sheetPr>` +
    `<pageSetup orientation="landscape" paperSize="9" fitToWidth="1" fitToHeight="0"/>` +
    `<pageMargins left="0.3" right="0.3" top="0.5" bottom="0.5" header="0.2" footer="0.2"/>` +
    `<headerFooter><oddFooter>&amp;C&amp;P / &amp;N</oddFooter></headerFooter>` +
    `<cols>${cols}</cols>` +
    `<sheetViews><sheetView workbookViewId="0"><pane${bekuX ? ` xSplit="${bekuX}"` : ""} ySplit="1" topLeftCell="${selAtas}" activePane="${bekuX ? "bottomRight" : "bottomLeft"}" state="frozen"/></sheetView></sheetViews>` +
    `<sheetData>${rows}</sheetData>${merge}</worksheet>`;
}

const PALET_MAPEL = ["E5EEFF", "D9F5EF", "FFF1CC", "FFE1DE", "EDE9FE", "E0F2FE",
  "FEF3C7", "DCFCE7", "FCE7F3", "E0E7FF", "CCFBF1", "FDE68A"];

const FILL_EKSTRA = ["0F2942", "0E8AA8", "9CA3AF", "FFF3C4"];
function stylesXml(palet = []) {
  const semuaFill = [...palet, ...FILL_EKSTRA];
  const fills = semuaFill.map((w) =>
    `<fill><patternFill patternType="solid"><fgColor rgb="FF${w}"/></patternFill></fill>`).join("");
  const dasar = 3 + palet.length;
  const xfs = palet.map((_, i) =>
    `<xf numFmtId="0" fontId="0" fillId="${3 + i}" borderId="1" xfId="0" applyFill="1" applyBorder="1" applyAlignment="1"><alignment vertical="center" wrapText="1"/></xf>`).join("") +
    // navy band, teal kosong, abu istirahat, krem apel, hari vertikal
    `<xf numFmtId="0" fontId="1" fillId="${dasar}" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>` +
    `<xf numFmtId="0" fontId="0" fillId="${dasar + 1}" borderId="1" xfId="0" applyFill="1" applyBorder="1"/>` +
    `<xf numFmtId="0" fontId="0" fillId="${dasar + 2}" borderId="1" xfId="0" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>` +
    `<xf numFmtId="0" fontId="0" fillId="${dasar + 3}" borderId="1" xfId="0" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>` +
    `<xf numFmtId="0" fontId="1" fillId="${dasar}" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" textRotation="90"/></xf>`;
  return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` +
  `<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">` +
  `<fonts count="2"><font><sz val="10"/><name val="Calibri"/></font>` +
  `<font><b/><sz val="10"/><color rgb="FFFFFFFF"/><name val="Calibri"/></font></fonts>` +
  `<fills count="${3 + semuaFill.length}"><fill><patternFill patternType="none"/></fill>` +
  `<fill><patternFill patternType="gray125"/></fill>` +
  `<fill><patternFill patternType="solid"><fgColor rgb="FF334155"/></patternFill></fill>${fills}</fills>` +
  `<borders count="2"><border/>` +
  `<border><left style="thin"><color rgb="FF94A3B8"/></left><right style="thin"><color rgb="FF94A3B8"/></right><top style="thin"><color rgb="FF94A3B8"/></top><bottom style="thin"><color rgb="FF94A3B8"/></bottom></border></borders>` +
  `<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>` +
  `<cellXfs count="${3 + palet.length + 5}"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>` +
  `<xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>` +
  `<xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1" applyAlignment="1"><alignment vertical="top" wrapText="1"/></xf>${xfs}</cellXfs></styleSheet>`;
}


/// XLSX jadwal lengkap: lembar matriks, matriks per guru, dan
/// penempatan mentah — tiga jalur dari proyeksi yang sama.
/// EN: Full timetable XLSX: matrix sheet, per-teacher matrix, and raw placements — three paths from the same projection.
export function xlsxJadwal(data, penempatan, opsi = {}) {
  const label = opsi.label || ((x) => x);
  const nama = opsi.namaLembar || {};
  const matriks = matriksJadwal(data, penempatan, opsi);
  const lembarMatriks = [
    ["urutan", "mulai", "selesai", "jenis", ...matriks.hari.map((h) => h.nama)],
    ...matriks.baris.map((b) => [String(b.urutan), b.mulai, b.selesai, b.jenis, ...b.sel]),
  ];
  const halamanGuru = halamanCetak(data, penempatan, { ...opsi, mode: "guru" });
  const lembarGuru = [["guru", "urutan", "mulai", "selesai", ...matriks.hari.map((h) => h.nama)]];
  for (const h of halamanGuru) {
    for (const b of h.baris) {
      if (b.sel.some((s) => s !== "")) {
        lembarGuru.push([h.judul, String(b.urutan), b.mulai, b.selesai, ...b.sel]);
      }
    }
  }
  const proyeksi = proyeksiTampilan(data, penempatan);
  const lembarPenempatan = uraiCsv(csvPenempatan(proyeksi, { label }));
  // Lembar pertama: tabel jadwal per kelompok mengikuti format
  // contoh: kop, band KELAS, ALOKASI WAKTU, apel/istirahat, blok
  // digabung, warna mapel, sel kosong teal.
  const mk = matriksKelompok(data, penempatan, opsi);
  const indeksMapel = new Map((data.mapel || []).map((m, i) => [m.id, i % PALET_MAPEL.length]));
  const gayaSel = new Map();
  const merge = [];
  const G_NAVY = 3 + PALET_MAPEL.length;
  const G_TEAL = G_NAVY + 1;
  const G_ABU = G_NAVY + 2;
  const G_KREM = G_NAVY + 3;
  const G_HARI = G_NAVY + 4;
  const jumlahKolom = 3 + mk.peserta.length;
  const kosong = () => Array.from({ length: jumlahKolom }, () => "");
  const barisMk = [];
  const gabung = (r1, c1, r2, c2) => {
    if (r1 !== r2 || c1 !== c2) merge.push(`${kolomHuruf(c1)}${r1 + 1}:${kolomHuruf(c2)}${r2 + 1}`);
  };
  // Kop
  let baris = kosong(); baris[0] = opsi.judulDokumen || "JADWAL PELAJARAN"; barisMk.push(baris);
  gabung(0, 0, 0, jumlahKolom - 1);
  baris = kosong(); baris[0] = opsi.subjudulDokumen || ""; barisMk.push(baris);
  gabung(1, 0, 1, jumlahKolom - 1);
  // Band grup
  baris = kosong();
  baris[0] = opsi.teksHari || "HARI";
  baris[1] = opsi.teksAlokasiWaktu || "ALOKASI WAKTU";
  gabung(2, 1, 2, 2);
  let kolom = 3;
  for (const g of mk.grup) {
    baris[kolom] = g.nama;
    gabung(2, kolom, 2, kolom + g.jumlah - 1);
    kolom += g.jumlah;
  }
  barisMk.push(baris);
  for (let c = 0; c < jumlahKolom; c++) gayaSel.set(`2,${c}`, G_NAVY);
  // Subheader peserta
  baris = kosong();
  baris[1] = opsi.teksJamKe || "JAM";
  baris[2] = opsi.teksWaktu || "WAKTU";
  mk.peserta.forEach((p, i) => { baris[3 + i] = p.nama; });
  barisMk.push(baris);
  for (let c = 0; c < jumlahKolom; c++) gayaSel.set(`3,${c}`, G_NAVY);
  gabung(2, 0, 3, 0);
  // Nomor kelompok
  baris = kosong();
  mk.peserta.forEach((_, i) => { baris[3 + i] = String(i + 1); });
  barisMk.push(baris);
  for (let c = 0; c < jumlahKolom; c++) gayaSel.set(`4,${c}`, G_NAVY);
  // Blok per hari
  const perHari = new Map();
  for (const b of mk.baris) {
    if (!perHari.has(b.hari_id)) perHari.set(b.hari_id, []);
    perHari.get(b.hari_id).push(b);
  }
  for (const daftar of perHari.values()) {
    const rMulai = barisMk.length;
    const barisApel = (labelApel) => {
      const r = barisMk.length;
      const b = kosong();
      b[3] = labelApel;
      barisMk.push(b);
      gabung(r, 3, r, jumlahKolom - 1);
      for (let c = 3; c < jumlahKolom; c++) gayaSel.set(`${r},${c}`, G_KREM);
    };
    barisApel(opsi.teksApelPagi || "GEMBA / APEL PAGI");
    for (const b of daftar) {
      const r = barisMk.length;
      if (b.jenis === "istirahat") {
        const isi = kosong();
        isi[1] = "—";
        isi[2] = `${b.mulai}–${b.selesai}`;
        isi[3] = opsi.teksIstirahat || "ISTIRAHAT";
        barisMk.push(isi);
        gabung(r, 3, r, jumlahKolom - 1);
        for (let c = 3; c < jumlahKolom; c++) gayaSel.set(`${r},${c}`, G_ABU);
        continue;
      }
      barisMk.push([
        "", String(b.urutan), `${b.mulai}–${b.selesai}`,
        ...b.sel.map((s) => s.teks),
      ]);
      b.sel.forEach((s, c) => {
        if (!s.mapel_id) {
          gayaSel.set(`${r},${c + 3}`, G_TEAL);
          return;
        }
        const gaya = 3 + (indeksMapel.get(s.mapel_id) ?? 0);
        gayaSel.set(`${r},${c + 3}`, gaya);
        if (!s.lanjutan && s.panjang > 1) {
          gabung(r, c + 3, r + s.panjang - 1, c + 3);
          for (let k = 1; k < s.panjang; k++) gayaSel.set(`${r + k},${c + 3}`, gaya);
        }
      });
    }
    barisApel(opsi.teksApelSiang || "GEMBA / APEL SIANG");
    const rAkhir = barisMk.length - 1;
    barisMk[rMulai][0] = daftar[0].hari.toUpperCase();
    gabung(rMulai, 0, rAkhir, 0);
    for (let r = rMulai; r <= rAkhir; r++) gayaSel.set(`${r},0`, G_HARI);
  }
  const lembar = [
    {
      nama: nama.matriksKelompok || "Matriks Kelompok", baris: barisMk,
      lebar: [7, 7, 14, ...mk.peserta.map(() => 17)],
      opsi: { gayaSel, merge, bekuX: 3 },
    },
    { nama: nama.matriks || "Matriks", baris: lembarMatriks, lebar: [8, 9, 9, 11, ...matriks.hari.map(() => 34)] },
    { nama: nama.perGuru || "Per Guru", baris: lembarGuru, lebar: [22, 8, 9, 9, ...matriks.hari.map(() => 34)] },
    { nama: nama.penempatan || "Penempatan", baris: lembarPenempatan, lebar: [12, 12, 9, 9, 9, 22, 26, 22, 14, 16, 9] },
  ];
  const enkoder = new TextEncoder();
  const namaAman = (n) => String(n).replace(/[\\/?*[\]:]/g, " ").slice(0, 31) || "Sheet";
  const berkas = [
    { nama: "[Content_Types].xml", isi: enkoder.encode(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>${lembar.map((_, i) => `<Override PartName="/xl/worksheets/sheet${i + 1}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>`).join("")}</Types>`) },
    { nama: "_rels/.rels", isi: enkoder.encode(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>`) },
    { nama: "xl/workbook.xml", isi: enkoder.encode(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>${lembar.map((l, i) => `<sheet name="${lolosXml(namaAman(l.nama))}" sheetId="${i + 1}" r:id="rId${i + 1}"/>`).join("")}</sheets></workbook>`) },
    { nama: "xl/_rels/workbook.xml.rels", isi: enkoder.encode(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${lembar.map((_, i) => `<Relationship Id="rId${i + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet${i + 1}.xml"/>`).join("")}<Relationship Id="rId${lembar.length + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>`) },
    { nama: "xl/styles.xml", isi: enkoder.encode(stylesXml(PALET_MAPEL)) },
    ...lembar.map((l, i) => ({ nama: `xl/worksheets/sheet${i + 1}.xml`, isi: enkoder.encode(lembarXml(l.baris, l.lebar, l.opsi || {})) })),
  ];
  return zipSimpan(berkas);
}

// PDF minimal tanpa library: Helvetica bawaan, tabel bergaris,
// kop judul, meta revisi/hash, footer nomor halaman. Hitam-putih
// hemat tinta adalah bawaan; warna hanya header tabel.
// EN: Minimal PDF without a library: built-in Helvetica, ruled table, title header, revision/hash meta, page-number footer. Ink-saving black-and-white is the default; colour only tints the table header.
export const UKURAN_KERTAS = {
  A4: [595.28, 841.89],
  F4: [609.45, 935.43],
};

const lolosPdf = (teks) => String(teks ?? "")
  .replace(/[^\x20-\x7E\xA0-\xFF]/g, "?")
  .replaceAll("\\", "\\\\").replaceAll("(", "\\(").replaceAll(")", "\\)");

function bungkusTeks(teks, maksKarakter) {
  const kata = String(teks ?? "").split(/\s+/).filter(Boolean);
  const baris = [];
  let kini = "";
  for (const k of kata) {
    if (kini && (kini + " " + k).length > maksKarakter) { baris.push(kini); kini = k; }
    else kini = kini ? kini + " " + k : k;
    while (kini.length > maksKarakter) { baris.push(kini.slice(0, maksKarakter)); kini = kini.slice(maksKarakter); }
  }
  if (kini) baris.push(kini);
  return baris.length ? baris : [""];
}

function rakitPdf(aliran, W, H) {
  const objek = [];
  const tambah = (isi) => { objek.push(isi); return objek.length; };
  const idKatalog = tambah("");
  const idHalamanInduk = tambah("");
  const idFont = tambah("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
  const idFontTebal = tambah("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>");
  const idHalaman = aliran.map((isi) => {
    const idIsi = tambah(`<< /Length ${isi.length} >>\nstream\n${isi}\nendstream`);
    return tambah(`<< /Type /Page /Parent ${idHalamanInduk} 0 R /MediaBox [0 0 ${W.toFixed(2)} ${H.toFixed(2)}] /Resources << /Font << /F1 ${idFont} 0 R /F2 ${idFontTebal} 0 R >> >> /Contents ${idIsi} 0 R >>`);
  });
  objek[idKatalog - 1] = `<< /Type /Catalog /Pages ${idHalamanInduk} 0 R >>`;
  objek[idHalamanInduk - 1] = `<< /Type /Pages /Kids [${idHalaman.map((id) => `${id} 0 R`).join(" ")}] /Count ${idHalaman.length} >>`;
  let pdf = "%PDF-1.4\n";
  const offset = [];
  objek.forEach((isi, i) => {
    offset.push(pdf.length);
    pdf += `${i + 1} 0 obj\n${isi}\nendobj\n`;
  });
  const awalXref = pdf.length;
  pdf += `xref\n0 ${objek.length + 1}\n0000000000 65535 f \n`;
  for (const o of offset) pdf += `${String(o).padStart(10, "0")} 00000 n \n`;
  pdf += `trailer\n<< /Size ${objek.length + 1} /Root ${idKatalog} 0 R >>\nstartxref\n${awalXref}\n%%EOF\n`;
  return new TextEncoder().encode(pdf);
}

/// PDF tabel jadwal per kelompok mengikuti format contoh: kop,
/// dua hari per halaman landscape, band KELAS, ALOKASI WAKTU,
/// apel/istirahat, blok digabung, warna mapel, sel kosong teal.
/// EN: Participant-group timetable PDF in the example format: header, two days per landscape page, class bands, time allocation, assembly/break rows, merged blocks, subject colours, teal empty cells.
function pdfMatriksKelompok(data, penempatan, opsi = {}) {
  const mk = matriksKelompok(data, penempatan, opsi);
  const [lebarKertas, tinggiKertas] = UKURAN_KERTAS[opsi.kertas] || UKURAN_KERTAS.A4;
  const W = tinggiKertas;
  const H = lebarKertas;
  const margin = 24;
  const hitamPutih = opsi.hitamPutih === true;
  const indeksMapel = new Map((data.mapel || []).map((m, i) => [m.id, i % PALET_MAPEL.length]));
  const warnaHex = (hex) => {
    const n = parseInt(hex, 16);
    return `${((n >> 16) & 255) / 255} ${((n >> 8) & 255) / 255} ${(n & 255) / 255} rg`;
  };
  const perHari = [];
  const petaHari = new Map();
  for (const b of mk.baris) {
    if (!petaHari.has(b.hari_id)) {
      const h = { nama: b.hari, baris: [] };
      petaHari.set(b.hari_id, h);
      perHari.push(h);
    }
    petaHari.get(b.hari_id).baris.push(b);
  }
  const halamanHari = [];
  for (let i = 0; i < perHari.length; i += 2) halamanHari.push(perHari.slice(i, i + 2));
  if (!halamanHari.length) halamanHari.push([]);
  const aliran = halamanHari.map((daftarHari, indeksHalaman) => {
    const perintah = [];
    const tulis = (x, y, ukuran, isi, tebal = false, putih = false) =>
      perintah.push(`${putih ? "1 g" : "0 g"} BT /${tebal ? "F2" : "F1"} ${ukuran} Tf ${x.toFixed(1)} ${(H - y).toFixed(1)} Td (${lolosPdf(isi)}) Tj ET 0 g`);
    const kotak = (x, y, w, h, isiWarna) => {
      if (isiWarna) perintah.push(`${isiWarna} ${x.toFixed(1)} ${(H - y - h).toFixed(1)} ${w.toFixed(1)} ${h.toFixed(1)} re f 0 g`);
      perintah.push(`0.5 w 0 G ${x.toFixed(1)} ${(H - y - h).toFixed(1)} ${w.toFixed(1)} ${h.toFixed(1)} re S`);
    };
    const teksTengah = (x, y, w, ukuran, isi, tebal = false, putih = false) => {
      const lebarTeks = String(isi).length * ukuran * 0.55;
      tulis(x + Math.max(2, (w - lebarTeks) / 2), y, ukuran, isi, tebal, putih);
    };
    // Kop kanan atas seperti contoh.
    const judul = opsi.judulDokumen || opsi.judul || "JADWAL PELAJARAN";
    teksTengah(W - margin - 320, margin + 12, 320, 14, judul, true);
    if (opsi.subjudulDokumen) teksTengah(W - margin - 320, margin + 25, 320, 9.5, opsi.subjudulDokumen, true);
    if (opsi.meta) tulis(margin, margin + 12, 7.5, opsi.meta);
    const lebarTabel = W - margin * 2;
    const kolomHari = 26;
    const kolomJam = 24;
    const kolomWaktu = 62;
    const kolomPeserta = mk.peserta.length
      ? (lebarTabel - kolomHari - kolomJam - kolomWaktu) / mk.peserta.length
      : 0;
    const xPeserta = margin + kolomHari + kolomJam + kolomWaktu;
    let y = margin + 36;
    const tinggiBlokHari = (H - margin - 14 - y) / Math.max(1, daftarHari.length);
    for (const hari of daftarHari) {
      const yAwalHari = y;
      // Header band
      kotak(margin, y, kolomHari, 28, hitamPutih ? "0.85 g" : warnaHex("0F2942"));
      teksTengah(margin, y + 12, kolomHari, 6, opsi.teksHari || "HARI", true, !hitamPutih);
      kotak(margin + kolomHari, y, kolomJam + kolomWaktu, 14, hitamPutih ? "0.85 g" : warnaHex("0F2942"));
      teksTengah(margin + kolomHari, y + 10, kolomJam + kolomWaktu, 6.5, opsi.teksAlokasiWaktu || "ALOKASI WAKTU", true, !hitamPutih);
      let x = xPeserta;
      for (const g of mk.grup) {
        kotak(x, y, kolomPeserta * g.jumlah, 14, hitamPutih ? "0.85 g" : warnaHex("0F2942"));
        teksTengah(x, y + 10, kolomPeserta * g.jumlah, 8, g.nama, true, !hitamPutih);
        x += kolomPeserta * g.jumlah;
      }
      y += 14;
      kotak(margin + kolomHari, y, kolomJam, 14, hitamPutih ? "0.9 g" : warnaHex("0F2942"));
      teksTengah(margin + kolomHari, y + 10, kolomJam, 6, opsi.teksJamKe || "JAM", true, !hitamPutih);
      kotak(margin + kolomHari + kolomJam, y, kolomWaktu, 14, hitamPutih ? "0.9 g" : warnaHex("0F2942"));
      teksTengah(margin + kolomHari + kolomJam, y + 10, kolomWaktu, 6, opsi.teksWaktu || "WAKTU", true, !hitamPutih);
      mk.peserta.forEach((p, i) => {
        const xp = xPeserta + i * kolomPeserta;
        kotak(xp, y, kolomPeserta, 14, hitamPutih ? "0.9 g" : warnaHex("0F2942"));
        const barisNama = bungkusTeks(p.nama, Math.max(6, Math.floor(kolomPeserta / 3.2))).slice(0, 2);
        barisNama.forEach((bn, j) =>
          teksTengah(xp, y + 6.5 + j * 5.5, kolomPeserta, 5.5, bn, true, !hitamPutih));
      });
      y += 14;
      const jumlahBaris = hari.baris.length + 2; // apel pagi + siang
      const tinggiBaris = Math.max(11, (tinggiBlokHari - 28) / Math.max(1, jumlahBaris));
      const barisBand = (labelBand, warna) => {
        kotak(margin + kolomHari, y, kolomJam + kolomWaktu, tinggiBaris, null);
        kotak(xPeserta, y, lebarTabel - kolomHari - kolomJam - kolomWaktu, tinggiBaris,
          hitamPutih ? "0.93 g" : warna);
        teksTengah(xPeserta, y + tinggiBaris - 3, lebarTabel - kolomHari - kolomJam - kolomWaktu, 6.5, labelBand, true);
        y += tinggiBaris;
      };
      barisBand(opsi.teksApelPagi || "GEMBA / APEL PAGI", warnaHex("FFF3C4"));
      const ySlotAwal = y;
      hari.baris.forEach((b, r) => {
        const yBaris = ySlotAwal + r * tinggiBaris;
        kotak(margin + kolomHari, yBaris, kolomJam, tinggiBaris, null);
        teksTengah(margin + kolomHari, yBaris + tinggiBaris - 3, kolomJam, 6.5,
          b.jenis === "istirahat" ? "-" : String(b.urutan), true);
        kotak(margin + kolomHari + kolomJam, yBaris, kolomWaktu, tinggiBaris, null);
        teksTengah(margin + kolomHari + kolomJam, yBaris + tinggiBaris - 3, kolomWaktu, 6,
          `${b.mulai}-${b.selesai}`);
        if (b.jenis === "istirahat") {
          kotak(xPeserta, yBaris, lebarTabel - kolomHari - kolomJam - kolomWaktu, tinggiBaris,
            hitamPutih ? "0.85 g" : warnaHex("9CA3AF"));
          teksTengah(xPeserta, yBaris + tinggiBaris - 3,
            lebarTabel - kolomHari - kolomJam - kolomWaktu, 6.5,
            opsi.teksIstirahat || "ISTIRAHAT", true);
          return;
        }
        b.sel.forEach((s, c) => {
          if (s.lanjutan) return; // sudah digambar sebagai blok gabung
          const xp = xPeserta + c * kolomPeserta;
          const tinggiSel = tinggiBaris * (s.panjang || 1);
          const warna = !s.mapel_id
            ? (hitamPutih ? null : warnaHex("0E8AA8"))
            : hitamPutih ? null : warnaHex(PALET_MAPEL[indeksMapel.get(s.mapel_id) ?? 0]);
          kotak(xp, yBaris, kolomPeserta, tinggiSel, warna);
          if (s.teks) {
            const maksKarakter = Math.max(7, Math.floor(kolomPeserta / 3.1));
            bungkusTeks(s.teks, maksKarakter)
              .slice(0, Math.max(1, Math.floor(tinggiSel / 7)))
              .forEach((teksBaris, j) =>
                teksTengah(xp, yBaris + 8 + j * 7, kolomPeserta, 5.8, teksBaris, j === 0));
          }
        });
      });
      y = ySlotAwal + hari.baris.length * tinggiBaris;
      barisBand(opsi.teksApelSiang || "GEMBA / APEL SIANG", warnaHex("FFF3C4"));
      // Nama hari vertikal di kolom pertama.
      kotak(margin, yAwalHari + 28, kolomHari, y - yAwalHari - 28,
        hitamPutih ? "0.85 g" : warnaHex("0F2942"));
      const namaHari = hari.nama.toUpperCase();
      perintah.push(`${hitamPutih ? "0 g" : "1 g"} BT /F2 11 Tf 0 1 -1 0 ${(margin + 17).toFixed(1)} ${(H - (yAwalHari + y) / 2 + namaHari.length * 3.4).toFixed(1)} Tm (${lolosPdf(namaHari)}) Tj ET 0 g`);
      y = yAwalHari + tinggiBlokHari;
    }
    const teks = opsi.teks || {};
    tulis(W - margin - 70, H - margin + 10, 8, `${teks.halaman || "Page"} ${indeksHalaman + 1} / ${halamanHari.length}`);
    tulis(margin, H - margin + 10, 8, "725Bells");
    return perintah.join("\n");
  });
  return rakitPdf(aliran, W, H);
}

/// PDF jadwal dari halaman cetak yang sama dengan pratinjau.
/// opsi: kertas "A4"|"F4", orientasi "landscape"|"portrait",
/// hitamPutih (bawaan true), judul, meta, parsial, teks{halaman,parsial,jam}.
/// EN: Timetable PDF from the same print pages as the preview. Options: paper, orientation, black-and-white (default), title, meta, partial flag, and footer/header labels.
export function pdfJadwal(data, penempatan, opsi = {}) {
  if (opsi.mode === "matriks-kelompok") return pdfMatriksKelompok(data, penempatan, opsi);
  const halaman = halamanCetak(data, penempatan, opsi);
  const [lebarKertas, tinggiKertas] = UKURAN_KERTAS[opsi.kertas] || UKURAN_KERTAS.A4;
  const landscape = opsi.orientasi !== "portrait";
  const W = landscape ? tinggiKertas : lebarKertas;
  const H = landscape ? lebarKertas : tinggiKertas;
  const margin = 36;
  const hitamPutih = opsi.hitamPutih !== false;
  const teks = opsi.teks || {};
  const aliran = halaman.map((hal, indeksHalaman) => {
    const perintah = [];
    const tulis = (x, y, ukuran, isi, tebal = false) =>
      perintah.push(`BT /${tebal ? "F2" : "F1"} ${ukuran} Tf ${x.toFixed(1)} ${(H - y).toFixed(1)} Td (${lolosPdf(isi)}) Tj ET`);
    const kotak = (x, y, w, h, isiWarna) => {
      if (isiWarna) perintah.push(`${isiWarna} ${x.toFixed(1)} ${(H - y - h).toFixed(1)} ${w.toFixed(1)} ${h.toFixed(1)} re f 0 g`);
      perintah.push(`0.6 w 0 G ${x.toFixed(1)} ${(H - y - h).toFixed(1)} ${w.toFixed(1)} ${h.toFixed(1)} re S`);
    };
    let y = margin;
    tulis(margin, y + 14, 15, opsi.judul || "725Bells", true);
    y += 22;
    if (hal.judul && hal.judul !== opsi.judul) { tulis(margin, y + 11, 11, hal.judul, true); y += 16; }
    if (opsi.meta) { tulis(margin, y + 9, 8.5, opsi.meta); y += 13; }
    if (opsi.parsial) {
      kotak(margin, y, W - margin * 2, 18, hitamPutih ? null : "0.98 0.85 0.85 rg");
      tulis(margin + 6, y + 12.5, 9, teks.parsial || "Partial placement (diagnosis), not a finished timetable.", true);
      y += 24;
    }
    const kolomJam = 74;
    const kolomHari = hal.hari.length ? (W - margin * 2 - kolomJam) / hal.hari.length : 0;
    const maksKarakter = Math.max(8, Math.floor(kolomHari / 4.4));
    const gambarBaris = (sel, tinggi, tebal, warna) => {
      let x = margin;
      sel.forEach((isi, i) => {
        const w = i === 0 ? kolomJam : kolomHari;
        kotak(x, y, w, tinggi, warna);
        bungkusTeks(isi, i === 0 ? 16 : maksKarakter).slice(0, Math.max(1, Math.floor(tinggi / 10)))
          .forEach((b, j) => tulis(x + 4, y + 11 + j * 10, 8, b, tebal));
        x += w;
      });
      y += tinggi;
    };
    gambarBaris([teks.jam || "Time", ...hal.hari.map((h) => h.nama)],
      20, true, hitamPutih ? "0.92 g" : "0.85 0.90 0.96 rg");
    for (const b of hal.baris) {
      const isiSel = [`${b.jenis === "istirahat" ? "-" : b.urutan} ${b.mulai}-${b.selesai}`, ...b.sel];
      const jumlahBaris = Math.max(1, ...isiSel.slice(1).map((s) => bungkusTeks(s, maksKarakter).length));
      const tinggi = Math.min(64, Math.max(16, jumlahBaris * 10 + 6));
      if (y + tinggi > H - margin - 14) break;
      gambarBaris(isiSel, tinggi, false, b.jenis === "istirahat" ? "0.96 g" : null);
    }
    const footer = `${teks.halaman || "Page"} ${indeksHalaman + 1} / ${halaman.length}`;
    tulis(W - margin - footer.length * 4.6, H - margin + 12, 8.5, footer);
    tulis(margin, H - margin + 12, 8.5, "725Bells");
    return perintah.join("\n");
  });
  const objek = [];
  const tambah = (isi) => { objek.push(isi); return objek.length; };
  const idKatalog = tambah("");
  const idHalamanInduk = tambah("");
  const idFont = tambah("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
  const idFontTebal = tambah("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>");
  const idHalaman = aliran.map((isi) => {
    const idIsi = tambah(`<< /Length ${isi.length} >>\nstream\n${isi}\nendstream`);
    return tambah(`<< /Type /Page /Parent ${idHalamanInduk} 0 R /MediaBox [0 0 ${W.toFixed(2)} ${H.toFixed(2)}] /Resources << /Font << /F1 ${idFont} 0 R /F2 ${idFontTebal} 0 R >> >> /Contents ${idIsi} 0 R >>`);
  });
  objek[idKatalog - 1] = `<< /Type /Catalog /Pages ${idHalamanInduk} 0 R >>`;
  objek[idHalamanInduk - 1] = `<< /Type /Pages /Kids [${idHalaman.map((id) => `${id} 0 R`).join(" ")}] /Count ${idHalaman.length} >>`;
  let pdf = "%PDF-1.4\n";
  const offset = [];
  objek.forEach((isi, i) => {
    offset.push(pdf.length);
    pdf += `${i + 1} 0 obj\n${isi}\nendobj\n`;
  });
  const awalXref = pdf.length;
  pdf += `xref\n0 ${objek.length + 1}\n0000000000 65535 f \n`;
  for (const o of offset) pdf += `${String(o).padStart(10, "0")} 00000 n \n`;
  pdf += `trailer\n<< /Size ${objek.length + 1} /Root ${idKatalog} 0 R >>\nstartxref\n${awalXref}\n%%EOF\n`;
  return new TextEncoder().encode(pdf);
}

// --- Fase 6: backend + login token + sinkron server --------------------------
//
// Profil server diatur pengguna; tidak ada alamat atau kredensial
// tertanam. Token hanya hidup di memori pemanggil dan dikirim sebagai
// header Authorization ke alamat HTTPS yang sudah dikonfirmasi.
// EN: Phase 6 backend: the server profile is user-configured; no embedded address or credentials. The token lives only in caller memory and is sent as an Authorization header to the confirmed HTTPS address.

/// Klien layanan dokumen: health/version publik, dokumen wajib token.
/// fetchImpl disuntikkan agar teruji tanpa jaringan.
/// EN: Document-service client: public health/version, token-required documents. fetchImpl is injected so it is testable without a network.
export function klienServer({ alamat, token = "", fetchImpl = fetch } = {}) {
  const dasar = String(alamat || "").replace(/\/+$/, "");
  const nilai = nilaiAlamatServer(dasar);
  if (!nilai.diterima) throw new Error(nilai.galat?.[0] || "profil.alamatTidakSah");
  async function panggil(jalur, opsi = {}) {
    const respons = await fetchImpl(dasar + jalur, {
      ...opsi,
      headers: {
        "content-type": "application/json",
        ...(token ? { authorization: `Bearer ${token}` } : {}),
        ...(opsi.headers || {}),
      },
    });
    let isi = null;
    try { isi = await respons.json(); } catch { /* badan kosong / empty body */ }
    if (!respons.ok) {
      const galat = new Error(isi?.error || `HTTP ${respons.status}`);
      galat.status = respons.status;
      galat.isi = isi;
      throw galat;
    }
    return isi;
  }
  return {
    alamat: dasar,
    health: () => panggil("/health"),
    version: () => panggil("/version"),
    daftarDokumen: () => panggil("/documents"),
    muatDokumen: (id) => panggil(`/documents/${encodeURIComponent(id)}`),
    buatDokumen: (id, judul, konten) => panggil("/documents", {
      method: "POST", body: JSON.stringify({ id, title: judul, content: konten }),
    }),
    simpanDokumen: (id, judul, konten, revisiDasar) => panggil(
      `/documents/${encodeURIComponent(id)}`, {
        method: "PUT",
        body: JSON.stringify({ title: judul, content: konten, base_revision: revisiDasar }),
      }),
    revisiDokumen: (id) => panggil(`/documents/${encodeURIComponent(id)}/revisions`),
  };
}

/// Rencana sinkron tiga arah atas revisi/hash: sama, unggah, unduh,
/// atau konflik berhenti untuk manusia. Tidak pernah menimpa diam-diam.
/// EN: Three-way sync plan over revision/hash: same, upload, download, or conflict stopping for a human. Never overwrites silently.
export function rencanaSinkronServer({ dasar, lokal, jauh }) {
  if (!jauh) return { aksi: "buat-baru" };
  if (lokal.hash === jauh.hash) return { aksi: "sama" };
  if (dasar && lokal.hash === dasar.hash && jauh.revisi !== dasar.revisi) {
    return { aksi: "unduh", revisiJauh: jauh.revisi };
  }
  if (dasar && jauh.hash === dasar.hash && lokal.hash !== dasar.hash) {
    return { aksi: "unggah", revisiDasar: jauh.revisi };
  }
  if (!dasar) return { aksi: "konflik", sebab: "tanpa-dasar" };
  return { aksi: "konflik", sebab: "dua-sisi-berubah" };
}

// --- Fase 7: sinkron Excel/Google Sheets cermin ------------------------------
//
// Sheets adalah cermin, bukan sumber kebenaran kedua: keluar sebagai
// matriks dari proyeksi yang sama, masuk hanya lewat unduh → diff →
// persetujuan manusia. OAuth PKCE scope drive.file; client ID milik
// pengguna, tidak ada kredensial tertanam.
// EN: Phase 7 Excel/Google Sheets mirror: Sheets is a mirror, not a second source of truth. Out as a matrix from the same projection; in only via download, diff, human approval. OAuth PKCE with drive.file scope; the client ID is the user's, nothing embedded.

export const SCOPE_SHEETS = "https://www.googleapis.com/auth/drive.file";

/// Pasangan PKCE S256 dari verifier acak pemanggil (crypto platform).
/// EN: S256 PKCE pair from a caller-supplied random verifier (platform crypto).
export function pasanganPkce(verifier) {
  const byte = new TextEncoder().encode(verifier);
  let biner = "";
  // sha256Hex mengembalikan hex; ubah ke base64url untuk challenge.
  // EN: sha256Hex returns hex; convert to base64url for the challenge.
  const hex = sha256Hex(verifier);
  for (let i = 0; i < hex.length; i += 2) biner += String.fromCharCode(parseInt(hex.slice(i, i + 2), 16));
  const challenge = btoa(biner).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
  return { verifier, challenge, metode: "S256", panjangVerifier: byte.length };
}

/// URL otorisasi OAuth PKCE; berhenti di sini sampai pemilik akun
/// menyetujui di layar Google. Tidak ada token yang diminta diam-diam.
/// EN: OAuth PKCE authorization URL; stops here until the account owner approves on Google's screen. No token is requested silently.
export function urlOtorisasiSheets({ clientId, redirectUri, challenge, state }) {
  if (!clientId) throw new Error("sheets.clientIdPerlu");
  const parameter = new URLSearchParams({
    client_id: clientId,
    redirect_uri: redirectUri,
    response_type: "code",
    scope: SCOPE_SHEETS,
    code_challenge: challenge,
    code_challenge_method: "S256",
    state: state || "",
    access_type: "offline",
    prompt: "consent",
  });
  return `https://accounts.google.com/o/oauth2/v2/auth?${parameter}`;
}

/// Payload values Sheets dari matriks jadwal (cermin keluar).
/// EN: Sheets values payload from the timetable matrix (outbound mirror).
export function payloadCerminSheets(data, penempatan, opsi = {}) {
  const matriks = matriksJadwal(data, penempatan, opsi);
  return {
    range: opsi.range || "A1",
    majorDimension: "ROWS",
    values: [
      ["urutan", "mulai", "selesai", "jenis", ...matriks.hari.map((h) => h.nama)],
      ...matriks.baris.map((b) => [String(b.urutan), b.mulai, b.selesai, b.jenis, ...b.sel]),
    ],
  };
}

/// Diff cermin masuk: baris lokal vs baris unduhan, kunci urutan+jenis.
/// Konflik = sel sama-sama berubah dari dasar; berhenti untuk manusia.
/// EN: Inbound mirror diff: local rows vs downloaded rows keyed by order+kind. A conflict is a cell changed on both sides from the base; it stops for a human.
export function diffCerminMatriks(dasar, lokal, jauh) {
  const peta = (baris) => new Map(baris.map((b) => [`${b[0]}|${b[3]}`, b]));
  const [pDasar, pLokal, pJauh] = [peta(dasar), peta(lokal), peta(jauh)];
  const hasil = { sama: 0, hanyaLokal: [], hanyaJauh: [], konflik: [] };
  for (const kunci of new Set([...pLokal.keys(), ...pJauh.keys()])) {
    const [b, l, j] = [pDasar.get(kunci), pLokal.get(kunci), pJauh.get(kunci)];
    if (JSON.stringify(l) === JSON.stringify(j)) { hasil.sama++; continue; }
    if (JSON.stringify(l) === JSON.stringify(b)) hasil.hanyaJauh.push(kunci);
    else if (JSON.stringify(j) === JSON.stringify(b)) hasil.hanyaLokal.push(kunci);
    else hasil.konflik.push(kunci);
  }
  hasil.amanDiterapkan = hasil.konflik.length === 0;
  return hasil;
}
