//! Deterministic dummy-data generator for solver benchmarks.
//!
//! The same seed and size always produce exactly the same data (a
//! self-contained SplitMix64 PRNG, no dependencies). All names are
//! generic: teachers, subjects, class groups, and rooms are only
//! sequence-coded. Cases are designed in grades — small, medium,
//! large, highly constrained, and impossible — so solver performance
//! and status honesty can be proven repeatedly. Sample names stay in
//! Indonesian as data; size values (`kecil`, `mustahil`, …) are the
//! serialized names accepted by the CLI and are not renamed.
//!
//! ID: Generator data dummy deterministik untuk benchmark solver.

use crate::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UkuranKasus {
    Kecil,
    Menengah,
    Besar,
    SangatTerkendala,
    Mustahil,
}

impl UkuranKasus {
    pub fn semua() -> [UkuranKasus; 5] {
        [
            UkuranKasus::Kecil,
            UkuranKasus::Menengah,
            UkuranKasus::Besar,
            UkuranKasus::SangatTerkendala,
            UkuranKasus::Mustahil,
        ]
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            UkuranKasus::Kecil => "kecil",
            UkuranKasus::Menengah => "menengah",
            UkuranKasus::Besar => "besar",
            UkuranKasus::SangatTerkendala => "sangat_terkendala",
            UkuranKasus::Mustahil => "mustahil",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        UkuranKasus::semua().into_iter().find(|u| u.as_str() == s)
    }
}

/// SplitMix64 PRNG: small, deterministic, enough to shuffle dummy data.
struct Acak(u64);

