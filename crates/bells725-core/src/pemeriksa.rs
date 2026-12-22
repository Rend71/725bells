//! Independent validator for solver results.
//!
//! This module deliberately does not use the solver's rejection /
//! violation functions: expected units are re-expanded from the
//! allocations, then every placement is checked from zero —
//! completeness, field fit, blocks, teacher/participant/room
//! conflicts, room capacity, dated exceptions, hard rules, and a
//! recount of soft violations. The point is to catch solver mistakes,
//! not to repeat its conclusions. Problem and violation messages are
//! bilingual: English first, then Indonesian.
//!
//! ID: Validator independen untuk hasil solver.

use crate::model::*;
use crate::solver::Pelanggaran;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaporanPemeriksaan {
    /// No hard problem was found.
    pub sah: bool,
    /// Every expected unit is present exactly once.
    pub lengkap: bool,
    pub masalah: Vec<String>,
    pub pelanggaran_lunak: Vec<Pelanggaran>,
    pub total_bobot_lunak: u32,
}

type KunciUnit = (String, Vec<String>, u32, u32);

fn unit_diharapkan(data: &Data) -> Vec<KunciUnit> {
    let mut hasil = Vec::new();
    for a in &data.alokasi {
        let daftar_peserta: Vec<Vec<Id>> = match a.mode {
            ModeAlokasi::Gabungan => vec![a.peserta.clone()],
            ModeAlokasi::Terpisah => a.peserta.iter().map(|p| vec![p.clone()]).collect(),
        };
        for peserta in daftar_peserta {
            for (sesi_ke, panjang) in a.panjang_sesi().into_iter().enumerate() {
                hasil.push((a.id.clone(), peserta.clone(), sesi_ke as u32, panjang));
            }
        }
    }
    hasil
}

fn subjek_cocok(data: &Data, subjek: &Subjek, p: &Penempatan) -> bool {
    match subjek {
        Subjek::Guru(id) => p.guru_ids.iter().any(|g| g == id),
        Subjek::Peserta(id) => {
            p.peserta.iter().any(|x| x == id)
                || data.peserta_bentrok(&p.peserta, std::slice::from_ref(id))
        }
        Subjek::Ruang(id) => p.ruang_id.as_deref() == Some(id.as_str()),
        Subjek::Mapel(id) => &p.mapel_id == id,
        Subjek::Alokasi(id) => &p.alokasi_id == id,
    }
}

fn rentang_urutan(data: &Data, p: &Penempatan) -> Option<(u32, u32)> {
    let mulai = data.cari_slot(&p.slot_mulai_id)?;
    Some((mulai.urutan, mulai.urutan + p.panjang.saturating_sub(1)))
}

