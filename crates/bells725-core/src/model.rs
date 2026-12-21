//! Model data penjadwalan. Semua id berupa teks bebas yang unik per jenis
//! entitas (id peserta unik lintas rombel dan kelompok).

use std::collections::BTreeSet;

pub type Id = String;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hari {
    pub id: Id,
    pub nama: String,
    pub urutan: u32,
    /// Tanggal konkret `YYYY-MM-DD` bila hari ini mewakili satu tanggal
    /// tertentu (mis. satu pekan nyata). `None` berarti pola berulang
    /// tanpa tanggal; pengecualian bertanggal hanya berpengaruh pada hari
    /// yang tanggalnya cocok persis.
    pub tanggal: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JenisSlot {
    Belajar,
    Istirahat,
}

impl JenisSlot {
    pub fn as_str(&self) -> &'static str {
        match self {
            JenisSlot::Belajar => "belajar",
            JenisSlot::Istirahat => "istirahat",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "belajar" => Some(JenisSlot::Belajar),
            "istirahat" => Some(JenisSlot::Istirahat),
            _ => None,
        }
    }
}

/// Satu jam pada satu hari. `urutan` adalah posisi dalam hari termasuk
/// istirahat, sehingga blok berurutan harus menempati urutan berturutan
/// dan semuanya berjenis belajar — blok tidak melintasi istirahat.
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
    /// Jumlah orang dalam rombel, untuk menegakkan kapasitas ruang.
    /// `None` berarti belum diketahui; ruang berkapasitas tidak dapat
    /// dibuktikan muat untuk peserta yang jumlahnya tidak diketahui.
    pub jumlah_peserta: Option<u32>,
}

/// Kelompok peserta generik: peminatan, kelompok agama, pilihan, dan
/// sejenisnya. `jenis` teks bebas agar tidak mengunci taksonomi tertentu.
/// `rombel_ids` menyatakan rombel asal anggotanya. Kelompok berjenis sama
/// dianggap partisi murid yang saling lepas; lihat
/// `Data::peserta_satuan_bentrok` untuk semantik bentrok lengkapnya.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kelompok {
    pub id: Id,
    pub nama: String,
    pub jenis: String,
    pub rombel_ids: Vec<Id>,
    /// Jumlah orang dalam kelompok ini, untuk kapasitas ruang.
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
    /// Tiap peserta mendapat sesi sendiri; boleh beda waktu.
    Terpisah,
    /// Semua peserta bersama dalam sesi yang sama (gabungan paralel
    /// lintas rombel/kelompok).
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

/// Kebutuhan terjadwal satu mata pelajaran.
///
/// `blok`: 0 atau 1 berarti tanpa blok (sesi 1 JP); 2/3/4/… berarti sesi
/// berurutan sepanjang itu. Bila `total_jp` tidak habis dibagi blok, sesi
/// terakhir adalah sisanya (mis. 5 JP blok 2 → 2+2+1).
/// `ruang_ids`: kandidat ruang; kosong berarti tidak butuh ruang khusus.
/// `grup_paralel`: label pengelompok alokasi yang berjalan sejajar;
/// penegakan "mulai bersamaan" dilakukan lewat aturan, label ini membantu
/// pengurutan solver dan pelaporan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alokasi {
    pub id: Id,
    pub mapel_id: Id,
    pub guru_ids: Vec<Id>,
    pub peserta: Vec<Id>,
    pub ruang_ids: Vec<Id>,
    pub total_jp: u32,
    pub blok: u32,
    pub mode: ModeAlokasi,
    pub grup_paralel: Option<String>,
}

