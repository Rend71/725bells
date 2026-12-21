//! Validasi struktural data sebelum solver dijalankan. Solver menolak
//! berjalan bila ada masalah bertingkat galat; peringatan tetap dilaporkan.

use crate::model::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tingkat {
    Galat,
    Peringatan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Masalah {
    pub tingkat: Tingkat,
    pub pesan: String,
}

impl Masalah {
    fn galat(pesan: String) -> Self {
        Masalah {
            tingkat: Tingkat::Galat,
            pesan,
        }
    }
    fn peringatan(pesan: String) -> Self {
        Masalah {
            tingkat: Tingkat::Peringatan,
            pesan,
        }
    }
}

pub fn ada_galat(masalah: &[Masalah]) -> bool {
    masalah.iter().any(|m| m.tingkat == Tingkat::Galat)
}

fn cek_unik(nama: &str, ids: &[Id], hasil: &mut Vec<Masalah>) {
    let mut terlihat = BTreeSet::new();
    for id in ids {
        if id.is_empty() {
            hasil.push(Masalah::galat(format!("{nama}: id kosong")));
        } else if !terlihat.insert(id.clone()) {
            hasil.push(Masalah::galat(format!("{nama}: id duplikat '{id}'")));
        }
    }
}

fn jam_valid(s: &str) -> bool {
    let mut bagian = s.split(':');
    let (Some(j), Some(m), None) = (bagian.next(), bagian.next(), bagian.next()) else {
        return false;
    };
    if j.len() != 2 || m.len() != 2 {
        return false;
    }
    match (j.parse::<u32>(), m.parse::<u32>()) {
        (Ok(jam), Ok(menit)) => jam < 24 && menit < 60,
        _ => false,
    }
}

pub fn validasi(data: &Data) -> Vec<Masalah> {
    let mut hasil = Vec::new();

    cek_unik(
        "hari",
        &data.hari.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "slot",
        &data.slot.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "guru",
        &data.guru.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "mapel",
        &data.mapel.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "ruang",
        &data.ruang.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "alokasi",
        &data
            .alokasi
            .iter()
            .map(|x| x.id.clone())
            .collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "aturan",
        &data.aturan.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    // Id peserta harus unik lintas rombel dan kelompok.
    let peserta_ids: Vec<Id> = data
        .rombel
        .iter()
        .map(|x| x.id.clone())
        .chain(data.kelompok.iter().map(|x| x.id.clone()))
        .collect();
    cek_unik("peserta (rombel/kelompok)", &peserta_ids, &mut hasil);

    if data.hari.is_empty() {
        hasil.push(Masalah::galat("tidak ada hari".into()));
    }
    let hari_ids: BTreeSet<&str> = data.hari.iter().map(|h| h.id.as_str()).collect();
    let guru_ids: BTreeSet<&str> = data.guru.iter().map(|g| g.id.as_str()).collect();
    let mapel_ids: BTreeSet<&str> = data.mapel.iter().map(|m| m.id.as_str()).collect();
    let rombel_ids: BTreeSet<&str> = data.rombel.iter().map(|r| r.id.as_str()).collect();
    let ruang_ids: BTreeSet<&str> = data.ruang.iter().map(|r| r.id.as_str()).collect();
    let peserta_set: BTreeSet<&str> = peserta_ids.iter().map(|s| s.as_str()).collect();
    let alokasi_ids: BTreeSet<&str> = data.alokasi.iter().map(|a| a.id.as_str()).collect();
    let slot_ids: BTreeSet<&str> = data.slot.iter().map(|s| s.id.as_str()).collect();

    for hari in &data.hari {
        let slots = data.slot_hari(&hari.id);
        if slots.iter().all(|s| s.jenis != JenisSlot::Belajar) {
            hasil.push(Masalah::peringatan(format!(
                "hari '{}' tidak punya slot belajar",
                hari.id
            )));
        }
        let mut urutan = BTreeSet::new();
        for s in slots {
            if !urutan.insert(s.urutan) {
                hasil.push(Masalah::galat(format!(
                    "slot '{}': urutan {} duplikat pada hari '{}'",
                    s.id, s.urutan, hari.id
                )));
            }
        }
    }
    for s in &data.slot {
        if !hari_ids.contains(s.hari_id.as_str()) {
            hasil.push(Masalah::galat(format!(
                "slot '{}': hari '{}' tidak dikenal",
                s.id, s.hari_id
            )));
        }
        if !jam_valid(&s.mulai) || !jam_valid(&s.selesai) {
            hasil.push(Masalah::galat(format!(
                "slot '{}': jam harus HH:MM (mulai '{}', selesai '{}')",
                s.id, s.mulai, s.selesai
            )));
        } else if s.mulai >= s.selesai {
            hasil.push(Masalah::galat(format!(
                "slot '{}': mulai {} tidak sebelum selesai {}",
                s.id, s.mulai, s.selesai
            )));
        }
    }

    for k in &data.kelompok {
        for r in &k.rombel_ids {
            if !rombel_ids.contains(r.as_str()) {
                hasil.push(Masalah::galat(format!(
                    "kelompok '{}': rombel asal '{}' tidak dikenal",
                    k.id, r
                )));
            }
        }
        if k.rombel_ids.is_empty() {
            hasil.push(Masalah::peringatan(format!(
                "kelompok '{}' tanpa rombel asal; hanya bentrok dengan dirinya",
                k.id
            )));
        }
    }

    // Panjang rentang belajar berurutan terpanjang (tanpa istirahat).
    let mut rentang_terpanjang = 0u32;
    for hari in &data.hari {
        let mut jalan = 0u32;
        let mut urutan_sebelum: Option<u32> = None;
        for s in data.slot_hari(&hari.id) {
            let berurutan = urutan_sebelum.map(|u| s.urutan == u + 1).unwrap_or(false);
            if s.jenis == JenisSlot::Belajar && (jalan == 0 || berurutan) {
                jalan += 1;
            } else if s.jenis == JenisSlot::Belajar {
                jalan = 1;
            } else {
                jalan = 0;
            }
            rentang_terpanjang = rentang_terpanjang.max(jalan);
            urutan_sebelum = Some(s.urutan);
        }
    }

    for a in &data.alokasi {
        if !mapel_ids.contains(a.mapel_id.as_str()) {
            hasil.push(Masalah::galat(format!(
                "alokasi '{}': mapel '{}' tidak dikenal",
                a.id, a.mapel_id
            )));
        }
        if a.guru_ids.is_empty() {
            hasil.push(Masalah::galat(format!("alokasi '{}': tanpa guru", a.id)));
        }
        for g in &a.guru_ids {
            if !guru_ids.contains(g.as_str()) {
                hasil.push(Masalah::galat(format!(
                    "alokasi '{}': guru '{}' tidak dikenal",
                    a.id, g
                )));
            }
        }
        if a.peserta.is_empty() {
            hasil.push(Masalah::galat(format!("alokasi '{}': tanpa peserta", a.id)));
        }
        for p in &a.peserta {
            if !peserta_set.contains(p.as_str()) {
                hasil.push(Masalah::galat(format!(
                    "alokasi '{}': peserta '{}' tidak dikenal",
                    a.id, p
                )));
            }
        }
        for r in &a.ruang_ids {
            if !ruang_ids.contains(r.as_str()) {
                hasil.push(Masalah::galat(format!(
                    "alokasi '{}': ruang '{}' tidak dikenal",
                    a.id, r
                )));
            }
        }
        if a.total_jp == 0 {
            hasil.push(Masalah::galat(format!("alokasi '{}': total_jp nol", a.id)));
        }
        if a.blok > 1 && a.total_jp % a.blok != 0 {
            hasil.push(Masalah::peringatan(format!(
                "alokasi '{}': {} JP blok {} menyisakan sesi terakhir {} JP",
                a.id,
                a.total_jp,
                a.blok,
                a.total_jp % a.blok
            )));
        }
        let sesi_terpanjang = a.panjang_sesi().into_iter().max().unwrap_or(0);
        if sesi_terpanjang > rentang_terpanjang {
            hasil.push(Masalah::galat(format!(
                "alokasi '{}': sesi {} JP tidak muat; rentang belajar berurutan terpanjang {} JP (blok tidak melintasi istirahat)",
                a.id, sesi_terpanjang, rentang_terpanjang
            )));
        }
    }

    let cek_subjek = |aturan_id: &str, subjek: &Subjek, hasil: &mut Vec<Masalah>| {
        let dikenal = match subjek {
            Subjek::Guru(id) => guru_ids.contains(id.as_str()),
            Subjek::Peserta(id) => peserta_set.contains(id.as_str()),
            Subjek::Ruang(id) => ruang_ids.contains(id.as_str()),
            Subjek::Mapel(id) => mapel_ids.contains(id.as_str()),
            Subjek::Alokasi(id) => alokasi_ids.contains(id.as_str()),
        };
        if !dikenal {
            hasil.push(Masalah::galat(format!(
                "aturan '{aturan_id}': subjek '{}' tidak dikenal",
                subjek.encode()
            )));
        }
    };
    let cek_hari_slot =
        |aturan_id: &str, hari_id: &Option<Id>, slot_id: &Option<Id>, hasil: &mut Vec<Masalah>| {
            if let Some(h) = hari_id {
                if !hari_ids.contains(h.as_str()) {
                    hasil.push(Masalah::galat(format!(
                        "aturan '{aturan_id}': hari '{h}' tidak dikenal"
                    )));
                }
            }
            if let Some(s) = slot_id {
                if !slot_ids.contains(s.as_str()) {
                    hasil.push(Masalah::galat(format!(
                        "aturan '{aturan_id}': slot '{s}' tidak dikenal"
                    )));
                }
            }
        };

    for aturan in &data.aturan {
        match &aturan.jenis {
            AturanJenis::Larangan {
                subjek,
                hari_id,
                slot_id,
            }
            | AturanJenis::Preferensi {
                subjek,
                hari_id,
                slot_id,
            } => {
                cek_subjek(&aturan.id, subjek, &mut hasil);
                cek_hari_slot(&aturan.id, hari_id, slot_id, &mut hasil);
            }
            AturanJenis::BatasHari {
                subjek,
                hari_ids: daftar,
            } => {
                cek_subjek(&aturan.id, subjek, &mut hasil);
                if daftar.is_empty() {
                    hasil.push(Masalah::galat(format!(
                        "aturan '{}': batas_hari tanpa hari",
                        aturan.id
                    )));
                }
                for h in daftar {
                    if !hari_ids.contains(h.as_str()) {
                        hasil.push(Masalah::galat(format!(
                            "aturan '{}': hari '{h}' tidak dikenal",
                            aturan.id
                        )));
                    }
                }
            }
            AturanJenis::BatasJam {
                subjek,
                urutan_min,
                urutan_maks,
            } => {
                cek_subjek(&aturan.id, subjek, &mut hasil);
                if let (Some(min), Some(maks)) = (urutan_min, urutan_maks) {
                    if min > maks {
                        hasil.push(Masalah::galat(format!(
                            "aturan '{}': batas_jam min {min} > maks {maks}",
                            aturan.id
                        )));
                    }
                }
            }
            AturanJenis::TidakHariSama {
                alokasi_ids: daftar,
            }
            | AturanJenis::MulaiBersamaan {
                alokasi_ids: daftar,
            } => {
                if daftar.is_empty() {
                    hasil.push(Masalah::galat(format!(
                        "aturan '{}': {} tanpa alokasi",
                        aturan.id,
                        aturan.jenis.nama()
                    )));
                }
                for id in daftar {
                    if !alokasi_ids.contains(id.as_str()) {
                        hasil.push(Masalah::galat(format!(
                            "aturan '{}': alokasi '{id}' tidak dikenal",
                            aturan.id
                        )));
                    }
                }
                if let AturanJenis::MulaiBersamaan { .. } = aturan.jenis {
                    let panjang: BTreeSet<Vec<u32>> = daftar
                        .iter()
                        .filter_map(|id| data.cari_alokasi(id))
                        .map(|a| a.panjang_sesi())
                        .collect();
                    if panjang.len() > 1 {
                        hasil.push(Masalah::peringatan(format!(
                            "aturan '{}': mulai_bersamaan dengan pola panjang sesi berbeda; hanya sesi yang sama indeksnya yang disamakan mulai",
                            aturan.id
                        )));
                    }
                }
            }
            AturanJenis::Berurutan { sebelum, sesudah } => {
                for id in [sebelum, sesudah] {
                    if !alokasi_ids.contains(id.as_str()) {
                        hasil.push(Masalah::galat(format!(
                            "aturan '{}': alokasi '{id}' tidak dikenal",
                            aturan.id
                        )));
                    }
                }
                if let (Some(a), Some(b)) = (data.cari_alokasi(sebelum), data.cari_alokasi(sesudah))
                {
                    if a.panjang_sesi().len() != b.panjang_sesi().len() {
                        hasil.push(Masalah::galat(format!(
                            "aturan '{}': berurutan butuh jumlah sesi sama ('{}' {} sesi, '{}' {} sesi)",
                            aturan.id,
                            sebelum,
                            a.panjang_sesi().len(),
                            sesudah,
                            b.panjang_sesi().len()
                        )));
                    }
                }
            }
            AturanJenis::Distribusi {
                alokasi_id,
                maks_jp_per_hari,
            } => {
                if !alokasi_ids.contains(alokasi_id.as_str()) {
                    hasil.push(Masalah::galat(format!(
                        "aturan '{}': alokasi '{alokasi_id}' tidak dikenal",
                        aturan.id
                    )));
                }
                if *maks_jp_per_hari == 0 {
                    hasil.push(Masalah::galat(format!(
                        "aturan '{}': distribusi maks_jp_per_hari nol",
                        aturan.id
                    )));
                }
            }
            AturanJenis::MaksJp {
                subjek,
                maks_per_hari,
                maks_per_minggu,
            } => {
                cek_subjek(&aturan.id, subjek, &mut hasil);
                if maks_per_hari.is_none() && maks_per_minggu.is_none() {
                    hasil.push(Masalah::galat(format!(
                        "aturan '{}': maks_jp tanpa batas",
                        aturan.id
                    )));
                }
            }
        }
    }

    hasil
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jam_valid_cek() {
        assert!(jam_valid("07:00"));
        assert!(jam_valid("23:59"));
        assert!(!jam_valid("24:00"));
        assert!(!jam_valid("7:00"));
        assert!(!jam_valid("07:60"));
        assert!(!jam_valid("pagi"));
    }
}
