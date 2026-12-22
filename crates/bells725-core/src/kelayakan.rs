//! Feasibility checks before the solver runs (Phase 2).
//!
//! These are cheap, honest necessary-condition checks, not proof that
//! a timetable exists: when a `Mustahil` (impossible) finding appears,
//! no placement satisfies the hard rules, and the reason is stated
//! with numbers (need vs capacity) so the planner can fix it without
//! waiting for the solver to fail. `Peringatan` (warning) means it may
//! be impossible but the data is not enough to decide (e.g. the
//! participant count has not been filled in for a room with capacity).
//!
//! Finding codes are stable and match the interface mirror
//! (`periksaKelayakan` in app/ui/logic.mjs) so the ID/EN text in the UI
//! does not depend on the Rust sentences, which are bilingual.
//!
//! ID: Pemeriksaan kelayakan sebelum solver dijalankan.

use crate::model::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TingkatKelayakan {
    Mustahil,
    Peringatan,
}

impl TingkatKelayakan {
    pub fn as_str(&self) -> &'static str {
        match self {
            TingkatKelayakan::Mustahil => "mustahil",
            TingkatKelayakan::Peringatan => "peringatan",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemuanKelayakan {
    pub tingkat: TingkatKelayakan,
    /// Stable code for interface i18n, e.g. "kelayakan.guruPenuh".
    pub kode: &'static str,
    /// Name/id of the subject discussed (teacher, class group, room, allocation).
    pub subjek: String,
    pub kebutuhan: u32,
    pub kapasitas: u32,
    pub pesan: String,
}

fn temuan(
    tingkat: TingkatKelayakan,
    kode: &'static str,
    subjek: impl Into<String>,
    kebutuhan: u32,
    kapasitas: u32,
    pesan: String,
) -> TemuanKelayakan {
    TemuanKelayakan {
        tingkat,
        kode,
        subjek: subjek.into(),
        kebutuhan,
        kapasitas,
        pesan,
    }
}

/// Lesson slots per week (all days). One participant/teacher/room can
/// occupy at most this many periods.
pub fn kapasitas_slot(data: &Data) -> u32 {
    data.slot
        .iter()
        .filter(|s| s.jenis == JenisSlot::Belajar)
        .count() as u32
}

/// Longest run of consecutive lesson slots in one day (a block must
/// not cross a break).
pub fn rentang_belajar_terpanjang(data: &Data) -> u32 {
    let mut terbaik = 0;
    for hari in &data.hari {
        let mut jalan = 0;
        let mut urutan_sebelum: Option<u32> = None;
        for slot in data.slot_hari(&hari.id) {
            if slot.jenis == JenisSlot::Belajar
                && urutan_sebelum.is_none_or(|u| slot.urutan == u + 1)
            {
                jalan += 1;
            } else if slot.jenis == JenisSlot::Belajar {
                jalan = 1;
            } else {
                jalan = 0;
            }
            urutan_sebelum = Some(slot.urutan);
            terbaik = terbaik.max(jalan);
        }
    }
    terbaik
}

/// Each teacher's periods-per-week load: combined mode counts once,
/// separate mode counts per participant.
pub fn beban_guru(data: &Data) -> BTreeMap<Id, u32> {
    let mut beban: BTreeMap<Id, u32> = BTreeMap::new();
    for a in &data.alokasi {
        let kali = match a.mode {
            ModeAlokasi::Gabungan => 1,
            ModeAlokasi::Terpisah => a.peserta.len().max(1) as u32,
        };
        for g in &a.guru_ids {
            *beban.entry(g.clone()).or_default() += a.total_jp * kali;
        }
    }
    beban
}

/// Each participant's (class group/group) periods-per-week need: a
/// participant attends every period of an allocation containing it,
/// combined or separate.
pub fn kebutuhan_peserta(data: &Data) -> BTreeMap<Id, u32> {
    let mut kebutuhan: BTreeMap<Id, u32> = BTreeMap::new();
    for a in &data.alokasi {
        for p in &a.peserta {
            *kebutuhan.entry(p.clone()).or_default() += a.total_jp;
        }
    }
    kebutuhan
}

/// Lesson slots still available to one teacher after hard ban /
/// day-bound / time-bound rules, capped by the weekly period maximum.
fn ketersediaan_guru(data: &Data, guru_id: &str) -> u32 {
    let mut tersedia: Vec<&Slot> = data
        .slot
        .iter()
        .filter(|s| s.jenis == JenisSlot::Belajar)
        .collect();
    let mut maks_minggu: Option<u32> = None;
    for aturan in &data.aturan {
        if aturan.kekuatan != Kekuatan::Keras {
            continue;
        }
        match &aturan.jenis {
            AturanJenis::Larangan {
                subjek: Subjek::Guru(id),
                hari_id,
                slot_id,
            } if id == guru_id => {
                tersedia.retain(|s| {
                    !(hari_id.as_deref().is_none_or(|h| h == s.hari_id)
                        && slot_id.as_deref().is_none_or(|x| x == s.id))
                });
            }
            AturanJenis::BatasHari {
                subjek: Subjek::Guru(id),
                hari_ids,
            } if id == guru_id => {
                tersedia.retain(|s| hari_ids.contains(&s.hari_id));
            }
            AturanJenis::BatasJam {
                subjek: Subjek::Guru(id),
                urutan_min,
                urutan_maks,
            } if id == guru_id => {
                tersedia.retain(|s| {
                    urutan_min.is_none_or(|m| s.urutan >= m)
                        && urutan_maks.is_none_or(|m| s.urutan <= m)
                });
            }
            AturanJenis::MaksJp {
                subjek: Subjek::Guru(id),
                maks_per_minggu,
                ..
            } if id == guru_id => {
                if let Some(m) = maks_per_minggu {
                    maks_minggu = Some(maks_minggu.map_or(*m, |lama: u32| lama.min(*m)));
                }
            }
            _ => {}
        }
    }
    let jumlah = tersedia.len() as u32;
    maks_minggu.map_or(jumlah, |m| jumlah.min(m))
}

pub fn periksa_kelayakan(data: &Data) -> Vec<TemuanKelayakan> {
    let mut hasil = Vec::new();
    let kapasitas = kapasitas_slot(data);
    let rentang = rentang_belajar_terpanjang(data);

    let id_guru: BTreeSet<&str> = data.guru.iter().map(|g| g.id.as_str()).collect();
    let id_mapel: BTreeSet<&str> = data.mapel.iter().map(|m| m.id.as_str()).collect();
    let id_peserta: BTreeSet<&str> = data
        .rombel
        .iter()
        .map(|r| r.id.as_str())
        .chain(data.kelompok.iter().map(|k| k.id.as_str()))
        .collect();
    let id_ruang: BTreeSet<&str> = data.ruang.iter().map(|r| r.id.as_str()).collect();
    for a in &data.alokasi {
        // No participants / ghost references can never be placed.
        if a.peserta.is_empty() {
            hasil.push(temuan(
                TingkatKelayakan::Mustahil,
                "kelayakan.tanpaPeserta",
                a.id.clone(),
                1,
                0,
                format!(
                    "allocation '{0}' has no participants, so it can never be placed / alokasi '{0}' tidak punya peserta, jadi tidak akan pernah terpasang",
                    a.id
                ),
            ));
        }
        let mut hantu: Vec<&str> = Vec::new();
        if !id_mapel.contains(a.mapel_id.as_str()) {
            hantu.push(a.mapel_id.as_str());
        }
        hantu.extend(
            a.guru_ids
                .iter()
                .map(|x| x.as_str())
                .filter(|x| !id_guru.contains(x)),
        );
        hantu.extend(
            a.peserta
                .iter()
                .map(|x| x.as_str())
                .filter(|x| !id_peserta.contains(x)),
        );
        hantu.extend(
            a.ruang_ids
                .iter()
                .map(|x| x.as_str())
                .filter(|x| !id_ruang.contains(x)),
        );
        if !hantu.is_empty() {
            hasil.push(temuan(
                TingkatKelayakan::Mustahil,
                "kelayakan.rujukanHantu",
                format!("{}: {}", a.id, hantu.join(", ")),
                hantu.len() as u32,
                0,
                format!(
                    "allocation '{0}' references entities that do not exist: {1} / alokasi '{0}' merujuk entitas yang tidak ada: {1}",
                    a.id,
                    hantu.join(", ")
                ),
            ));
        }
    }
    // Blocks that fit in no lesson-slot run.
    for a in &data.alokasi {
        let sesi_terpanjang = a.panjang_sesi().into_iter().max().unwrap_or(0);
        // Usahakan may split and Auto is free, so only hard schemes
        // (harus / bagi rata) can be impossible by block length.
        if sesi_terpanjang > rentang
            && matches!(a.skema_blok, SkemaBlok::Harus | SkemaBlok::BagiRata)
        {
            hasil.push(temuan(
                TingkatKelayakan::Mustahil,
                "kelayakan.blokTidakMuat",
                a.id.clone(),
                sesi_terpanjang,
                rentang,
                format!(
                    "allocation '{0}': a {1}-period session does not fit; the longest run of consecutive lesson slots is {2} periods / alokasi '{0}': sesi {1} JP tidak muat; rentang belajar berurutan terpanjang {2} JP",
                    a.id, sesi_terpanjang, rentang
                ),
            ));
        }
        // Candidate rooms: capacity vs participant count.
        if !a.ruang_ids.is_empty() {
            match data.jumlah_peserta(&a.peserta) {
                Some(jumlah) => {
                    let muat = a.ruang_ids.iter().any(|r| {
                        data.cari_ruang(r)
                            .is_some_and(|ruang| ruang.kapasitas.is_none_or(|k| k >= jumlah))
                    });
                    if !muat {
                        let terbesar = a
                            .ruang_ids
                            .iter()
                            .filter_map(|r| data.cari_ruang(r).and_then(|ruang| ruang.kapasitas))
                            .max()
                            .unwrap_or(0);
                        hasil.push(temuan(
                            TingkatKelayakan::Mustahil,
                            "kelayakan.ruangKecil",
                            a.id.clone(),
                            jumlah,
                            terbesar,
                            format!(
                                "allocation '{0}': {1} participants fit in no candidate room (largest {2}) / alokasi '{0}': {1} peserta tidak muat di ruang kandidat mana pun (terbesar {2})",
                                a.id, jumlah, terbesar
                            ),
                        ));
                    }
                }
                None => {
                    let ada_kapasitas = a.ruang_ids.iter().any(|r| {
                        data.cari_ruang(r)
                            .is_some_and(|ruang| ruang.kapasitas.is_some())
                    });
                    if ada_kapasitas {
                        hasil.push(temuan(
                            TingkatKelayakan::Peringatan,
                            "kelayakan.jumlahPesertaBelumDiisi",
                            a.id.clone(),
                            0,
                            0,
                            format!(
                                "allocation '{0}': the participant count has not been filled in, so room capacity cannot yet be proven / alokasi '{0}': jumlah peserta belum diisi, kapasitas ruang belum dapat dibuktikan",
                                a.id
                            ),
                        ));
                    }
                }
            }
        }
    }

    // Participants: period need vs lesson slots in a week.
    let nama_peserta = |id: &str| {
        data.rombel
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.nama.clone())
            .or_else(|| {
                data.kelompok
                    .iter()
                    .find(|k| k.id == id)
                    .map(|k| k.nama.clone())
            })
            .unwrap_or_else(|| id.to_string())
    };
    for (peserta, kebutuhan) in kebutuhan_peserta(data) {
        if kebutuhan > kapasitas {
            hasil.push(temuan(
                TingkatKelayakan::Mustahil,
                "kelayakan.pesertaPenuh",
                peserta.clone(),
                kebutuhan,
                kapasitas,
                format!(
                    "participant '{0}' needs {1} periods/week, but there are only {2} lesson slots / peserta '{0}' butuh {1} JP/minggu, slot belajar hanya {2}",
                    nama_peserta(&peserta),
                    kebutuhan,
                    kapasitas
                ),
            ));
        }
    }

    // Teachers: load vs availability (slots minus hard bans/bounds).
    for guru in &data.guru {
        let beban = beban_guru(data).get(&guru.id).copied().unwrap_or(0);
        let tersedia = ketersediaan_guru(data, &guru.id);
        if beban > tersedia {
            hasil.push(temuan(
                TingkatKelayakan::Mustahil,
                "kelayakan.guruPenuh",
                guru.id.clone(),
                beban,
                tersedia,
                format!(
                    "teacher '{0}' has a load of {1} periods/week, but only {2} slots are available (the teacher cannot avoid conflicts) / guru '{0}' beban {1} JP/minggu, slot tersedia hanya {2} (guru mustahil tanpa bentrok)",
                    guru.nama, beban, tersedia
                ),
            ));
        }
    }

    // Single candidate room: period need vs slots in a week. An
    // allocation with several candidates is not charged to one room.
    let mut kebutuhan_ruang: BTreeMap<Id, u32> = BTreeMap::new();
    for a in &data.alokasi {
        if a.ruang_ids.len() == 1 {
            let kali = match a.mode {
                ModeAlokasi::Gabungan => 1,
                ModeAlokasi::Terpisah => a.peserta.len().max(1) as u32,
            };
            *kebutuhan_ruang.entry(a.ruang_ids[0].clone()).or_default() += a.total_jp * kali;
        }
    }
    for (ruang_id, kebutuhan) in kebutuhan_ruang {
        if kebutuhan > kapasitas {
            let nama = data
                .cari_ruang(&ruang_id)
                .map(|r| r.nama.clone())
                .unwrap_or_else(|| ruang_id.clone());
            hasil.push(temuan(
                TingkatKelayakan::Mustahil,
                "kelayakan.ruangPenuh",
                ruang_id,
                kebutuhan,
                kapasitas,
                format!(
                    "room '{0}' is needed for {1} periods/week, but there are only {2} lesson slots / ruang '{0}' dibutuhkan {1} JP/minggu, slot belajar hanya {2}",
                    nama, kebutuhan, kapasitas
                ),
            ));
        }
    }

    hasil
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contoh;

    #[test]
    fn dummy_layak_tanpa_temuan_mustahil() {
        let temuan = periksa_kelayakan(&contoh::dummy());
        assert!(
            temuan
                .iter()
                .all(|t| t.tingkat != TingkatKelayakan::Mustahil),
            "{temuan:?}"
        );
    }

    #[test]
    fn guru_dan_peserta_melebihi_slot_mustahil() {
        let mut data = contoh::dummy();
        // One giant allocation for the same teacher and class group.
        let kapasitas = kapasitas_slot(&data);
        data.alokasi[0].total_jp = kapasitas + 5;
        data.alokasi[0].blok = 1;
        let temuan = periksa_kelayakan(&data);
        assert!(temuan
            .iter()
            .any(|t| t.kode == "kelayakan.guruPenuh" && t.kebutuhan > t.kapasitas));
        assert!(temuan.iter().any(|t| t.kode == "kelayakan.pesertaPenuh"));
    }

    #[test]
    fn tanpa_peserta_dan_rujukan_hantu_mustahil() {
        let mut data = contoh::dummy();
        data.alokasi[0].peserta.clear();
        data.alokasi[1].guru_ids = vec!["GURU-HANTU".into()];
        let temuan = periksa_kelayakan(&data);
        assert!(temuan.iter().any(|t| t.kode == "kelayakan.tanpaPeserta"));
        assert!(temuan.iter().any(|t| t.kode == "kelayakan.rujukanHantu"));
    }

    #[test]
    fn larangan_keras_mengurangi_ketersediaan_guru() {
        let mut data = contoh::dummy();
        let guru_id = data.alokasi[0].guru_ids[0].clone();
        // Ban that teacher on every day except the first.
        let hari_lain: Vec<Id> = data.hari.iter().skip(1).map(|h| h.id.clone()).collect();
        data.aturan.push(Aturan {
            id: "ATURAN-UJI".into(),
            kekuatan: Kekuatan::Keras,
            bobot: 0,
            jenis: AturanJenis::BatasHari {
                subjek: Subjek::Guru(guru_id),
                hari_ids: vec![data.hari[0].id.clone()],
            },
        });
        let _ = hari_lain;
        let temuan = periksa_kelayakan(&data);
        // That teacher's load exceeds one day's slots in the dummy.
        assert!(
            temuan.iter().any(|t| t.kode == "kelayakan.guruPenuh"),
            "{temuan:?}"
        );
    }

    #[test]
    fn ruang_kecil_dan_jumlah_belum_diisi() {
        let mut data = contoh::dummy();
        // Shrink every room with a capacity to 1.
        for ruang in &mut data.ruang {
            if ruang.kapasitas.is_some() {
                ruang.kapasitas = Some(1);
            }
        }
        let temuan = periksa_kelayakan(&data);
        assert!(temuan.iter().any(|t| t.kode == "kelayakan.ruangKecil"));
        // Clear the class groups' participant counts: a warning, not impossible.
        for rombel in &mut data.rombel {
            rombel.jumlah_peserta = None;
        }
        for kelompok in &mut data.kelompok {
            kelompok.jumlah_peserta = None;
        }
        let temuan = periksa_kelayakan(&data);
        assert!(temuan
            .iter()
            .any(|t| t.kode == "kelayakan.jumlahPesertaBelumDiisi"
                && t.tingkat == TingkatKelayakan::Peringatan));
    }
}
