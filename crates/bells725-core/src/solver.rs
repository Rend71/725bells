//! Deterministic solver: backtracking with most-constrained units
//! first, candidates ordered by soft violations, and simple forward
//! checking.
//!
//! Deterministic means the same data always yields the same
//! placements: every ordering has a fixed tie-breaking key and there
//! is no randomness. Failure is reported honestly together with the
//! rejection reasons that appeared most often at the deepest depth
//! reached. Status values (`berhasil`, `gagal`, …) are serialized
//! names and stay Indonesian; reasons and violation messages are
//! bilingual, English first, then Indonesian.
//!
//! ID: Solver deterministik dengan backtracking dan forward checking.

use crate::model::*;
use crate::validasi::{ada_galat, validasi, Masalah, Tingkat};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Cooperative cancellation token: the interface holds a copy and can
/// ask the solver to stop from another thread. The solver checks it
/// periodically during the search; stopping yields the `Dibatalkan`
/// status and partial placements labelled as diagnosis, not a
/// finished timetable.
#[derive(Clone, Debug, Default)]
pub struct TokenBatal {
    bendera: Arc<AtomicBool>,
}

impl TokenBatal {
    pub fn baru() -> Self {
        TokenBatal::default()
    }
    pub fn batalkan(&self) {
        self.bendera.store(true, Ordering::Relaxed);
    }
    pub fn dibatalkan(&self) -> bool {
        self.bendera.load(Ordering::Relaxed)
    }
}

#[derive(Clone, Debug)]
pub struct KonfigurasiSolver {
    /// Search node limit; exceeding it yields the BatasNode status,
    /// not a claim that a timetable is impossible.
    pub batas_node: u64,
    /// Wall-clock search time limit. `None` means no time limit (only
    /// the node limit and cancellation stop the search). An interactive
    /// interface should always set it.
    pub batas_waktu: Option<Duration>,
    /// The caller's cancellation token, when present.
    pub token_batal: Option<TokenBatal>,
    /// Progress callback called every this many nodes (0 = start/end only).
    pub interval_progres: u64,
    /// Locked placements (Phase 2 cell locks): a named unit may only
    /// land exactly at this position/room. A lock that does not match
    /// an allocation unit is an honest error, not ignored.
    pub penempatan_terkunci: Vec<Penempatan>,
}

impl Default for KonfigurasiSolver {
    fn default() -> Self {
        KonfigurasiSolver {
            batas_node: 200_000,
            batas_waktu: None,
            token_batal: None,
            interval_progres: 1_000,
            penempatan_terkunci: Vec::new(),
        }
    }
}

/// Search-progress snapshot for the interface. `kedalaman` is the
/// units currently placed on the present search path; `terdalam` is
/// the deepest partial placement ever reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgresSolver {
    pub node: u64,
    pub backtrack: u64,
    pub total_unit: usize,
    pub kedalaman: usize,
    pub terdalam: usize,
    pub berlalu: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusHasil {
    Berhasil,
    /// Proven: no placement satisfies every hard rule (within the
    /// search space the model defines).
    Gagal,
    /// The search was stopped by the node limit; not yet proven impossible.
    BatasNode,
    /// The search was stopped by the time limit; not yet proven impossible.
    BatasWaktu,
    /// The search was cancelled by the caller; not yet proven impossible.
    Dibatalkan,
}

