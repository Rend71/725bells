//! Structural validation of the data before the solver runs. The
//! solver refuses to run when any error-level problem exists;
//! warnings are still reported. Problem messages are bilingual:
//! English first, then Indonesian.
//!
//! ID: Validasi struktural data sebelum solver dijalankan.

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
            hasil.push(Masalah::galat(format!("{nama}: empty id / id kosong")));
        } else if !terlihat.insert(id.clone()) {
            hasil.push(Masalah::galat(format!(
                "{nama}: duplicate id / id duplikat '{id}'"
            )));
        }
    }
}

fn cek_duplikat_daftar(konteks: &str, daftar: &[Id], hasil: &mut Vec<Masalah>) {
    let mut terlihat = BTreeSet::new();
    for id in daftar {
        if !terlihat.insert(id.clone()) {
            hasil.push(Masalah::galat(format!(
                "{konteks}: '{id}' listed more than once / disebut lebih dari sekali"
            )));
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
        "day/hari",
        &data.hari.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "slot",
        &data.slot.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "teacher/guru",
        &data.guru.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "subject/mapel",
        &data.mapel.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "room/ruang",
        &data.ruang.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "allocation/alokasi",
        &data
            .alokasi
            .iter()
            .map(|x| x.id.clone())
            .collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "rule/aturan",
        &data.aturan.iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        &mut hasil,
    );
    cek_unik(
        "exception/pengecualian",
        &data
            .pengecualian
            .iter()
            .map(|x| x.id.clone())
            .collect::<Vec<_>>(),
        &mut hasil,
    );
    // Participant ids must be unique across class groups and groups.
    let peserta_ids: Vec<Id> = data
        .rombel
        .iter()
        .map(|x| x.id.clone())
        .chain(data.kelompok.iter().map(|x| x.id.clone()))
        .collect();
    cek_unik(
        "participants (class groups/groups) / peserta (rombel/kelompok)",
        &peserta_ids,
        &mut hasil,
    );

    if data.hari.is_empty() {
        hasil.push(Masalah::galat("no days / tidak ada hari".into()));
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
                "day '{0}' has no lesson slots / hari '{0}' tidak punya slot belajar",
                hari.id
            )));
        }
        let mut urutan = BTreeSet::new();
        for s in slots {
            if !urutan.insert(s.urutan) {
                hasil.push(Masalah::galat(format!(
                    "slot '{0}': duplicate position {1} on day '{2}' / slot '{0}': urutan {1} duplikat pada hari '{2}'",
                    s.id, s.urutan, hari.id
                )));
            }
        }
    }
    let mut tanggal_hari = BTreeSet::new();
    for hari in &data.hari {
        if let Some(tanggal) = &hari.tanggal {
            if !tanggal_valid(tanggal) {
                hasil.push(Masalah::galat(format!(
                    "day '{0}': date '{tanggal}' is not a valid YYYY-MM-DD date / hari '{0}': tanggal '{tanggal}' bukan tanggal YYYY-MM-DD yang sah",
                    hari.id
                )));
            } else if !tanggal_hari.insert(tanggal.clone()) {
                hasil.push(Masalah::galat(format!(
                    "date {tanggal} is used by more than one day / tanggal {tanggal} dipakai lebih dari satu hari"
                )));
            }
        }
    }
    for s in &data.slot {
        if !hari_ids.contains(s.hari_id.as_str()) {
            hasil.push(Masalah::galat(format!(
                "slot '{0}': unknown day '{1}' / slot '{0}': hari '{1}' tidak dikenal",
                s.id, s.hari_id
            )));
        }
        if !jam_valid(&s.mulai) || !jam_valid(&s.selesai) {
            hasil.push(Masalah::galat(format!(
                "slot '{0}': times must be HH:MM (start '{1}', end '{2}') / slot '{0}': jam harus HH:MM (mulai '{1}', selesai '{2}')",
                s.id, s.mulai, s.selesai
            )));
        } else if s.mulai >= s.selesai {
            hasil.push(Masalah::galat(format!(
                "slot '{0}': start {1} is not before end {2} / slot '{0}': mulai {1} tidak sebelum selesai {2}",
                s.id, s.mulai, s.selesai
            )));
        }
    }

    for r in &data.rombel {
        if r.jumlah_peserta == Some(0) {
            hasil.push(Masalah::galat(format!(
                "class group '{0}': jumlah_peserta is zero / rombel '{0}': jumlah_peserta nol",
                r.id
            )));
        }
    }
    for ruang in &data.ruang {
        if ruang.kapasitas == Some(0) {
            hasil.push(Masalah::galat(format!(
                "room '{0}': capacity is zero / ruang '{0}': kapasitas nol",
                ruang.id
            )));
        }
    }
    for k in &data.kelompok {
        if k.jumlah_peserta == Some(0) {
            hasil.push(Masalah::galat(format!(
                "group '{0}': jumlah_peserta is zero / kelompok '{0}': jumlah_peserta nol",
                k.id
            )));
        }
        cek_duplikat_daftar(
            &format!("group/kelompok '{}' rombel_ids", k.id),
            &k.rombel_ids,
            &mut hasil,
        );
        for r in &k.rombel_ids {
            if !rombel_ids.contains(r.as_str()) {
                hasil.push(Masalah::galat(format!(
                    "group '{0}': unknown origin class group '{1}' / kelompok '{0}': rombel asal '{1}' tidak dikenal",
                    k.id, r
                )));
            }
        }
        if k.rombel_ids.is_empty() {
            hasil.push(Masalah::peringatan(format!(
                "group '{0}' has no origin class group; it only conflicts with itself / kelompok '{0}' tanpa rombel asal; hanya bentrok dengan dirinya",
                k.id
            )));
        }
    }

    // Length of the longest run of consecutive lesson slots (no break).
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
        cek_duplikat_daftar(
            &format!("allocation/alokasi '{}' guru_ids", a.id),
            &a.guru_ids,
            &mut hasil,
        );
        cek_duplikat_daftar(
            &format!("allocation/alokasi '{}' peserta", a.id),
            &a.peserta,
            &mut hasil,
        );
        cek_duplikat_daftar(
            &format!("allocation/alokasi '{}' ruang_ids", a.id),
            &a.ruang_ids,
            &mut hasil,
        );
        if !mapel_ids.contains(a.mapel_id.as_str()) {
            hasil.push(Masalah::galat(format!(
                "allocation '{0}': unknown subject '{1}' / alokasi '{0}': mapel '{1}' tidak dikenal",
                a.id, a.mapel_id
            )));
        }
        if a.guru_ids.is_empty() {
            hasil.push(Masalah::galat(format!(
                "allocation '{0}': no teacher / alokasi '{0}': tanpa guru",
                a.id
            )));
        }
        for g in &a.guru_ids {
            if !guru_ids.contains(g.as_str()) {
                hasil.push(Masalah::galat(format!(
                    "allocation '{0}': unknown teacher '{1}' / alokasi '{0}': guru '{1}' tidak dikenal",
                    a.id, g
                )));
            }
        }
        if a.peserta.is_empty() {
            hasil.push(Masalah::galat(format!(
                "allocation '{0}': no participants / alokasi '{0}': tanpa peserta",
                a.id
            )));
        }
        for p in &a.peserta {
            if !peserta_set.contains(p.as_str()) {
                hasil.push(Masalah::galat(format!(
                    "allocation '{0}': unknown participant '{1}' / alokasi '{0}': peserta '{1}' tidak dikenal",
                    a.id, p
                )));
            }
        }
        for r in &a.ruang_ids {
            if !ruang_ids.contains(r.as_str()) {
                hasil.push(Masalah::galat(format!(
                    "allocation '{0}': unknown room '{1}' / alokasi '{0}': ruang '{1}' tidak dikenal",
                    a.id, r
                )));
            }
        }
        // Room capacity is a hard rule. When the participant count is
        // not yet known, a room with a capacity cannot be proven to fit.
        let peserta_per_sesi: Vec<&[Id]> = match a.mode {
            ModeAlokasi::Gabungan => vec![a.peserta.as_slice()],
            ModeAlokasi::Terpisah => a.peserta.iter().map(std::slice::from_ref).collect(),
        };
        for peserta in peserta_per_sesi {
            let jumlah = data.jumlah_peserta(peserta);
            let mut ada_ruang_muat = a.ruang_ids.is_empty();
            let mut ada_kapasitas_tak_terbukti = false;
            for ruang_id in &a.ruang_ids {
                let Some(ruang) = data.cari_ruang(ruang_id) else {
                    continue;
                };
                match (ruang.kapasitas, jumlah) {
                    (None, _) => ada_ruang_muat = true,
                    (Some(kapasitas), Some(jumlah)) if jumlah <= kapasitas => ada_ruang_muat = true,
                    (Some(_), None) => ada_kapasitas_tak_terbukti = true,
                    _ => {}
                }
            }
            if ada_kapasitas_tak_terbukti && !ada_ruang_muat {
                hasil.push(Masalah::peringatan(format!(
                    "allocation '{0}': the participant count for {1} is not yet known, so candidate-room capacity cannot be proven to fit; fill in jumlah_peserta or clear the room capacity / alokasi '{0}': jumlah peserta {1} belum diketahui, sehingga kapasitas ruang kandidat tidak dapat dibuktikan muat; isi jumlah_peserta atau kosongkan kapasitas ruang",
                    a.id,
                    peserta.join("+")
                )));
            } else if !ada_ruang_muat {
                hasil.push(Masalah::galat(format!(
                    "allocation '{0}': {1} participants ({2}) fit in no candidate room / alokasi '{0}': {1} peserta {2} tidak muat di ruang kandidat mana pun",
                    a.id,
                    jumlah.unwrap_or(0),
                    peserta.join("+")
                )));
            }
        }
        if a.total_jp == 0 {
            hasil.push(Masalah::galat(format!(
                "allocation '{0}': total_jp is zero / alokasi '{0}': total_jp nol",
                a.id
            )));
        }
        if a.skema_blok == SkemaBlok::Harus && a.blok > 1 && a.total_jp % a.blok != 0 {
            hasil.push(Masalah::peringatan(format!(
                "allocation '{0}': {1} periods in blocks of {2} leave a final session of {3} periods / alokasi '{0}': {1} JP blok {2} menyisakan sesi terakhir {3} JP",
                a.id,
                a.total_jp,
                a.blok,
                a.total_jp % a.blok
            )));
        }
        let sesi_terpanjang = a.panjang_sesi().into_iter().max().unwrap_or(0);
        if sesi_terpanjang > rentang_terpanjang && a.skema_blok == SkemaBlok::Usahakan {
            hasil.push(Masalah::peringatan(format!(
                "allocation '{0}': a {1}-period block does not fit the longest run of {2} periods, so the solver will split it / alokasi '{0}': blok {1} JP tidak muat pada rentang terpanjang {2} JP, jadi solver akan memecahnya",
                a.id, sesi_terpanjang, rentang_terpanjang
            )));
        } else if sesi_terpanjang > rentang_terpanjang {
            hasil.push(Masalah::galat(format!(
                "allocation '{0}': a {1}-period session does not fit; the longest run of consecutive lesson slots is {2} periods (a block never crosses a break) / alokasi '{0}': sesi {1} JP tidak muat; rentang belajar berurutan terpanjang {2} JP (blok tidak melintasi istirahat)",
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
                "rule '{aturan_id}': unknown subject '{0}' / aturan '{aturan_id}': subjek '{0}' tidak dikenal",
                subjek.encode()
            )));
        }
    };
    let cek_hari_slot = |aturan_id: &str,
                         hari_id: &Option<Id>,
                         slot_id: &Option<Id>,
                         hasil: &mut Vec<Masalah>| {
        if let Some(h) = hari_id {
            if !hari_ids.contains(h.as_str()) {
                hasil.push(Masalah::galat(format!(
                        "rule '{aturan_id}': unknown day '{h}' / aturan '{aturan_id}': hari '{h}' tidak dikenal"
                    )));
            }
        }
        if let Some(s) = slot_id {
            if !slot_ids.contains(s.as_str()) {
                hasil.push(Masalah::galat(format!(
                        "rule '{aturan_id}': unknown slot '{s}' / aturan '{aturan_id}': slot '{s}' tidak dikenal"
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
                        "rule '{0}': batas_hari without any day / aturan '{0}': batas_hari tanpa hari",
                        aturan.id
                    )));
                }
                for h in daftar {
                    if !hari_ids.contains(h.as_str()) {
                        hasil.push(Masalah::galat(format!(
                            "rule '{0}': unknown day '{h}' / aturan '{0}': hari '{h}' tidak dikenal",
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
                            "rule '{0}': batas_jam min {min} > max {maks} / aturan '{0}': batas_jam min {min} > maks {maks}",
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
                        "rule '{0}': {1} without any allocation / aturan '{0}': {1} tanpa alokasi",
                        aturan.id,
                        aturan.jenis.nama()
                    )));
                }
                for id in daftar {
                    if !alokasi_ids.contains(id.as_str()) {
                        hasil.push(Masalah::galat(format!(
                            "rule '{0}': unknown allocation '{id}' / aturan '{0}': alokasi '{id}' tidak dikenal",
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
                            "rule '{0}': mulai_bersamaan with differing session-length patterns; only sessions with the same index are made to start together / aturan '{0}': mulai_bersamaan dengan pola panjang sesi berbeda; hanya sesi yang sama indeksnya yang disamakan mulai",
                            aturan.id
                        )));
                    }
                }
            }
            AturanJenis::Berurutan { sebelum, sesudah } => {
                for id in [sebelum, sesudah] {
                    if !alokasi_ids.contains(id.as_str()) {
                        hasil.push(Masalah::galat(format!(
                            "rule '{0}': unknown allocation '{id}' / aturan '{0}': alokasi '{id}' tidak dikenal",
                            aturan.id
                        )));
                    }
                }
                if let (Some(a), Some(b)) = (data.cari_alokasi(sebelum), data.cari_alokasi(sesudah))
                {
                    if a.panjang_sesi().len() != b.panjang_sesi().len() {
                        hasil.push(Masalah::galat(format!(
                            "rule '{0}': berurutan needs equal session counts ('{1}' has {2} sessions, '{3}' has {4} sessions) / aturan '{0}': berurutan butuh jumlah sesi sama ('{1}' {2} sesi, '{3}' {4} sesi)",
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
                        "rule '{0}': unknown allocation '{alokasi_id}' / aturan '{0}': alokasi '{alokasi_id}' tidak dikenal",
                        aturan.id
                    )));
                }
                if *maks_jp_per_hari == 0 {
                    hasil.push(Masalah::galat(format!(
                        "rule '{0}': distribusi maks_jp_per_hari is zero / aturan '{0}': distribusi maks_jp_per_hari nol",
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
                        "rule '{0}': maks_jp without any limit / aturan '{0}': maks_jp tanpa batas",
                        aturan.id
                    )));
                }
            }
        }
    }

    for pengecualian in &data.pengecualian {
        if !tanggal_valid(&pengecualian.tanggal) {
            hasil.push(Masalah::galat(format!(
                "exception '{0}': date '{1}' is not a valid YYYY-MM-DD date / pengecualian '{0}': tanggal '{1}' bukan tanggal YYYY-MM-DD yang sah",
                pengecualian.id, pengecualian.tanggal
            )));
            continue;
        }
        if let Some(subjek) = &pengecualian.subjek {
            let dikenal = match subjek {
                Subjek::Guru(id) => guru_ids.contains(id.as_str()),
                Subjek::Peserta(id) => peserta_set.contains(id.as_str()),
                Subjek::Ruang(id) => ruang_ids.contains(id.as_str()),
                Subjek::Mapel(id) => mapel_ids.contains(id.as_str()),
                Subjek::Alokasi(id) => alokasi_ids.contains(id.as_str()),
            };
            if !dikenal {
                hasil.push(Masalah::galat(format!(
                    "exception '{0}': unknown subject '{1}' / pengecualian '{0}': subjek '{1}' tidak dikenal",
                    pengecualian.id,
                    subjek.encode()
                )));
            }
        }
        cek_duplikat_daftar(
            &format!("exception/pengecualian '{}' slot_ids", pengecualian.id),
            &pengecualian.slot_ids,
            &mut hasil,
        );
        let hari_cocok = data
            .hari
            .iter()
            .find(|h| h.tanggal.as_deref() == Some(pengecualian.tanggal.as_str()));
        if hari_cocok.is_none() {
            hasil.push(Masalah::peringatan(format!(
                "exception '{0}' date {1} matches no day's date; it has no effect on this data / pengecualian '{0}' tanggal {1} tidak cocok dengan tanggal hari mana pun; tidak berpengaruh pada data ini",
                pengecualian.id, pengecualian.tanggal
            )));
        }
        for slot_id in &pengecualian.slot_ids {
            match data.cari_slot(slot_id) {
                None => hasil.push(Masalah::galat(format!(
                    "exception '{0}': unknown slot '{slot_id}' / pengecualian '{0}': slot '{slot_id}' tidak dikenal",
                    pengecualian.id
                ))),
                Some(slot) => {
                    let tanggal_slot = data
                        .cari_hari(&slot.hari_id)
                        .and_then(|h| h.tanggal.as_deref());
                    if tanggal_slot != Some(pengecualian.tanggal.as_str()) {
                        hasil.push(Masalah::galat(format!(
                            "exception '{0}': slot '{slot_id}' does not belong to date {1} / pengecualian '{0}': slot '{slot_id}' bukan berasal dari tanggal {1}",
                            pengecualian.id, pengecualian.tanggal
                        )));
                    }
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
