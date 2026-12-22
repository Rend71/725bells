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
//! The search hot path checks candidate feasibility with index-based
//! data and incremental counters (`Pencari::layak`), never building
//! reason strings; the string-building `alasan_tolak` remains the
//! semantic reference and is only re-run to report reasons when a
//! unit actually runs out of candidates. Both paths must agree on
//! every candidate (covered by a unit test), so the static-order
//! search tree, node/backtrack counts, placements, and soft weight
//! are exactly what the reason-building search would produce, only
//! faster. If that phase exhausts an internal slice without
//! finishing, a second exhaustive phase with dynamic
//! minimum-remaining-values ordering continues with the remaining
//! user budget; both phases prove `gagal` the same way and report
//! stopped searches as partial diagnosis, never as a finished
//! timetable.
//!
//! ID: Solver deterministik dengan backtracking dan forward checking;
//! jalur panasnya memakai indeks dan penghitung bertahap, alasan
//! penolakan hanya dibangun saat benar-benar dilaporkan.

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

/// Internal node slice for the first (static-order) search phase.
/// Well above what solvable benchmark cases need (largest verified:
/// 2,121 nodes), low enough that a thrashing static order hands over
/// to the dynamic-order phase within a couple of seconds. The time
/// slice is a quarter of the caller's time limit, when one is set.
const IRISAN_NODE_FASE_PERTAMA: u64 = 10_000;

/// Step cap for the min-conflicts phase when no time limit bounds
/// it earlier. Steps also count as nodes, so a smaller caller node
/// limit always wins.
const BATAS_LANGKAH_MIN_KONFLIK: u64 = 200_000;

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
    /// Index-based mirrors of the ids above, filled by `siapkan`
    /// before the search starts; the hot path compares these instead
    /// of strings. Defaults are placeholders until then.
    hari_idx: usize,
    slot_mulai_idx: usize,
    slot_idx: Vec<usize>,
    ruang_idx: Option<usize>,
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
                    hari_idx: 0,
                    slot_mulai_idx: 0,
                    slot_idx: Vec::new(),
                    ruang_idx: None,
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

