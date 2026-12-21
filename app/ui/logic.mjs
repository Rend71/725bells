// Logika murni antarmuka 725Bells: tanpa DOM, diuji dengan node --test.
// Semantik bentrok peserta meniru bells725-core (model.rs): kelompok
// berjenis sama adalah partisi saling lepas; kelompok beda jenis yang
// berbagi rombel asal bentrok; rombel bentrok dengan kelompok asalnya.

export function petaId(daftar) {
  return new Map((daftar || []).map((x) => [x.id, x]));
}

export function hariTerurut(data) {
  return [...(data.hari || [])].sort((a, b) => a.urutan - b.urutan);
}

export function slotHari(data, hariId) {
  return (data.slot || [])
    .filter((s) => s.hari_id === hariId)
    .sort((a, b) => a.urutan - b.urutan);
}

export function rombelAsal(data, pesertaId) {
  if ((data.rombel || []).some((r) => r.id === pesertaId)) return [pesertaId];
  const kelompok = (data.kelompok || []).find((k) => k.id === pesertaId);
  return kelompok ? [...kelompok.rombel_ids] : [];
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

function irisan(a, b) {
  const set = new Set(b);
  return a.filter((x) => set.has(x));
}

/// Deteksi bentrok antarpenempatan: guru, peserta, dan ruang pada slot
/// yang beririsan. Mengembalikan daftar {indeks:[i,j], jenis, pesan}.
export function deteksiBentrok(data, penempatan) {
  const hasil = [];
  const namaGuru = petaId(data.guru);
  const namaRuang = petaId(data.ruang);
  for (let i = 0; i < penempatan.length; i++) {
    for (let j = i + 1; j < penempatan.length; j++) {
      const a = penempatan[i];
      const b = penempatan[j];
      if (irisan(a.slot_ids, b.slot_ids).length === 0) continue;
      const guruSama = irisan(a.guru_ids, b.guru_ids);
      if (guruSama.length) {
        hasil.push({
          indeks: [i, j],
          jenis: "guru",
          kode: "bentrok.guru",
          parameter: { nama: guruSama.map((g) => namaGuru.get(g)?.nama || g).join(", ") },
          pesan: `Bentrok guru ${guruSama.map((g) => namaGuru.get(g)?.nama || g).join(", ")}`,
        });
      }
      if (pesertaBentrok(data, a.peserta, b.peserta)) {
        hasil.push({
          indeks: [i, j],
          jenis: "peserta",
          kode: "bentrok.peserta",
          parameter: { a: a.peserta.join("+"), b: b.peserta.join("+") },
          pesan: `Bentrok peserta ${a.peserta.join("+")} × ${b.peserta.join("+")}`,
        });
      }
      if (a.ruang_id && a.ruang_id === b.ruang_id) {
        hasil.push({
          indeks: [i, j],
          jenis: "ruang",
          kode: "bentrok.ruang",
          parameter: { nama: namaRuang.get(a.ruang_id)?.nama || a.ruang_id },
          pesan: `Bentrok ruang ${namaRuang.get(a.ruang_id)?.nama || a.ruang_id}`,
        });
      }
    }
  }
  return hasil;
}

export function indeksBentrok(bentrok) {
  const set = new Set();
  for (const b of bentrok) for (const i of b.indeks) set.add(i);
  return set;
}

/// Rencanakan pemindahan satu kartu ke hari/urutan mulai baru.
/// Blok tidak boleh melintasi istirahat atau keluar hari; penolakan
/// dikembalikan sebagai {ok:false, alasan} agar antarmuka jujur.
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
