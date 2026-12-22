//! Generic dummy data for demos and tests. Not real school data:
//! teacher names are role labels, and class groups (rombel) and groups
//! are only pattern examples. The sample names themselves stay in
//! Indonesian: they are data, and changing them would change the
//! canonical document hash shared with the interface test vector.
//!
//! ID: Data dummy generik untuk demo dan uji, bukan data nyata.

use crate::model::*;

pub fn dummy() -> Data {
    let mut d = Data::default();
    let nama_hari = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat"];
    let tanggal_hari = [
        "2026-09-07",
        "2026-09-08",
        "2026-09-09",
        "2026-09-10",
        "2026-09-11",
    ];
    // Day pattern: 3 lesson slots, break, 3 lesson slots, break, 2 lesson slots.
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
    for (i, nama) in nama_hari.into_iter().enumerate() {
        let tanggal = tanggal_hari[i];
        let hari_id = format!("H{}", i + 1);
        d.hari.push(Hari {
            id: hari_id.clone(),
            nama: nama.into(),
            urutan: (i + 1) as u32,
            tanggal: Some(tanggal.into()),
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

    for (id, nama) in [
        ("G-MAT", "Guru Matematika"),
        ("G-BHS", "Guru Bahasa"),
        ("G-IPA", "Guru IPA"),
        ("G-AGM-A", "Guru Agama A"),
        ("G-AGM-B", "Guru Agama B"),
        ("G-OLA", "Guru Olahraga"),
        ("G-SEN", "Guru Seni"),
    ] {
        d.guru.push(Guru {
            id: id.into(),
            nama: nama.into(),
            kode: None,
        });
    }
    for (id, nama) in [
        ("MAT", "Matematika"),
        ("BHS", "Bahasa"),
        ("IPA", "IPA"),
        ("AGM", "Agama"),
        ("OLA", "Olahraga"),
        ("SEN", "Seni"),
    ] {
        d.mapel.push(Mapel {
            id: id.into(),
            nama: nama.into(),
        });
    }
    for (id, jumlah) in [("X-1", 30), ("X-2", 28), ("X-3", 32)] {
        d.rombel.push(Rombel {
            id: id.into(),
            nama: format!("Rombel {id}"),
            jumlah_peserta: Some(jumlah),
        });
    }
    d.kelompok.push(Kelompok {
        id: "AGM-A".into(),
        nama: "Kelompok Agama A".into(),
        jenis: "agama".into(),
        rombel_ids: vec!["X-1".into(), "X-2".into(), "X-3".into()],
        jumlah_peserta: Some(45),
    });
    d.kelompok.push(Kelompok {
        id: "AGM-B".into(),
        nama: "Kelompok Agama B".into(),
        jenis: "agama".into(),
        rombel_ids: vec!["X-1".into(), "X-2".into(), "X-3".into()],
        jumlah_peserta: Some(45),
    });
    d.kelompok.push(Kelompok {
        id: "MIN-1".into(),
        nama: "Kelompok Peminatan 1".into(),
        jenis: "peminatan".into(),
        rombel_ids: vec!["X-1".into(), "X-2".into()],
        jumlah_peserta: Some(24),
    });
    d.ruang.push(Ruang {
        id: "LAB-1".into(),
        nama: "Laboratorium 1".into(),
        kapasitas: Some(36),
    });
    d.ruang.push(Ruang {
        id: "LAP-1".into(),
        nama: "Lapangan 1".into(),
        kapasitas: None,
    });

    let alokasi = |id: &str,
                   mapel: &str,
                   guru: &str,
                   peserta: &[&str],
                   ruang: &[&str],
                   total: u32,
                   blok: u32,
                   mode: ModeAlokasi,
                   grup: Option<&str>| Alokasi {
        id: id.into(),
        mapel_id: mapel.into(),
        guru_ids: vec![guru.into()],
        peserta: peserta.iter().map(|s| s.to_string()).collect(),
        ruang_ids: ruang.iter().map(|s| s.to_string()).collect(),
        total_jp: total,
        blok,
        skema_blok: SkemaBlok::Harus,
        mode,
        grup_paralel: grup.map(|s| s.to_string()),
    };
    // Separate mode: each class group gets its own session, same teacher.
    d.alokasi.push(alokasi(
        "A-MAT",
        "MAT",
        "G-MAT",
        &["X-1", "X-2", "X-3"],
        &[],
        4,
        2,
        ModeAlokasi::Terpisah,
        None,
    ));
    // Combined parallel session across class groups.
    d.alokasi.push(alokasi(
        "A-BHS",
        "BHS",
        "G-BHS",
        &["X-1", "X-2"],
        &[],
        3,
        0,
        ModeAlokasi::Gabungan,
        None,
    ));
    d.alokasi.push(alokasi(
        "A-IPA",
        "IPA",
        "G-IPA",
        &["X-3"],
        &["LAB-1"],
        3,
        3,
        ModeAlokasi::Terpisah,
        None,
    ));
    // Parallel religion groups, starting together.
    d.alokasi.push(alokasi(
        "A-AGM-A",
        "AGM",
        "G-AGM-A",
        &["AGM-A"],
        &[],
        2,
        0,
        ModeAlokasi::Gabungan,
        Some("agama"),
    ));
    d.alokasi.push(alokasi(
        "A-AGM-B",
        "AGM",
        "G-AGM-B",
        &["AGM-B"],
        &[],
        2,
        0,
        ModeAlokasi::Gabungan,
        Some("agama"),
    ));
    d.alokasi.push(alokasi(
        "A-OLA",
        "OLA",
        "G-OLA",
        &["X-1", "X-2", "X-3"],
        &["LAP-1"],
        2,
        2,
        ModeAlokasi::Terpisah,
        None,
    ));
    d.alokasi.push(alokasi(
        "A-SEN",
        "SEN",
        "G-SEN",
        &["MIN-1"],
        &[],
        2,
        2,
        ModeAlokasi::Gabungan,
        None,
    ));

    let aturan = |id: &str, kekuatan: Kekuatan, bobot: u32, jenis: AturanJenis| Aturan {
        id: id.into(),
        kekuatan,
        bobot,
        jenis,
    };
    d.aturan.push(aturan(
        "T-AGAMA-SEJAJAR",
        Kekuatan::Keras,
        0,
        AturanJenis::MulaiBersamaan {
            alokasi_ids: vec!["A-AGM-A".into(), "A-AGM-B".into()],
        },
    ));
    d.aturan.push(aturan(
        "T-MAT-DISTRIBUSI",
        Kekuatan::Keras,
        0,
        AturanJenis::Distribusi {
            alokasi_id: "A-MAT".into(),
            maks_jp_per_hari: 2,
        },
    ));
    d.aturan.push(aturan(
        "T-BHS-BEDA-HARI",
        Kekuatan::Keras,
        0,
        AturanJenis::TidakHariSama {
            alokasi_ids: vec!["A-BHS".into()],
        },
    ));
    d.aturan.push(aturan(
        "T-OLA-BUKAN-JUMAT",
        Kekuatan::Keras,
        0,
        AturanJenis::Larangan {
            subjek: Subjek::Guru("G-OLA".into()),
            hari_id: Some("H5".into()),
            slot_id: None,
        },
    ));
    d.aturan.push(aturan(
        "T-MAT-MAKS",
        Kekuatan::Keras,
        0,
        AturanJenis::MaksJp {
            subjek: Subjek::Guru("G-MAT".into()),
            maks_per_hari: Some(4),
            maks_per_minggu: None,
        },
    ));
    d.aturan.push(aturan(
        "T-OLA-PAGI",
        Kekuatan::Lunak,
        3,
        AturanJenis::BatasJam {
            subjek: Subjek::Mapel("OLA".into()),
            urutan_min: None,
            urutan_maks: Some(7),
        },
    ));
    d.aturan.push(aturan(
        "T-IPA-RABU",
        Kekuatan::Lunak,
        2,
        AturanJenis::Preferensi {
            subjek: Subjek::Alokasi("A-IPA".into()),
            hari_id: Some("H3".into()),
            slot_id: None,
        },
    ));
    d.pengecualian.push(PengecualianTanggal {
        id: "P-SEN-JUMAT".into(),
        tanggal: "2026-09-11".into(),
        subjek: Some(Subjek::Guru("G-SEN".into())),
        slot_ids: vec![],
        keterangan: Some("Pengajar seni berhalangan pada tanggal contoh".into()),
    });
    d
}
