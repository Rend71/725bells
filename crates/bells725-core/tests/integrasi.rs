use bells725_core::contoh::dummy;
use bells725_core::csv::{data_dari_csv, data_ke_csv, penempatan_ke_csv};
use bells725_core::json::{data_dari_json, data_ke_json, parse, serialisasi};
use bells725_core::model::JenisSlot;
use bells725_core::solver::{selesaikan, KonfigurasiSolver, StatusHasil};
use bells725_core::validasi::{ada_galat, validasi};

#[test]
fn dummy_valid_dan_terpecahkan() {
    let data = dummy();
    let masalah = validasi(&data);
    assert!(!ada_galat(&masalah), "problems/masalah: {masalah:?}");
    let hasil = selesaikan(&data, &KonfigurasiSolver::default());
    assert_eq!(
        hasil.status,
        StatusHasil::Berhasil,
        "reasons/alasan: {:?}",
        hasil.alasan_gagal
    );
    // MAT 6 sessions, BHS 3, IPA 1, religion 2+2, OLA 3, SEN 1.
    assert_eq!(hasil.penempatan.len(), 18);
    // No session occupies a break slot.
    for p in &hasil.penempatan {
        for slot_id in &p.slot_ids {
            let slot = data.cari_slot(slot_id).unwrap();
            assert_eq!(
                slot.jenis,
                JenisSlot::Belajar,
                "session {0} in a break / sesi {0} di istirahat",
                p.alokasi_id
            );
        }
    }
    // The religion groups start together per session.
    for sesi in 0..2 {
        let a = hasil
            .penempatan
            .iter()
            .find(|p| p.alokasi_id == "A-AGM-A" && p.sesi_ke == sesi)
            .unwrap();
        let b = hasil
            .penempatan
            .iter()
            .find(|p| p.alokasi_id == "A-AGM-B" && p.sesi_ke == sesi)
            .unwrap();
        assert_eq!(a.slot_mulai_id, b.slot_mulai_id);
    }
}

#[test]
fn roundtrip_json() {
    let data = dummy();
    let teks = serialisasi(&data_ke_json(&data));
    let kembali = data_dari_json(&parse(&teks).unwrap()).unwrap();
    assert_eq!(kembali, data);
}

#[test]
fn roundtrip_csv() {
    let data = dummy();
    let teks = data_ke_csv(&data);
    let kembali = data_dari_csv(&teks).unwrap();
    assert_eq!(kembali, data);
}

#[test]
fn json_csv_saling_konversi() {
    let data = dummy();
    let dari_csv = data_dari_csv(&data_ke_csv(&data)).unwrap();
    let dari_json =
        data_dari_json(&parse(&serialisasi(&data_ke_json(&dari_csv))).unwrap()).unwrap();
    assert_eq!(dari_json, data);
}

#[test]
fn ekspor_penempatan_csv() {
    let data = dummy();
    let hasil = selesaikan(&data, &KonfigurasiSolver::default());
    let csv = penempatan_ke_csv(&hasil.penempatan);
    assert_eq!(csv.lines().count(), 1 + hasil.penempatan.len());
    assert!(csv.starts_with("hari_id,slot_mulai_id,"));
}