impl StatusHasil {
    pub fn as_str(&self) -> &'static str {
        match self {
            StatusHasil::Berhasil => "berhasil",
            StatusHasil::Gagal => "gagal",
            StatusHasil::BatasNode => "batas_node",
            StatusHasil::BatasWaktu => "batas_waktu",
            StatusHasil::Dibatalkan => "dibatalkan",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pelanggaran {
    pub aturan_id: Id,
    pub bobot: u32,
    pub pesan: String,
}

#[derive(Clone, Debug)]
pub struct Hasil {
    pub status: StatusHasil,
    /// Complete placements on success; the deepest partial placements
    /// on failure/stop (for diagnosis, not a finished timetable).
    pub penempatan: Vec<Penempatan>,
    /// `true` when the placements are not a complete finished
    /// timetable. The interface must label them diagnosis/partial and
    /// must not display them as a final timetable.
    pub penempatan_parsial: bool,
    pub pelanggaran_lunak: Vec<Pelanggaran>,
    pub total_bobot_lunak: u32,
    pub node: u64,
    pub backtrack: u64,
    pub alasan_gagal: Vec<String>,
    pub masalah_validasi: Vec<Masalah>,
}

#[derive(Clone, Debug)]
struct Unit {
    alokasi_idx: usize,
    peserta: Vec<Id>,
    sesi_ke: u32,
    panjang: u32,
}

#[derive(Clone, Debug)]
struct Kandidat {
    hari_id: Id,
    hari_urutan: u32,
    slot_mulai_id: Id,
    slot_ids: Vec<Id>,
    urutan_mulai: u32,
    urutan_selesai: u32,
    ruang_id: Option<Id>,
}

fn kembangkan_unit(data: &Data) -> Vec<Unit> {
    let mut units = Vec::new();
    for (idx, a) in data.alokasi.iter().enumerate() {
        match a.mode {
            ModeAlokasi::Gabungan => {
                for (sesi_ke, panjang) in a.panjang_sesi().into_iter().enumerate() {
                    units.push(Unit {
                        alokasi_idx: idx,
                        peserta: a.peserta.clone(),
                        sesi_ke: sesi_ke as u32,
                        panjang,
                    });
                }
            }
            ModeAlokasi::Terpisah => {
                for peserta in &a.peserta {
                    for (sesi_ke, panjang) in a.panjang_sesi().into_iter().enumerate() {
                        units.push(Unit {
                            alokasi_idx: idx,
                            peserta: vec![peserta.clone()],
                            sesi_ke: sesi_ke as u32,
                            panjang,
                        });
                    }
                }
            }
        }
    }
    units
}

fn kandidat_unit(data: &Data, unit: &Unit) -> Vec<Kandidat> {
    let alokasi = &data.alokasi[unit.alokasi_idx];
    let ruang_pilihan: Vec<Option<Id>> = if alokasi.ruang_ids.is_empty() {
        vec![None]
    } else {
        alokasi.ruang_ids.iter().cloned().map(Some).collect()
    };
    let mut hasil = Vec::new();
    for hari in data.hari_terurut() {
        let slots = data.slot_hari(&hari.id);
        for mulai_idx in 0..slots.len() {
            let mulai = slots[mulai_idx];
            if mulai.jenis != JenisSlot::Belajar {
                continue;
            }
            // Block: consecutive positions, all lesson slots. A break
            // in the middle cuts the run so a block never crosses it.
            let mut slot_ids = Vec::new();
            let mut valid = true;
            for k in 0..unit.panjang {
                match slots.get(mulai_idx + k as usize) {
                    Some(s) if s.jenis == JenisSlot::Belajar && s.urutan == mulai.urutan + k => {
                        slot_ids.push(s.id.clone());
                    }
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
            if !valid {
                continue;
            }
            for ruang_id in &ruang_pilihan {
                hasil.push(Kandidat {
                    hari_id: hari.id.clone(),
                    hari_urutan: hari.urutan,
                    slot_mulai_id: mulai.id.clone(),
                    slot_ids: slot_ids.clone(),
                    urutan_mulai: mulai.urutan,
                    urutan_selesai: mulai.urutan + unit.panjang - 1,
                    ruang_id: ruang_id.clone(),
                });
            }
        }
    }
    hasil
}

fn subjek_cocok(
    data: &Data,
    subjek: &Subjek,
    alokasi: &Alokasi,
    peserta: &[Id],
    ruang_id: &Option<Id>,
) -> bool {
    match subjek {
        Subjek::Guru(id) => alokasi.guru_ids.iter().any(|g| g == id),
        Subjek::Peserta(id) => {
            peserta.iter().any(|p| p == id)
                || data.peserta_bentrok(peserta, std::slice::from_ref(id))
        }
        Subjek::Ruang(id) => ruang_id.as_deref() == Some(id.as_str()),
        Subjek::Mapel(id) => &alokasi.mapel_id == id,
        Subjek::Alokasi(id) => &alokasi.id == id,
    }
}

fn subjek_cocok_penempatan(data: &Data, subjek: &Subjek, p: &Penempatan) -> bool {
    match data.cari_alokasi(&p.alokasi_id) {
        Some(a) => subjek_cocok(data, subjek, a, &p.peserta, &p.ruang_id),
        None => false,
    }
}

fn urutan_penempatan(data: &Data, p: &Penempatan) -> Option<(u32, u32)> {
    let mulai = data.cari_slot(&p.slot_mulai_id)?;
    Some((mulai.urutan, mulai.urutan + p.panjang - 1))
}

/// Hard-rule rejection reasons plus resource conflicts for one
/// candidate. Empty means the candidate may be placed over
/// `terpasang`.
fn alasan_tolak(
    data: &Data,
    unit: &Unit,
    kandidat: &Kandidat,
    terpasang: &[Penempatan],
    tumpang_tindih: &[&Penempatan],
    aturan_keras_relevan: &[usize],
) -> Vec<String> {
    let alokasi = &data.alokasi[unit.alokasi_idx];
    let mut alasan = Vec::new();

    for p in tumpang_tindih {
        for g in &alokasi.guru_ids {
            if p.guru_ids.contains(g) {
                alasan.push(format!("teacher conflict {g} with allocation {0} / bentrok guru {g} dengan alokasi {0}", p.alokasi_id));
            }
        }
        if data.peserta_bentrok(&unit.peserta, &p.peserta) {
            alasan.push(format!(
                "participant conflict {0} with allocation {1} / bentrok peserta {0} dengan alokasi {1}",
                unit.peserta.join("+"),
                p.alokasi_id
            ));
        }
        if let (Some(r), Some(rp)) = (&kandidat.ruang_id, &p.ruang_id) {
            if r == rp {
                alasan.push(format!("room conflict {r} with allocation {0} / bentrok ruang {r} dengan alokasi {0}", p.alokasi_id));
            }
        }
    }

    // Room capacity: hard. An unknown participant count must not be
    // assumed to fit a room with a capacity.
    if let Some(ruang_id) = &kandidat.ruang_id {
        if let Some(ruang) = data.cari_ruang(ruang_id) {
            if let Some(kapasitas) = ruang.kapasitas {
                match data.jumlah_peserta(&unit.peserta) {
                    Some(jumlah) if jumlah > kapasitas => alasan.push(format!(
                        "room {ruang_id} capacity {kapasitas} is exceeded by {jumlah} participants ({0}) / kapasitas ruang {ruang_id} {kapasitas} terlampaui oleh {jumlah} peserta {0}",
                        unit.peserta.join("+")
                    )),
                    None => alasan.push(format!(
                        "participant count for {0} is unknown; room {ruang_id} capacity {kapasitas} cannot be proven to fit / jumlah peserta {0} tidak diketahui; kapasitas ruang {ruang_id} {kapasitas} tidak dapat dibuktikan muat",
                        unit.peserta.join("+")
                    )),
                    _ => {}
                }
            }
        }
    }

    // Dated exceptions: hard, only on a day with a matching date.
    if let Some(tanggal) = data
        .cari_hari(&kandidat.hari_id)
        .and_then(|h| h.tanggal.as_deref())
    {
        for pengecualian in data.pengecualian.iter().filter(|p| p.tanggal == tanggal) {
            let subjek_kena = match &pengecualian.subjek {
                None => true,
                Some(subjek) => {
                    subjek_cocok(data, subjek, alokasi, &unit.peserta, &kandidat.ruang_id)
                }
            };
            let slot_kena = pengecualian.slot_ids.is_empty()
                || pengecualian
                    .slot_ids
                    .iter()
                    .any(|s| kandidat.slot_ids.contains(s));
            if subjek_kena && slot_kena {
                alasan.push(format!(
                    "exception {0} dated {1} ({2}) / pengecualian {0} tanggal {1} ({2})",
                    pengecualian.id,
                    pengecualian.tanggal,
                    pengecualian
                        .subjek
                        .as_ref()
                        .map(|s| s.encode())
                        .unwrap_or_else(|| "all activities / semua kegiatan".into())
                ));
            }
        }
    }

    for &indeks_aturan in aturan_keras_relevan {
        let aturan = &data.aturan[indeks_aturan];
        match &aturan.jenis {
            AturanJenis::Larangan {
                subjek,
                hari_id,
                slot_id,
            } => {
                if subjek_cocok(data, subjek, alokasi, &unit.peserta, &kandidat.ruang_id)
                    && hari_id
                        .as_deref()
                        .map(|h| h == kandidat.hari_id)
                        .unwrap_or(true)
                    && slot_id
                        .as_deref()
                        .map(|s| kandidat.slot_ids.iter().any(|x| x == s))
                        .unwrap_or(true)
                {
                    alasan.push(format!(
                        "rule {0} (ban/larangan {1}) / aturan {0} (larangan {1})",
                        aturan.id,
                        subjek.encode()
                    ));
                }
            }
            AturanJenis::BatasHari { subjek, hari_ids } => {
                if subjek_cocok(data, subjek, alokasi, &unit.peserta, &kandidat.ruang_id)
                    && !hari_ids.contains(&kandidat.hari_id)
                {
                    alasan.push(format!(
                        "rule {0} (day bound/batas_hari {1}) / aturan {0} (batas_hari {1})",
                        aturan.id,
                        subjek.encode()
                    ));
                }
            }
            AturanJenis::BatasJam {
                subjek,
                urutan_min,
                urutan_maks,
            } => {
                if subjek_cocok(data, subjek, alokasi, &unit.peserta, &kandidat.ruang_id)
                    && (urutan_min
                        .map(|m| kandidat.urutan_mulai < m)
                        .unwrap_or(false)
                        || urutan_maks
                            .map(|m| kandidat.urutan_selesai > m)
                            .unwrap_or(false))
                {
                    alasan.push(format!(
                        "rule {0} (time bound/batas_jam {1}) / aturan {0} (batas_jam {1})",
                        aturan.id,
                        subjek.encode()
                    ));
                }
            }
            AturanJenis::Preferensi {
                subjek,
                hari_id,
                slot_id,
            } => {
                if subjek_cocok(data, subjek, alokasi, &unit.peserta, &kandidat.ruang_id)
                    && !(hari_id
                        .as_deref()
                        .map(|h| h == kandidat.hari_id)
                        .unwrap_or(true)
                        && slot_id
                            .as_deref()
                            .map(|s| s == kandidat.slot_mulai_id)
                            .unwrap_or(true))
                {
                    alasan.push(format!(
                        "rule {0} (hard preference/preferensi keras {1}) / aturan {0} (preferensi keras {1})",
                        aturan.id,
                        subjek.encode()
                    ));
                }
            }
            AturanJenis::TidakHariSama { alokasi_ids } => {
                if alokasi_ids.contains(&alokasi.id)
                    && terpasang.iter().any(|p| {
                        alokasi_ids.contains(&p.alokasi_id) && p.hari_id == kandidat.hari_id
                    })
                {
                    alasan.push(format!("rule {0} (not-same-day/tidak_hari_sama) / aturan {0} (tidak_hari_sama)", aturan.id));
                }
            }
            AturanJenis::Berurutan { sebelum, sesudah } => {
                if &alokasi.id == sesudah {
                    if let Some(p) = terpasang
                        .iter()
                        .find(|p| &p.alokasi_id == sebelum && p.sesi_ke == unit.sesi_ke)
                    {
                        let pas = urutan_penempatan(data, p)
                            .map(|(_, selesai)| {
                                p.hari_id == kandidat.hari_id
                                    && selesai + 1 == kandidat.urutan_mulai
                            })
                            .unwrap_or(false);
                        if !pas {
                            alasan.push(format!("rule {0} (consecutive/berurutan) / aturan {0} (berurutan)", aturan.id));
                        }
                    }
                }
                if &alokasi.id == sebelum {
                    if let Some(p) = terpasang
                        .iter()
                        .find(|p| &p.alokasi_id == sesudah && p.sesi_ke == unit.sesi_ke)
                    {
                        let pas = urutan_penempatan(data, p)
                            .map(|(mulai, _)| {
                                p.hari_id == kandidat.hari_id
                                    && kandidat.urutan_selesai + 1 == mulai
                            })
                            .unwrap_or(false);
                        if !pas {
                            alasan.push(format!("rule {0} (consecutive/berurutan) / aturan {0} (berurutan)", aturan.id));
                        }
                    }
                }
            }
            AturanJenis::MulaiBersamaan { alokasi_ids } => {
                if alokasi_ids.contains(&alokasi.id) {
                    let beda = terpasang.iter().any(|p| {
                        alokasi_ids.contains(&p.alokasi_id)
                            && p.alokasi_id != alokasi.id
                            && p.sesi_ke == unit.sesi_ke
                            && (p.hari_id != kandidat.hari_id
                                || p.slot_mulai_id != kandidat.slot_mulai_id)
                    });
                    if beda {
                        alasan.push(format!("rule {0} (start-together/mulai_bersamaan) / aturan {0} (mulai_bersamaan)", aturan.id));
                    }
                }
            }
            AturanJenis::Distribusi {
                alokasi_id,
                maks_jp_per_hari,
            } => {
                if alokasi_id == &alokasi.id {
                    let sudah: u32 = terpasang
                        .iter()
                        .filter(|p| {
                            &p.alokasi_id == alokasi_id
                                && p.peserta == unit.peserta
                                && p.hari_id == kandidat.hari_id
                        })
                        .map(|p| p.panjang)
                        .sum();
                    if sudah + unit.panjang > *maks_jp_per_hari {
                        alasan.push(format!("rule {0} (distribution/distribusi) / aturan {0} (distribusi)", aturan.id));
                    }
                }
            }
            AturanJenis::MaksJp {
                subjek,
                maks_per_hari,
                maks_per_minggu,
            } => {
                if subjek_cocok(data, subjek, alokasi, &unit.peserta, &kandidat.ruang_id) {
                    let jp_hari: u32 = terpasang
                        .iter()
                        .filter(|p| {
                            p.hari_id == kandidat.hari_id
                                && subjek_cocok_penempatan(data, subjek, p)
                        })
                        .map(|p| p.panjang)
                        .sum();
                    let jp_minggu: u32 = terpasang
                        .iter()
                        .filter(|p| subjek_cocok_penempatan(data, subjek, p))
                        .map(|p| p.panjang)
                        .sum();
                    if maks_per_hari
                        .map(|m| jp_hari + unit.panjang > m)
                        .unwrap_or(false)
                        || maks_per_minggu
                            .map(|m| jp_minggu + unit.panjang > m)
                            .unwrap_or(false)
                    {
                        alasan.push(format!(
                            "rule {0} (period maximum/maks_jp {1}) / aturan {0} (maks_jp {1})",
                            aturan.id,
                            subjek.encode()
                        ));
                    }
                }
            }
        }
    }
    alasan
}

fn ke_penempatan(data: &Data, unit: &Unit, kandidat: &Kandidat) -> Penempatan {
    let alokasi = &data.alokasi[unit.alokasi_idx];
    Penempatan {
        alokasi_id: alokasi.id.clone(),
        mapel_id: alokasi.mapel_id.clone(),
        guru_ids: alokasi.guru_ids.clone(),
        peserta: unit.peserta.clone(),
        ruang_id: kandidat.ruang_id.clone(),
        hari_id: kandidat.hari_id.clone(),
        slot_mulai_id: kandidat.slot_mulai_id.clone(),
        slot_ids: kandidat.slot_ids.clone(),
        sesi_ke: unit.sesi_ke,
        panjang: unit.panjang,
    }
}

/// Count soft-rule violations over a set of placements (may be
/// partial; also used to order candidates).
pub fn pelanggaran_lunak(data: &Data, penempatan: &[Penempatan]) -> Vec<Pelanggaran> {
    pelanggaran_lunak_terfilter(data, penempatan, None)
}

/// Like `pelanggaran_lunak`, but only the rules at the named indices.
/// Used by the solver to compute a candidate's delta without
/// re-scoring rules that candidate cannot change.
fn pelanggaran_lunak_terfilter(
    data: &Data,
    penempatan: &[Penempatan],
    hanya_indeks: Option<&[usize]>,
) -> Vec<Pelanggaran> {
    let mut hasil = Vec::new();
    for (indeks, aturan) in data.aturan.iter().enumerate() {
        if aturan.kekuatan != Kekuatan::Lunak {
            continue;
        }
        if let Some(daftar) = hanya_indeks {
            if !daftar.contains(&indeks) {
                continue;
            }
        }
        let mut tambah = |bobot: u32, pesan: String| {
            hasil.push(Pelanggaran {
                aturan_id: aturan.id.clone(),
                bobot,
                pesan,
            });
        };
        match &aturan.jenis {
            AturanJenis::Larangan {
                subjek,
                hari_id,
                slot_id,
            } => {
                for p in penempatan {
                    if subjek_cocok_penempatan(data, subjek, p)
                        && hari_id.as_deref().map(|h| h == p.hari_id).unwrap_or(true)
                        && slot_id
                            .as_deref()
                            .map(|s| p.slot_ids.iter().any(|x| x == s))
                            .unwrap_or(true)
                    {
                        tambah(
                            aturan.bobot,
                            format!(
                                "{0} is scheduled under ban {1} / terjadwal pada larangan {1}",
                                p.alokasi_id,
                                subjek.encode()
                            ),
                        );
                    }
                }
            }
            AturanJenis::BatasHari { subjek, hari_ids } => {
                for p in penempatan {
                    if subjek_cocok_penempatan(data, subjek, p) && !hari_ids.contains(&p.hari_id) {
                        tambah(
                            aturan.bobot,
                            format!("{0} is outside the day bound for {1} / di luar batas hari {1}", p.alokasi_id, subjek.encode()),
                        );
                    }
                }
            }
            AturanJenis::BatasJam {
                subjek,
                urutan_min,
                urutan_maks,
            } => {
                for p in penempatan {
                    if subjek_cocok_penempatan(data, subjek, p) {
                        if let Some((mulai, selesai)) = urutan_penempatan(data, p) {
                            if urutan_min.map(|m| mulai < m).unwrap_or(false)
                                || urutan_maks.map(|m| selesai > m).unwrap_or(false)
                            {
                                tambah(
                                    aturan.bobot,
                                    format!(
                                        "{0} is outside the time bound for {1} / di luar batas jam {1}",
                                        p.alokasi_id,
                                        subjek.encode()
                                    ),
                                );
                            }
                        }
                    }
                }
            }
            AturanJenis::Preferensi {
                subjek,
                hari_id,
                slot_id,
            } => {
                for p in penempatan {
                    if subjek_cocok_penempatan(data, subjek, p)
                        && !(hari_id.as_deref().map(|h| h == p.hari_id).unwrap_or(true)
                            && slot_id
                                .as_deref()
                                .map(|s| s == p.slot_mulai_id)
                                .unwrap_or(true))
                    {
                        tambah(
                            aturan.bobot,
                            format!("{0} is not at the preference for {1} / tidak pada preferensi {1}", p.alokasi_id, subjek.encode()),
                        );
                    }
                }
            }
            AturanJenis::TidakHariSama { alokasi_ids } => {
                let mut per_hari: BTreeMap<&str, u32> = BTreeMap::new();
                for p in penempatan
                    .iter()
                    .filter(|p| alokasi_ids.contains(&p.alokasi_id))
                {
                    *per_hari.entry(p.hari_id.as_str()).or_default() += 1;
                }
                for (hari, jumlah) in per_hari {
                    if jumlah > 1 {
                        tambah(
                            aturan.bobot * (jumlah - 1),
                            format!("{jumlah} sessions share day {hari} / sesi berbagi hari {hari}"),
                        );
                    }
                }
            }
            AturanJenis::Berurutan { sebelum, sesudah } => {
                for p in penempatan.iter().filter(|p| &p.alokasi_id == sesudah) {
                    let pas = penempatan
                        .iter()
                        .find(|q| &q.alokasi_id == sebelum && q.sesi_ke == p.sesi_ke)
                        .map(|q| {
                            urutan_penempatan(data, q)
                                .zip(urutan_penempatan(data, p))
                                .map(|((_, selesai_q), (mulai_p, _))| {
                                    q.hari_id == p.hari_id && selesai_q + 1 == mulai_p
                                })
                                .unwrap_or(false)
                        })
                        .unwrap_or(false);
                    if !pas {
                        tambah(
                            aturan.bobot,
                            format!("session {0} of {sesudah} is not immediately after {sebelum} / sesi {0} {sesudah} tidak tepat sesudah {sebelum}", p.sesi_ke),
                        );
                    }
                }
            }
            AturanJenis::MulaiBersamaan { alokasi_ids } => {
                let mut per_sesi: BTreeMap<u32, Vec<(&str, &str)>> = BTreeMap::new();
                for p in penempatan
                    .iter()
                    .filter(|p| alokasi_ids.contains(&p.alokasi_id))
                {
                    per_sesi
                        .entry(p.sesi_ke)
                        .or_default()
                        .push((p.hari_id.as_str(), p.slot_mulai_id.as_str()));
                }
                for (sesi, mulai) in per_sesi {
                    let mut unik = mulai.clone();
                    unik.sort();
                    unik.dedup();
                    if unik.len() > 1 {
                        tambah(
                            aturan.bobot * (unik.len() as u32 - 1),
                            format!("session {sesi} starts at {0} different times / mulai pada {0} waktu berbeda", unik.len()),
                        );
                    }
                }
            }
            AturanJenis::Distribusi {
                alokasi_id,
                maks_jp_per_hari,
            } => {
                let mut per: BTreeMap<(&str, String), u32> = BTreeMap::new();
                for p in penempatan.iter().filter(|p| &p.alokasi_id == alokasi_id) {
                    *per.entry((p.hari_id.as_str(), p.peserta.join("+")))
                        .or_default() += p.panjang;
                }
                for ((hari, peserta), jp) in per {
                    if jp > *maks_jp_per_hari {
                        tambah(
                            aturan.bobot * (jp - maks_jp_per_hari),
                            format!(
                                "{alokasi_id} for {peserta} has {jp} periods on {hari}, max {maks_jp_per_hari} / untuk {peserta} {jp} JP pada {hari}, maks {maks_jp_per_hari}"
                            ),
                        );
                    }
                }
            }
            AturanJenis::MaksJp {
                subjek,
                maks_per_hari,
                maks_per_minggu,
            } => {
                if let Some(maks) = maks_per_hari {
                    let mut per_hari: BTreeMap<&str, u32> = BTreeMap::new();
                    for p in penempatan
                        .iter()
                        .filter(|p| subjek_cocok_penempatan(data, subjek, p))
                    {
                        *per_hari.entry(p.hari_id.as_str()).or_default() += p.panjang;
                    }
                    for (hari, jp) in per_hari {
                        if jp > *maks {
                            tambah(
                                aturan.bobot * (jp - maks),
                                format!("{0} has {jp} periods on {hari}, max {maks} / {jp} JP pada {hari}, maks {maks}", subjek.encode()),
                            );
                        }
                    }
                }
                if let Some(maks) = maks_per_minggu {
                    let jp: u32 = penempatan
                        .iter()
                        .filter(|p| subjek_cocok_penempatan(data, subjek, p))
                        .map(|p| p.panjang)
                        .sum();
                    if jp > *maks {
                        tambah(
                            aturan.bobot * (jp - maks),
                            format!("{0} has {jp} periods a week, max {maks} / {jp} JP seminggu, maks {maks}", subjek.encode()),
                        );
                    }
                }
            }
        }
    }
    hasil
}

/// Indices of rules of a given strength that this unit can affect.
/// Other rules cannot change because of this unit's placement, so they
/// are safe to skip on the search hot path.
fn aturan_relevan(
    data: &Data,
    unit: &Unit,
    kandidat: &[Kandidat],
    kekuatan: Kekuatan,
) -> Vec<usize> {
    let alokasi = &data.alokasi[unit.alokasi_idx];
    let subjek_relevan = |subjek: &Subjek| -> bool {
        match subjek {
            Subjek::Ruang(id) => kandidat
                .iter()
                .any(|k| k.ruang_id.as_deref() == Some(id.as_str())),
            _ => subjek_cocok(data, subjek, alokasi, &unit.peserta, &None),
        }
    };
    data.aturan
        .iter()
        .enumerate()
        .filter(|(_, aturan)| aturan.kekuatan == kekuatan)
        .filter(|(_, aturan)| match &aturan.jenis {
            AturanJenis::Larangan { subjek, .. }
            | AturanJenis::BatasHari { subjek, .. }
            | AturanJenis::BatasJam { subjek, .. }
            | AturanJenis::Preferensi { subjek, .. }
            | AturanJenis::MaksJp { subjek, .. } => subjek_relevan(subjek),
            AturanJenis::TidakHariSama { alokasi_ids }
            | AturanJenis::MulaiBersamaan { alokasi_ids } => alokasi_ids.contains(&alokasi.id),
            AturanJenis::Berurutan { sebelum, sesudah } => {
                sebelum == &alokasi.id || sesudah == &alokasi.id
            }
            AturanJenis::Distribusi { alokasi_id, .. } => alokasi_id == &alokasi.id,
        })
        .map(|(indeks, _)| indeks)
        .collect()
}

struct Pencari<'a> {
    data: &'a Data,
    units: Vec<Unit>,
    kandidat: Vec<Vec<Kandidat>>,
    terpasang: Vec<Penempatan>,
    /// Placement index per slot, for conflict checks without scanning all.
    per_slot: BTreeMap<Id, Vec<usize>>,
    aturan_keras_relevan: Vec<Vec<usize>>,
    aturan_lunak_relevan: Vec<Vec<usize>>,
    batas_node: u64,
    batas_waktu: Option<Duration>,
    token_batal: Option<TokenBatal>,
    interval_progres: u64,
    progres: &'a mut dyn FnMut(&ProgresSolver) -> bool,
    mulai: Instant,
    node: u64,
    backtrack: u64,
    pemeriksaan: u64,
    berhenti: Option<StatusHasil>,
    terdalam: Vec<Penempatan>,
    alasan_terdalam: Vec<String>,
    kedalaman_alasan: usize,
}

impl<'a> Pencari<'a> {
    fn potret_progres(&self) -> ProgresSolver {
        ProgresSolver {
            node: self.node,
            backtrack: self.backtrack,
            total_unit: self.units.len(),
            kedalaman: self.terpasang.len(),
            terdalam: self.terdalam.len().max(self.terpasang.len()),
            berlalu: self.mulai.elapsed(),
        }
    }

    /// Check the cancellation token and time limit. Returns `true`
    /// when the search must stop; the reason is stored in `berhenti`.
    fn cek_berhenti(&mut self) -> bool {
        if self.berhenti.is_some() {
            return true;
        }
        if self
            .token_batal
            .as_ref()
            .map(|t| t.dibatalkan())
            .unwrap_or(false)
        {
            self.berhenti = Some(StatusHasil::Dibatalkan);
            return true;
        }
        if let Some(batas) = self.batas_waktu {
            if self.mulai.elapsed() >= batas {
                self.berhenti = Some(StatusHasil::BatasWaktu);
                return true;
            }
        }
        false
    }

    fn laporkan_progres(&mut self) {
        let potret = self.potret_progres();
        if !(self.progres)(&potret) && self.berhenti.is_none() {
            self.berhenti = Some(StatusHasil::Dibatalkan);
        }
    }

    fn pasang(&mut self, penempatan: Penempatan) {
        let indeks = self.terpasang.len();
        for slot_id in &penempatan.slot_ids {
            self.per_slot
                .entry(slot_id.clone())
                .or_default()
                .push(indeks);
        }
        self.terpasang.push(penempatan);
    }

    fn lepas(&mut self) {
        if let Some(penempatan) = self.terpasang.pop() {
            let indeks = self.terpasang.len();
            for slot_id in &penempatan.slot_ids {
                if let Some(daftar) = self.per_slot.get_mut(slot_id) {
                    daftar.retain(|&i| i != indeks);
                }
            }
        }
    }

    fn tumpang_tindih(&self, kandidat: &Kandidat) -> Vec<&Penempatan> {
        let mut indeks: Vec<usize> = Vec::new();
        for slot_id in &kandidat.slot_ids {
            if let Some(daftar) = self.per_slot.get(slot_id) {
                for &i in daftar {
                    if !indeks.contains(&i) {
                        indeks.push(i);
                    }
                }
            }
        }
        indeks.sort_unstable();
        indeks.iter().map(|&i| &self.terpasang[i]).collect()
    }

    fn catat_alasan(&mut self, kedalaman: usize, alasan: Vec<String>) {
        if kedalaman > self.kedalaman_alasan
            || (kedalaman == self.kedalaman_alasan && self.alasan_terdalam.is_empty())
        {
            self.kedalaman_alasan = kedalaman;
            self.alasan_terdalam = alasan;
        }
    }

    /// Order candidates: smallest added soft weight, then spread
    /// (periods of the same allocation that day), then time position,
    /// then room.
    fn kandidat_terurut(&self, idx: usize) -> Vec<Kandidat> {
        let unit = &self.units[idx];
        let relevan = &self.aturan_lunak_relevan[idx];
        let bobot_awal: u32 = if relevan.is_empty() {
            0
        } else {
            pelanggaran_lunak_terfilter(self.data, &self.terpasang, Some(relevan))
                .iter()
                .map(|p| p.bobot)
                .sum()
        };
        let mut dinilai: Vec<(u32, u32, u32, u32, String, Kandidat)> = self.kandidat[idx]
            .iter()
            .map(|k| {
                let bobot: u32 = if relevan.is_empty() {
                    0
                } else {
                    let mut coba = self.terpasang.clone();
                    coba.push(ke_penempatan(self.data, unit, k));
                    pelanggaran_lunak_terfilter(self.data, &coba, Some(relevan))
                        .iter()
                        .map(|p| p.bobot)
                        .sum()
                };
                let jp_hari_ini: u32 = self
                    .terpasang
                    .iter()
                    .filter(|p| {
                        p.alokasi_id == self.data.alokasi[unit.alokasi_idx].id
                            && p.hari_id == k.hari_id
                    })
                    .map(|p| p.panjang)
                    .sum();
                (
                    bobot.saturating_sub(bobot_awal),
                    jp_hari_ini,
                    k.hari_urutan,
                    k.urutan_mulai,
                    k.ruang_id.clone().unwrap_or_default(),
                    k.clone(),
                )
            })
            .collect();
        dinilai.sort_by(|a, b| (a.0, a.1, a.2, a.3, &a.4).cmp(&(b.0, b.1, b.2, b.3, &b.4)));
        dinilai.into_iter().map(|x| x.5).collect()
    }

    /// Forward checking: every remaining unit must still have at least
    /// one candidate not rejected by the current placements.
    fn maju_masih_mungkin(&mut self, dari: usize) -> Option<String> {
        for idx in dari..self.units.len() {
            let unit = self.units[idx].clone();
            let mut hitung: BTreeMap<String, u32> = BTreeMap::new();
            let mut ada = false;
            for k in self.kandidat[idx].clone() {
                self.pemeriksaan += 1;
                if self.pemeriksaan % 512 == 0 && self.cek_berhenti() {
                    return Some("search stopped / pencarian dihentikan".into());
                }
                let tumpang = self.tumpang_tindih(&k);
                let alasan = alasan_tolak(
                    self.data,
                    &unit,
                    &k,
                    &self.terpasang,
                    &tumpang,
                    &self.aturan_keras_relevan[idx],
                );
                if alasan.is_empty() {
                    ada = true;
                    break;
                }
                for a in alasan {
                    *hitung.entry(a).or_default() += 1;
                }
            }
            if !ada {
                let mut daftar: Vec<(String, u32)> = hitung.into_iter().collect();
                daftar.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                let sebab: Vec<String> = daftar
                    .into_iter()
                    .take(4)
                    .map(|(alasan, jumlah)| format!("{alasan} ({jumlah} candidates/kandidat)"))
                    .collect();
                return Some(format!(
                    "allocation {0} session {1} for {2} ran out of candidates / unit alokasi {0} sesi {1} untuk {2} kehabisan kandidat: {3}",
                    self.data.alokasi[unit.alokasi_idx].id,
                    unit.sesi_ke,
                    unit.peserta.join("+"),
                    sebab.join("; ")
                ));
            }
        }
        None
    }

    fn cari(&mut self, idx: usize) -> bool {
        if self.cek_berhenti() {
            return false;
        }
        if idx == self.units.len() {
            return true;
        }
        if self.terpasang.len() > self.terdalam.len() {
            self.terdalam = self.terpasang.clone();
        }
        let unit = self.units[idx].clone();
        let mut hitung_alasan: BTreeMap<String, u32> = BTreeMap::new();
        for kandidat in self.kandidat_terurut(idx) {
            if self.berhenti.is_some() {
                return false;
            }
            self.node += 1;
            if self.node > self.batas_node {
                self.berhenti = Some(StatusHasil::BatasNode);
                return false;
            }
            if self.interval_progres > 0 && self.node % self.interval_progres == 0 {
                self.laporkan_progres();
                if self.berhenti.is_some() {
                    return false;
                }
            } else if self.node % 128 == 0 && self.cek_berhenti() {
                return false;
            }
            let tumpang = self.tumpang_tindih(&kandidat);
            let alasan = alasan_tolak(
                self.data,
                &unit,
                &kandidat,
                &self.terpasang,
                &tumpang,
                &self.aturan_keras_relevan[idx],
            );
            if !alasan.is_empty() {
                for a in alasan {
                    *hitung_alasan.entry(a).or_default() += 1;
                }
                continue;
            }
            self.pasang(ke_penempatan(self.data, &unit, &kandidat));
            if let Some(sebab) = self.maju_masih_mungkin(idx + 1) {
                if self.berhenti.is_some() {
                    self.lepas();
                    return false;
                }
                self.catat_alasan(idx + 1, vec![sebab]);
                self.lepas();
                self.backtrack += 1;
                continue;
            }
            if self.cari(idx + 1) {
                return true;
            }
            self.lepas();
            self.backtrack += 1;
        }
        if !hitung_alasan.is_empty() {
            let mut daftar: Vec<(String, u32)> = hitung_alasan.into_iter().collect();
            daftar.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let ringkas: Vec<String> = daftar
                .into_iter()
                .take(8)
                .map(|(alasan, jumlah)| {
                    format!(
                        "allocation {0} session {1} ({2}) / alokasi {0} sesi {1} ({2}): {alasan} — {jumlah} candidates rejected / kandidat ditolak",
                        self.data.alokasi[unit.alokasi_idx].id,
                        unit.sesi_ke,
                        unit.peserta.join("+")
                    )
                })
                .collect();
            self.catat_alasan(idx, ringkas);
        }
        false
    }
}

pub fn selesaikan(data: &Data, konfigurasi: &KonfigurasiSolver) -> Hasil {
    selesaikan_dengan_progres(data, konfigurasi, &mut |_| true)
}

/// Like `selesaikan`, but calls `progres` at the start, every
/// `interval_progres` nodes, and at the end of the search. The
/// callback returns `false` to cancel cooperatively.
pub fn selesaikan_dengan_progres(
    data: &Data,
    konfigurasi: &KonfigurasiSolver,
    progres: &mut dyn FnMut(&ProgresSolver) -> bool,
) -> Hasil {
    let masalah = validasi(data);
    if ada_galat(&masalah) {
        let alasan: Vec<String> = masalah
            .iter()
            .filter(|m| m.tingkat == Tingkat::Galat)
            .map(|m| m.pesan.clone())
            .collect();
        return Hasil {
            status: StatusHasil::Gagal,
            penempatan: Vec::new(),
            penempatan_parsial: true,
            pelanggaran_lunak: Vec::new(),
            total_bobot_lunak: 0,
            node: 0,
            backtrack: 0,
            alasan_gagal: alasan,
            masalah_validasi: masalah,
        };
    }

    let mut units = kembangkan_unit(data);
    let mut kandidat: Vec<Vec<Kandidat>> = units.iter().map(|u| kandidat_unit(data, u)).collect();

    // Cell locks: filter a locked unit's candidates to exactly its
    // locked position. A foreign/mismatched lock stops the solver with
    // a written reason so the user unlocks or fixes it.
    if !konfigurasi.penempatan_terkunci.is_empty() {
        let mut galat_kunci: Vec<String> = Vec::new();
        for terkunci in &konfigurasi.penempatan_terkunci {
            let posisi = units.iter().position(|u| {
                data.alokasi[u.alokasi_idx].id == terkunci.alokasi_id
                    && u.peserta == terkunci.peserta
                    && u.sesi_ke == terkunci.sesi_ke
                    && u.panjang == terkunci.panjang
            });
            match posisi {
                None => galat_kunci.push(format!(
                    "cell lock for allocation {0} session {1} does not match a current allocation unit; unlock it or fix the allocation / kunci sel alokasi {0} sesi {1} tidak cocok dengan unit alokasi saat ini; buka kunci atau perbaiki alokasinya",
                    terkunci.alokasi_id, terkunci.sesi_ke
                )),
                Some(idx) => {
                    let cocok: Vec<Kandidat> = kandidat[idx]
                        .iter()
                        .filter(|k| {
                            k.hari_id == terkunci.hari_id
                                && k.slot_mulai_id == terkunci.slot_mulai_id
                                && k.slot_ids == terkunci.slot_ids
                                && k.ruang_id == terkunci.ruang_id
                        })
                        .cloned()
                        .collect();
                    if cocok.is_empty() {
                        galat_kunci.push(format!(
                            "cell lock for allocation {0} session {1} names a slot/room that is not a valid candidate; unlock it or move the card / kunci sel alokasi {0} sesi {1} menunjuk slot/ruang yang bukan kandidat sah; buka kunci atau pindahkan kartunya",
                            terkunci.alokasi_id, terkunci.sesi_ke
                        ));
                    } else {
                        kandidat[idx] = cocok;
                    }
                }
            }
        }
        if !galat_kunci.is_empty() {
            return Hasil {
                status: StatusHasil::Gagal,
                penempatan: Vec::new(),
                penempatan_parsial: true,
                pelanggaran_lunak: Vec::new(),
                total_bobot_lunak: 0,
                node: 0,
                backtrack: 0,
                alasan_gagal: galat_kunci,
                masalah_validasi: masalah,
            };
        }
    }

    // Most-constrained units first; units bound by
    // mulai_bersamaan/berurutan rules go earlier so their partners
    // lock in quickly.
    let terikat = |unit: &Unit| -> bool {
        let id = &data.alokasi[unit.alokasi_idx].id;
        data.aturan.iter().any(|a| match &a.jenis {
            AturanJenis::MulaiBersamaan { alokasi_ids } => alokasi_ids.contains(id),
            AturanJenis::Berurutan { sebelum, sesudah } => sebelum == id || sesudah == id,
            _ => false,
        })
    };
    let mut urutan: Vec<usize> = (0..units.len()).collect();
    urutan.sort_by(|&a, &b| {
        let (ua, ub) = (&units[a], &units[b]);
        (
            !terikat(ua),
            kandidat[a].len(),
            std::cmp::Reverse(ua.panjang),
        )
            .cmp(&(
                !terikat(ub),
                kandidat[b].len(),
                std::cmp::Reverse(ub.panjang),
            ))
            .then(
                data.alokasi[ua.alokasi_idx]
                    .id
                    .cmp(&data.alokasi[ub.alokasi_idx].id),
            )
            .then(ua.peserta.cmp(&ub.peserta))
            .then(ua.sesi_ke.cmp(&ub.sesi_ke))
    });
    units = urutan.iter().map(|&i| units[i].clone()).collect();
    kandidat = urutan.iter().map(|&i| kandidat[i].clone()).collect();

    let aturan_keras_relevan: Vec<Vec<usize>> = units
        .iter()
        .zip(kandidat.iter())
        .map(|(unit, kandidat)| aturan_relevan(data, unit, kandidat, Kekuatan::Keras))
        .collect();
    let aturan_lunak_relevan: Vec<Vec<usize>> = units
        .iter()
        .zip(kandidat.iter())
        .map(|(unit, kandidat)| aturan_relevan(data, unit, kandidat, Kekuatan::Lunak))
        .collect();
    let mut pencari = Pencari {
        data,
        units,
        kandidat,
        terpasang: Vec::new(),
        per_slot: BTreeMap::new(),
        aturan_keras_relevan,
        aturan_lunak_relevan,
        batas_node: konfigurasi.batas_node,
        batas_waktu: konfigurasi.batas_waktu,
        token_batal: konfigurasi.token_batal.clone(),
        interval_progres: konfigurasi.interval_progres,
        progres,
        mulai: Instant::now(),
        node: 0,
        backtrack: 0,
        pemeriksaan: 0,
        berhenti: None,
        terdalam: Vec::new(),
        alasan_terdalam: Vec::new(),
        kedalaman_alasan: 0,
    };
    pencari.laporkan_progres();
    let berhasil = pencari.berhenti.is_none() && pencari.cari(0);
    pencari.laporkan_progres();

    let (status, penempatan, alasan_gagal) = if berhasil {
        let mut p = pencari.terpasang.clone();
        urutkan_penempatan(data, &mut p);
        (StatusHasil::Berhasil, p, Vec::new())
    } else if let Some(status_berhenti) = pencari.berhenti {
        // Deepest partial placements; when the search stopped while the
        // current path was deeper, use that path as the diagnosis.
        let mut p = if pencari.terpasang.len() > pencari.terdalam.len() {
            pencari.terpasang.clone()
        } else {
            pencari.terdalam.clone()
        };
        urutkan_penempatan(data, &mut p);
        let alasan = match status_berhenti {
            StatusHasil::BatasNode => format!(
                "node limit {0} reached; not yet proven impossible — raise the limit or loosen the hard rules / batas node {0} tercapai; belum terbukti mustahil — naikkan batas atau longgarkan aturan keras",
                konfigurasi.batas_node
            ),
            StatusHasil::BatasWaktu => format!(
                "time limit {0:?} reached; not yet proven impossible / batas waktu {0:?} tercapai; belum terbukti mustahil",
                konfigurasi.batas_waktu.unwrap_or_default()
            ),
            StatusHasil::Dibatalkan => {
                "search cancelled by the caller; not yet proven impossible / pencarian dibatalkan pemanggil; belum terbukti mustahil".into()
            }
            _ => "search stopped; not yet proven impossible / pencarian dihentikan; belum terbukti mustahil".into(),
        };
        (status_berhenti, p, vec![alasan])
    } else {
        let mut p = pencari.terdalam.clone();
        urutkan_penempatan(data, &mut p);
        let mut alasan = pencari.alasan_terdalam.clone();
        if alasan.is_empty() {
            alasan.push("no placement satisfies every hard rule / tidak ada penempatan yang memenuhi semua aturan keras".into());
        }
        (StatusHasil::Gagal, p, alasan)
    };

    let pelanggaran = pelanggaran_lunak(data, &penempatan);
    let total_bobot = pelanggaran.iter().map(|p| p.bobot).sum();
    Hasil {
        penempatan_parsial: status != StatusHasil::Berhasil,
        status,
        penempatan,
        pelanggaran_lunak: pelanggaran,
        total_bobot_lunak: total_bobot,
        node: pencari.node,
        backtrack: pencari.backtrack,
        alasan_gagal,
        masalah_validasi: masalah,
    }
}

fn urutkan_penempatan(data: &Data, penempatan: &mut [Penempatan]) {
    let urutan_hari = |id: &str| {
        data.hari
            .iter()
            .find(|h| h.id == id)
            .map(|h| h.urutan)
            .unwrap_or(0)
    };
    penempatan.sort_by(|a, b| {
        let kunci = |p: &Penempatan| {
            (
                urutan_hari(&p.hari_id),
                urutan_penempatan(data, p)
                    .map(|(mulai, _)| mulai)
                    .unwrap_or(0),
                p.alokasi_id.clone(),
                p.peserta.clone(),
                p.sesi_ke,
            )
        };
        kunci(a).cmp(&kunci(b))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two days, each: lesson, lesson, break, lesson, lesson.
    fn data_dasar() -> Data {
        let mut d = Data::default();
        for (hari, urutan) in [("H1", 1), ("H2", 2)] {
            d.hari.push(Hari {
                id: hari.into(),
                nama: hari.into(),
                urutan,
                tanggal: Some(if hari == "H1" {
                    "2026-09-07".into()
                } else {
                    "2026-09-08".into()
                }),
            });
            let jenis = [
                JenisSlot::Belajar,
                JenisSlot::Belajar,
                JenisSlot::Istirahat,
                JenisSlot::Belajar,
                JenisSlot::Belajar,
            ];
            for (i, j) in jenis.into_iter().enumerate() {
                d.slot.push(Slot {
                    id: format!("{hari}-S{}", i + 1),
                    hari_id: hari.into(),
                    urutan: (i + 1) as u32,
                    mulai: format!("{:02}:00", 7 + i),
                    selesai: format!("{:02}:45", 7 + i),
                    jenis: j,
                });
            }
        }
        d.guru.push(Guru {
            id: "G1".into(),
            nama: "Guru 1".into(),
        });
        d.guru.push(Guru {
            id: "G2".into(),
            nama: "Guru 2".into(),
        });
        d.mapel.push(Mapel {
            id: "M1".into(),
            nama: "Mapel 1".into(),
        });
        d.rombel.push(Rombel {
            id: "R1".into(),
            nama: "Rombel 1".into(),
            jumlah_peserta: Some(30),
        });
        d.rombel.push(Rombel {
            id: "R2".into(),
            nama: "Rombel 2".into(),
            jumlah_peserta: Some(28),
        });
        d
    }

    fn alokasi(
        id: &str,
        guru: &str,
        peserta: &[&str],
        total: u32,
        blok: u32,
        mode: ModeAlokasi,
    ) -> Alokasi {
        Alokasi {
            id: id.into(),
            mapel_id: "M1".into(),
            guru_ids: vec![guru.into()],
            peserta: peserta.iter().map(|s| s.to_string()).collect(),
            ruang_ids: vec![],
            total_jp: total,
            blok,
            mode,
            grup_paralel: None,
        }
    }

    fn aturan(id: &str, kekuatan: Kekuatan, jenis: AturanJenis) -> Aturan {
        Aturan {
            id: id.into(),
            kekuatan,
            bobot: 5,
            jenis,
        }
    }

    #[test]
    fn blok_tidak_melintasi_istirahat() {
        let mut d = data_dasar();
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 2, 2, ModeAlokasi::Terpisah));
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil);
        let slot = &h.penempatan[0].slot_ids;
        assert!(
            slot == &vec!["H1-S1".to_string(), "H1-S2".to_string()]
                || slot == &vec!["H1-S4".to_string(), "H1-S5".to_string()],
            "block crosses a break / blok melintasi istirahat: {slot:?}"
        );
    }

    #[test]
    fn bentrok_guru_mustahil_dilaporkan() {
        let mut d = data_dasar();
        d.hari.retain(|h| h.id == "H1");
        d.slot.retain(|s| s.hari_id == "H1");
        // 4 lesson slots; two allocations with the same teacher, 4 periods each.
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 4, 0, ModeAlokasi::Terpisah));
        d.alokasi
            .push(alokasi("A2", "G1", &["R2"], 4, 0, ModeAlokasi::Terpisah));
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Gagal);
        assert!(
            h.alasan_gagal.iter().any(|a| a.contains("bentrok guru G1")),
            "reasons/alasan: {:?}",
            h.alasan_gagal
        );
    }

    #[test]
    fn gabungan_satu_sesi_terpisah_per_peserta() {
        let mut d = data_dasar();
        d.alokasi.push(alokasi(
            "A1",
            "G1",
            &["R1", "R2"],
            2,
            0,
            ModeAlokasi::Gabungan,
        ));
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil);
        assert_eq!(h.penempatan.len(), 2);
        assert!(h.penempatan.iter().all(|p| p.peserta.len() == 2));

        let mut d2 = data_dasar();
        d2.alokasi.push(alokasi(
            "A1",
            "G1",
            &["R1", "R2"],
            2,
            0,
            ModeAlokasi::Terpisah,
        ));
        let h2 = selesaikan(&d2, &KonfigurasiSolver::default());
        assert_eq!(h2.status, StatusHasil::Berhasil);
        assert_eq!(h2.penempatan.len(), 4);
    }

    #[test]
    fn mulai_bersamaan_kelompok_paralel() {
        let mut d = data_dasar();
        d.kelompok.push(Kelompok {
            id: "K1".into(),
            nama: "Kelompok 1".into(),
            jenis: "agama".into(),
            rombel_ids: vec!["R1".into()],
            jumlah_peserta: Some(15),
        });
        d.kelompok.push(Kelompok {
            id: "K2".into(),
            nama: "Kelompok 2".into(),
            jenis: "agama".into(),
            rombel_ids: vec!["R2".into()],
            jumlah_peserta: Some(14),
        });
        d.alokasi
            .push(alokasi("A1", "G1", &["K1"], 1, 0, ModeAlokasi::Gabungan));
        d.alokasi
            .push(alokasi("A2", "G2", &["K2"], 1, 0, ModeAlokasi::Gabungan));
        d.aturan.push(aturan(
            "T1",
            Kekuatan::Keras,
            AturanJenis::MulaiBersamaan {
                alokasi_ids: vec!["A1".into(), "A2".into()],
            },
        ));
        // Lock A1 to H1-S4; A2 must follow.
        d.aturan.push(aturan(
            "T2",
            Kekuatan::Keras,
            AturanJenis::Larangan {
                subjek: Subjek::Alokasi("A1".into()),
                hari_id: Some("H2".into()),
                slot_id: None,
            },
        ));
        d.aturan.push(aturan(
            "T3",
            Kekuatan::Keras,
            AturanJenis::BatasJam {
                subjek: Subjek::Alokasi("A1".into()),
                urutan_min: Some(4),
                urutan_maks: Some(4),
            },
        ));
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil, "{:?}", h.alasan_gagal);
        assert!(h.penempatan.iter().all(|p| p.slot_mulai_id == "H1-S4"));
    }

    #[test]
    fn berurutan_dan_tidak_hari_sama() {
        let mut d = data_dasar();
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 2, 0, ModeAlokasi::Terpisah));
        d.alokasi
            .push(alokasi("A2", "G2", &["R1"], 2, 0, ModeAlokasi::Terpisah));
        d.aturan.push(aturan(
            "T1",
            Kekuatan::Keras,
            AturanJenis::TidakHariSama {
                alokasi_ids: vec!["A1".into()],
            },
        ));
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil);
        let hari_a1: Vec<&str> = h
            .penempatan
            .iter()
            .filter(|p| p.alokasi_id == "A1")
            .map(|p| p.hari_id.as_str())
            .collect();
        assert_ne!(hari_a1[0], hari_a1[1]);

        let mut d2 = data_dasar();
        d2.alokasi
            .push(alokasi("A1", "G1", &["R1"], 1, 0, ModeAlokasi::Terpisah));
        d2.alokasi
            .push(alokasi("A2", "G2", &["R1"], 1, 0, ModeAlokasi::Terpisah));
        d2.aturan.push(aturan(
            "T1",
            Kekuatan::Keras,
            AturanJenis::Berurutan {
                sebelum: "A1".into(),
                sesudah: "A2".into(),
            },
        ));
        let h2 = selesaikan(&d2, &KonfigurasiSolver::default());
        assert_eq!(h2.status, StatusHasil::Berhasil, "{:?}", h2.alasan_gagal);
        let a1 = h2.penempatan.iter().find(|p| p.alokasi_id == "A1").unwrap();
        let a2 = h2.penempatan.iter().find(|p| p.alokasi_id == "A2").unwrap();
        assert_eq!(a1.hari_id, a2.hari_id);
        assert_eq!(
            urutan_penempatan(&d2, a1).unwrap().1 + 1,
            urutan_penempatan(&d2, a2).unwrap().0
        );
    }

    #[test]
    fn preferensi_lunak_yang_mustahil_dilaporkan() {
        let mut d = data_dasar();
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 1, 0, ModeAlokasi::Terpisah));
        d.aturan.push(aturan(
            "T1",
            Kekuatan::Lunak,
            AturanJenis::Preferensi {
                subjek: Subjek::Alokasi("A1".into()),
                hari_id: Some("H2".into()),
                slot_id: None,
            },
        ));
        d.aturan.push(aturan(
            "T2",
            Kekuatan::Keras,
            AturanJenis::Larangan {
                subjek: Subjek::Alokasi("A1".into()),
                hari_id: Some("H2".into()),
                slot_id: None,
            },
        ));
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil);
        assert_eq!(h.pelanggaran_lunak.len(), 1);
        assert_eq!(h.total_bobot_lunak, 5);
    }

    #[test]
    fn distribusi_dan_maks_jp_keras() {
        let mut d = data_dasar();
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 4, 0, ModeAlokasi::Terpisah));
        d.aturan.push(aturan(
            "T1",
            Kekuatan::Keras,
            AturanJenis::Distribusi {
                alokasi_id: "A1".into(),
                maks_jp_per_hari: 2,
            },
        ));
        d.aturan.push(aturan(
            "T2",
            Kekuatan::Keras,
            AturanJenis::MaksJp {
                subjek: Subjek::Guru("G1".into()),
                maks_per_hari: Some(2),
                maks_per_minggu: Some(4),
            },
        ));
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil, "{:?}", h.alasan_gagal);
        for hari in ["H1", "H2"] {
            let jp: u32 = h
                .penempatan
                .iter()
                .filter(|p| p.hari_id == hari)
                .map(|p| p.panjang)
                .sum();
            assert_eq!(jp, 2);
        }
    }

    #[test]
    fn deterministik() {
        let mut d = data_dasar();
        d.alokasi.push(alokasi(
            "A1",
            "G1",
            &["R1", "R2"],
            3,
            0,
            ModeAlokasi::Terpisah,
        ));
        d.alokasi
            .push(alokasi("A2", "G2", &["R1"], 2, 2, ModeAlokasi::Terpisah));
        let h1 = selesaikan(&d, &KonfigurasiSolver::default());
        let h2 = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h1.status, StatusHasil::Berhasil);
        assert_eq!(h1.penempatan, h2.penempatan);
    }

    #[test]
    fn kapasitas_ruang_ditegakkan() {
        let mut d = data_dasar();
        d.ruang.push(Ruang {
            id: "LAB".into(),
            nama: "Lab".into(),
            kapasitas: Some(20),
        });
        let mut a = alokasi("A1", "G1", &["R1"], 1, 0, ModeAlokasi::Terpisah);
        a.ruang_ids = vec!["LAB".into()];
        d.alokasi.push(a);
        // R1 holds 30 participants, the lab only fits 20: validation already errors.
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Gagal);
        assert!(
            h.alasan_gagal.iter().any(|x| x.contains("tidak muat")),
            "{:?}",
            h.alasan_gagal
        );

        // An unknown count must not be assumed to fit either.
        d.rombel[0].jumlah_peserta = None;
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Gagal);
        assert!(
            h.alasan_gagal
                .iter()
                .any(|x| x.contains("tidak dapat dibuktikan muat")),
            "{:?}",
            h.alasan_gagal
        );

        // Once the count is filled in and fits, it succeeds.
        d.rombel[0].jumlah_peserta = Some(18);
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil, "{:?}", h.alasan_gagal);
    }

    #[test]
    fn pengecualian_tanggal_ditegakkan() {
        let mut d = data_dasar();
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 4, 0, ModeAlokasi::Terpisah));
        // G1 is unavailable for the whole first day's date; 4 periods
        // must fit on the second day (4 lesson slots).
        d.pengecualian.push(PengecualianTanggal {
            id: "P1".into(),
            tanggal: "2026-09-07".into(),
            subjek: Some(Subjek::Guru("G1".into())),
            slot_ids: vec![],
            keterangan: None,
        });
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil, "{:?}", h.alasan_gagal);
        assert!(h.penempatan.iter().all(|p| p.hari_id == "H2"));

        // A total holiday on both dates makes it impossible.
        d.pengecualian.push(PengecualianTanggal {
            id: "P2".into(),
            tanggal: "2026-09-08".into(),
            subjek: None,
            slot_ids: vec![],
            keterangan: Some("libur".into()),
        });
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Gagal);
        assert!(
            h.alasan_gagal.iter().any(|x| x.contains("pengecualian")),
            "{:?}",
            h.alasan_gagal
        );
    }

    #[test]
    fn batas_waktu_dan_pembatalan_jujur() {
        let mut d = data_dasar();
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 4, 0, ModeAlokasi::Terpisah));

        let h = selesaikan(
            &d,
            &KonfigurasiSolver {
                batas_waktu: Some(Duration::ZERO),
                ..KonfigurasiSolver::default()
            },
        );
        assert_eq!(h.status, StatusHasil::BatasWaktu);
        assert!(h.penempatan_parsial);
        assert!(h.alasan_gagal[0].contains("belum terbukti mustahil"));

        let token = TokenBatal::baru();
        token.batalkan();
        let h = selesaikan(
            &d,
            &KonfigurasiSolver {
                token_batal: Some(token),
                ..KonfigurasiSolver::default()
            },
        );
        assert_eq!(h.status, StatusHasil::Dibatalkan);
        assert!(h.penempatan_parsial);
    }

    #[test]
    fn progres_dilaporkan_dan_dapat_membatalkan() {
        let mut d = data_dasar();
        d.alokasi.push(alokasi(
            "A1",
            "G1",
            &["R1", "R2"],
            3,
            0,
            ModeAlokasi::Terpisah,
        ));
        let mut panggilan = 0u32;
        let mut total_unit = 0usize;
        let h = selesaikan_dengan_progres(
            &d,
            &KonfigurasiSolver {
                interval_progres: 1,
                ..KonfigurasiSolver::default()
            },
            &mut |p| {
                panggilan += 1;
                total_unit = p.total_unit;
                panggilan < 3
            },
        );
        assert_eq!(h.status, StatusHasil::Dibatalkan);
        assert!(h.penempatan_parsial);
        assert_eq!(total_unit, 6);
        assert!(panggilan >= 3);
    }

    #[test]
    fn kunci_sel_dihormati_solver() {
        let mut d = data_dasar();
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 2, 0, ModeAlokasi::Terpisah));
        let awal = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(awal.status, StatusHasil::Berhasil);
        // Lock session 0 at its position; re-solving must keep it.
        let terkunci = awal.penempatan[0].clone();
        let h = selesaikan(
            &d,
            &KonfigurasiSolver {
                penempatan_terkunci: vec![terkunci.clone()],
                ..KonfigurasiSolver::default()
            },
        );
        assert_eq!(h.status, StatusHasil::Berhasil);
        assert!(h.penempatan.contains(&terkunci));
        // A foreign lock is honestly rejected, not ignored.
        let mut asing = terkunci.clone();
        asing.sesi_ke = 99;
        let h = selesaikan(
            &d,
            &KonfigurasiSolver {
                penempatan_terkunci: vec![asing],
                ..KonfigurasiSolver::default()
            },
        );
        assert_eq!(h.status, StatusHasil::Gagal);
        assert!(h.alasan_gagal[0].contains("kunci sel"));
    }

    #[test]
    fn batas_node_jujur() {
        let mut d = data_dasar();
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 4, 0, ModeAlokasi::Terpisah));
        let h = selesaikan(
            &d,
            &KonfigurasiSolver {
                batas_node: 1,
                ..KonfigurasiSolver::default()
            },
        );
        assert_eq!(h.status, StatusHasil::BatasNode);
        assert!(h.alasan_gagal[0].contains("belum terbukti mustahil"));
    }
}
