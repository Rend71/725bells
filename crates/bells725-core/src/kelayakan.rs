//! Pemeriksaan kelayakan sebelum solver dijalankan (Fase 2).
//!
//! Ini pemeriksaan syarat perlu yang murah dan jujur, bukan bukti
//! jadwal pasti ada: bila satu temuan `Mustahil` muncul, tidak ada
//! penempatan yang memenuhi aturan keras, dan alasannya disebut
//! dengan angka (kebutuhan vs kapasitas) agar penyusun dapat
//! memperbaikinya tanpa menunggu solver gagal. `Peringatan` berarti
//! mungkin mustahil tetapi datanya belum cukup untuk memutuskannya
//! (mis. jumlah peserta belum diisi untuk ruang berkapasitas).
//!
//! Kode temuan stabil dan sama dengan cermin antarmuka
//! (`periksaKelayakan` di app/ui/logic.mjs) agar teks ID/EN di UI
//! tidak bergantung pada kalimat Rust.

use crate::model::*;
use std::collections::BTreeMap;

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
    /// Kode stabil untuk i18n antarmuka, mis. "kelayakan.guruPenuh".
    pub kode: &'static str,
    /// Nama/id subjek yang dibicarakan (guru, rombel, ruang, alokasi).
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

/// Slot belajar per pekan (semua hari). Satu peserta/guru/ruang paling
/// banyak menempati sekian JP.
pub fn kapasitas_slot(data: &Data) -> u32 {
    data.slot
        .iter()
        .filter(|s| s.jenis == JenisSlot::Belajar)
        .count() as u32
}

/// Rentang belajar berurutan terpanjang pada satu hari (blok tidak
/// boleh melintasi istirahat).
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

/// Beban JP/minggu tiap guru: mode gabungan dihitung sekali, mode
/// terpisah dihitung per peserta.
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

/// Kebutuhan JP/minggu tiap peserta (rombel/kelompok): peserta
/// menghadiri seluruh JP alokasi yang memuatnya, gabungan maupun
/// terpisah.
pub fn kebutuhan_peserta(data: &Data) -> BTreeMap<Id, u32> {
    let mut kebutuhan: BTreeMap<Id, u32> = BTreeMap::new();
    for a in &data.alokasi {
        for p in &a.peserta {
            *kebutuhan.entry(p.clone()).or_default() += a.total_jp;
        }
    }
    kebutuhan
}

/// Slot belajar yang masih tersedia untuk satu guru sesudah aturan
/// keras larangan/batas hari/batas jam, dibatasi maks JP/minggu.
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

    // Blok yang tidak muat di rentang belajar mana pun.
    for a in &data.alokasi {
        let sesi_terpanjang = a.panjang_sesi().into_iter().max().unwrap_or(0);
        if sesi_terpanjang > rentang {
            hasil.push(temuan(
                TingkatKelayakan::Mustahil,
                "kelayakan.blokTidakMuat",
                a.id.clone(),
                sesi_terpanjang,
                rentang,
                format!(
                    "alokasi '{}': sesi {} JP tidak muat; rentang belajar berurutan terpanjang {} JP",
                    a.id, sesi_terpanjang, rentang
                ),
            ));
        }
        // Ruang kandidat: kapasitas vs jumlah peserta.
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
                                "alokasi '{}': {} peserta tidak muat di ruang kandidat mana pun (terbesar {})",
                                a.id, jumlah, terbesar
                            ),
                        ));
                    }
                }
                None => {
                    let ada_kapasitas = a.ruang_ids.iter().any(|r| {
                        data.cari_ruang(r).is_some_and(|ruang| ruang.kapasitas.is_some())
                    });
                    if ada_kapasitas {
                        hasil.push(temuan(
                            TingkatKelayakan::Peringatan,
                            "kelayakan.jumlahPesertaBelumDiisi",
                            a.id.clone(),
                            0,
                            0,
                            format!(
                                "alokasi '{}': jumlah peserta belum diisi, kapasitas ruang belum dapat dibuktikan",
                                a.id
                            ),
                        ));
                    }
                }
            }
        }
    }

    // Peserta: kebutuhan JP vs slot belajar sepekan.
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
                    "peserta '{}' butuh {} JP/minggu, slot belajar hanya {}",
                    nama_peserta(&peserta),
                    kebutuhan,
                    kapasitas
                ),
            ));
        }
    }

    // Guru: beban vs ketersediaan (slot dikurangi larangan/batas keras).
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
                    "guru '{}' beban {} JP/minggu, slot tersedia hanya {} (guru mustahil tanpa bentrok)",
                    guru.nama, beban, tersedia
                ),
            ));
        }
    }

    // Ruang tunggal kandidat: kebutuhan JP vs slot sepekan. Alokasi
    // dengan beberapa kandidat tidak dibebankan ke satu ruang.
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
                    "ruang '{}' dibutuhkan {} JP/minggu, slot belajar hanya {}",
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
        // Satu alokasi raksasa untuk guru+rombel yang sama.
        let kapasitas = kapasitas_slot(&data);
        data.alokasi[0].total_jp = kapasitas + 5;
        data.alokasi[0].blok = 1;
        let temuan = periksa_kelayakan(&data);
        assert!(temuan.iter().any(|t| t.kode == "kelayakan.guruPenuh"
            && t.kebutuhan > t.kapasitas));
        assert!(temuan.iter().any(|t| t.kode == "kelayakan.pesertaPenuh"));
    }

    #[test]
    fn larangan_keras_mengurangi_ketersediaan_guru() {
        let mut data = contoh::dummy();
        let guru_id = data.alokasi[0].guru_ids[0].clone();
        // Larang guru itu di semua hari kecuali hari pertama.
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
        // Beban guru itu melampaui slot satu hari pada dummy.
        assert!(
            temuan.iter().any(|t| t.kode == "kelayakan.guruPenuh"),
            "{temuan:?}"
        );
    }

    #[test]
    fn ruang_kecil_dan_jumlah_belum_diisi() {
        let mut data = contoh::dummy();
        // Kecilkan semua ruang berkapasitas menjadi 1.
        for ruang in &mut data.ruang {
            if ruang.kapasitas.is_some() {
                ruang.kapasitas = Some(1);
            }
        }
        let temuan = periksa_kelayakan(&data);
        assert!(temuan.iter().any(|t| t.kode == "kelayakan.ruangKecil"));
        // Kosongkan jumlah peserta rombel: jadi peringatan, bukan mustahil.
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
