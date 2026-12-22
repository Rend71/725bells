//! Timetabling data model. Every id is free text, unique per entity
//! kind (participant ids are unique across class groups (rombel) and
//! groups). Identifiers, field names, and serialized enum values keep
//! their Indonesian names: they are the public API and file schema.
//!
//! ID: Model data penjadwalan; nama API dan skema berkas tidak diubah.

use std::collections::BTreeSet;

pub type Id = String;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hari {
    pub id: Id,
    pub nama: String,
    pub urutan: u32,
    /// Concrete `YYYY-MM-DD` date when this day stands for one specific
    /// date (e.g. one real week). `None` means a repeating pattern with
    /// no date; a dated exception only affects a day whose date matches
    /// exactly.
    pub tanggal: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JenisSlot {
    Belajar,
    Istirahat,
    /// Fixed school activity (e.g. Friday Kewiraan): occupies periods,
    /// solver never places lessons there.
    Kegiatan,
}

impl JenisSlot {
    pub fn as_str(&self) -> &'static str {
        match self {
            JenisSlot::Belajar => "belajar",
            JenisSlot::Istirahat => "istirahat",
            JenisSlot::Kegiatan => "kegiatan",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "belajar" => Some(JenisSlot::Belajar),
            "istirahat" => Some(JenisSlot::Istirahat),
            "kegiatan" => Some(JenisSlot::Kegiatan),
            _ => None,
        }
    }
}

/// One period within a day. `urutan` is the position in the day
/// including breaks, so a consecutive block must occupy consecutive
/// positions and all of them must be lesson slots — a block never
/// crosses a break.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub id: Id,
    pub hari_id: Id,
    pub urutan: u32,
    pub mulai: String,   // "HH:MM"
    pub selesai: String, // "HH:MM"
    pub jenis: JenisSlot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guru {
    pub id: Id,
    pub nama: String,
    /// Optional short code (teacher/supervisor code) shown in
    /// printed group-matrix cells instead of the subject name.
    pub kode: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mapel {
    pub id: Id,
    pub nama: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rombel {
    pub id: Id,
    pub nama: String,
    /// Number of people in the class group, for enforcing room
    /// capacity. `None` means not yet known; a room with a capacity
    /// cannot be proven to fit participants whose count is unknown.
    pub jumlah_peserta: Option<u32>,
}

/// A generic participant group: a specialization track, a religion
/// group, an elective, and the like. `jenis` is free text so no
/// particular taxonomy is locked in. `rombel_ids` names the class
/// groups its members come from. Groups of the same kind are treated
/// as a disjoint partition of students; see
/// `Data::peserta_satuan_bentrok` for the full conflict semantics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kelompok {
    pub id: Id,
    pub nama: String,
    pub jenis: String,
    pub rombel_ids: Vec<Id>,
    /// Number of people in this group, for room capacity.
    pub jumlah_peserta: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ruang {
    pub id: Id,
    pub nama: String,
    pub kapasitas: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeAlokasi {
    /// Each participant gets its own session; times may differ.
    Terpisah,
    /// All participants together in the same session (a parallel
    /// combination across class groups/groups).
    Gabungan,
}

impl ModeAlokasi {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModeAlokasi::Terpisah => "terpisah",
            ModeAlokasi::Gabungan => "gabungan",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "terpisah" => Some(ModeAlokasi::Terpisah),
            "gabungan" => Some(ModeAlokasi::Gabungan),
            _ => None,
        }
    }
}

/// How the block size of an allocation is enforced.
///
/// - `Harus` (must): every session is exactly `blok` periods, except a
///   final remainder session. This is the legacy meaning of a bare
///   `blok` number, so old documents without a scheme read as `Harus`.
/// - `Usahakan` (if possible): sessions of `blok` periods are strongly
///   preferred; the solver first tries them as hard blocks and only
///   splits into single periods (with a soft penalty) when no
///   timetable exists otherwise.
/// - `BagiRata` (split even): sessions are balanced and never longer
///   than `blok` (7 periods, block 3 -> 3+2+2).
/// - `Auto`: the solver is free; sessions are single periods and the
///   block number is ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SkemaBlok {
    #[default]
    Harus,
    Usahakan,
    BagiRata,
    Auto,
}

impl SkemaBlok {
    pub fn as_str(&self) -> &'static str {
        match self {
            SkemaBlok::Harus => "harus",
            SkemaBlok::Usahakan => "usahakan",
            SkemaBlok::BagiRata => "bagi_rata",
            SkemaBlok::Auto => "auto",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "harus" | "must" => Some(SkemaBlok::Harus),
            "usahakan" | "if_possible" => Some(SkemaBlok::Usahakan),
            "bagi_rata" | "split_even" => Some(SkemaBlok::BagiRata),
            "auto" => Some(SkemaBlok::Auto),
            _ => None,
        }
    }
}