/// Like `subjek_cocok_penempatan`, but allocation lookup goes through
/// a prebuilt map (first allocation per id, matching `cari_alokasi`)
/// instead of a linear scan per placement.
fn subjek_cocok_penempatan_peta(
    data: &Data,
    subjek: &Subjek,
    p: &Penempatan,
    peta_alokasi: &BTreeMap<&str, &Alokasi>,
) -> bool {
    match peta_alokasi.get(p.alokasi_id.as_str()) {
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
                alasan.push(format!(
                    "room conflict {r} with allocation {0} / bentrok ruang {r} dengan alokasi {0}",
                    p.alokasi_id
                ));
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
                    alasan.push(format!(
                        "rule {0} (not-same-day/tidak_hari_sama) / aturan {0} (tidak_hari_sama)",
                        aturan.id
                    ));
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
                            alasan.push(format!(
                                "rule {0} (consecutive/berurutan) / aturan {0} (berurutan)",
                                aturan.id
                            ));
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
                            alasan.push(format!(
                                "rule {0} (consecutive/berurutan) / aturan {0} (berurutan)",
                                aturan.id
                            ));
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
                        alasan.push(format!(
                            "rule {0} (distribution/distribusi) / aturan {0} (distribusi)",
                            aturan.id
                        ));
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
    let rujukan: Vec<&Penempatan> = penempatan.iter().collect();
    pelanggaran_lunak_terfilter(data, &rujukan, None)
}

/// Like `pelanggaran_lunak`, but only the rules at the named indices.
/// Used by the solver to compute a candidate's delta without
/// re-scoring rules that candidate cannot change. Placements are
/// passed by reference so candidate scoring never clones them.
fn pelanggaran_lunak_terfilter(
    data: &Data,
    penempatan: &[&Penempatan],
    hanya_indeks: Option<&[usize]>,
) -> Vec<Pelanggaran> {
    let mut peta_alokasi: BTreeMap<&str, &Alokasi> = BTreeMap::new();
    for a in &data.alokasi {
        peta_alokasi.entry(a.id.as_str()).or_insert(a);
    }
    let cocok = |subjek: &Subjek, p: &Penempatan| {
        subjek_cocok_penempatan_peta(data, subjek, p, &peta_alokasi)
    };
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
                    if cocok(subjek, p)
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
                    if cocok(subjek, p) && !hari_ids.contains(&p.hari_id) {
                        tambah(
                            aturan.bobot,
                            format!(
                                "{0} is outside the day bound for {1} / di luar batas hari {1}",
                                p.alokasi_id,
                                subjek.encode()
                            ),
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
                    if cocok(subjek, p) {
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
                    if cocok(subjek, p)
                        && !(hari_id.as_deref().map(|h| h == p.hari_id).unwrap_or(true)
                            && slot_id
                                .as_deref()
                                .map(|s| s == p.slot_mulai_id)
                                .unwrap_or(true))
                    {
                        tambah(
                            aturan.bobot,
                            format!(
                                "{0} is not at the preference for {1} / tidak pada preferensi {1}",
                                p.alokasi_id,
                                subjek.encode()
                            ),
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
                            format!(
                                "{jumlah} sessions share day {hari} / sesi berbagi hari {hari}"
                            ),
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
                    for p in penempatan.iter().filter(|p| cocok(subjek, p)) {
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
                        .filter(|p| cocok(subjek, p))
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

/// One relevant hard `maks_jp` rule for a unit, pre-digested for the
/// hot path: which counter to read, and whether a candidate matches
/// the rule subject (room subjects depend on the candidate's room,
/// every other subject is fixed per unit).
#[derive(Clone, Copy, Debug)]
struct InfoMaks {
    penghitung: usize,
    cocok_tanpa_ruang: bool,
    ruang_subjek: Option<usize>,
    maks_hari: Option<u32>,
    maks_minggu: Option<u32>,
}

/// One relevant hard `berurutan` rule for a unit. Allocation identity
/// is an interned code, so equal ids share a code exactly like the
/// string comparisons in `alasan_tolak`.
#[derive(Clone, Copy, Debug)]
struct InfoBerurutan {
    sebelum_kode: usize,
    sesudah_kode: usize,
    sebagai_sesudah: bool,
    sebagai_sebelum: bool,
}

/// Per-unit precomputed data for index-based feasibility checks.
/// Only hard rules already judged relevant for the unit appear here,
/// mirroring the rule set `alasan_tolak` would check.
#[derive(Clone, Debug)]
struct InfoUnit {
    guru_idx: Vec<usize>,
    peserta_idx: Vec<usize>,
    /// Participant indices that conflict with this unit's participants.
    /// Sorted participant indices conflicting with this unit.
    peserta_bentrok: Vec<usize>,
    alokasi_kode: usize,
    /// Interned participant-list identity, for `distribusi` counters.
    peserta_kunci: usize,
    /// (counter index, max periods per day) per relevant rule.
    distribusi: Vec<(usize, u32)>,
    maks: Vec<InfoMaks>,
    tidak_hari_sama: Vec<usize>,
    mulai_bersamaan: Vec<usize>,
    berurutan: Vec<InfoBerurutan>,
    /// Room subsets this unit's remaining demand counts against
    /// (Hall-style room capacity pruning): every subset that covers
    /// all rooms its statically feasible candidates can use. Empty
    /// when the unit can avoid rooms entirely.
    subset_ruang: Vec<usize>,
}

/// One placed unit on the search stack.
#[derive(Clone, Copy, Debug)]
struct Entri {
    unit: usize,
    kandidat: usize,
    hari_idx: usize,
    urutan_mulai: u32,
    urutan_selesai: u32,
}

/// Per `mulai_bersamaan` rule: session -> (allocation code, day
/// index, start slot index) of placed partners, in placement order.
type KeadaanMulai = Vec<BTreeMap<u32, Vec<(usize, usize, usize)>>>;

#[derive(Clone, Debug)]
struct PenghitungMaks {
    per_hari: Vec<u32>,
    per_minggu: u32,
}

/// Everything `siapkan` precomputes before the search: per-unit info,
/// materialized candidate placements, static feasibility, and the
/// empty incremental counters the search then maintains.
struct Siapan {
    info: Vec<InfoUnit>,
    penempatan_kandidat: Vec<Vec<Penempatan>>,
    /// Candidate passes every check that does not depend on other
    /// placements (room capacity, dated exceptions, static hard
    /// rules). Computed once via `alasan_tolak` on an empty board.
    statis_layak: Vec<Vec<bool>>,
    jumlah_slot: usize,
    jumlah_hari: usize,
    hitung_distribusi: Vec<BTreeMap<(usize, usize), u32>>,
    hitung_maks: Vec<PenghitungMaks>,
    hitung_tidak: Vec<Vec<u32>>,
    /// Per rule: session -> (allocation code, day index, start slot
    /// index) of placed partners, in placement order.
    keadaan_mulai: KeadaanMulai,
    /// Room-capacity pruning state, indexed by room subset mask.
    /// Supply of a subset is the number of distinct (room, slot)
    /// pairs any statically feasible candidate can occupy in it —
    /// an overestimate of what placements can use, so demand above
    /// supply proves the branch impossible. Empty when there are
    /// too many rooms to enumerate subsets.
    pasokan_subset_ruang: Vec<u32>,
    sisa_permintaan_subset_ruang: Vec<i64>,
    subset_per_ruang: Vec<Vec<usize>>,
    ruang_ids: Vec<Id>,
    terkait_aturan: Vec<Vec<usize>>,
}

fn intern(peta: &mut BTreeMap<String, usize>, id: &str) -> usize {
    let berikut = peta.len();
    *peta.entry(id.to_string()).or_insert(berikut)
}

/// Fill candidate index mirrors and precompute the hot-path data.
/// Runs once per solve; the search itself then compares only
/// integers and reads counters instead of scanning placements and
/// formatting rejection strings.
fn siapkan(
    data: &Data,
    units: &[Unit],
    kandidat: &mut [Vec<Kandidat>],
    aturan_keras_relevan: &[Vec<usize>],
) -> Siapan {
    let mut hari_peta: BTreeMap<String, usize> = BTreeMap::new();
    for h in &data.hari {
        intern(&mut hari_peta, &h.id);
    }
    let mut slot_peta: BTreeMap<String, usize> = BTreeMap::new();
    for s in &data.slot {
        intern(&mut slot_peta, &s.id);
    }
    let mut ruang_peta: BTreeMap<String, usize> = BTreeMap::new();
    for r in &data.ruang {
        intern(&mut ruang_peta, &r.id);
    }
    for a in &data.alokasi {
        for r in &a.ruang_ids {
            intern(&mut ruang_peta, r);
        }
    }
    let mut guru_peta: BTreeMap<String, usize> = BTreeMap::new();
    for a in &data.alokasi {
        for g in &a.guru_ids {
            intern(&mut guru_peta, g);
        }
    }
    let mut peserta_peta: BTreeMap<String, usize> = BTreeMap::new();
    for u in units {
        for p in &u.peserta {
            intern(&mut peserta_peta, p);
        }
    }
    let mut alokasi_peta: BTreeMap<String, usize> = BTreeMap::new();
    for a in &data.alokasi {
        intern(&mut alokasi_peta, &a.id);
    }
    for aturan in &data.aturan {
        match &aturan.jenis {
            AturanJenis::Larangan { subjek, .. }
            | AturanJenis::BatasHari { subjek, .. }
            | AturanJenis::BatasJam { subjek, .. }
            | AturanJenis::Preferensi { subjek, .. }
            | AturanJenis::MaksJp { subjek, .. } => match subjek {
                Subjek::Ruang(id) => {
                    intern(&mut ruang_peta, id);
                }
                Subjek::Alokasi(id) => {
                    intern(&mut alokasi_peta, id);
                }
                _ => {}
            },
            AturanJenis::TidakHariSama { alokasi_ids }
            | AturanJenis::MulaiBersamaan { alokasi_ids } => {
                for id in alokasi_ids {
                    intern(&mut alokasi_peta, id);
                }
            }
            AturanJenis::Berurutan { sebelum, sesudah } => {
                intern(&mut alokasi_peta, sebelum);
                intern(&mut alokasi_peta, sesudah);
            }
            AturanJenis::Distribusi { alokasi_id, .. } => {
                intern(&mut alokasi_peta, alokasi_id);
            }
        }
    }

    for daftar in kandidat.iter_mut() {
        for k in daftar.iter_mut() {
            k.hari_idx = hari_peta[k.hari_id.as_str()];
            k.slot_mulai_idx = slot_peta[k.slot_mulai_id.as_str()];
            k.slot_idx = k.slot_ids.iter().map(|s| slot_peta[s.as_str()]).collect();
            k.ruang_idx = k.ruang_id.as_ref().map(|r| ruang_peta[r.as_str()]);
        }
    }

    // One counter per hard rule of each counted kind; map rule index
    // to its counter index.
    let jumlah_hari = data.hari.len();
    let mut peta_distribusi: BTreeMap<usize, usize> = BTreeMap::new();
    let mut peta_maks: BTreeMap<usize, usize> = BTreeMap::new();
    let mut peta_tidak: BTreeMap<usize, usize> = BTreeMap::new();
    let mut peta_mulai: BTreeMap<usize, usize> = BTreeMap::new();
    for (indeks, aturan) in data.aturan.iter().enumerate() {
        if aturan.kekuatan != Kekuatan::Keras {
            continue;
        }
        match &aturan.jenis {
            AturanJenis::Distribusi { .. } => {
                let berikut = peta_distribusi.len();
                peta_distribusi.insert(indeks, berikut);
            }
            AturanJenis::MaksJp { .. } => {
                let berikut = peta_maks.len();
                peta_maks.insert(indeks, berikut);
            }
            AturanJenis::TidakHariSama { .. } => {
                let berikut = peta_tidak.len();
                peta_tidak.insert(indeks, berikut);
            }
            AturanJenis::MulaiBersamaan { .. } => {
                let berikut = peta_mulai.len();
                peta_mulai.insert(indeks, berikut);
            }
            _ => {}
        }
    }

    let mut peserta_kunci_peta: BTreeMap<Vec<Id>, usize> = BTreeMap::new();
    let mut info = Vec::with_capacity(units.len());
    for (idx, unit) in units.iter().enumerate() {
        let alokasi = &data.alokasi[unit.alokasi_idx];
        let mut peserta_bentrok: Vec<usize> = peserta_peta
            .iter()
            .filter(|(id, _)| data.peserta_bentrok(&unit.peserta, std::slice::from_ref(*id)))
            .map(|(_, &pidx)| pidx)
            .collect();
        peserta_bentrok.sort_unstable();
        let berikut = peserta_kunci_peta.len();
        let peserta_kunci = *peserta_kunci_peta
            .entry(unit.peserta.clone())
            .or_insert(berikut);
        let mut info_unit = InfoUnit {
            guru_idx: alokasi
                .guru_ids
                .iter()
                .map(|g| guru_peta[g.as_str()])
                .collect(),
            peserta_idx: unit
                .peserta
                .iter()
                .map(|p| peserta_peta[p.as_str()])
                .collect(),
            peserta_bentrok,
            alokasi_kode: alokasi_peta[alokasi.id.as_str()],
            peserta_kunci,
            distribusi: Vec::new(),
            maks: Vec::new(),
            tidak_hari_sama: Vec::new(),
            mulai_bersamaan: Vec::new(),
            berurutan: Vec::new(),
            subset_ruang: Vec::new(),
        };
        for &indeks_aturan in &aturan_keras_relevan[idx] {
            match &data.aturan[indeks_aturan].jenis {
                AturanJenis::Distribusi {
                    maks_jp_per_hari, ..
                } => info_unit
                    .distribusi
                    .push((peta_distribusi[&indeks_aturan], *maks_jp_per_hari)),
                AturanJenis::MaksJp {
                    subjek,
                    maks_per_hari,
                    maks_per_minggu,
                } => {
                    let (cocok_tanpa_ruang, ruang_subjek) = match subjek {
                        Subjek::Ruang(id) => (false, Some(ruang_peta[id.as_str()])),
                        _ => (
                            subjek_cocok(data, subjek, alokasi, &unit.peserta, &None),
                            None,
                        ),
                    };
                    info_unit.maks.push(InfoMaks {
                        penghitung: peta_maks[&indeks_aturan],
                        cocok_tanpa_ruang,
                        ruang_subjek,
                        maks_hari: *maks_per_hari,
                        maks_minggu: *maks_per_minggu,
                    });
                }
                AturanJenis::TidakHariSama { .. } => {
                    info_unit.tidak_hari_sama.push(peta_tidak[&indeks_aturan])
                }
                AturanJenis::MulaiBersamaan { .. } => {
                    info_unit.mulai_bersamaan.push(peta_mulai[&indeks_aturan])
                }
                AturanJenis::Berurutan { sebelum, sesudah } => {
                    info_unit.berurutan.push(InfoBerurutan {
                        sebelum_kode: alokasi_peta[sebelum.as_str()],
                        sesudah_kode: alokasi_peta[sesudah.as_str()],
                        sebagai_sesudah: &alokasi.id == sesudah,
                        sebagai_sebelum: &alokasi.id == sebelum,
                    })
                }
                // Static kinds are already settled by statis_layak.
                _ => {}
            }
        }
        info.push(info_unit);
    }

    let statis_layak: Vec<Vec<bool>> = units
        .iter()
        .enumerate()
        .map(|(idx, unit)| {
            kandidat[idx]
                .iter()
                .map(|k| {
                    alasan_tolak(data, unit, k, &[], &[], &aturan_keras_relevan[idx]).is_empty()
                })
                .collect()
        })
        .collect();
    let penempatan_kandidat: Vec<Vec<Penempatan>> = units
        .iter()
        .enumerate()
        .map(|(idx, unit)| {
            kandidat[idx]
                .iter()
                .map(|k| ke_penempatan(data, unit, k))
                .collect()
        })
        .collect();

    // Room-capacity (Hall) pruning data. Enumerating room subsets
    // is only worthwhile for a handful of rooms.
    let jumlah_ruang = ruang_peta.len();
    let mut ruang_ids = vec![String::new(); jumlah_ruang];
    for (id, &idx) in &ruang_peta {
        ruang_ids[idx] = id.clone();
    }
    let (pasokan_subset_ruang, sisa_permintaan_subset_ruang, subset_per_ruang) =
        if jumlah_ruang == 0 || jumlah_ruang > 6 {
            (Vec::new(), Vec::new(), vec![Vec::new(); jumlah_ruang])
        } else {
            let jumlah_subset = 1usize << jumlah_ruang;
            let mut pasangan: std::collections::BTreeSet<(usize, usize)> =
                std::collections::BTreeSet::new();
            for (idx, daftar) in kandidat.iter().enumerate() {
                for (k_idx, k) in daftar.iter().enumerate() {
                    if statis_layak[idx][k_idx] {
                        if let Some(ruang) = k.ruang_idx {
                            for &slot in &k.slot_idx {
                                pasangan.insert((ruang, slot));
                            }
                        }
                    }
                }
            }
            let mut pasokan = vec![0u32; jumlah_subset];
            for (subset, nilai) in pasokan.iter_mut().enumerate() {
                *nilai = pasangan
                    .iter()
                    .filter(|&&(ruang, _)| subset & (1 << ruang) != 0)
                    .count() as u32;
            }
            let mut sisa = vec![0i64; jumlah_subset];
            for (idx, unit) in units.iter().enumerate() {
                let mut opsi_mask = 0usize;
                let mut bisa_tanpa_ruang = false;
                for (k_idx, k) in kandidat[idx].iter().enumerate() {
                    if !statis_layak[idx][k_idx] {
                        continue;
                    }
                    match k.ruang_idx {
                        Some(ruang) => opsi_mask |= 1 << ruang,
                        None => bisa_tanpa_ruang = true,
                    }
                }
                if bisa_tanpa_ruang || opsi_mask == 0 {
                    continue;
                }
                for (subset, nilai) in sisa.iter_mut().enumerate() {
                    if opsi_mask & !subset == 0 {
                        info[idx].subset_ruang.push(subset);
                        *nilai += unit.panjang as i64;
                    }
                }
            }
            let subset_per_ruang: Vec<Vec<usize>> = (0..jumlah_ruang)
                .map(|ruang| {
                    (0..jumlah_subset)
                        .filter(|subset| subset & (1 << ruang) != 0)
                        .collect()
                })
                .collect();
            (pasokan, sisa, subset_per_ruang)
        };

    // Rule-linked unit adjacency for local-search cost updates.
    let terkait_aturan: Vec<Vec<usize>> = (0..units.len())
        .map(|a| {
            (0..units.len())
                .filter(|&b| {
                    b != a
                        && (info[a].alokasi_kode == info[b].alokasi_kode
                            || info[a]
                                .tidak_hari_sama
                                .iter()
                                .any(|c| info[b].tidak_hari_sama.contains(c))
                            || info[a]
                                .mulai_bersamaan
                                .iter()
                                .any(|c| info[b].mulai_bersamaan.contains(c))
                            || info[a]
                                .maks
                                .iter()
                                .any(|m| info[b].maks.iter().any(|n| n.penghitung == m.penghitung))
                            || info[a].berurutan.iter().any(|r| {
                                info[b].alokasi_kode == r.sebelum_kode
                                    || info[b].alokasi_kode == r.sesudah_kode
                            })
                            || info[b].berurutan.iter().any(|r| {
                                info[a].alokasi_kode == r.sebelum_kode
                                    || info[a].alokasi_kode == r.sesudah_kode
                            }))
                })
                .collect()
        })
        .collect();

    Siapan {
        info,
        penempatan_kandidat,
        statis_layak,
        pasokan_subset_ruang,
        sisa_permintaan_subset_ruang,
        subset_per_ruang,
        ruang_ids,
        terkait_aturan,
        jumlah_slot: slot_peta.len(),
        jumlah_hari,
        hitung_distribusi: vec![BTreeMap::new(); peta_distribusi.len()],
        hitung_maks: vec![
            PenghitungMaks {
                per_hari: vec![0; jumlah_hari],
                per_minggu: 0,
            };
            peta_maks.len()
        ],
        hitung_tidak: vec![vec![0; jumlah_hari]; peta_tidak.len()],
        keadaan_mulai: vec![BTreeMap::new(); peta_mulai.len()],
    }
}

struct Pencari<'a> {
    data: &'a Data,
    units: Vec<Unit>,
    kandidat: Vec<Vec<Kandidat>>,
    info: Vec<InfoUnit>,
    penempatan_kandidat: Vec<Vec<Penempatan>>,
    statis_layak: Vec<Vec<bool>>,
    terpasang: Vec<Penempatan>,
    tumpukan: Vec<Entri>,
    /// Stack positions per slot index, for conflict checks without
    /// scanning all placements.
    per_slot: Vec<Vec<usize>>,
    jumlah_hari: usize,
    hitung_distribusi: Vec<BTreeMap<(usize, usize), u32>>,
    hitung_maks: Vec<PenghitungMaks>,
    hitung_tidak: Vec<Vec<u32>>,
    keadaan_mulai: KeadaanMulai,
    pasokan_subset_ruang: Vec<u32>,
    sisa_permintaan_subset_ruang: Vec<i64>,
    terpakai_subset_ruang: Vec<u32>,
    subset_per_ruang: Vec<Vec<usize>>,
    ruang_ids: Vec<Id>,
    aturan_keras_relevan: Vec<Vec<usize>>,
    aturan_lunak_relevan: Vec<Vec<usize>>,
    /// Which units are currently on the stack (dynamic ordering).
    terpasang_unit: Vec<bool>,
    /// Candidate currently chosen per unit, when placed.
    pilihan_unit: Vec<Option<usize>>,
    /// Units whose conflict cost can change when this unit moves
    /// through a shared rule counter (slot-overlap conflicts are
    /// found through `per_slot` instead).
    terkait_aturan: Vec<Vec<usize>>,
    batas_node: u64,
    batas_waktu: Option<Duration>,
    /// Internal first-phase slice: stop the static-order search at
    /// this absolute node count / elapsed time so the dynamic-order
    /// phase can take over with the remaining user budget. `None`
    /// in the second phase and whenever the user budget is smaller.
    batas_node_irisan: Option<u64>,
    batas_waktu_irisan: Option<Duration>,
    /// The search stopped because the internal slice ran out, not
    /// because a user limit or cancellation stopped it.
    irisan_habis: bool,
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
    #[allow(clippy::too_many_arguments)]
    fn baru(
        data: &'a Data,
        units: Vec<Unit>,
        mut kandidat: Vec<Vec<Kandidat>>,
        aturan_keras_relevan: Vec<Vec<usize>>,
        aturan_lunak_relevan: Vec<Vec<usize>>,
        konfigurasi: &KonfigurasiSolver,
        progres: &'a mut dyn FnMut(&ProgresSolver) -> bool,
        mulai: Instant,
        node_awal: u64,
        backtrack_awal: u64,
        batas_node_irisan: Option<u64>,
        batas_waktu_irisan: Option<Duration>,
    ) -> Self {
        let siapan = siapkan(data, &units, &mut kandidat, &aturan_keras_relevan);
        let jumlah_unit = units.len();
        Pencari {
            data,
            units,
            kandidat,
            info: siapan.info,
            penempatan_kandidat: siapan.penempatan_kandidat,
            statis_layak: siapan.statis_layak,
            terpasang: Vec::new(),
            tumpukan: Vec::new(),
            per_slot: vec![Vec::new(); siapan.jumlah_slot],
            jumlah_hari: siapan.jumlah_hari,
            hitung_distribusi: siapan.hitung_distribusi,
            hitung_maks: siapan.hitung_maks,
            hitung_tidak: siapan.hitung_tidak,
            keadaan_mulai: siapan.keadaan_mulai,
            terpakai_subset_ruang: vec![0; siapan.pasokan_subset_ruang.len()],
            pasokan_subset_ruang: siapan.pasokan_subset_ruang,
            sisa_permintaan_subset_ruang: siapan.sisa_permintaan_subset_ruang,
            subset_per_ruang: siapan.subset_per_ruang,
            ruang_ids: siapan.ruang_ids,
            aturan_keras_relevan,
            aturan_lunak_relevan,
            terpasang_unit: vec![false; jumlah_unit],
            pilihan_unit: vec![None; jumlah_unit],
            terkait_aturan: siapan.terkait_aturan,
            batas_node: konfigurasi.batas_node,
            batas_waktu: konfigurasi.batas_waktu,
            batas_node_irisan,
            batas_waktu_irisan,
            irisan_habis: false,
            token_batal: konfigurasi.token_batal.clone(),
            interval_progres: konfigurasi.interval_progres,
            progres,
            mulai,
            node: node_awal,
            backtrack: backtrack_awal,
            pemeriksaan: 0,
            berhenti: None,
            terdalam: Vec::new(),
            alasan_terdalam: Vec::new(),
            kedalaman_alasan: 0,
        }
    }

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
        if let Some(irisan) = self.batas_waktu_irisan {
            if self.mulai.elapsed() >= irisan {
                self.berhenti = Some(StatusHasil::BatasWaktu);
                self.irisan_habis = true;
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

    /// Place candidate `k_idx` of unit `idx` and update every
    /// incremental counter. `lepas` is its exact inverse.
    fn pasang(&mut self, idx: usize, k_idx: usize) {
        self.terpasang_unit[idx] = true;
        self.pilihan_unit[idx] = Some(k_idx);
        let posisi = self.tumpukan.len();
        let (hari_idx, urutan_mulai, urutan_selesai) = {
            let k = &self.kandidat[idx][k_idx];
            (k.hari_idx, k.urutan_mulai, k.urutan_selesai)
        };
        for i in 0..self.kandidat[idx][k_idx].slot_idx.len() {
            let slot = self.kandidat[idx][k_idx].slot_idx[i];
            self.per_slot[slot].push(posisi);
        }
        self.terpasang
            .push(self.penempatan_kandidat[idx][k_idx].clone());
        self.tumpukan.push(Entri {
            unit: idx,
            kandidat: k_idx,
            hari_idx,
            urutan_mulai,
            urutan_selesai,
        });
        self.tambah_penghitung(idx, k_idx);
    }

    /// Add one placement's contribution to every incremental
    /// counter. `kurangi_penghitung` is its exact inverse.
    fn tambah_penghitung(&mut self, idx: usize, k_idx: usize) {
        let (hari_idx, slot_mulai_idx, ruang_idx) = {
            let k = &self.kandidat[idx][k_idx];
            (k.hari_idx, k.slot_mulai_idx, k.ruang_idx)
        };
        let panjang = self.units[idx].panjang;
        let peserta_kunci = self.info[idx].peserta_kunci;
        for i in 0..self.info[idx].distribusi.len() {
            let (penghitung, _) = self.info[idx].distribusi[i];
            *self.hitung_distribusi[penghitung]
                .entry((peserta_kunci, hari_idx))
                .or_default() += panjang;
        }
        for i in 0..self.info[idx].maks.len() {
            let m = self.info[idx].maks[i];
            if m.cocok_tanpa_ruang || (m.ruang_subjek.is_some() && m.ruang_subjek == ruang_idx) {
                self.hitung_maks[m.penghitung].per_hari[hari_idx] += panjang;
                self.hitung_maks[m.penghitung].per_minggu += panjang;
            }
        }
        for i in 0..self.info[idx].tidak_hari_sama.len() {
            let penghitung = self.info[idx].tidak_hari_sama[i];
            self.hitung_tidak[penghitung][hari_idx] += 1;
        }
        let sesi_ke = self.units[idx].sesi_ke;
        let alokasi_kode = self.info[idx].alokasi_kode;
        for i in 0..self.info[idx].mulai_bersamaan.len() {
            let penghitung = self.info[idx].mulai_bersamaan[i];
            self.keadaan_mulai[penghitung]
                .entry(sesi_ke)
                .or_default()
                .push((alokasi_kode, hari_idx, slot_mulai_idx));
        }
        for i in 0..self.info[idx].subset_ruang.len() {
            let subset = self.info[idx].subset_ruang[i];
            self.sisa_permintaan_subset_ruang[subset] -= panjang as i64;
        }
        if let Some(ruang) = ruang_idx {
            for i in 0..self.subset_per_ruang[ruang].len() {
                let subset = self.subset_per_ruang[ruang][i];
                self.terpakai_subset_ruang[subset] += panjang;
            }
        }
    }

    fn kurangi_penghitung(&mut self, idx: usize, k_idx: usize) {
        let (hari_idx, slot_mulai_idx, ruang_idx) = {
            let k = &self.kandidat[idx][k_idx];
            (k.hari_idx, k.slot_mulai_idx, k.ruang_idx)
        };
        let panjang = self.units[idx].panjang;
        let peserta_kunci = self.info[idx].peserta_kunci;
        for i in 0..self.info[idx].distribusi.len() {
            let (penghitung, _) = self.info[idx].distribusi[i];
            let kunci = (peserta_kunci, hari_idx);
            if let Some(jumlah) = self.hitung_distribusi[penghitung].get_mut(&kunci) {
                *jumlah -= panjang;
                if *jumlah == 0 {
                    self.hitung_distribusi[penghitung].remove(&kunci);
                }
            }
        }
        for i in 0..self.info[idx].maks.len() {
            let m = self.info[idx].maks[i];
            if m.cocok_tanpa_ruang || (m.ruang_subjek.is_some() && m.ruang_subjek == ruang_idx) {
                self.hitung_maks[m.penghitung].per_hari[hari_idx] -= panjang;
                self.hitung_maks[m.penghitung].per_minggu -= panjang;
            }
        }
        for i in 0..self.info[idx].tidak_hari_sama.len() {
            let penghitung = self.info[idx].tidak_hari_sama[i];
            self.hitung_tidak[penghitung][hari_idx] -= 1;
        }
        let sesi_ke = self.units[idx].sesi_ke;
        let alokasi_kode = self.info[idx].alokasi_kode;
        for i in 0..self.info[idx].mulai_bersamaan.len() {
            let penghitung = self.info[idx].mulai_bersamaan[i];
            if let Some(daftar) = self.keadaan_mulai[penghitung].get_mut(&sesi_ke) {
                let sasaran = (alokasi_kode, hari_idx, slot_mulai_idx);
                if let Some(pos) = daftar.iter().rposition(|&x| x == sasaran) {
                    daftar.remove(pos);
                }
            }
        }
        for i in 0..self.info[idx].subset_ruang.len() {
            let subset = self.info[idx].subset_ruang[i];
            self.sisa_permintaan_subset_ruang[subset] += panjang as i64;
        }
        if let Some(ruang) = ruang_idx {
            for i in 0..self.subset_per_ruang[ruang].len() {
                let subset = self.subset_per_ruang[ruang][i];
                self.terpakai_subset_ruang[subset] -= panjang;
            }
        }
    }

    fn lepas(&mut self) {
        let Some(entri) = self.tumpukan.pop() else {
            return;
        };
        self.terpasang.pop();
        let posisi = self.tumpukan.len();
        let (idx, k_idx) = (entri.unit, entri.kandidat);
        self.terpasang_unit[idx] = false;
        self.pilihan_unit[idx] = None;
        for i in 0..self.kandidat[idx][k_idx].slot_idx.len() {
            let slot = self.kandidat[idx][k_idx].slot_idx[i];
            let daftar = &mut self.per_slot[slot];
            if daftar.last() == Some(&posisi) {
                daftar.pop();
            } else {
                daftar.retain(|&i| i != posisi);
            }
        }
        self.kurangi_penghitung(idx, k_idx);
    }

    /// Remove one unit's placement wherever it sits on the stack
    /// (local-search moves are not LIFO). Stack positions above it
    /// shift down; per-slot lists are adjusted to match.
    fn lepas_unit(&mut self, idx: usize) {
        let Some(posisi) = self.tumpukan.iter().position(|e| e.unit == idx) else {
            return;
        };
        let entri = self.tumpukan.remove(posisi);
        self.terpasang.remove(posisi);
        self.terpasang_unit[idx] = false;
        self.pilihan_unit[idx] = None;
        for daftar in self.per_slot.iter_mut() {
            daftar.retain(|&i| i != posisi);
            for i in daftar.iter_mut() {
                if *i > posisi {
                    *i -= 1;
                }
            }
        }
        self.kurangi_penghitung(idx, entri.kandidat);
    }

    /// Room-capacity pruning: when the remaining period demand that
    /// can only use rooms in some subset exceeds that subset's
    /// remaining (room, slot) supply, no completion exists below
    /// this branch. Returns the bilingual reason when pruned.
    fn alasan_ruang_penuh(&self) -> Option<String> {
        for subset in 0..self.pasokan_subset_ruang.len() {
            let sisa_pasokan =
                self.pasokan_subset_ruang[subset] - self.terpakai_subset_ruang[subset];
            if self.sisa_permintaan_subset_ruang[subset] > sisa_pasokan as i64 {
                let ruang: Vec<&str> = (0..self.ruang_ids.len())
                    .filter(|ruang| subset & (1 << ruang) != 0)
                    .map(|ruang| self.ruang_ids[ruang].as_str())
                    .collect();
                return Some(format!(
                    "room capacity: remaining demand {0} periods can only use room(s) {1}, with {2} room-slots left / kapasitas ruang: sisa kebutuhan {0} JP hanya dapat memakai ruang {1}, tersisa {2} slot-ruang",
                    self.sisa_permintaan_subset_ruang[subset],
                    ruang.join("+"),
                    sisa_pasokan
                ));
            }
        }
        None
    }

    /// Boolean feasibility of one candidate over the current stack:
    /// exactly `alasan_tolak(...).is_empty()`, but index-based,
    /// early-exit, and without building reason strings. Static
    /// checks were settled in `siapkan`; dynamic checks read the
    /// incremental counters and the per-slot overlap lists.
    fn layak(&self, idx: usize, k_idx: usize) -> bool {
        if !self.statis_layak[idx][k_idx] {
            return false;
        }
        let unit = &self.units[idx];
        let info = &self.info[idx];
        let k = &self.kandidat[idx][k_idx];
        // Deduplicate overlap entries on the stack; past the small
        // buffer a repeat check is harmless, so no allocation here.
        let mut terlihat = [0usize; 24];
        let mut jumlah_terlihat = 0usize;
        for &slot in &k.slot_idx {
            for &posisi in &self.per_slot[slot] {
                if terlihat[..jumlah_terlihat].contains(&posisi) {
                    continue;
                }
                if jumlah_terlihat < terlihat.len() {
                    terlihat[jumlah_terlihat] = posisi;
                    jumlah_terlihat += 1;
                }
                let lain_entri = &self.tumpukan[posisi];
                let lain = &self.info[lain_entri.unit];
                if info.guru_idx.iter().any(|g| lain.guru_idx.contains(g)) {
                    return false;
                }
                if lain
                    .peserta_idx
                    .iter()
                    .any(|p| info.peserta_bentrok.binary_search(p).is_ok())
                {
                    return false;
                }
                if k.ruang_idx.is_some()
                    && k.ruang_idx == self.kandidat[lain_entri.unit][lain_entri.kandidat].ruang_idx
                {
                    return false;
                }
            }
        }
        for &(penghitung, maks) in &info.distribusi {
            let sudah = self.hitung_distribusi[penghitung]
                .get(&(info.peserta_kunci, k.hari_idx))
                .copied()
                .unwrap_or(0);
            if sudah + unit.panjang > maks {
                return false;
            }
        }
        for m in &info.maks {
            let cocok =
                m.cocok_tanpa_ruang || (m.ruang_subjek.is_some() && m.ruang_subjek == k.ruang_idx);
            if cocok {
                let hitung = &self.hitung_maks[m.penghitung];
                if m.maks_hari
                    .map(|maks| hitung.per_hari[k.hari_idx] + unit.panjang > maks)
                    .unwrap_or(false)
                    || m.maks_minggu
                        .map(|maks| hitung.per_minggu + unit.panjang > maks)
                        .unwrap_or(false)
                {
                    return false;
                }
            }
        }
        for &penghitung in &info.tidak_hari_sama {
            if self.hitung_tidak[penghitung][k.hari_idx] > 0 {
                return false;
            }
        }
        for &penghitung in &info.mulai_bersamaan {
            if let Some(daftar) = self.keadaan_mulai[penghitung].get(&unit.sesi_ke) {
                if daftar.iter().any(|&(kode, hari, slot)| {
                    kode != info.alokasi_kode && (hari != k.hari_idx || slot != k.slot_mulai_idx)
                }) {
                    return false;
                }
            }
        }
        for b in &info.berurutan {
            if b.sebagai_sesudah {
                if let Some(e) = self.tumpukan.iter().find(|e| {
                    self.info[e.unit].alokasi_kode == b.sebelum_kode
                        && self.units[e.unit].sesi_ke == unit.sesi_ke
                }) {
                    if !(e.hari_idx == k.hari_idx && e.urutan_selesai + 1 == k.urutan_mulai) {
                        return false;
                    }
                }
            }
            if b.sebagai_sebelum {
                if let Some(e) = self.tumpukan.iter().find(|e| {
                    self.info[e.unit].alokasi_kode == b.sesudah_kode
                        && self.units[e.unit].sesi_ke == unit.sesi_ke
                }) {
                    if !(e.hari_idx == k.hari_idx && k.urutan_selesai + 1 == e.urutan_mulai) {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn tumpang_tindih(&self, kandidat: &Kandidat) -> Vec<&Penempatan> {
        let mut indeks: Vec<usize> = Vec::new();
        for &slot in &kandidat.slot_idx {
            for &i in &self.per_slot[slot] {
                if !indeks.contains(&i) {
                    indeks.push(i);
                }
            }
        }
        indeks.sort_unstable();
        indeks.iter().map(|&i| &self.terpasang[i]).collect()
    }

    /// Rejection-reason counts over every candidate of a unit,
    /// recomputed with the string-building reference check. Only
    /// called when reasons are actually reported, against the same
    /// placements the search just tried, so counts match what the
    /// search itself observed.
    fn hitung_alasan_unit(&self, idx: usize) -> BTreeMap<String, u32> {
        let mut hitung: BTreeMap<String, u32> = BTreeMap::new();
        for k in &self.kandidat[idx] {
            let tumpang = self.tumpang_tindih(k);
            for alasan in alasan_tolak(
                self.data,
                &self.units[idx],
                k,
                &self.terpasang,
                &tumpang,
                &self.aturan_keras_relevan[idx],
            ) {
                *hitung.entry(alasan).or_default() += 1;
            }
        }
        hitung
    }

    fn catat_alasan(&mut self, kedalaman: usize, alasan: Vec<String>) {
        if kedalaman > self.kedalaman_alasan
            || (kedalaman == self.kedalaman_alasan && self.alasan_terdalam.is_empty())
        {
            self.kedalaman_alasan = kedalaman;
            self.alasan_terdalam = alasan;
        }
    }

    /// Order candidates (by index): smallest added soft weight, then
    /// spread (periods of the same allocation that day), then time
    /// position, then room. The added soft weight is the exact
    /// difference full re-scoring would give, computed from per-rule
    /// aggregates over the current placements instead of re-scoring
    /// every placement for every candidate; `berurutan` rules keep
    /// the full re-score because adding a predecessor can also fix
    /// existing violations.
    fn kandidat_terurut(&self, idx: usize) -> Vec<usize> {
        let unit = &self.units[idx];
        let alokasi = &self.data.alokasi[unit.alokasi_idx];
        let relevan = &self.aturan_lunak_relevan[idx];

        enum Delta {
            /// Per-placement soft rule: delta when the candidate
            /// itself matches the subject and the rule condition.
            PerPenempatan {
                bobot: u32,
                subjek: Subjek,
                jenis: AturanJenis,
            },
            TidakHariSama {
                bobot: u32,
                per_hari: Vec<u32>,
            },
            MulaiBersamaan {
                bobot: u32,
                mulai_per_sesi: BTreeMap<u32, Vec<(usize, usize)>>,
            },
            Distribusi {
                bobot: u32,
                maks: u32,
                jp_per_hari: Vec<u32>,
            },
            MaksJp {
                bobot: u32,
                subjek: Subjek,
                maks_hari: Option<u32>,
                maks_minggu: Option<u32>,
                jp_per_hari: Vec<u32>,
                jp_minggu: u32,
            },
            /// Fallback: full re-score of this one rule.
            SkorUlang {
                indeks_aturan: usize,
                bobot_awal: u32,
            },
            Nol,
        }

        let mut peta_alokasi: BTreeMap<&str, &Alokasi> = BTreeMap::new();
        for a in &self.data.alokasi {
            peta_alokasi.entry(a.id.as_str()).or_insert(a);
        }
        let rujukan: Vec<&Penempatan> = self.terpasang.iter().collect();
        let mut delta_aturan: Vec<Delta> = Vec::with_capacity(relevan.len());
        for &indeks_aturan in relevan {
            let aturan = &self.data.aturan[indeks_aturan];
            let bobot = aturan.bobot;
            let delta = match &aturan.jenis {
                AturanJenis::Larangan { subjek, .. }
                | AturanJenis::BatasHari { subjek, .. }
                | AturanJenis::BatasJam { subjek, .. }
                | AturanJenis::Preferensi { subjek, .. } => Delta::PerPenempatan {
                    bobot,
                    subjek: subjek.clone(),
                    jenis: aturan.jenis.clone(),
                },
                AturanJenis::TidakHariSama { alokasi_ids } => {
                    if alokasi_ids.contains(&alokasi.id) {
                        let mut per_hari = vec![0u32; self.jumlah_hari];
                        for entri in &self.tumpukan {
                            if alokasi_ids
                                .contains(&self.data.alokasi[self.units[entri.unit].alokasi_idx].id)
                            {
                                per_hari[entri.hari_idx] += 1;
                            }
                        }
                        Delta::TidakHariSama { bobot, per_hari }
                    } else {
                        Delta::Nol
                    }
                }
                AturanJenis::MulaiBersamaan { alokasi_ids } => {
                    if alokasi_ids.contains(&alokasi.id) {
                        let mut mulai_per_sesi: BTreeMap<u32, Vec<(usize, usize)>> =
                            BTreeMap::new();
                        for entri in &self.tumpukan {
                            if alokasi_ids
                                .contains(&self.data.alokasi[self.units[entri.unit].alokasi_idx].id)
                            {
                                mulai_per_sesi
                                    .entry(self.units[entri.unit].sesi_ke)
                                    .or_default()
                                    .push((
                                        entri.hari_idx,
                                        self.kandidat[entri.unit][entri.kandidat].slot_mulai_idx,
                                    ));
                            }
                        }
                        Delta::MulaiBersamaan {
                            bobot,
                            mulai_per_sesi,
                        }
                    } else {
                        Delta::Nol
                    }
                }
                AturanJenis::Distribusi {
                    alokasi_id,
                    maks_jp_per_hari,
                } => {
                    if alokasi_id == &alokasi.id {
                        let mut jp_per_hari = vec![0u32; self.jumlah_hari];
                        for entri in &self.tumpukan {
                            let lain = &self.units[entri.unit];
                            if self.data.alokasi[lain.alokasi_idx].id == *alokasi_id
                                && lain.peserta == unit.peserta
                            {
                                jp_per_hari[entri.hari_idx] += lain.panjang;
                            }
                        }
                        Delta::Distribusi {
                            bobot,
                            maks: *maks_jp_per_hari,
                            jp_per_hari,
                        }
                    } else {
                        Delta::Nol
                    }
                }
                AturanJenis::MaksJp {
                    subjek,
                    maks_per_hari,
                    maks_per_minggu,
                } => {
                    let mut jp_per_hari = vec![0u32; self.jumlah_hari];
                    let mut jp_minggu = 0u32;
                    for (entri, penempatan) in self.tumpukan.iter().zip(self.terpasang.iter()) {
                        if subjek_cocok_penempatan_peta(
                            self.data,
                            subjek,
                            penempatan,
                            &peta_alokasi,
                        ) {
                            jp_per_hari[entri.hari_idx] += penempatan.panjang;
                            jp_minggu += penempatan.panjang;
                        }
                    }
                    Delta::MaksJp {
                        bobot,
                        subjek: subjek.clone(),
                        maks_hari: *maks_per_hari,
                        maks_minggu: *maks_per_minggu,
                        jp_per_hari,
                        jp_minggu,
                    }
                }
                AturanJenis::Berurutan { .. } => {
                    let bobot_awal: u32 =
                        pelanggaran_lunak_terfilter(self.data, &rujukan, Some(&[indeks_aturan]))
                            .iter()
                            .map(|p| p.bobot)
                            .sum();
                    Delta::SkorUlang {
                        indeks_aturan,
                        bobot_awal,
                    }
                }
            };
            delta_aturan.push(delta);
        }

        let delta_kandidat = |k_idx: usize, k: &Kandidat| -> u32 {
            let mut total: i64 = 0;
            for delta in &delta_aturan {
                total += match delta {
                    Delta::Nol => 0,
                    Delta::PerPenempatan {
                        bobot,
                        subjek,
                        jenis,
                    } => {
                        if !subjek_cocok(self.data, subjek, alokasi, &unit.peserta, &k.ruang_id) {
                            0
                        } else {
                            let kena = match jenis {
                                AturanJenis::Larangan {
                                    hari_id, slot_id, ..
                                } => {
                                    hari_id.as_deref().map(|h| h == k.hari_id).unwrap_or(true)
                                        && slot_id
                                            .as_deref()
                                            .map(|s| k.slot_ids.iter().any(|x| x == s))
                                            .unwrap_or(true)
                                }
                                AturanJenis::BatasHari { hari_ids, .. } => {
                                    !hari_ids.contains(&k.hari_id)
                                }
                                AturanJenis::BatasJam {
                                    urutan_min,
                                    urutan_maks,
                                    ..
                                } => {
                                    urutan_min.map(|m| k.urutan_mulai < m).unwrap_or(false)
                                        || urutan_maks
                                            .map(|m| k.urutan_selesai > m)
                                            .unwrap_or(false)
                                }
                                AturanJenis::Preferensi {
                                    hari_id, slot_id, ..
                                } => {
                                    !(hari_id.as_deref().map(|h| h == k.hari_id).unwrap_or(true)
                                        && slot_id
                                            .as_deref()
                                            .map(|s| s == k.slot_mulai_id)
                                            .unwrap_or(true))
                                }
                                _ => false,
                            };
                            if kena {
                                *bobot as i64
                            } else {
                                0
                            }
                        }
                    }
                    Delta::TidakHariSama { bobot, per_hari } => {
                        if per_hari[k.hari_idx] >= 1 {
                            *bobot as i64
                        } else {
                            0
                        }
                    }
                    Delta::MulaiBersamaan {
                        bobot,
                        mulai_per_sesi,
                    } => match mulai_per_sesi.get(&unit.sesi_ke) {
                        Some(mulai)
                            if !mulai.is_empty()
                                && !mulai.contains(&(k.hari_idx, k.slot_mulai_idx)) =>
                        {
                            *bobot as i64
                        }
                        _ => 0,
                    },
                    Delta::Distribusi {
                        bobot,
                        maks,
                        jp_per_hari,
                    } => {
                        let sebelum = jp_per_hari[k.hari_idx].saturating_sub(*maks);
                        let sesudah =
                            (jp_per_hari[k.hari_idx] + unit.panjang).saturating_sub(*maks);
                        (*bobot * (sesudah - sebelum)) as i64
                    }
                    Delta::MaksJp {
                        bobot,
                        subjek,
                        maks_hari,
                        maks_minggu,
                        jp_per_hari,
                        jp_minggu,
                    } => {
                        if !subjek_cocok(self.data, subjek, alokasi, &unit.peserta, &k.ruang_id) {
                            0
                        } else {
                            let mut tambah = 0u32;
                            if let Some(maks) = maks_hari {
                                tambah += (jp_per_hari[k.hari_idx] + unit.panjang)
                                    .saturating_sub(*maks)
                                    - jp_per_hari[k.hari_idx].saturating_sub(*maks);
                            }
                            if let Some(maks) = maks_minggu {
                                tambah += (jp_minggu + unit.panjang).saturating_sub(*maks)
                                    - jp_minggu.saturating_sub(*maks);
                            }
                            (*bobot * tambah) as i64
                        }
                    }
                    Delta::SkorUlang {
                        indeks_aturan,
                        bobot_awal,
                    } => {
                        let mut coba = rujukan.clone();
                        coba.push(&self.penempatan_kandidat[idx][k_idx]);
                        let bobot: u32 =
                            pelanggaran_lunak_terfilter(self.data, &coba, Some(&[*indeks_aturan]))
                                .iter()
                                .map(|p| p.bobot)
                                .sum();
                        bobot as i64 - *bobot_awal as i64
                    }
                };
            }
            // Full re-scoring saturated at zero; mirror that.
            total.max(0) as u32
        };

        let mut jp_per_hari = vec![0u32; self.jumlah_hari];
        for entri in &self.tumpukan {
            if self.info[entri.unit].alokasi_kode == self.info[idx].alokasi_kode {
                jp_per_hari[entri.hari_idx] += self.units[entri.unit].panjang;
            }
        }
        let mut dinilai: Vec<(u32, u32, u32, u32, usize)> = self.kandidat[idx]
            .iter()
            .enumerate()
            .map(|(k_idx, k)| {
                (
                    delta_kandidat(k_idx, k),
                    jp_per_hari[k.hari_idx],
                    k.hari_urutan,
                    k.urutan_mulai,
                    k_idx,
                )
            })
            .collect();
        dinilai.sort_by(|a, b| {
            (a.0, a.1, a.2, a.3)
                .cmp(&(b.0, b.1, b.2, b.3))
                .then_with(|| {
                    let ruang_a = self.kandidat[idx][a.4].ruang_id.as_deref().unwrap_or("");
                    let ruang_b = self.kandidat[idx][b.4].ruang_id.as_deref().unwrap_or("");
                    ruang_a.cmp(ruang_b)
                })
        });
        dinilai.into_iter().map(|x| x.4).collect()
    }

    /// Forward checking: every remaining unit must still have at least
    /// one candidate not rejected by the current placements.
    fn maju_masih_mungkin(&mut self, dari: usize) -> Option<String> {
        for idx in dari..self.units.len() {
            let mut ada = false;
            for k_idx in 0..self.kandidat[idx].len() {
                self.pemeriksaan += 1;
                if self.pemeriksaan % 512 == 0 && self.cek_berhenti() {
                    return Some("search stopped / pencarian dihentikan".into());
                }
                if self.layak(idx, k_idx) {
                    ada = true;
                    break;
                }
            }
            if !ada {
                let unit = &self.units[idx];
                let mut daftar: Vec<(String, u32)> =
                    self.hitung_alasan_unit(idx).into_iter().collect();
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
        for k_idx in self.kandidat_terurut(idx) {
            if !self.catat_node() {
                return false;
            }
            if !self.layak(idx, k_idx) {
                continue;
            }
            self.pasang(idx, k_idx);
            if let Some(sebab) = self.alasan_ruang_penuh() {
                self.catat_alasan(idx + 1, vec![sebab]);
                self.lepas();
                self.backtrack += 1;
                continue;
            }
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
        // Reasons are recomputed only now that they may be reported;
        // placements are back to what this unit was tried against,
        // so the counts are the ones the search observed.
        let hitung_alasan = self.hitung_alasan_unit(idx);
        if !hitung_alasan.is_empty() {
            let unit = &self.units[idx];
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

    /// Count one tried candidate against the user node limit, the
    /// internal phase slice, progress reporting, and cancellation.
    /// Returns `false` when the search must stop.
    fn catat_node(&mut self) -> bool {
        if self.berhenti.is_some() {
            return false;
        }
        self.node += 1;
        if self.node > self.batas_node {
            self.berhenti = Some(StatusHasil::BatasNode);
            return false;
        }
        if let Some(irisan) = self.batas_node_irisan {
            if self.node > irisan {
                self.berhenti = Some(StatusHasil::BatasNode);
                self.irisan_habis = true;
                return false;
            }
        }
        if self.interval_progres > 0 && self.node % self.interval_progres == 0 {
            self.laporkan_progres();
            if self.berhenti.is_some() {
                return false;
            }
        } else if self.node % 128 == 0 && self.cek_berhenti() {
            return false;
        }
        true
    }

    /// Dynamic-order exhaustive search (second phase): at every step
    /// place the unplaced unit with the fewest feasible candidates
    /// (minimum-remaining-values), ties broken by the static unit
    /// order, candidates in the same soft/spread/time/room order as
    /// the static search. Computing every domain doubles as forward
    /// checking: a unit with no feasible candidate fails the branch
    /// at once. The search is still exhaustive, so `gagal` from this
    /// phase is a proof, and determinism is preserved by the fixed
    /// tie-breaking. Node counting differs from the static phase by
    /// design: only feasible candidates are ever tried, so each
    /// tried candidate is one node.
    fn cari_mrv(&mut self, terpasang_count: usize) -> bool {
        if self.cek_berhenti() {
            return false;
        }
        if terpasang_count == self.units.len() {
            return true;
        }
        if self.terpasang.len() > self.terdalam.len() {
            self.terdalam = self.terpasang.clone();
        }
        if let Some(sebab) = self.alasan_ruang_penuh() {
            self.catat_alasan(terpasang_count + 1, vec![sebab]);
            return false;
        }
        // Pick the most constrained unplaced unit. Counting stops
        // once a unit is known to have more feasible candidates than
        // the current best, so most units cost only a few checks.
        let mut terbaik: Option<(usize, usize, Vec<bool>)> = None;
        for idx in 0..self.units.len() {
            if self.terpasang_unit[idx] {
                continue;
            }
            let batas_hitung = terbaik.as_ref().map(|(jumlah, _, _)| *jumlah);
            let mut layak_bendera = vec![false; self.kandidat[idx].len()];
            let mut jumlah = 0usize;
            for (k_idx, bendera) in layak_bendera.iter_mut().enumerate() {
                self.pemeriksaan += 1;
                if self.pemeriksaan % 512 == 0 && self.cek_berhenti() {
                    return false;
                }
                if self.layak(idx, k_idx) {
                    *bendera = true;
                    jumlah += 1;
                    if batas_hitung.map(|batas| jumlah > batas).unwrap_or(false) {
                        break;
                    }
                }
            }
            if jumlah == 0 {
                let unit = &self.units[idx];
                let mut daftar: Vec<(String, u32)> =
                    self.hitung_alasan_unit(idx).into_iter().collect();
                daftar.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                let sebab: Vec<String> = daftar
                    .into_iter()
                    .take(4)
                    .map(|(alasan, jumlah)| format!("{alasan} ({jumlah} candidates/kandidat)"))
                    .collect();
                self.catat_alasan(
                    terpasang_count + 1,
                    vec![format!(
                        "allocation {0} session {1} for {2} ran out of candidates / unit alokasi {0} sesi {1} untuk {2} kehabisan kandidat: {3}",
                        self.data.alokasi[unit.alokasi_idx].id,
                        unit.sesi_ke,
                        unit.peserta.join("+"),
                        sebab.join("; ")
                    )],
                );
                return false;
            }
            if batas_hitung.map(|batas| jumlah < batas).unwrap_or(true) {
                terbaik = Some((jumlah, idx, layak_bendera));
            }
        }
        let Some((_, idx, layak_bendera)) = terbaik else {
            return true;
        };
        let urutan: Vec<usize> = self
            .kandidat_terurut(idx)
            .into_iter()
            .filter(|&k_idx| layak_bendera[k_idx])
            .collect();
        for k_idx in urutan {
            if !self.catat_node() {
                return false;
            }
            self.pasang(idx, k_idx);
            if self.cari_mrv(terpasang_count + 1) {
                return true;
            }
            self.lepas();
            self.backtrack += 1;
            if self.berhenti.is_some() {
                return false;
            }
        }
        let hitung_alasan = self.hitung_alasan_unit(idx);
        if !hitung_alasan.is_empty() {
            let unit = &self.units[idx];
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
            self.catat_alasan(terpasang_count, ringkas);
        }
        false
    }

    /// Hard-conflict cost of one candidate against the other placed
    /// units (its own placement, when present, is excluded). Zero
    /// exactly when the candidate could be placed over the others
    /// without breaking a hard rule; statically infeasible
    /// candidates cost a dominating constant. Counts mirror the
    /// rejection kinds of `alasan_tolak`, weighted by excess where a
    /// gradient helps local search.
    fn biaya_konflik(&self, idx: usize, k_idx: usize) -> u32 {
        if !self.statis_layak[idx][k_idx] {
            return 10_000;
        }
        let unit = &self.units[idx];
        let info = &self.info[idx];
        let k = &self.kandidat[idx][k_idx];
        let sendiri = self.pilihan_unit[idx].map(|k_lama| {
            let lama = &self.kandidat[idx][k_lama];
            (lama.hari_idx, lama.ruang_idx)
        });
        let mut biaya = 0u32;
        let mut terlihat = [0usize; 24];
        let mut jumlah_terlihat = 0usize;
        for &slot in &k.slot_idx {
            for &posisi in &self.per_slot[slot] {
                if terlihat[..jumlah_terlihat].contains(&posisi) {
                    continue;
                }
                if jumlah_terlihat < terlihat.len() {
                    terlihat[jumlah_terlihat] = posisi;
                    jumlah_terlihat += 1;
                }
                let lain_entri = &self.tumpukan[posisi];
                if lain_entri.unit == idx {
                    continue;
                }
                let lain = &self.info[lain_entri.unit];
                if info.guru_idx.iter().any(|g| lain.guru_idx.contains(g)) {
                    biaya += 1;
                }
                if lain
                    .peserta_idx
                    .iter()
                    .any(|p| info.peserta_bentrok.binary_search(p).is_ok())
                {
                    biaya += 1;
                }
                if k.ruang_idx.is_some()
                    && k.ruang_idx == self.kandidat[lain_entri.unit][lain_entri.kandidat].ruang_idx
                {
                    biaya += 1;
                }
            }
        }
        for &(penghitung, maks) in &info.distribusi {
            let mut sudah = self.hitung_distribusi[penghitung]
                .get(&(info.peserta_kunci, k.hari_idx))
                .copied()
                .unwrap_or(0);
            if let Some((hari_lama, _)) = sendiri {
                if hari_lama == k.hari_idx {
                    sudah -= unit.panjang;
                }
            }
            biaya += (sudah + unit.panjang).saturating_sub(maks);
        }
        for m in &info.maks {
            let cocok =
                m.cocok_tanpa_ruang || (m.ruang_subjek.is_some() && m.ruang_subjek == k.ruang_idx);
            if !cocok {
                continue;
            }
            let hitung = &self.hitung_maks[m.penghitung];
            let sendiri_cocok = sendiri
                .map(|(_, ruang_lama)| {
                    m.cocok_tanpa_ruang
                        || (m.ruang_subjek.is_some() && m.ruang_subjek == ruang_lama)
                })
                .unwrap_or(false);
            if let Some(maks) = m.maks_hari {
                let mut sudah = hitung.per_hari[k.hari_idx];
                if sendiri_cocok && sendiri.map(|(hari, _)| hari) == Some(k.hari_idx) {
                    sudah -= unit.panjang;
                }
                biaya += (sudah + unit.panjang).saturating_sub(maks);
            }
            if let Some(maks) = m.maks_minggu {
                let mut sudah = hitung.per_minggu;
                if sendiri_cocok {
                    sudah -= unit.panjang;
                }
                biaya += (sudah + unit.panjang).saturating_sub(maks);
            }
        }
        for &penghitung in &info.tidak_hari_sama {
            let mut lain = self.hitung_tidak[penghitung][k.hari_idx];
            if sendiri.map(|(hari, _)| hari) == Some(k.hari_idx) {
                lain -= 1;
            }
            biaya += lain;
        }
        for &penghitung in &info.mulai_bersamaan {
            if let Some(daftar) = self.keadaan_mulai[penghitung].get(&unit.sesi_ke) {
                biaya += daftar
                    .iter()
                    .filter(|&&(kode, hari, slot)| {
                        kode != info.alokasi_kode
                            && (hari != k.hari_idx || slot != k.slot_mulai_idx)
                    })
                    .count() as u32;
            }
        }
        for b in &info.berurutan {
            if b.sebagai_sesudah {
                if let Some(e) = self.tumpukan.iter().find(|e| {
                    e.unit != idx
                        && self.info[e.unit].alokasi_kode == b.sebelum_kode
                        && self.units[e.unit].sesi_ke == unit.sesi_ke
                }) {
                    if !(e.hari_idx == k.hari_idx && e.urutan_selesai + 1 == k.urutan_mulai) {
                        biaya += 1;
                    }
                }
            }
            if b.sebagai_sebelum {
                if let Some(e) = self.tumpukan.iter().find(|e| {
                    e.unit != idx
                        && self.info[e.unit].alokasi_kode == b.sesudah_kode
                        && self.units[e.unit].sesi_ke == unit.sesi_ke
                }) {
                    if !(e.hari_idx == k.hari_idx && k.urutan_selesai + 1 == e.urutan_mulai) {
                        biaya += 1;
                    }
                }
            }
        }
        biaya
    }

    /// Exact verification of a complete assignment with the
    /// string-building reference check, unit by unit against all
    /// others. Local search may only report success through here.
    fn verifikasi_lengkap(&self) -> bool {
        if self.tumpukan.len() != self.units.len() {
            return false;
        }
        for (posisi, entri) in self.tumpukan.iter().enumerate() {
            let lain: Vec<Penempatan> = self
                .terpasang
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != posisi)
                .map(|(_, p)| p.clone())
                .collect();
            let kandidat = &self.kandidat[entri.unit][entri.kandidat];
            let tumpang: Vec<&Penempatan> = lain
                .iter()
                .filter(|p| p.slot_ids.iter().any(|s| kandidat.slot_ids.contains(s)))
                .collect();
            if !alasan_tolak(
                self.data,
                &self.units[entri.unit],
                kandidat,
                &lain,
                &tumpang,
                &self.aturan_keras_relevan[entri.unit],
            )
            .is_empty()
            {
                return false;
            }
        }
        true
    }

    /// Deterministic seeded min-conflicts local search (second
    /// phase): greedy conflict-minimizing initial assignment, then
    /// repeatedly move a conflicted unit to its least-conflicting
    /// candidate, with seeded tie-breaking, a short tabu tenure, a
    /// small random-walk probability, and restarts. Same data always
    /// walks the same path. Success is only reported after exact
    /// verification; failure proves nothing and the exhaustive
    /// phase still runs with the remaining budget. Steps count as
    /// nodes against the caller's node limit.
    fn cari_min_konflik(&mut self, batas_langkah: u64, tenggat_fase: Option<Duration>) -> bool {
        if self.units.is_empty() {
            return true;
        }
        let total_kandidat: usize = self.kandidat.iter().map(|d| d.len()).sum();
        let mut acak = AcakSolver(
            0x725B_E11A_5EED_0001 ^ ((self.units.len() as u64) << 32) ^ total_kandidat as u64,
        );
        let langkah_per_restart = (self.units.len() as u64 * 30).max(2_000);
        let mut langkah_total = 0u64;
        let mut restart = 0u64;
        loop {
            while !self.tumpukan.is_empty() {
                self.lepas();
            }
            let mut urutan_unit: Vec<usize> = (0..self.units.len()).collect();
            if restart > 0 {
                acak.acak_urutan(&mut urutan_unit);
            }
            for idx in urutan_unit {
                if !self.catat_node() {
                    return false;
                }
                let mut terbaik = u32::MAX;
                let mut pilihan: Vec<usize> = Vec::new();
                for k_idx in self.kandidat_terurut(idx) {
                    let biaya = self.biaya_konflik(idx, k_idx);
                    if biaya < terbaik {
                        terbaik = biaya;
                        pilihan.clear();
                        pilihan.push(k_idx);
                    } else if biaya == terbaik {
                        pilihan.push(k_idx);
                    }
                }
                let k_idx = pilihan[acak.di_bawah(pilihan.len() as u64) as usize];
                self.pasang(idx, k_idx);
            }
            let mut biaya_unit: Vec<u32> = (0..self.units.len())
                .map(|idx| self.biaya_konflik(idx, self.pilihan_unit[idx].unwrap()))
                .collect();
            let mut total: u32 = biaya_unit.iter().sum();
            if total == 0 && self.verifikasi_lengkap() {
                self.perbaiki_lunak(tenggat_fase);
                return self.verifikasi_lengkap();
            }
            let mut tabu: Vec<Vec<u64>> = self
                .kandidat
                .iter()
                .map(|daftar| vec![0u64; daftar.len()])
                .collect();
            let mut terbaik_total = total;
            let mut langkah_restart = 0u64;
            let mut sejak_terbaik = 0u64;
            while langkah_restart < langkah_per_restart && langkah_total < batas_langkah {
                if langkah_total % 128 == 0 {
                    if self.cek_berhenti() {
                        return false;
                    }
                    if tenggat_fase
                        .map(|tenggat| self.mulai.elapsed() >= tenggat)
                        .unwrap_or(false)
                    {
                        return false;
                    }
                }
                let berkonflik: Vec<usize> = (0..self.units.len())
                    .filter(|&idx| biaya_unit[idx] > 0)
                    .collect();
                if berkonflik.is_empty() {
                    break;
                }
                let idx = if acak.di_bawah(10) < 8 {
                    let maks = berkonflik.iter().map(|&i| biaya_unit[i]).max().unwrap();
                    let terburuk: Vec<usize> = berkonflik
                        .iter()
                        .copied()
                        .filter(|&i| biaya_unit[i] == maks)
                        .collect();
                    terburuk[acak.di_bawah(terburuk.len() as u64) as usize]
                } else {
                    berkonflik[acak.di_bawah(berkonflik.len() as u64) as usize]
                };
                let k_lama = self.pilihan_unit[idx].unwrap();
                let statis: Vec<usize> = (0..self.kandidat[idx].len())
                    .filter(|&k_idx| self.statis_layak[idx][k_idx])
                    .collect();
                let k_baru = if acak.di_bawah(10) == 0 && statis.len() > 1 {
                    // Random walk step, seeded.
                    let mut k_idx = statis[acak.di_bawah(statis.len() as u64) as usize];
                    if k_idx == k_lama {
                        k_idx = statis
                            [(statis.iter().position(|&x| x == k_idx).unwrap() + 1) % statis.len()];
                    }
                    k_idx
                } else {
                    let mut terbaik = u32::MAX;
                    let mut pilihan: Vec<usize> = Vec::new();
                    for (k_idx, &tabu_sampai) in tabu[idx].iter().enumerate() {
                        let biaya = self.biaya_konflik(idx, k_idx);
                        let tabu_aktif = tabu_sampai > langkah_total;
                        let aspirasi = total - biaya_unit[idx] + biaya < terbaik_total;
                        if tabu_aktif && !aspirasi && k_idx != k_lama {
                            continue;
                        }
                        if biaya < terbaik {
                            terbaik = biaya;
                            pilihan.clear();
                            pilihan.push(k_idx);
                        } else if biaya == terbaik {
                            pilihan.push(k_idx);
                        }
                    }
                    if pilihan.is_empty() {
                        break;
                    }
                    pilihan[acak.di_bawah(pilihan.len() as u64) as usize]
                };
                if k_baru == k_lama {
                    // Local minimum for this unit; count the step and
                    // let another unit move next.
                    langkah_total += 1;
                    langkah_restart += 1;
                    sejak_terbaik += 1;
                    if !self.catat_node() {
                        return false;
                    }
                    if sejak_terbaik > langkah_per_restart / 2 {
                        break;
                    }
                    continue;
                }
                // Units whose cost this move can change.
                let mut terdampak: Vec<usize> = vec![idx];
                for &slot in &self.kandidat[idx][k_lama].slot_idx {
                    for &posisi in &self.per_slot[slot] {
                        let lain = self.tumpukan[posisi].unit;
                        if !terdampak.contains(&lain) {
                            terdampak.push(lain);
                        }
                    }
                }
                for &slot in &self.kandidat[idx][k_baru].slot_idx {
                    for &posisi in &self.per_slot[slot] {
                        let lain = self.tumpukan[posisi].unit;
                        if !terdampak.contains(&lain) {
                            terdampak.push(lain);
                        }
                    }
                }
                for &lain in &self.terkait_aturan[idx] {
                    if !terdampak.contains(&lain) {
                        terdampak.push(lain);
                    }
                }
                let biaya_lama: u32 = terdampak.iter().map(|&i| biaya_unit[i]).sum();
                self.lepas_unit(idx);
                self.pasang(idx, k_baru);
                tabu[idx][k_lama] = langkah_total + 10 + acak.di_bawah(10);
                for &i in &terdampak {
                    biaya_unit[i] = self.biaya_konflik(i, self.pilihan_unit[i].unwrap());
                }
                let biaya_baru: u32 = terdampak.iter().map(|&i| biaya_unit[i]).sum();
                total = total - biaya_lama + biaya_baru;
                langkah_total += 1;
                langkah_restart += 1;
                if !self.catat_node() {
                    return false;
                }
                if total == 0 && self.verifikasi_lengkap() {
                    self.perbaiki_lunak(tenggat_fase);
                    return self.verifikasi_lengkap();
                }
                if total < terbaik_total {
                    terbaik_total = total;
                    sejak_terbaik = 0;
                } else {
                    sejak_terbaik += 1;
                    if sejak_terbaik > langkah_per_restart / 2 {
                        break;
                    }
                }
            }
            restart += 1;
            if langkah_total >= batas_langkah
                || self.berhenti.is_some()
                || tenggat_fase
                    .map(|tenggat| self.mulai.elapsed() >= tenggat)
                    .unwrap_or(false)
            {
                return false;
            }
        }
    }

    /// Soft-weight hill climbing on a verified complete assignment:
    /// repeatedly take the single feasible move that lowers total
    /// soft weight most, until none does or the phase deadline
    /// passes. Feasibility is preserved by construction (only
    /// zero-conflict candidates move) and re-verified by the caller.
    fn perbaiki_lunak(&mut self, tenggat_fase: Option<Duration>) {
        let bobot_total = |data: &Data, terpasang: &[Penempatan]| -> u32 {
            pelanggaran_lunak(data, terpasang)
                .iter()
                .map(|p| p.bobot)
                .sum()
        };
        let mut sekarang = bobot_total(self.data, &self.terpasang);
        for _ in 0..30 {
            if sekarang == 0 || self.cek_berhenti() {
                return;
            }
            if tenggat_fase
                .map(|tenggat| self.mulai.elapsed() >= tenggat)
                .unwrap_or(false)
            {
                return;
            }
            let mut gerakan: Option<(u32, usize, usize)> = None;
            for idx in 0..self.units.len() {
                if self.kandidat[idx].len() <= 1 {
                    continue;
                }
                let k_lama = self.pilihan_unit[idx].unwrap();
                let posisi = self.tumpukan.iter().position(|e| e.unit == idx).unwrap();
                for k_idx in 0..self.kandidat[idx].len() {
                    if k_idx == k_lama || self.biaya_konflik(idx, k_idx) != 0 {
                        continue;
                    }
                    let coba = self.penempatan_kandidat[idx][k_idx].clone();
                    let lama = std::mem::replace(&mut self.terpasang[posisi], coba);
                    let bobot = bobot_total(self.data, &self.terpasang);
                    self.terpasang[posisi] = lama;
                    if bobot < sekarang
                        && gerakan
                            .map(|(terbaik, _, _)| bobot < terbaik)
                            .unwrap_or(true)
                    {
                        gerakan = Some((bobot, idx, k_idx));
                    }
                }
            }
            match gerakan {
                Some((bobot, idx, k_idx)) => {
                    self.lepas_unit(idx);
                    self.pasang(idx, k_idx);
                    sekarang = bobot;
                    if !self.catat_node() {
                        return;
                    }
                }
                None => return,
            }
        }
    }
}

/// SplitMix64 PRNG for seeded local search: same data, same path.
struct AcakSolver(u64);

impl AcakSolver {
    fn berikut(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn di_bawah(&mut self, batas: u64) -> u64 {
        self.berikut() % batas
    }
    fn acak_urutan<T>(&mut self, daftar: &mut [T]) {
        for i in (1..daftar.len()).rev() {
            let j = self.di_bawah((i + 1) as u64) as usize;
            daftar.swap(i, j);
        }
    }
}

pub fn selesaikan(data: &Data, konfigurasi: &KonfigurasiSolver) -> Hasil {
    selesaikan_dengan_progres(data, konfigurasi, &mut |_| true)
}

/// Like `selesaikan`, but calls `progres` at the start, every
/// `interval_progres` nodes, and at the end of the search. The
/// callback returns `false` to cancel cooperatively.
///
/// Block scheme "usahakan" (if possible): the first pass treats its
/// blocks as hard. Only when that pass does not produce a timetable
/// (and was not cancelled) does a second pass split those allocations
/// into single periods, charging a soft penalty per extra session so
/// the split is visible in the report, never silent. Allocations
/// with a locked placement keep their block: the lock wins.
pub fn selesaikan_dengan_progres(
    data: &Data,
    konfigurasi: &KonfigurasiSolver,
    progres: &mut dyn FnMut(&ProgresSolver) -> bool,
) -> Hasil {
    let hasil = selesaikan_inti(data, konfigurasi, progres);
    if hasil.status == StatusHasil::Berhasil || hasil.status == StatusHasil::Dibatalkan {
        return hasil;
    }
    let terkunci: std::collections::BTreeSet<&str> = konfigurasi
        .penempatan_terkunci
        .iter()
        .map(|p| p.alokasi_id.as_str())
        .collect();
    let dapat_dipecah: Vec<&str> = data
        .alokasi
        .iter()
        .filter(|a| {
            a.skema_blok == SkemaBlok::Usahakan && a.blok > 1 && !terkunci.contains(a.id.as_str())
        })
        .map(|a| a.id.as_str())
        .collect();
    if dapat_dipecah.is_empty() {
        return hasil;
    }
    let mut data_pecah = data.clone();
    for a in data_pecah.alokasi.iter_mut() {
        if dapat_dipecah.contains(&a.id.as_str()) {
            a.skema_blok = SkemaBlok::Auto;
        }
    }
    let mut hasil_pecah = selesaikan_inti(&data_pecah, konfigurasi, progres);
    hasil_pecah.node += hasil.node;
    hasil_pecah.backtrack += hasil.backtrack;
    if hasil_pecah.status != StatusHasil::Berhasil {
        // Keep the original diagnosis; splitting did not help either.
        let mut asli = hasil;
        asli.node = hasil_pecah.node;
        asli.backtrack = hasil_pecah.backtrack;
        return asli;
    }
    // Soft penalty: 20 per session beyond the preferred block count,
    // counted per participant set from contiguous runs.
    for a in data
        .alokasi
        .iter()
        .filter(|a| dapat_dipecah.contains(&a.id.as_str()))
    {
        let sesi_ideal = a.panjang_sesi().len() as u32;
        let daftar_peserta: Vec<Vec<Id>> = match a.mode {
            ModeAlokasi::Gabungan => vec![a.peserta.clone()],
            ModeAlokasi::Terpisah => a.peserta.iter().map(|x| vec![x.clone()]).collect(),
        };
        for peserta in daftar_peserta {
            let mut kartu: Vec<&Penempatan> = hasil_pecah
                .penempatan
                .iter()
                .filter(|p| p.alokasi_id == a.id && p.peserta == peserta)
                .collect();
            kartu.sort_by(|x, y| {
                (x.hari_id.as_str(), x.slot_mulai_id.as_str())
                    .cmp(&(y.hari_id.as_str(), y.slot_mulai_id.as_str()))
            });
            // Count contiguous runs by slot order within each day.
            let mut run = 0u32;
            let mut akhir: Option<(String, u32)> = None;
            for p in kartu {
                let mulai = data
                    .cari_slot(&p.slot_mulai_id)
                    .map(|s| s.urutan)
                    .unwrap_or(0);
                let sambung = matches!(&akhir, Some((hari, selesai)) if *hari == p.hari_id && *selesai + 1 == mulai);
                if !sambung {
                    run += 1;
                }
                akhir = Some((p.hari_id.clone(), mulai + p.panjang - 1));
            }
            if run > sesi_ideal {
                let bobot = 20 * (run - sesi_ideal);
                hasil_pecah.total_bobot_lunak += bobot;
                hasil_pecah.pelanggaran_lunak.push(Pelanggaran {
                    aturan_id: format!("skema-blok:{}", a.id),
                    bobot,
                    pesan: format!(
                        "allocation {0}: if-possible block of {1} was split into {2} sessions (preferred {3}) / alokasi {0}: blok usahakan {1} JP dipecah menjadi {2} sesi (diinginkan {3} sesi)",
                        a.id, a.blok, run, sesi_ideal
                    ),
                });
            }
        }
    }
    hasil_pecah
}

fn selesaikan_inti(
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
    // Three phases share one user budget. Phase one is the
    // static-order exhaustive search, unchanged: cases it finishes
    // (the common case, including every benchmark size) return
    // exactly its placements, node/backtrack counts, and soft
    // weight. Only when phase one burns through its internal slice
    // without finishing — the signature of a thrashing static order
    // on a tightly constrained case — do the later phases run:
    // seeded min-conflicts local search first (it finds feasible
    // timetables in tight cases where exhaustive search thrashes,
    // and proves nothing when it fails), then dynamic
    // minimum-remaining-values exhaustive search with whatever
    // budget remains, which can still prove `gagal`. Cancellation
    // and user limits are never overridden by internal slices;
    // node/backtrack counts and elapsed time are cumulative across
    // phases; and the deepest partial placement of the exhaustive
    // phases is what a stopped search reports as diagnosis.
    let mulai = Instant::now();
    let irisan_node =
        (konfigurasi.batas_node > IRISAN_NODE_FASE_PERTAMA).then_some(IRISAN_NODE_FASE_PERTAMA);
    let irisan_waktu = konfigurasi
        .batas_waktu
        .map(|batas| batas / 4)
        .filter(|irisan| !irisan.is_zero());

    // State carried between phases.
    let mut node_total: u64;
    let mut backtrack_total: u64;
    let mut terdalam_terbaik: Vec<Penempatan>;
    let mut alasan_terdalam: Vec<String>;
    let mut berhenti_akhir: Option<StatusHasil> = None;
    let mut penempatan_berhasil: Option<Vec<Penempatan>> = None;

    // Phase one: static-order exhaustive search with internal slice.
    let (units, kandidat, aturan_keras_relevan, aturan_lunak_relevan, lanjut) = {
        let mut pencari = Pencari::baru(
            data,
            units,
            kandidat,
            aturan_keras_relevan,
            aturan_lunak_relevan,
            konfigurasi,
            progres,
            mulai,
            0,
            0,
            irisan_node,
            irisan_waktu,
        );
        pencari.laporkan_progres();
        let berhasil = pencari.berhenti.is_none() && pencari.cari(0);
        node_total = pencari.node;
        backtrack_total = pencari.backtrack;
        terdalam_terbaik = if pencari.terpasang.len() > pencari.terdalam.len() {
            pencari.terpasang.clone()
        } else {
            pencari.terdalam.clone()
        };
        alasan_terdalam = pencari.alasan_terdalam.clone();
        let lanjut =
            !berhasil && pencari.irisan_habis && pencari.berhenti != Some(StatusHasil::Dibatalkan);
        if berhasil {
            penempatan_berhasil = Some(pencari.terpasang.clone());
        } else if !lanjut {
            berhenti_akhir = pencari.berhenti;
        }
        (
            std::mem::take(&mut pencari.units),
            std::mem::take(&mut pencari.kandidat),
            std::mem::take(&mut pencari.aturan_keras_relevan),
            std::mem::take(&mut pencari.aturan_lunak_relevan),
            lanjut,
        )
    };

    // Phase two: seeded min-conflicts, bounded by a step cap and,
    // when the caller set a time limit, a phase deadline that
    // leaves the last stretch of the budget to the exhaustive
    // phase. Its conflicted assignments are never reported.
    let (units, kandidat, aturan_keras_relevan, aturan_lunak_relevan, lanjut) = if lanjut {
        let tenggat_fase = konfigurasi.batas_waktu.map(|batas| batas * 3 / 5);
        let mut pencari = Pencari::baru(
            data,
            units,
            kandidat,
            aturan_keras_relevan,
            aturan_lunak_relevan,
            konfigurasi,
            progres,
            mulai,
            node_total,
            backtrack_total,
            None,
            None,
        );
        pencari.laporkan_progres();
        let berhasil = pencari.berhenti.is_none()
            && pencari.cari_min_konflik(BATAS_LANGKAH_MIN_KONFLIK, tenggat_fase);
        node_total = pencari.node;
        backtrack_total = pencari.backtrack;
        let lanjut = !berhasil && pencari.berhenti.is_none();
        if berhasil {
            penempatan_berhasil = Some(pencari.terpasang.clone());
        } else if !lanjut {
            berhenti_akhir = pencari.berhenti;
        }
        (
            std::mem::take(&mut pencari.units),
            std::mem::take(&mut pencari.kandidat),
            std::mem::take(&mut pencari.aturan_keras_relevan),
            std::mem::take(&mut pencari.aturan_lunak_relevan),
            lanjut,
        )
    } else {
        (
            units,
            kandidat,
            aturan_keras_relevan,
            aturan_lunak_relevan,
            false,
        )
    };

    // Phase three: dynamic-order exhaustive search with the
    // remaining budget; this phase can still prove `gagal`.
    if lanjut {
        let mut pencari = Pencari::baru(
            data,
            units,
            kandidat,
            aturan_keras_relevan,
            aturan_lunak_relevan,
            konfigurasi,
            progres,
            mulai,
            node_total,
            backtrack_total,
            None,
            None,
        );
        pencari.laporkan_progres();
        let berhasil = pencari.berhenti.is_none() && pencari.cari_mrv(0);
        node_total = pencari.node;
        backtrack_total = pencari.backtrack;
        let terdalam_fase = if pencari.terpasang.len() > pencari.terdalam.len() {
            pencari.terpasang.clone()
        } else {
            pencari.terdalam.clone()
        };
        if terdalam_fase.len() > terdalam_terbaik.len() {
            terdalam_terbaik = terdalam_fase;
        }
        if berhasil {
            penempatan_berhasil = Some(pencari.terpasang.clone());
        } else {
            berhenti_akhir = pencari.berhenti;
            if berhenti_akhir.is_none() {
                alasan_terdalam = pencari.alasan_terdalam.clone();
            }
        }
        pencari.laporkan_progres();
    }

    let (status, penempatan, alasan_gagal) = if let Some(mut p) = penempatan_berhasil {
        urutkan_penempatan(data, &mut p);
        (StatusHasil::Berhasil, p, Vec::new())
    } else if let Some(status_berhenti) = berhenti_akhir {
        let mut p = terdalam_terbaik;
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
        let mut p = terdalam_terbaik;
        urutkan_penempatan(data, &mut p);
        let mut alasan = alasan_terdalam;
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
        node: node_total,
        backtrack: backtrack_total,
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
            kode: None,
        });
        d.guru.push(Guru {
            id: "G2".into(),
            nama: "Guru 2".into(),
            kode: None,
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
            skema_blok: SkemaBlok::Harus,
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
    fn skema_blok_harus_usahakan_bagi_rata_auto() {
        // Longest lesson run in data_dasar is 2 (break in the middle).
        // Harus block 3: impossible, honest failure.
        let mut d = data_dasar();
        d.alokasi
            .push(alokasi("A1", "G1", &["R1"], 6, 3, ModeAlokasi::Terpisah));
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_ne!(h.status, StatusHasil::Berhasil);

        // Usahakan block 3: split into singles, soft penalty charged.
        d.alokasi[0].skema_blok = SkemaBlok::Usahakan;
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil, "{:?}", h.alasan_gagal);
        assert_eq!(h.penempatan.iter().map(|p| p.panjang).sum::<u32>(), 6);
        assert!(h.total_bobot_lunak > 0, "split must be charged");
        assert!(h
            .pelanggaran_lunak
            .iter()
            .any(|p| p.aturan_id == "skema-blok:A1"));

        // Bagi rata 8 block 2 -> balanced 2+2+2+2.
        let mut d = data_dasar();
        let mut a = alokasi("A1", "G1", &["R1"], 8, 2, ModeAlokasi::Terpisah);
        a.skema_blok = SkemaBlok::BagiRata;
        d.alokasi.push(a);
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil, "{:?}", h.alasan_gagal);
        assert!(h.penempatan.iter().all(|p| p.panjang == 2));

        // Auto ignores the block number: singles.
        let mut d = data_dasar();
        let mut a = alokasi("A1", "G1", &["R1"], 4, 3, ModeAlokasi::Terpisah);
        a.skema_blok = SkemaBlok::Auto;
        d.alokasi.push(a);
        let h = selesaikan(&d, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Berhasil, "{:?}", h.alasan_gagal);
        assert!(h.penempatan.iter().all(|p| p.panjang == 1));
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
    /// Build a searcher directly (no unit ordering, no locks) for
    /// equivalence tests against the reference checks.
    fn dengan_pencari(data: &Data, f: impl FnOnce(&mut Pencari)) {
        let units = kembangkan_unit(data);
        let kandidat: Vec<Vec<Kandidat>> = units.iter().map(|u| kandidat_unit(data, u)).collect();
        let keras: Vec<Vec<usize>> = units
            .iter()
            .zip(kandidat.iter())
            .map(|(u, k)| aturan_relevan(data, u, k, Kekuatan::Keras))
            .collect();
        let lunak: Vec<Vec<usize>> = units
            .iter()
            .zip(kandidat.iter())
            .map(|(u, k)| aturan_relevan(data, u, k, Kekuatan::Lunak))
            .collect();
        let mut progres = |_: &ProgresSolver| true;
        let mut pencari = Pencari::baru(
            data,
            units,
            kandidat,
            keras,
            lunak,
            &KonfigurasiSolver::default(),
            &mut progres,
            Instant::now(),
            0,
            0,
            None,
            None,
        );
        f(&mut pencari);
    }

    /// Every candidate: fast feasibility must agree with the
    /// string-building reference, and zero conflict cost (for
    /// unplaced units) must agree with both.
    fn cek_ekuivalensi(pencari: &Pencari) {
        for idx in 0..pencari.units.len() {
            for k_idx in 0..pencari.kandidat[idx].len() {
                let layak = pencari.layak(idx, k_idx);
                let tumpang = pencari.tumpang_tindih(&pencari.kandidat[idx][k_idx]);
                let alasan = alasan_tolak(
                    pencari.data,
                    &pencari.units[idx],
                    &pencari.kandidat[idx][k_idx],
                    &pencari.terpasang,
                    &tumpang,
                    &pencari.aturan_keras_relevan[idx],
                );
                assert_eq!(
                    layak,
                    alasan.is_empty(),
                    "unit {idx} kandidat {k_idx} alasan {alasan:?}"
                );
                if !pencari.terpasang_unit[idx] {
                    assert_eq!(
                        pencari.biaya_konflik(idx, k_idx) == 0,
                        layak,
                        "biaya unit {idx} kandidat {k_idx}"
                    );
                }
            }
        }
    }

    /// Greedily place the first feasible candidate per unit,
    /// checking equivalence along the way, then unplace everything
    /// and require every counter back at its initial value.
    fn cek_ekuivalensi_serakah(data: &Data, setiap: usize) {
        dengan_pencari(data, |pencari| {
            let sisa_awal = pencari.sisa_permintaan_subset_ruang.clone();
            cek_ekuivalensi(pencari);
            for idx in 0..pencari.units.len() {
                if idx % setiap == 0 {
                    cek_ekuivalensi(pencari);
                }
                let pilihan = pencari
                    .kandidat_terurut(idx)
                    .into_iter()
                    .find(|&k_idx| pencari.layak(idx, k_idx));
                if let Some(k_idx) = pilihan {
                    pencari.pasang(idx, k_idx);
                }
            }
            cek_ekuivalensi(pencari);
            while !pencari.tumpukan.is_empty() {
                pencari.lepas();
            }
            assert!(pencari.per_slot.iter().all(|d| d.is_empty()));
            assert!(pencari.pilihan_unit.iter().all(|p| p.is_none()));
            assert!(pencari.hitung_distribusi.iter().all(|peta| peta.is_empty()));
            assert!(pencari
                .hitung_maks
                .iter()
                .all(|h| h.per_minggu == 0 && h.per_hari.iter().all(|&jp| jp == 0)));
            assert!(pencari
                .hitung_tidak
                .iter()
                .all(|per_hari| per_hari.iter().all(|&n| n == 0)));
            assert!(pencari
                .keadaan_mulai
                .iter()
                .all(|peta| peta.values().all(|d| d.is_empty())));
            assert!(pencari.terpakai_subset_ruang.iter().all(|&n| n == 0));
            assert_eq!(pencari.sisa_permintaan_subset_ruang, sisa_awal);
            cek_ekuivalensi(pencari);
        });
    }

    /// Synthetic data exercising every hard and soft rule kind,
    /// dated exceptions, rooms, and parallel groups.
    fn data_semua_aturan() -> Data {
        let mut d = data_dasar();
        d.guru.push(Guru {
            id: "G3".into(),
            nama: "Guru 3".into(),
            kode: None,
        });
        d.mapel.push(Mapel {
            id: "M2".into(),
            nama: "Mapel 2".into(),
        });
        d.ruang.push(Ruang {
            id: "LAB".into(),
            nama: "Lab".into(),
            kapasitas: Some(32),
        });
        d.ruang.push(Ruang {
            id: "AULA".into(),
            nama: "Aula".into(),
            kapasitas: Some(90),
        });
        for (id, rombel, jumlah) in [("K1", "R1", 15), ("K2", "R2", 14)] {
            d.kelompok.push(Kelompok {
                id: id.into(),
                nama: id.into(),
                jenis: "agama".into(),
                rombel_ids: vec![rombel.into()],
                jumlah_peserta: Some(jumlah),
            });
        }
        let mut a1 = alokasi("A1", "G1", &["R1"], 4, 2, ModeAlokasi::Terpisah);
        a1.ruang_ids = vec!["LAB".into(), "AULA".into()];
        d.alokasi.push(a1);
        let mut a2 = alokasi("A2", "G2", &["R2"], 3, 0, ModeAlokasi::Terpisah);
        a2.ruang_ids = vec!["LAB".into()];
        d.alokasi.push(a2);
        let mut a3 = alokasi("A3", "G1", &["R2"], 2, 0, ModeAlokasi::Terpisah);
        a3.mapel_id = "M2".into();
        d.alokasi.push(a3);
        let mut a4 = alokasi("A4", "G3", &["K1"], 2, 0, ModeAlokasi::Gabungan);
        a4.ruang_ids = vec!["AULA".into()];
        d.alokasi.push(a4);
        d.alokasi
            .push(alokasi("A5", "G2", &["K2"], 2, 0, ModeAlokasi::Gabungan));
        let mut a6 = alokasi("A6", "G3", &["R1"], 2, 0, ModeAlokasi::Terpisah);
        a6.mapel_id = "M2".into();
        a6.ruang_ids = vec!["LAB".into(), "AULA".into()];
        d.alokasi.push(a6);

        let keras = [
            (
                "T1",
                AturanJenis::Larangan {
                    subjek: Subjek::Guru("G1".into()),
                    hari_id: Some("H1".into()),
                    slot_id: Some("H1-S1".into()),
                },
            ),
            (
                "T2",
                AturanJenis::BatasHari {
                    subjek: Subjek::Mapel("M2".into()),
                    hari_ids: vec!["H2".into()],
                },
            ),
            (
                "T3",
                AturanJenis::BatasJam {
                    subjek: Subjek::Peserta("R1".into()),
                    urutan_min: Some(2),
                    urutan_maks: Some(5),
                },
            ),
            (
                "T4",
                AturanJenis::Preferensi {
                    subjek: Subjek::Alokasi("A2".into()),
                    hari_id: Some("H2".into()),
                    slot_id: None,
                },
            ),
            (
                "T5",
                AturanJenis::TidakHariSama {
                    alokasi_ids: vec!["A1".into()],
                },
            ),
            (
                "T6",
                AturanJenis::Berurutan {
                    sebelum: "A3".into(),
                    sesudah: "A6".into(),
                },
            ),
            (
                "T7",
                AturanJenis::MulaiBersamaan {
                    alokasi_ids: vec!["A4".into(), "A5".into()],
                },
            ),
            (
                "T8",
                AturanJenis::Distribusi {
                    alokasi_id: "A1".into(),
                    maks_jp_per_hari: 2,
                },
            ),
            (
                "T9",
                AturanJenis::MaksJp {
                    subjek: Subjek::Guru("G1".into()),
                    maks_per_hari: Some(3),
                    maks_per_minggu: Some(6),
                },
            ),
            (
                "T10",
                AturanJenis::MaksJp {
                    subjek: Subjek::Ruang("LAB".into()),
                    maks_per_hari: Some(3),
                    maks_per_minggu: Some(5),
                },
            ),
            (
                "T11",
                AturanJenis::MaksJp {
                    subjek: Subjek::Peserta("R2".into()),
                    maks_per_hari: Some(3),
                    maks_per_minggu: None,
                },
            ),
            (
                "T12",
                AturanJenis::Larangan {
                    subjek: Subjek::Ruang("LAB".into()),
                    hari_id: Some("H2".into()),
                    slot_id: Some("H2-S4".into()),
                },
            ),
        ];
        for (id, jenis) in keras {
            d.aturan.push(aturan(id, Kekuatan::Keras, jenis));
        }
        let lunak = [
            (
                "L1",
                AturanJenis::Larangan {
                    subjek: Subjek::Guru("G2".into()),
                    hari_id: Some("H1".into()),
                    slot_id: None,
                },
            ),
            (
                "L2",
                AturanJenis::BatasHari {
                    subjek: Subjek::Alokasi("A1".into()),
                    hari_ids: vec!["H1".into()],
                },
            ),
            (
                "L3",
                AturanJenis::BatasJam {
                    subjek: Subjek::Mapel("M1".into()),
                    urutan_min: None,
                    urutan_maks: Some(4),
                },
            ),
            (
                "L4",
                AturanJenis::Preferensi {
                    subjek: Subjek::Guru("G1".into()),
                    hari_id: Some("H2".into()),
                    slot_id: None,
                },
            ),
            (
                "L5",
                AturanJenis::TidakHariSama {
                    alokasi_ids: vec!["A2".into(), "A3".into()],
                },
            ),
            (
                "L6",
                AturanJenis::Berurutan {
                    sebelum: "A1".into(),
                    sesudah: "A3".into(),
                },
            ),
            (
                "L7",
                AturanJenis::MulaiBersamaan {
                    alokasi_ids: vec!["A1".into(), "A2".into()],
                },
            ),
            (
                "L8",
                AturanJenis::Distribusi {
                    alokasi_id: "A2".into(),
                    maks_jp_per_hari: 1,
                },
            ),
            (
                "L9",
                AturanJenis::MaksJp {
                    subjek: Subjek::Guru("G2".into()),
                    maks_per_hari: Some(2),
                    maks_per_minggu: Some(3),
                },
            ),
        ];
        for (id, jenis) in lunak {
            d.aturan.push(aturan(id, Kekuatan::Lunak, jenis));
        }
        d.pengecualian.push(PengecualianTanggal {
            id: "P1".into(),
            tanggal: "2026-09-07".into(),
            subjek: Some(Subjek::Guru("G3".into())),
            slot_ids: vec!["H1-S4".into()],
            keterangan: None,
        });
        d.pengecualian.push(PengecualianTanggal {
            id: "P2".into(),
            tanggal: "2026-09-08".into(),
            subjek: Some(Subjek::Ruang("LAB".into())),
            slot_ids: vec!["H2-S1".into(), "H2-S2".into()],
            keterangan: None,
        });
        d.pengecualian.push(PengecualianTanggal {
            id: "P3".into(),
            tanggal: "2026-09-07".into(),
            subjek: None,
            slot_ids: vec!["H1-S5".into()],
            keterangan: None,
        });
        d
    }

    #[test]
    fn layak_dan_biaya_sama_dengan_alasan_tolak() {
        cek_ekuivalensi_serakah(&data_semua_aturan(), 1);
        let data = crate::generator::hasilkan(crate::generator::UkuranKasus::SangatTerkendala, 725);
        cek_ekuivalensi_serakah(&data, 70);
    }

    #[test]
    fn urutan_kandidat_sama_dengan_skor_ulang() {
        // Brute-force candidate order by full soft re-scoring.
        fn urutan_brute(pencari: &Pencari, idx: usize) -> Vec<usize> {
            let relevan = &pencari.aturan_lunak_relevan[idx];
            let rujukan: Vec<&Penempatan> = pencari.terpasang.iter().collect();
            let bobot_awal: u32 =
                pelanggaran_lunak_terfilter(pencari.data, &rujukan, Some(relevan))
                    .iter()
                    .map(|p| p.bobot)
                    .sum();
            let mut dinilai: Vec<(u32, u32, u32, u32, String, usize)> = pencari.kandidat[idx]
                .iter()
                .enumerate()
                .map(|(k_idx, k)| {
                    let mut coba = rujukan.clone();
                    coba.push(&pencari.penempatan_kandidat[idx][k_idx]);
                    let bobot: u32 =
                        pelanggaran_lunak_terfilter(pencari.data, &coba, Some(relevan))
                            .iter()
                            .map(|p| p.bobot)
                            .sum();
                    let jp_hari: u32 = pencari
                        .terpasang
                        .iter()
                        .filter(|p| {
                            p.alokasi_id == pencari.data.alokasi[pencari.units[idx].alokasi_idx].id
                                && p.hari_id == k.hari_id
                        })
                        .map(|p| p.panjang)
                        .sum();
                    (
                        bobot.saturating_sub(bobot_awal),
                        jp_hari,
                        k.hari_urutan,
                        k.urutan_mulai,
                        k.ruang_id.clone().unwrap_or_default(),
                        k_idx,
                    )
                })
                .collect();
            dinilai.sort_by(|a, b| (a.0, a.1, a.2, a.3, &a.4).cmp(&(b.0, b.1, b.2, b.3, &b.4)));
            dinilai.into_iter().map(|x| x.5).collect()
        }
        for data in [
            data_semua_aturan(),
            crate::generator::hasilkan(crate::generator::UkuranKasus::Menengah, 725),
        ] {
            dengan_pencari(&data, |pencari| {
                for idx in 0..pencari.units.len() {
                    assert_eq!(
                        pencari.kandidat_terurut(idx),
                        urutan_brute(pencari, idx),
                        "urutan unit {idx} kosong"
                    );
                    let pilihan = pencari
                        .kandidat_terurut(idx)
                        .into_iter()
                        .find(|&k_idx| pencari.layak(idx, k_idx));
                    if let Some(k_idx) = pilihan {
                        pencari.pasang(idx, k_idx);
                    }
                    if idx % 3 == 0 {
                        for lain in (0..pencari.units.len()).step_by(7) {
                            assert_eq!(
                                pencari.kandidat_terurut(lain),
                                urutan_brute(pencari, lain),
                                "urutan unit {lain} sesudah {idx} terpasang"
                            );
                        }
                    }
                }
            });
        }
    }

    #[test]
    fn min_konflik_dan_mrv_menyelesaikan_kasus_generator() {
        let data = crate::generator::hasilkan(crate::generator::UkuranKasus::SangatTerkendala, 725);
        let mut penempatan_pertama = None;
        for putaran in 0..2 {
            dengan_pencari(&data, |pencari| {
                assert!(
                    pencari.cari_min_konflik(200_000, None),
                    "min-conflicts putaran {putaran} gagal"
                );
                assert!(pencari.verifikasi_lengkap());
                let laporan = crate::pemeriksa::periksa_penempatan(&data, &pencari.terpasang, true);
                assert!(laporan.sah && laporan.lengkap, "{:?}", laporan.masalah);
                // Seeded local search is deterministic.
                match &penempatan_pertama {
                    None => penempatan_pertama = Some(pencari.terpasang.clone()),
                    Some(awal) => assert_eq!(&pencari.terpasang, awal),
                }
            });
        }
        let data = crate::generator::hasilkan(crate::generator::UkuranKasus::Menengah, 725);
        dengan_pencari(&data, |pencari| {
            assert!(pencari.cari_mrv(0), "MRV gagal");
            assert!(pencari.verifikasi_lengkap());
            let laporan = crate::pemeriksa::periksa_penempatan(&data, &pencari.terpasang, true);
            assert!(laporan.sah && laporan.lengkap, "{:?}", laporan.masalah);
        });
    }

    #[test]
    fn kapasitas_ruang_agregat_membuktikan_gagal() {
        // The mustahil benchmark case: room demand alone exceeds
        // the (room, slot) supply its candidates can occupy.
        let data = crate::generator::hasilkan(crate::generator::UkuranKasus::Mustahil, 725);
        let h = selesaikan(&data, &KonfigurasiSolver::default());
        assert_eq!(h.status, StatusHasil::Gagal);
        assert!(
            h.alasan_gagal.iter().any(|a| a.contains("kapasitas ruang")),
            "alasan: {:?}",
            h.alasan_gagal
        );
    }

    /// Harder sangat_terkendala variant from docs/benchmark.md:
    /// deterministically add special-room requirements until 65% of
    /// allocations need a room. The static-order search alone hits
    /// the time limit on this case; the later phases must finish it.
    #[cfg(not(debug_assertions))]
    fn varian_keras_65(seed: u64) -> Data {
        fn acak(mut x: u64) -> u64 {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        let mut d =
            crate::generator::hasilkan(crate::generator::UkuranKasus::SangatTerkendala, seed);
        let total = d.alokasi.len();
        let target = total * 65 / 100;
        let mut beruang = d.alokasi.iter().filter(|a| !a.ruang_ids.is_empty()).count();
        let mut calon: Vec<usize> = (0..total)
            .filter(|&i| d.alokasi[i].ruang_ids.is_empty())
            .collect();
        calon.sort_by_key(|&i| acak(seed ^ (i as u64).wrapping_mul(0x2545_F491)));
        for i in calon {
            if beruang >= target {
                break;
            }
            let peserta = d.alokasi[i].peserta[0].clone();
            let jumlah = d.jumlah_peserta_satuan(&peserta).unwrap_or(0);
            d.alokasi[i].ruang_ids = if jumlah > 28 {
                vec!["LAB-1".into(), "AULA".into()]
            } else {
                vec!["LAB-1".into(), "LAB-2".into()]
            };
            beruang += 1;
        }
        d
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn varian_keras_65_persen_berhasil_dan_batas_node_jujur() {
        let data = varian_keras_65(725);
        let h = selesaikan(
            &data,
            &KonfigurasiSolver {
                batas_node: 5_000_000,
                batas_waktu: Some(Duration::from_secs(30)),
                ..KonfigurasiSolver::default()
            },
        );
        assert_eq!(h.status, StatusHasil::Berhasil, "{:?}", h.alasan_gagal);
        assert!(!h.penempatan_parsial);
        let laporan = crate::pemeriksa::periksa_penempatan(&data, &h.penempatan, true);
        assert!(laporan.sah && laporan.lengkap, "{:?}", laporan.masalah);
        // Deterministic across runs, later phases included.
        let h2 = selesaikan(
            &data,
            &KonfigurasiSolver {
                batas_node: 5_000_000,
                batas_waktu: Some(Duration::from_secs(30)),
                ..KonfigurasiSolver::default()
            },
        );
        assert_eq!(h.penempatan, h2.penempatan);
        assert_eq!(h.node, h2.node);
        // A node budget that ends right after the first-phase slice
        // stops honestly in the local-search phase.
        let h = selesaikan(
            &data,
            &KonfigurasiSolver {
                batas_node: IRISAN_NODE_FASE_PERTAMA + 1,
                ..KonfigurasiSolver::default()
            },
        );
        assert_eq!(h.status, StatusHasil::BatasNode);
        assert!(h.penempatan_parsial);
        assert!(h.alasan_gagal[0].contains("belum terbukti mustahil"));
    }

    /// Benchmark cases the static phase finishes must keep their
    /// exact node/backtrack/soft-weight results.
    #[cfg(not(debug_assertions))]
    #[test]
    fn benchmark_besar_dan_sangat_tetap_persis() {
        for (ukuran, node, bobot) in [
            (crate::generator::UkuranKasus::Besar, 1616, 6),
            (crate::generator::UkuranKasus::SangatTerkendala, 2121, 18),
        ] {
            let baris = crate::benchmark::jalankan(ukuran, 725);
            assert_eq!(baris.status, StatusHasil::Berhasil, "{}", ukuran.as_str());
            assert_eq!(baris.node, node, "{}", ukuran.as_str());
            assert_eq!(baris.backtrack, 0, "{}", ukuran.as_str());
            assert_eq!(baris.bobot_lunak, bobot, "{}", ukuran.as_str());
            assert!(baris.validator_sah && baris.validator_lengkap);
        }
    }
}