impl Acak {
    fn berikut(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// A number in `0..batas` (batas > 0).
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

struct Parameter {
    rombel: usize,
    guru: usize,
    mapel: usize,
    alokasi_per_rombel: usize,
    jp_min: u32,
    jp_maks: u32,
    /// Percent chance an allocation uses a block of 2 (when periods are even).
    peluang_blok: u64,
    /// Percent chance an allocation needs a special room.
    peluang_ruang: u64,
    kelompok_paralel: bool,
    aturan_ketat: bool,
}

fn parameter(ukuran: UkuranKasus) -> Parameter {
    match ukuran {
        UkuranKasus::Kecil => Parameter {
            rombel: 3,
            guru: 6,
            mapel: 6,
            alokasi_per_rombel: 4,
            jp_min: 2,
            jp_maks: 3,
            peluang_blok: 30,
            peluang_ruang: 20,
            kelompok_paralel: false,
            aturan_ketat: false,
        },
        UkuranKasus::Menengah => Parameter {
            rombel: 6,
            guru: 12,
            mapel: 8,
            alokasi_per_rombel: 5,
            jp_min: 2,
            jp_maks: 4,
            peluang_blok: 40,
            peluang_ruang: 30,
            kelompok_paralel: true,
            aturan_ketat: false,
        },
        UkuranKasus::Besar => Parameter {
            rombel: 12,
            guru: 24,
            mapel: 10,
            alokasi_per_rombel: 6,
            jp_min: 2,
            jp_maks: 4,
            peluang_blok: 40,
            peluang_ruang: 30,
            kelompok_paralel: true,
            aturan_ketat: false,
        },
        UkuranKasus::SangatTerkendala => Parameter {
            rombel: 8,
            guru: 12,
            mapel: 8,
            alokasi_per_rombel: 6,
            jp_min: 3,
            jp_maks: 4,
            peluang_blok: 60,
            peluang_ruang: 40,
            kelompok_paralel: true,
            aturan_ketat: true,
        },
        UkuranKasus::Mustahil => Parameter {
            rombel: 4,
            guru: 4,
            mapel: 4,
            alokasi_per_rombel: 1,
            jp_min: 6,
            jp_maks: 6,
            peluang_blok: 100,
            peluang_ruang: 100,
            kelompok_paralel: false,
            aturan_ketat: true,
        },
    }
}

/// Generate one dummy case. Fully deterministic in `(ukuran, seed)`.
pub fn hasilkan(ukuran: UkuranKasus, seed: u64) -> Data {
    let param = parameter(ukuran);
    let mut acak = Acak(seed ^ 0x725B_E11A_0000_0001);
    let mut d = Data::default();

    // Five days with concrete dates, pattern 3 lesson slots - break -
    // 3 lesson slots - break - 2 lesson slots (8 lesson slots per day).
    let nama_hari = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat"];
    let tanggal = [
        "2026-09-07",
        "2026-09-08",
        "2026-09-09",
        "2026-09-10",
        "2026-09-11",
    ];
    let pola = [
        JenisSlot::Belajar,
        JenisSlot::Belajar,
        JenisSlot::Belajar,
        JenisSlot::Istirahat,
        JenisSlot::Belajar,
        JenisSlot::Belajar,
        JenisSlot::Belajar,
        JenisSlot::Istirahat,
        JenisSlot::Belajar,
        JenisSlot::Belajar,
    ];
    for i in 0..5 {
        let hari_id = format!("H{}", i + 1);
        d.hari.push(Hari {
            id: hari_id.clone(),
            nama: nama_hari[i].into(),
            urutan: (i + 1) as u32,
            tanggal: Some(tanggal[i].into()),
        });
        for (j, jenis) in pola.into_iter().enumerate() {
            d.slot.push(Slot {
                id: format!("{hari_id}-S{}", j + 1),
                hari_id: hari_id.clone(),
                urutan: (j + 1) as u32,
                mulai: format!("{:02}:00", 7 + j),
                selesai: format!("{:02}:45", 7 + j),
                jenis,
            });
        }
    }

    for i in 0..param.guru {
        d.guru.push(Guru {
            id: format!("G{:02}", i + 1),
            nama: format!("Guru {:02}", i + 1),
            kode: None,
        });
    }
    for i in 0..param.mapel {
        d.mapel.push(Mapel {
            id: format!("M{:02}", i + 1),
            nama: format!("Mapel {:02}", i + 1),
        });
    }
    let mut jumlah_rombel = Vec::new();
    for i in 0..param.rombel {
        let jumlah = 24 + acak.di_bawah(9) as u32; // 24..=32
        jumlah_rombel.push(jumlah);
        d.rombel.push(Rombel {
            id: format!("R{:02}", i + 1),
            nama: format!("Rombel {:02}", i + 1),
            jumlah_peserta: Some(jumlah),
        });
    }
    // Rooms: two labs with different capacities, a large hall, an unbounded field.
    for (id, nama, kapasitas) in [
        ("LAB-1", "Laboratorium 1", Some(36)),
        ("LAB-2", "Laboratorium 2", Some(28)),
        ("AULA", "Aula", Some(90)),
        ("LAP-1", "Lapangan 1", None),
    ] {
        d.ruang.push(Ruang {
            id: id.into(),
            nama: nama.into(),
            kapasitas,
        });
    }

    if param.kelompok_paralel {
        let total: u32 = jumlah_rombel.iter().sum();
        for (id, nama) in [("KEL-A", "Kelompok A"), ("KEL-B", "Kelompok B")] {
            d.kelompok.push(Kelompok {
                id: id.into(),
                nama: nama.into(),
                jenis: "kelompok".into(),
                rombel_ids: d.rombel.iter().map(|r| r.id.clone()).collect(),
                jumlah_peserta: Some((total / 2).min(40)),
            });
        }
    }

    // Allocations per class group. Teachers are chosen in rotation by
    // subject so the load spreads; subject order is shuffled per class
    // group by seed.
    let mut nomor_alokasi = 0usize;
    let mut beban_guru = vec![0u32; param.guru];
    for (r, _) in jumlah_rombel.iter().enumerate().take(param.rombel) {
        let mut mapel_urutan: Vec<usize> = (0..param.mapel).collect();
        acak.acak_urutan(&mut mapel_urutan);
        for &m in mapel_urutan.iter().take(param.alokasi_per_rombel) {
            nomor_alokasi += 1;
            // The lightest-loaded teacher among those who "teach" this
            // subject (teacher index in the same residue class modulo the
            // subject count), so the load stays even.
            let kandidat_guru: Vec<usize> = (0..param.guru)
                .filter(|g| g % param.mapel == m % param.mapel || param.guru <= param.mapel)
                .collect();
            let guru_idx = *kandidat_guru
                .iter()
                .min_by_key(|&&g| (beban_guru[g], g))
                .unwrap_or(&0);
            let total_jp =
                param.jp_min + acak.di_bawah((param.jp_maks - param.jp_min + 1) as u64) as u32;
            beban_guru[guru_idx] += total_jp;
            let blok = if total_jp % 2 == 0 && acak.di_bawah(100) < param.peluang_blok {
                2
            } else {
                0
            };
            let ruang_ids = if acak.di_bawah(100) < param.peluang_ruang {
                if ukuran == UkuranKasus::Mustahil {
                    // Every allocation competes for one lab on the same
                    // day (rule below): provably impossible.
                    vec!["LAB-1".to_string()]
                } else if jumlah_rombel[r] > 28 {
                    vec!["LAB-1".to_string(), "AULA".to_string()]
                } else {
                    vec!["LAB-1".to_string(), "LAB-2".to_string()]
                }
            } else {
                Vec::new()
            };
            d.alokasi.push(Alokasi {
                id: format!("A{:03}", nomor_alokasi),
                mapel_id: format!("M{:02}", m + 1),
                guru_ids: vec![format!("G{:02}", guru_idx + 1)],
                peserta: vec![format!("R{:02}", r + 1)],
                ruang_ids,
                total_jp,
                blok,
                skema_blok: SkemaBlok::Harus,
                mode: ModeAlokasi::Terpisah,
                grup_paralel: None,
            });
        }
    }

    if param.kelompok_paralel {
        // Two parallel groups starting together, special teachers at the list's end.
        let guru_a = param.guru - 1;
        let guru_b = param.guru - 2;
        for (id, kelompok, guru_idx, ruang) in [
            ("A-KEL-A", "KEL-A", guru_a, "AULA"),
            ("A-KEL-B", "KEL-B", guru_b, "LAP-1"),
        ] {
            d.alokasi.push(Alokasi {
                id: id.into(),
                mapel_id: "M01".into(),
                guru_ids: vec![format!("G{:02}", guru_idx + 1)],
                peserta: vec![kelompok.into()],
                ruang_ids: vec![ruang.into()],
                total_jp: 2,
                blok: 0,
                skema_blok: SkemaBlok::Harus,
                mode: ModeAlokasi::Gabungan,
                grup_paralel: Some("kelompok".into()),
            });
        }
        d.aturan.push(Aturan {
            id: "T-KEL-SEJAJAR".into(),
            kekuatan: Kekuatan::Keras,
            bobot: 0,
            jenis: AturanJenis::MulaiBersamaan {
                alokasi_ids: vec!["A-KEL-A".into(), "A-KEL-B".into()],
            },
        });
    }

    // General hard rules: distribution of blocked allocations and teacher periods/day maxima.
    for a in d.alokasi.clone() {
        if a.blok > 1 {
            d.aturan.push(Aturan {
                id: format!("T-DIST-{}", a.id),
                kekuatan: Kekuatan::Keras,
                bobot: 0,
                jenis: AturanJenis::Distribusi {
                    alokasi_id: a.id.clone(),
                    maks_jp_per_hari: a.blok,
                },
            });
        }
    }
    for g in 0..param.guru {
        d.aturan.push(Aturan {
            id: format!("T-MAKS-G{:02}", g + 1),
            kekuatan: Kekuatan::Keras,
            bobot: 0,
            jenis: AturanJenis::MaksJp {
                subjek: Subjek::Guru(format!("G{:02}", g + 1)),
                maks_per_hari: Some(6),
                maks_per_minggu: None,
            },
        });
    }

    if param.aturan_ketat && ukuran != UkuranKasus::Mustahil {
        // Two teachers unavailable on different dates, one lab closed
        // for a day, and some subjects only in the morning.
        d.pengecualian.push(PengecualianTanggal {
            id: "P-GURU-1".into(),
            tanggal: "2026-09-08".into(),
            subjek: Some(Subjek::Guru("G01".into())),
            slot_ids: vec![],
            keterangan: Some("berhalangan".into()),
        });
        d.pengecualian.push(PengecualianTanggal {
            id: "P-GURU-2".into(),
            tanggal: "2026-09-10".into(),
            subjek: Some(Subjek::Guru("G02".into())),
            slot_ids: vec![],
            keterangan: Some("berhalangan".into()),
        });
        d.pengecualian.push(PengecualianTanggal {
            id: "P-LAB-2".into(),
            tanggal: "2026-09-09".into(),
            subjek: Some(Subjek::Ruang("LAB-2".into())),
            slot_ids: vec![],
            keterangan: Some("perawatan".into()),
        });
        d.aturan.push(Aturan {
            id: "T-M01-PAGI".into(),
            kekuatan: Kekuatan::Keras,
            bobot: 0,
            jenis: AturanJenis::BatasJam {
                subjek: Subjek::Mapel("M01".into()),
                urutan_min: None,
                urutan_maks: Some(7),
            },
        });
    }

    if ukuran == UkuranKasus::Mustahil {
        // Every allocation may only use the first day and competes for
        // the same LAB-1: 4 class groups x 6 periods do not fit in one
        // room's 8 slots.
        for a in d.alokasi.clone() {
            d.aturan.push(Aturan {
                id: format!("T-HARI-{}", a.id),
                kekuatan: Kekuatan::Keras,
                bobot: 0,
                jenis: AturanJenis::BatasHari {
                    subjek: Subjek::Alokasi(a.id.clone()),
                    hari_ids: vec!["H1".into()],
                },
            });
        }
    }

    // Soft rules: day preferences and time bounds for some subjects.
    d.aturan.push(Aturan {
        id: "T-LUNAK-M02-PAGI".into(),
        kekuatan: Kekuatan::Lunak,
        bobot: 3,
        jenis: AturanJenis::BatasJam {
            subjek: Subjek::Mapel("M02".into()),
            urutan_min: None,
            urutan_maks: Some(7),
        },
    });
    d.aturan.push(Aturan {
        id: "T-LUNAK-G01-SENIN".into(),
        kekuatan: Kekuatan::Lunak,
        bobot: 2,
        jenis: AturanJenis::Preferensi {
            subjek: Subjek::Guru("G01".into()),
            hari_id: Some("H1".into()),
            slot_id: None,
        },
    });

    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validasi::{ada_galat, validasi};

    #[test]
    fn deterministik_dan_valid() {
        for ukuran in UkuranKasus::semua() {
            for seed in [1u64, 725, 2026] {
                let a = hasilkan(ukuran, seed);
                let b = hasilkan(ukuran, seed);
                assert_eq!(
                    a,
                    b,
                    "{} seed {seed} is not deterministic / tidak deterministik",
                    ukuran.as_str()
                );
                let masalah = validasi(&a);
                assert!(
                    !ada_galat(&masalah),
                    "{} seed {seed}: problems/masalah: {masalah:?}",
                    ukuran.as_str()
                );
            }
        }
    }

    #[test]
    fn seed_berbeda_data_berbeda() {
        assert_ne!(
            hasilkan(UkuranKasus::Menengah, 1),
            hasilkan(UkuranKasus::Menengah, 2)
        );
    }
}