/// The scheduled requirement for one subject.
///
/// `blok`: 0 or 1 means no block (1-period sessions); 2/3/4/… means
/// consecutive sessions of that length. When `total_jp` is not evenly
/// divisible by the block, the last session is the remainder
/// (e.g. 5 periods in blocks of 2 → 2+2+1).
/// `ruang_ids`: candidate rooms; empty means no special room is needed.
/// `grup_paralel`: a grouping label for allocations that run in
/// parallel; "start together" is enforced through rules, while this
/// label helps solver ordering and reporting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alokasi {
    pub id: Id,
    pub mapel_id: Id,
    pub guru_ids: Vec<Id>,
    pub peserta: Vec<Id>,
    pub ruang_ids: Vec<Id>,
    pub total_jp: u32,
    pub blok: u32,
    pub skema_blok: SkemaBlok,
    pub mode: ModeAlokasi,
    pub grup_paralel: Option<String>,
}

impl Alokasi {
    /// Length of each session under the block scheme. Harus/Usahakan:
    /// total 5, block 2 -> [2, 2, 1]. BagiRata: total 7, block 3 ->
    /// [3, 2, 2] (balanced, never above the block). Auto: singles.
    pub fn panjang_sesi(&self) -> Vec<u32> {
        let blok = if self.blok == 0 { 1 } else { self.blok };
        match self.skema_blok {
            SkemaBlok::Auto => vec![1; self.total_jp as usize],
            SkemaBlok::BagiRata => {
                if self.total_jp == 0 {
                    return Vec::new();
                }
                let jumlah_sesi = self.total_jp.div_ceil(blok).max(1);
                let dasar = self.total_jp / jumlah_sesi;
                let lebih = self.total_jp % jumlah_sesi;
                (0..jumlah_sesi)
                    .map(|i| dasar + u32::from(i < lebih))
                    .collect()
            }
            SkemaBlok::Harus | SkemaBlok::Usahakan => {
                let mut sisa = self.total_jp;
                let mut hasil = Vec::new();
                while sisa > 0 {
                    let ambil = blok.min(sisa);
                    hasil.push(ambil);
                    sisa -= ambil;
                }
                hasil
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kekuatan {
    Keras,
    Lunak,
}

impl Kekuatan {
    pub fn as_str(&self) -> &'static str {
        match self {
            Kekuatan::Keras => "keras",
            Kekuatan::Lunak => "lunak",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "keras" => Some(Kekuatan::Keras),
            "lunak" => Some(Kekuatan::Lunak),
            _ => None,
        }
    }
}

/// The subject of a rule. A participant may be a class-group id or a group id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subjek {
    Guru(Id),
    Peserta(Id),
    Ruang(Id),
    Mapel(Id),
    Alokasi(Id),
}

impl Subjek {
    pub fn encode(&self) -> String {
        match self {
            Subjek::Guru(id) => format!("guru:{id}"),
            Subjek::Peserta(id) => format!("peserta:{id}"),
            Subjek::Ruang(id) => format!("ruang:{id}"),
            Subjek::Mapel(id) => format!("mapel:{id}"),
            Subjek::Alokasi(id) => format!("alokasi:{id}"),
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        let (jenis, id) = s.split_once(':')?;
        if id.is_empty() {
            return None;
        }
        match jenis {
            "guru" => Some(Subjek::Guru(id.to_string())),
            "peserta" => Some(Subjek::Peserta(id.to_string())),
            "ruang" => Some(Subjek::Ruang(id.to_string())),
            "mapel" => Some(Subjek::Mapel(id.to_string())),
            "alokasi" => Some(Subjek::Alokasi(id.to_string())),
            _ => None,
        }
    }
    pub fn id(&self) -> &str {
        match self {
            Subjek::Guru(id)
            | Subjek::Peserta(id)
            | Subjek::Ruang(id)
            | Subjek::Mapel(id)
            | Subjek::Alokasi(id) => id,
        }
    }
}

/// Rule kinds. Each variant's semantics are documented in
/// docs/arsitektur.md and enforced by the solver at hard strength;
/// soft strength is counted as a weighted violation in the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AturanJenis {
    /// The subject must not be scheduled on the given day(s) and/or
    /// slot(s). Both empty means a total ban (usually only sensible as
    /// a soft rule).
    Larangan {
        subjek: Subjek,
        hari_id: Option<Id>,
        slot_id: Option<Id>,
    },
    /// The subject may only be scheduled on these days.
    BatasHari { subjek: Subjek, hari_ids: Vec<Id> },
    /// The subject may only be scheduled in lesson slots whose position
    /// lies in this inclusive range (a time-of-day bound).
    BatasJam {
        subjek: Subjek,
        urutan_min: Option<u32>,
        urutan_maks: Option<u32>,
    },
    /// The subject is preferred on the given day(s) and/or slot(s);
    /// placement outside them is a violation (usually soft).
    Preferensi {
        subjek: Subjek,
        hari_id: Option<Id>,
        slot_id: Option<Id>,
    },
    /// Sessions of the named allocations must not share a day. A single
    /// allocation means its own sessions fall on different days.
    TidakHariSama { alokasi_ids: Vec<Id> },
    /// Every `sesudah` (after) session starts immediately after a
    /// `sebelum` (before) session ends on the same day (and vice
    /// versa). Both allocations must have the same number of sessions.
    Berurutan { sebelum: Id, sesudah: Id },
    /// Session i of every named allocation starts in the same slot.
    MulaiBersamaan { alokasi_ids: Vec<Id> },
    /// One allocation has at most `maks_jp_per_hari` periods per day.
    Distribusi {
        alokasi_id: Id,
        maks_jp_per_hari: u32,
    },
    /// The subject has at most this many periods per day and/or per week.
    MaksJp {
        subjek: Subjek,
        maks_per_hari: Option<u32>,
        maks_per_minggu: Option<u32>,
    },
}

impl AturanJenis {
    pub fn nama(&self) -> &'static str {
        match self {
            AturanJenis::Larangan { .. } => "larangan",
            AturanJenis::BatasHari { .. } => "batas_hari",
            AturanJenis::BatasJam { .. } => "batas_jam",
            AturanJenis::Preferensi { .. } => "preferensi",
            AturanJenis::TidakHariSama { .. } => "tidak_hari_sama",
            AturanJenis::Berurutan { .. } => "berurutan",
            AturanJenis::MulaiBersamaan { .. } => "mulai_bersamaan",
            AturanJenis::Distribusi { .. } => "distribusi",
            AturanJenis::MaksJp { .. } => "maks_jp",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aturan {
    pub id: Id,
    pub kekuatan: Kekuatan,
    /// Violation weight for a soft rule (ignored by hard rules).
    pub bobot: u32,
    pub jenis: AturanJenis,
}

/// Unavailability on one concrete date: a holiday, a teacher who
/// cannot teach, participants at another activity, or a room used by
/// someone else.
///
/// Its semantics are always hard. An exception only takes effect when
/// some `Hari` has a `tanggal` exactly equal to the exception's
/// `tanggal`; a repeating pattern without dates is unaffected.
/// `subjek: None` means every activity is banned (e.g. a holiday).
/// An empty `slot_ids` means the whole day; when filled, only the
/// named slots are banned, and those slots must belong to the day with
/// the same date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PengecualianTanggal {
    pub id: Id,
    /// `YYYY-MM-DD`.
    pub tanggal: String,
    pub subjek: Option<Subjek>,
    pub slot_ids: Vec<Id>,
    pub keterangan: Option<String>,
}

/// Whether the text is a valid `YYYY-MM-DD` calendar date, including
/// leap years.
pub fn tanggal_valid(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let angka =
        |awal: usize, panjang: usize| -> Option<u32> { s.get(awal..awal + panjang)?.parse().ok() };
    let (Some(tahun), Some(bulan), Some(tanggal)) = (angka(0, 4), angka(5, 2), angka(8, 2)) else {
        return false;
    };
    if !(1..=12).contains(&bulan) || tanggal == 0 {
        return false;
    }
    let kabisat = (tahun % 4 == 0 && tahun % 100 != 0) || tahun % 400 == 0;
    let maks = match bulan {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if kabisat => 29,
        2 => 28,
        _ => return false,
    };
    tanggal <= maks
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Data {
    pub hari: Vec<Hari>,
    pub slot: Vec<Slot>,
    pub guru: Vec<Guru>,
    pub mapel: Vec<Mapel>,
    pub rombel: Vec<Rombel>,
    pub kelompok: Vec<Kelompok>,
    pub ruang: Vec<Ruang>,
    pub alokasi: Vec<Alokasi>,
    pub aturan: Vec<Aturan>,
    pub pengecualian: Vec<PengecualianTanggal>,
}

impl Data {
    pub fn hari_terurut(&self) -> Vec<&Hari> {
        let mut v: Vec<&Hari> = self.hari.iter().collect();
        v.sort_by(|a, b| a.urutan.cmp(&b.urutan).then(a.id.cmp(&b.id)));
        v
    }

    pub fn slot_hari(&self, hari_id: &str) -> Vec<&Slot> {
        let mut v: Vec<&Slot> = self.slot.iter().filter(|s| s.hari_id == hari_id).collect();
        v.sort_by(|a, b| a.urutan.cmp(&b.urutan).then(a.id.cmp(&b.id)));
        v
    }

    pub fn cari_slot(&self, id: &str) -> Option<&Slot> {
        self.slot.iter().find(|s| s.id == id)
    }

    pub fn cari_alokasi(&self, id: &str) -> Option<&Alokasi> {
        self.alokasi.iter().find(|a| a.id == id)
    }

    pub fn cari_hari(&self, id: &str) -> Option<&Hari> {
        self.hari.iter().find(|h| h.id == id)
    }

    pub fn cari_ruang(&self, id: &str) -> Option<&Ruang> {
        self.ruang.iter().find(|r| r.id == id)
    }

    /// Participant count for one class-group/group id; `None` when the
    /// id is unknown or its count has not been filled in.
    pub fn jumlah_peserta_satuan(&self, peserta_id: &str) -> Option<u32> {
        if let Some(r) = self.rombel.iter().find(|r| r.id == peserta_id) {
            return r.jumlah_peserta;
        }
        self.kelompok
            .iter()
            .find(|k| k.id == peserta_id)
            .and_then(|k| k.jumlah_peserta)
    }

    /// Total participants in the list. `None` when any count is unknown
    /// or the sum overflows; room capacity must never be guessed from
    /// an incomplete total.
    pub fn jumlah_peserta(&self, peserta: &[Id]) -> Option<u32> {
        let mut total = 0u32;
        for id in peserta {
            total = total.checked_add(self.jumlah_peserta_satuan(id)?)?;
        }
        Some(total)
    }

    /// The set of origin class groups of one participant: the class
    /// group itself, or its group's origin class groups. A group with
    /// no origin class group is represented by its own id so it still
    /// conflicts with itself.
    pub fn rombel_asal(&self, peserta_id: &str) -> BTreeSet<Id> {
        if self.rombel.iter().any(|r| r.id == peserta_id) {
            return BTreeSet::from([peserta_id.to_string()]);
        }
        if let Some(k) = self.kelompok.iter().find(|k| k.id == peserta_id) {
            if k.rombel_ids.is_empty() {
                return BTreeSet::from([k.id.clone()]);
            }
            return k.rombel_ids.iter().cloned().collect();
        }
        BTreeSet::from([peserta_id.to_string()])
    }

    /// Whether two single participants conflict under partition
    /// semantics:
    /// - class group vs class group: only when the ids are equal;
    /// - class group vs group: when the class group is among the
    ///   group's origins (a whole-class lesson cannot run parallel to
    ///   one of its groups);
    /// - group vs group: when the ids are equal, or the kinds differ
    ///   and they share an origin class group. Groups of the same kind
    ///   are treated as a disjoint partition of students (e.g. religion
    ///   groups A and B from the same class group may run in parallel),
    ///   while groups of different kinds may share students and are
    ///   therefore treated as conflicting.
    pub fn peserta_satuan_bentrok(&self, a: &str, b: &str) -> bool {
        if a == b {
            return true;
        }
        let kelompok_a = self.kelompok.iter().find(|k| k.id == a);
        let kelompok_b = self.kelompok.iter().find(|k| k.id == b);
        match (kelompok_a, kelompok_b) {
            (Some(ka), Some(kb)) => {
                ka.jenis != kb.jenis && ka.rombel_ids.iter().any(|r| kb.rombel_ids.contains(r))
            }
            (Some(k), None) => k.rombel_ids.iter().any(|r| r == b),
            (None, Some(k)) => k.rombel_ids.iter().any(|r| r == a),
            (None, None) => false,
        }
    }

    /// Two participant lists conflict when any single pair conflicts.
    pub fn peserta_bentrok(&self, a: &[Id], b: &[Id]) -> bool {
        a.iter()
            .any(|x| b.iter().any(|y| self.peserta_satuan_bentrok(x, y)))
    }
}

/// One session already placed by the solver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Penempatan {
    pub alokasi_id: Id,
    pub mapel_id: Id,
    pub guru_ids: Vec<Id>,
    pub peserta: Vec<Id>,
    pub ruang_id: Option<Id>,
    pub hari_id: Id,
    pub slot_mulai_id: Id,
    pub slot_ids: Vec<Id>,
    /// Session index within the allocation (in separate mode: within that participant).
    pub sesi_ke: u32,
    pub panjang: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alokasi(total: u32, blok: u32) -> Alokasi {
        Alokasi {
            id: "A1".into(),
            mapel_id: "M1".into(),
            guru_ids: vec!["G1".into()],
            peserta: vec!["R1".into()],
            ruang_ids: vec![],
            total_jp: total,
            blok,
            skema_blok: SkemaBlok::Harus,
            mode: ModeAlokasi::Terpisah,
            grup_paralel: None,
        }
    }

    #[test]
    fn panjang_sesi_blok() {
        assert_eq!(alokasi(4, 0).panjang_sesi(), vec![1, 1, 1, 1]);
        assert_eq!(alokasi(4, 2).panjang_sesi(), vec![2, 2]);
        assert_eq!(alokasi(5, 2).panjang_sesi(), vec![2, 2, 1]);
        assert_eq!(alokasi(6, 3).panjang_sesi(), vec![3, 3]);
        assert_eq!(alokasi(4, 4).panjang_sesi(), vec![4]);
    }

    #[test]
    fn panjang_sesi_skema_blok() {
        let mut a = alokasi(7, 3);
        assert_eq!(a.panjang_sesi(), vec![3, 3, 1]); // harus (lama)
        a.skema_blok = SkemaBlok::Usahakan;
        assert_eq!(a.panjang_sesi(), vec![3, 3, 1]);
        a.skema_blok = SkemaBlok::BagiRata;
        assert_eq!(a.panjang_sesi(), vec![3, 2, 2]);
        a.skema_blok = SkemaBlok::Auto;
        assert_eq!(a.panjang_sesi(), vec![1; 7]);
        let mut b = alokasi(10, 3);
        b.skema_blok = SkemaBlok::BagiRata;
        assert_eq!(b.panjang_sesi(), vec![3, 3, 2, 2]);
        assert_eq!(SkemaBlok::parse("bagi_rata"), Some(SkemaBlok::BagiRata));
        assert_eq!(SkemaBlok::parse("split_even"), Some(SkemaBlok::BagiRata));
        assert_eq!(SkemaBlok::parse("aneh"), None);
    }

    #[test]
    fn tanggal_kalender_valid() {
        assert!(tanggal_valid("2026-09-07"));
        assert!(tanggal_valid("2028-02-29"));
        assert!(!tanggal_valid("2026-02-29"));
        assert!(!tanggal_valid("2026-13-01"));
        assert!(!tanggal_valid("07-09-2026"));
        assert!(!tanggal_valid("2026-9-7"));
    }

    #[test]
    fn subjek_encode_parse() {
        for s in [
            Subjek::Guru("G1".into()),
            Subjek::Peserta("K-1".into()),
            Subjek::Ruang("LAB".into()),
            Subjek::Mapel("M1".into()),
            Subjek::Alokasi("A1".into()),
        ] {
            assert_eq!(Subjek::parse(&s.encode()), Some(s));
        }
        assert_eq!(Subjek::parse("asing:X"), None);
        assert_eq!(Subjek::parse("guru:"), None);
    }

    #[test]
    fn peserta_kelompok_bentrok_dengan_rombel_asal() {
        let mut d = Data::default();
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
        d.kelompok.push(Kelompok {
            id: "K1".into(),
            nama: "Kelompok 1".into(),
            jenis: "peminatan".into(),
            rombel_ids: vec!["R1".into()],
            jumlah_peserta: Some(12),
        });
        assert!(d.peserta_bentrok(&["K1".into()], &["R1".into()]));
        assert!(!d.peserta_bentrok(&["K1".into()], &["R2".into()]));
        // Same-kind groups = disjoint partition; different kinds = conflict.
        d.kelompok.push(Kelompok {
            id: "K2".into(),
            nama: "Kelompok 2".into(),
            jenis: "peminatan".into(),
            rombel_ids: vec!["R1".into()],
            jumlah_peserta: Some(12),
        });
        d.kelompok.push(Kelompok {
            id: "K3".into(),
            nama: "Kelompok 3".into(),
            jenis: "agama".into(),
            rombel_ids: vec!["R1".into()],
            jumlah_peserta: Some(12),
        });
        assert!(!d.peserta_bentrok(&["K1".into()], &["K2".into()]));
        assert!(d.peserta_bentrok(&["K1".into()], &["K3".into()]));
        assert!(d.peserta_bentrok(&["K1".into()], &["K1".into()]));
    }
}