/// Check placements. When `wajib_lengkap` is true, a missing or extra
/// unit is a problem; when false, partial placements are checked as
/// they are (for diagnosis) and `lengkap` reports the state.
pub fn periksa_penempatan(
    data: &Data,
    penempatan: &[Penempatan],
    wajib_lengkap: bool,
) -> LaporanPemeriksaan {
    let mut masalah: Vec<String> = Vec::new();
    let mut lengkap_usahakan = true;

    // --- Unit completeness / Kelengkapan unit ---
    // Usahakan allocations may legitimately be split by the solver,
    // so their completeness is counted in total periods per
    // participant set, not exact session lengths.
    let usahakan_ids: std::collections::BTreeSet<&str> = data
        .alokasi
        .iter()
        .filter(|a| a.skema_blok == SkemaBlok::Usahakan)
        .map(|a| a.id.as_str())
        .collect();
    let mut diharapkan: BTreeMap<KunciUnit, u32> = BTreeMap::new();
    for kunci in unit_diharapkan(data) {
        if usahakan_ids.contains(kunci.0.as_str()) {
            continue;
        }
        *diharapkan.entry(kunci).or_default() += 1;
    }
    let mut ditemukan: BTreeMap<KunciUnit, u32> = BTreeMap::new();
    for p in penempatan {
        if usahakan_ids.contains(p.alokasi_id.as_str()) {
            continue;
        }
        *ditemukan
            .entry((
                p.alokasi_id.clone(),
                p.peserta.clone(),
                p.sesi_ke,
                p.panjang,
            ))
            .or_default() += 1;
    }
    for a in data
        .alokasi
        .iter()
        .filter(|a| a.skema_blok == SkemaBlok::Usahakan)
    {
        let daftar_peserta: Vec<Vec<Id>> = match a.mode {
            ModeAlokasi::Gabungan => vec![a.peserta.clone()],
            ModeAlokasi::Terpisah => a.peserta.iter().map(|p| vec![p.clone()]).collect(),
        };
        for peserta in daftar_peserta {
            let jp: u32 = penempatan
                .iter()
                .filter(|p| p.alokasi_id == a.id && p.peserta == peserta)
                .map(|p| p.panjang)
                .sum();
            if jp != a.total_jp {
                lengkap_usahakan = false;
                if wajib_lengkap {
                    masalah.push(format!(
                        "allocation {0} participants {1} (if-possible block): expected {2} periods in total, found {3} / alokasi {0} peserta {1} (blok usahakan): diharapkan total {2} JP, ditemukan {3} JP",
                        a.id,
                        peserta.join("+"),
                        a.total_jp,
                        jp
                    ));
                }
            }
        }
    }
    let mut lengkap = lengkap_usahakan;
    for (kunci, jumlah) in &diharapkan {
        let ada = ditemukan.get(kunci).copied().unwrap_or(0);
        if ada != *jumlah {
            lengkap = false;
            if wajib_lengkap {
                masalah.push(format!(
                    "allocation {0} participants {1} session {2} ({3} periods) unit: expected {jumlah}, found {ada} / unit alokasi {0} peserta {1} sesi {2} ({3} JP): diharapkan {jumlah}, ditemukan {ada}",
                    kunci.0,
                    kunci.1.join("+"),
                    kunci.2,
                    kunci.3
                ));
            }
        }
    }
    for kunci in ditemukan.keys() {
        if !diharapkan.contains_key(kunci) {
            lengkap = false;
            masalah.push(format!(
                "unexpected placement: allocation {0} participants {1} session {2} ({3} periods) / penempatan tidak diharapkan: alokasi {0} peserta {1} sesi {2} ({3} JP)",
                kunci.0,
                kunci.1.join("+"),
                kunci.2,
                kunci.3
            ));
        }
    }

    // --- Per placement / Per penempatan ---
    for p in penempatan {
        let label = format!("{} session/sesi {}", p.alokasi_id, p.sesi_ke);
        match data.cari_alokasi(&p.alokasi_id) {
            None => masalah.push(format!(
                "{label}: unknown allocation / alokasi tidak dikenal"
            )),
            Some(a) => {
                if p.mapel_id != a.mapel_id {
                    masalah.push(format!(
                        "{label}: subject {0} differs from the allocation's {1} / mapel {0} tidak sama dengan alokasi {1}",
                        p.mapel_id, a.mapel_id
                    ));
                }
                if p.guru_ids != a.guru_ids {
                    masalah.push(format!("{label}: teachers differ from the allocation / guru tidak sama dengan alokasi"));
                }
                if !a.ruang_ids.is_empty() {
                    match &p.ruang_id {
                        Some(r) if a.ruang_ids.contains(r) => {}
                        _ => masalah.push(format!(
                            "{label}: room {0:?} is not an allocation candidate / ruang {0:?} bukan kandidat alokasi",
                            p.ruang_id
                        )),
                    }
                }
            }
        }
        if data.cari_hari(&p.hari_id).is_none() {
            masalah.push(format!(
                "{label}: unknown day {0} / hari {0} tidak dikenal",
                p.hari_id
            ));
        }
        if p.slot_ids.len() as u32 != p.panjang {
            masalah.push(format!(
                "{label}: {0} slots for a {1}-period session / {0} slot untuk sesi {1} JP",
                p.slot_ids.len(),
                p.panjang
            ));
        }
        if p.slot_ids.first().map(|s| s.as_str()) != Some(p.slot_mulai_id.as_str()) {
            masalah.push(format!(
                "{label}: slot_mulai_id is not the first slot / bukan slot pertama"
            ));
        }
        let mut urutan_sebelum: Option<u32> = None;
        for slot_id in &p.slot_ids {
            match data.cari_slot(slot_id) {
                None => masalah.push(format!(
                    "{label}: unknown slot {slot_id} / slot {slot_id} tidak dikenal"
                )),
                Some(slot) => {
                    if slot.hari_id != p.hari_id {
                        masalah.push(format!(
                            "{label}: slot {slot_id} belongs to day {0} / berasal dari hari {0}",
                            slot.hari_id
                        ));
                    }
                    if slot.jenis != JenisSlot::Belajar {
                        masalah.push(format!("{label}: occupies break slot {slot_id} / menempati slot istirahat {slot_id}"));
                    }
                    if let Some(sebelum) = urutan_sebelum {
                        if slot.urutan != sebelum + 1 {
                            masalah
                                .push(format!("{label}: block is not consecutive at slot {slot_id} / blok tidak berurutan di slot {slot_id}"));
                        }
                    }
                    urutan_sebelum = Some(slot.urutan);
                }
            }
        }

        // Room capacity.
        if let Some(ruang_id) = &p.ruang_id {
            match data.cari_ruang(ruang_id) {
                None => masalah.push(format!(
                    "{label}: unknown room {ruang_id} / ruang {ruang_id} tidak dikenal"
                )),
                Some(ruang) => {
                    if let Some(kapasitas) = ruang.kapasitas {
                        match data.jumlah_peserta(&p.peserta) {
                            Some(jumlah) if jumlah > kapasitas => masalah.push(format!(
                                "{label}: {jumlah} participants exceed room {ruang_id} capacity {kapasitas} / {jumlah} peserta melebihi kapasitas ruang {ruang_id} {kapasitas}"
                            )),
                            None => masalah.push(format!(
                                "{label}: participant count unknown; room {ruang_id} capacity is not proven to fit / jumlah peserta tidak diketahui; kapasitas ruang {ruang_id} tidak terbukti muat"
                            )),
                            _ => {}
                        }
                    }
                }
            }
        }

        // Dated exceptions.
        if let Some(tanggal) = data
            .cari_hari(&p.hari_id)
            .and_then(|h| h.tanggal.as_deref())
        {
            for pengecualian in data.pengecualian.iter().filter(|x| x.tanggal == tanggal) {
                let subjek_kena = match &pengecualian.subjek {
                    None => true,
                    Some(subjek) => subjek_cocok(data, subjek, p),
                };
                let slot_kena = pengecualian.slot_ids.is_empty()
                    || pengecualian.slot_ids.iter().any(|s| p.slot_ids.contains(s));
                if subjek_kena && slot_kena {
                    masalah.push(format!(
                        "{label}: violates exception {0} dated {1} / melanggar pengecualian {0} tanggal {1}",
                        pengecualian.id, pengecualian.tanggal
                    ));
                }
            }
        }
    }

    // --- Conflicts between placements / Bentrok antarpenempatan ---
    for i in 0..penempatan.len() {
        for j in (i + 1)..penempatan.len() {
            let (a, b) = (&penempatan[i], &penempatan[j]);
            if !a.slot_ids.iter().any(|s| b.slot_ids.contains(s)) {
                continue;
            }
            for g in &a.guru_ids {
                if b.guru_ids.contains(g) {
                    masalah.push(format!(
                        "teacher conflict {g}: {0} session {1} with {2} session {3} / bentrok guru {g}: {0} sesi {1} dengan {2} sesi {3}",
                        a.alokasi_id, a.sesi_ke, b.alokasi_id, b.sesi_ke
                    ));
                }
            }
            if data.peserta_bentrok(&a.peserta, &b.peserta) {
                masalah.push(format!(
                    "participant conflict {0} with {1}: {2} session {3} / {4} session {5} / bentrok peserta {0} dengan {1}: {2} sesi {3} / {4} sesi {5}",
                    a.peserta.join("+"),
                    b.peserta.join("+"),
                    a.alokasi_id,
                    a.sesi_ke,
                    b.alokasi_id,
                    b.sesi_ke
                ));
            }
            if let (Some(ra), Some(rb)) = (&a.ruang_id, &b.ruang_id) {
                if ra == rb {
                    masalah.push(format!(
                        "room conflict {ra}: {0} session {1} with {2} session {3} / bentrok ruang {ra}: {0} sesi {1} dengan {2} sesi {3}",
                        a.alokasi_id, a.sesi_ke, b.alokasi_id, b.sesi_ke
                    ));
                }
            }
        }
    }

    // --- Hard rules and soft recount / Aturan keras dan hitung ulang lunak ---
    let mut pelanggaran: Vec<Pelanggaran> = Vec::new();
    for aturan in &data.aturan {
        let keras = aturan.kekuatan == Kekuatan::Keras;
        let mut catat = |bobot: u32, pesan: String, masalah: &mut Vec<String>| {
            if keras {
                masalah.push(format!(
                    "hard rule {0} violated / aturan keras {0} dilanggar: {pesan}",
                    aturan.id
                ));
            } else {
                pelanggaran.push(Pelanggaran {
                    aturan_id: aturan.id.clone(),
                    bobot,
                    pesan,
                });
            }
        };
        match &aturan.jenis {
            AturanJenis::Larangan {
                subjek,
                hari_id,
                slot_id,
            } => {
                for p in penempatan {
                    if subjek_cocok(data, subjek, p)
                        && hari_id.as_deref().map(|h| h == p.hari_id).unwrap_or(true)
                        && slot_id
                            .as_deref()
                            .map(|s| p.slot_ids.iter().any(|x| x == s))
                            .unwrap_or(true)
                    {
                        catat(
                            aturan.bobot,
                            format!(
                                "{0} falls under ban {1} / pada larangan {1}",
                                p.alokasi_id,
                                subjek.encode()
                            ),
                            &mut masalah,
                        );
                    }
                }
            }
            AturanJenis::BatasHari { subjek, hari_ids } => {
                for p in penempatan {
                    if subjek_cocok(data, subjek, p) && !hari_ids.contains(&p.hari_id) {
                        catat(
                            aturan.bobot,
                            format!(
                                "{0} is outside the day bound for {1} / di luar batas hari {1}",
                                p.alokasi_id,
                                subjek.encode()
                            ),
                            &mut masalah,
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
                    if subjek_cocok(data, subjek, p) {
                        if let Some((mulai, selesai)) = rentang_urutan(data, p) {
                            if urutan_min.map(|m| mulai < m).unwrap_or(false)
                                || urutan_maks.map(|m| selesai > m).unwrap_or(false)
                            {
                                catat(
                                    aturan.bobot,
                                    format!(
                                        "{0} is outside the time bound for {1} / di luar batas jam {1}",
                                        p.alokasi_id,
                                        subjek.encode()
                                    ),
                                    &mut masalah,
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
                    if subjek_cocok(data, subjek, p)
                        && !(hari_id.as_deref().map(|h| h == p.hari_id).unwrap_or(true)
                            && slot_id
                                .as_deref()
                                .map(|s| s == p.slot_mulai_id)
                                .unwrap_or(true))
                    {
                        catat(
                            aturan.bobot,
                            format!(
                                "{0} is not at the preference for {1} / tidak pada preferensi {1}",
                                p.alokasi_id,
                                subjek.encode()
                            ),
                            &mut masalah,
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
                        catat(
                            aturan.bobot * (jumlah - 1),
                            format!(
                                "{jumlah} sessions share day {hari} / sesi berbagi hari {hari}"
                            ),
                            &mut masalah,
                        );
                    }
                }
            }
            AturanJenis::Berurutan { sebelum, sesudah } => {
                for p in penempatan.iter().filter(|p| &p.alokasi_id == sesudah) {
                    let pasangan = penempatan
                        .iter()
                        .find(|q| &q.alokasi_id == sebelum && q.sesi_ke == p.sesi_ke);
                    match pasangan {
                        Some(q) => {
                            let pas = rentang_urutan(data, q)
                                .zip(rentang_urutan(data, p))
                                .map(|((_, selesai_q), (mulai_p, _))| {
                                    q.hari_id == p.hari_id && selesai_q + 1 == mulai_p
                                })
                                .unwrap_or(false);
                            if !pas {
                                catat(
                                    aturan.bobot,
                                    format!(
                                        "session {0} of {sesudah} is not immediately after {sebelum} / sesi {0} {sesudah} tidak tepat sesudah {sebelum}",
                                        p.sesi_ke
                                    ),
                                    &mut masalah,
                                );
                            }
                        }
                        None if wajib_lengkap => {
                            catat(
                                aturan.bobot,
                                format!("the {sebelum} partner for session {0} is missing / pasangan {sebelum} sesi {0} hilang", p.sesi_ke),
                                &mut masalah,
                            );
                        }
                        None => {}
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
                        catat(
                            aturan.bobot * (unik.len() as u32 - 1),
                            format!("session {sesi} starts at {0} different times / mulai pada {0} waktu berbeda", unik.len()),
                            &mut masalah,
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
                        catat(
                            aturan.bobot * (jp - maks_jp_per_hari),
                            format!(
                                "{alokasi_id} for {peserta} has {jp} periods on {hari}, max {maks_jp_per_hari} / untuk {peserta} {jp} JP pada {hari}, maks {maks_jp_per_hari}"
                            ),
                            &mut masalah,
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
                    for p in penempatan.iter().filter(|p| subjek_cocok(data, subjek, p)) {
                        *per_hari.entry(p.hari_id.as_str()).or_default() += p.panjang;
                    }
                    for (hari, jp) in per_hari {
                        if jp > *maks {
                            catat(
                                aturan.bobot * (jp - maks),
                                format!("{0} has {jp} periods on {hari}, max {maks} / {jp} JP pada {hari}, maks {maks}", subjek.encode()),
                                &mut masalah,
                            );
                        }
                    }
                }
                if let Some(maks) = maks_per_minggu {
                    let jp: u32 = penempatan
                        .iter()
                        .filter(|p| subjek_cocok(data, subjek, p))
                        .map(|p| p.panjang)
                        .sum();
                    if jp > *maks {
                        catat(
                            aturan.bobot * (jp - maks),
                            format!("{0} has {jp} periods a week, max {maks} / {jp} JP seminggu, maks {maks}", subjek.encode()),
                            &mut masalah,
                        );
                    }
                }
            }
        }
    }

    let total_bobot_lunak = pelanggaran.iter().map(|p| p.bobot).sum();
    LaporanPemeriksaan {
        sah: masalah.is_empty(),
        lengkap,
        masalah,
        pelanggaran_lunak: pelanggaran,
        total_bobot_lunak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contoh::dummy;
    use crate::solver::{selesaikan, KonfigurasiSolver, StatusHasil};

    #[test]
    fn hasil_dummy_sah_dan_lengkap() {
        let data = dummy();
        let hasil = selesaikan(&data, &KonfigurasiSolver::default());
        assert_eq!(hasil.status, StatusHasil::Berhasil);
        let laporan = periksa_penempatan(&data, &hasil.penempatan, true);
        assert!(laporan.sah, "problems/masalah: {:?}", laporan.masalah);
        assert!(laporan.lengkap);
        assert_eq!(laporan.total_bobot_lunak, hasil.total_bobot_lunak);
    }

    #[test]
    fn penempatan_rusak_tertangkap() {
        let data = dummy();
        let hasil = selesaikan(&data, &KonfigurasiSolver::default());
        // Remove one unit and duplicate another.
        let mut rusak = hasil.penempatan.clone();
        rusak.remove(0);
        let ganda = rusak[0].clone();
        rusak.push(ganda);
        let laporan = periksa_penempatan(&data, &rusak, true);
        assert!(!laporan.sah);
        assert!(!laporan.lengkap);
        assert!(
            laporan.masalah.iter().any(|m| m.contains("bentrok")),
            "{:?}",
            laporan.masalah
        );
    }

    #[test]
    fn parsial_tidak_diklaim_lengkap() {
        let data = dummy();
        let hasil = selesaikan(&data, &KonfigurasiSolver::default());
        let parsial = &hasil.penempatan[..3];
        let laporan = periksa_penempatan(&data, parsial, false);
        assert!(!laporan.lengkap);
        assert!(laporan.sah, "problems/masalah: {:?}", laporan.masalah);
    }
}