impl Alokasi {
    /// Panjang tiap sesi menurut blok, mis. total 5 blok 2 → [2, 2, 1].
    pub fn panjang_sesi(&self) -> Vec<u32> {
        let blok = if self.blok == 0 { 1 } else { self.blok };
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

/// Subjek aturan. Peserta dapat berupa id rombel atau id kelompok.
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

/// Jenis aturan. Semantik tiap varian didokumentasikan di docs/arsitektur.md
/// dan ditegakkan solver untuk kekuatan keras; kekuatan lunak dihitung
/// sebagai pelanggaran berbobot pada hasil.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AturanJenis {
    /// Subjek tidak boleh terjadwal pada hari dan/atau slot tertentu.
    /// Keduanya kosong berarti larangan total (biasanya hanya masuk akal
    /// sebagai aturan lunak).
    Larangan {
        subjek: Subjek,
        hari_id: Option<Id>,
        slot_id: Option<Id>,
    },
    /// Subjek hanya boleh terjadwal pada hari-hari ini.
    BatasHari { subjek: Subjek, hari_ids: Vec<Id> },
    /// Subjek hanya boleh terjadwal pada slot belajar dengan urutan dalam
    /// rentang inklusif ini (batas jam).
    BatasJam {
        subjek: Subjek,
        urutan_min: Option<u32>,
        urutan_maks: Option<u32>,
    },
    /// Subjek lebih disukai pada hari dan/atau slot tertentu; penempatan
    /// di luarnya adalah pelanggaran (umumnya lunak).
    Preferensi {
        subjek: Subjek,
        hari_id: Option<Id>,
        slot_id: Option<Id>,
    },
    /// Sesi-sesi alokasi yang disebut tidak boleh berbagi hari yang sama.
    /// Satu alokasi berarti sesi-sesinya sendiri beda hari.
    TidakHariSama { alokasi_ids: Vec<Id> },
    /// Setiap sesi `sesudah` mulai tepat setelah satu sesi `sebelum`
    /// selesai pada hari yang sama (dan sebaliknya). Jumlah sesi kedua
    /// alokasi harus sama.
    Berurutan { sebelum: Id, sesudah: Id },
    /// Sesi ke-i semua alokasi yang disebut mulai pada slot yang sama.
    MulaiBersamaan { alokasi_ids: Vec<Id> },
    /// Satu alokasi paling banyak `maks_jp_per_hari` JP pada satu hari.
    Distribusi {
        alokasi_id: Id,
        maks_jp_per_hari: u32,
    },
    /// Subjek paling banyak sekian JP per hari dan/atau per minggu.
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
    /// Bobot pelanggaran untuk aturan lunak (diabaikan aturan keras).
    pub bobot: u32,
    pub jenis: AturanJenis,
}

/// Ketidaktersediaan pada satu tanggal konkret: hari libur, pengajar
/// berhalangan, peserta kegiatan lain, atau ruang dipakai pihak lain.
///
/// Semantiknya selalu keras. Pengecualian hanya berpengaruh bila ada
/// `Hari` yang `tanggal`-nya sama persis dengan `tanggal` pengecualian;
/// pola berulang tanpa tanggal tidak terpengaruh. `subjek: None` berarti
/// semua kegiatan terlarang (mis. hari libur). `slot_ids` kosong berarti
/// sepanjang hari itu; bila terisi, hanya slot yang disebut yang terlarang
/// dan slot itu harus berasal dari hari bertanggal sama.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PengecualianTanggal {
    pub id: Id,
    /// `YYYY-MM-DD`.
    pub tanggal: String,
    pub subjek: Option<Subjek>,
    pub slot_ids: Vec<Id>,
    pub keterangan: Option<String>,
}

/// Apakah teks adalah tanggal kalender `YYYY-MM-DD` yang sah, termasuk
/// tahun kabisat.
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

    /// Jumlah peserta satu id rombel/kelompok; `None` bila id tidak
    /// dikenal atau jumlahnya belum diisi.
    pub fn jumlah_peserta_satuan(&self, peserta_id: &str) -> Option<u32> {
        if let Some(r) = self.rombel.iter().find(|r| r.id == peserta_id) {
            return r.jumlah_peserta;
        }
        self.kelompok
            .iter()
            .find(|k| k.id == peserta_id)
            .and_then(|k| k.jumlah_peserta)
    }

    /// Jumlah seluruh peserta dalam daftar. `None` bila salah satu jumlah
    /// tidak diketahui atau penjumlahannya meluap; kapasitas ruang tidak
    /// boleh ditebak dari jumlah yang tidak lengkap.
    pub fn jumlah_peserta(&self, peserta: &[Id]) -> Option<u32> {
        let mut total = 0u32;
        for id in peserta {
            total = total.checked_add(self.jumlah_peserta_satuan(id)?)?;
        }
        Some(total)
    }

    /// Himpunan rombel asal satu peserta: rombel itu sendiri, atau rombel
    /// asal kelompoknya. Kelompok tanpa rombel asal diwakili id-nya sendiri
    /// agar tetap bentrok dengan dirinya.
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

    /// Dua peserta satuan bentrok menurut semantik partisi:
    /// - rombel vs rombel: hanya bila id sama;
    /// - rombel vs kelompok: bila rombel termasuk rombel asal kelompok
    ///   (pelajaran rombel utuh tidak dapat sejajar dengan kelompoknya);
    /// - kelompok vs kelompok: bila id sama, atau jenisnya berbeda dan
    ///   berbagi rombel asal. Kelompok berjenis sama dianggap partisi
    ///   murid yang saling lepas (mis. kelompok agama A dan B dari rombel
    ///   yang sama dapat berjalan sejajar), sedangkan kelompok beda jenis
    ///   berpotensi berbagi murid sehingga dianggap bentrok.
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

    /// Dua daftar peserta bentrok bila ada pasangan satuan yang bentrok.
    pub fn peserta_bentrok(&self, a: &[Id], b: &[Id]) -> bool {
        a.iter()
            .any(|x| b.iter().any(|y| self.peserta_satuan_bentrok(x, y)))
    }
}

/// Satu sesi yang sudah ditempatkan solver.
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
    /// Indeks sesi dalam alokasi (untuk mode terpisah: dalam peserta itu).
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
        // Kelompok sejenis = partisi saling lepas; beda jenis = bentrok.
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
