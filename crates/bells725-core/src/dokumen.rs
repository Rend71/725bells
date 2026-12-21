//! Dokumen kanonis 725Bells: satu-satunya sumber kebenaran keadaan
//! jadwal yang dapat disimpan, dimuat, diekspor, dan kelak disinkronkan.
//!
//! Dokumen memuat data induk **dan** penempatan (hasil solver maupun
//! pindahan manual), nomor revisi, label parsial, status validator
//! terakhir, dan hash isi. Sebelum modul ini ada, draf hanya menyimpan
//! data induk sehingga penempatan hilang saat draf dimuat ulang;
//! dokumen menutup celah itu.
//!
//! Identitas kartu adalah kunci unit stabil
//! `alokasi + peserta + sesi_ke`, bukan indeks larik: kunci yang sama
//! menunjuk sesi yang sama sesudah urutan larik berubah, sesudah
//! simpan/muat, dan di semua jalur interaksi (seret, ketuk, keyboard,
//! formulir) yang menghasilkan perintah yang sama.
//!
//! Hash isi adalah SHA-256 atas serialisasi kanonis
//! `{data, kunci, parsial, penempatan}` dengan penempatan terurut kunci unit.
//! Revisi dan status validator tidak ikut di-hash: revisi adalah
//! penghitung versi dokumen, status adalah putusan turunan. Bentuk
//! kanonis adalah kontrak lintas bahasa dengan antarmuka
//! (app/ui/logic.mjs); vektor uji bersama mengunci byte-nya.

use crate::hash::sha256_hex;
use crate::json::{self, Nilai};
use crate::model::{Data, Penempatan};
use std::collections::BTreeSet;

/// Versi skema dokumen kanonis (pembungkus data + penempatan + kunci).
/// Berbeda dari `versi_skema` data induk di dalam `data`. Versi 1
/// (tanpa kunci sel) tetap dibaca dan dimigrasikan; penulisan selalu
/// versi ini.
pub const VERSI_SKEMA_DOKUMEN: u32 = 2;

/// Putusan validator independen terakhir atas penempatan dokumen.
/// `None` pada dokumen berarti belum pernah divalidasi; antarmuka
/// tidak boleh menampilkannya sebagai sah.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusValidator {
    pub sah: bool,
    pub lengkap: bool,
    pub jumlah_masalah: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dokumen {
    /// Penghitung versi monoton: naik pada setiap perintah yang
    /// diterapkan (termasuk urungkan/ulangi, yang menghasilkan versi
    /// baru ber-hash lama).
    pub revisi: u64,
    pub data: Data,
    pub penempatan: Vec<Penempatan>,
    /// `true` bila penempatan adalah hasil parsial/diagnosis, bukan
    /// jadwal jadi. Label ini ikut tersimpan agar tidak hilang.
    pub parsial: bool,
    pub status_validator: Option<StatusValidator>,
    /// Kunci unit penempatan yang dikunci pengguna (kunci sel Fase 2):
    /// solver dan pindah manual wajib menghormatinya. Terurut unik;
    /// kunci yang unitnya tidak ada di penempatan adalah galat baca.
    pub kunci: Vec<String>,
}

/// Kunci unit stabil satu penempatan: alokasi + peserta + sesi.
/// Peserta diurutkan agar urutan penulisan tidak mengubah identitas.
/// Pemisah `\u{1}` tidak muncul pada id yang wajar; id yang memuatnya
/// tetap unik karena sesi_ke selalu komponen terakhir berupa angka.
pub fn kunci_unit(p: &Penempatan) -> String {
    let mut peserta: Vec<&str> = p.peserta.iter().map(|s| s.as_str()).collect();
    peserta.sort_unstable();
    format!(
        "{}\u{1}{}\u{1}{}",
        p.alokasi_id,
        peserta.join("\u{1}"),
        p.sesi_ke
    )
}

impl Dokumen {
    pub fn baru(data: Data) -> Self {
        Dokumen {
            revisi: 0,
            data,
            penempatan: Vec::new(),
            parsial: false,
            status_validator: None,
            kunci: Vec::new(),
        }
    }

    /// Penempatan terurut kunci unit: urutan kanonis untuk simpan,
    /// hash, dan perbandingan antarjalur.
    pub fn penempatan_terurut(&self) -> Vec<&Penempatan> {
        let mut v: Vec<&Penempatan> = self.penempatan.iter().collect();
        v.sort_by_key(|p| kunci_unit(p));
        v
    }

    fn nilai_isi(&self) -> Nilai {
        Nilai::Objek(vec![
            ("data".into(), json::data_ke_json(&self.data)),
            ("parsial".into(), Nilai::Bool(self.parsial)),
            (
                "kunci".into(),
                Nilai::Larik(self.kunci.iter().cloned().map(Nilai::Teks).collect()),
            ),
            (
                "penempatan".into(),
                Nilai::Larik(
                    self.penempatan_terurut()
                        .iter()
                        .map(|p| json::penempatan_ke_json(p))
                        .collect(),
                ),
            ),
        ])
    }

    /// Hash isi dokumen (SHA-256 hex atas serialisasi kanonis isi).
    pub fn hash_isi(&self) -> String {
        sha256_hex(json::serialisasi_kanonis(&self.nilai_isi()).as_bytes())
    }

    pub fn ke_json(&self) -> Nilai {
        let status = match &self.status_validator {
            Some(s) => Nilai::Objek(vec![
                ("sah".into(), Nilai::Bool(s.sah)),
                ("lengkap".into(), Nilai::Bool(s.lengkap)),
                (
                    "jumlah_masalah".into(),
                    Nilai::Angka(s.jumlah_masalah as f64),
                ),
            ]),
            None => Nilai::Null,
        };
        Nilai::Objek(vec![
            (
                "versi_skema_dokumen".into(),
                Nilai::Angka(VERSI_SKEMA_DOKUMEN as f64),
            ),
            ("revisi".into(), Nilai::Angka(self.revisi as f64)),
            ("parsial".into(), Nilai::Bool(self.parsial)),
            (
                "kunci".into(),
                Nilai::Larik(self.kunci.iter().cloned().map(Nilai::Teks).collect()),
            ),
            ("status_validator".into(), status),
            ("data".into(), json::data_ke_json(&self.data)),
            (
                "penempatan".into(),
                Nilai::Larik(
                    self.penempatan_terurut()
                        .iter()
                        .map(|p| json::penempatan_ke_json(p))
                        .collect(),
                ),
            ),
            ("hash".into(), Nilai::Teks(self.hash_isi())),
        ])
    }

    /// Baca dokumen dari nilai JSON.
    ///
    /// Dua bentuk diterima:
    /// - dokumen kanonis (`versi_skema_dokumen` + `data` + `penempatan`);
    /// - data induk polos skema lama (tanpa pembungkus), dimigrasikan
    ///   menjadi dokumen revisi 0 tanpa penempatan, agar draf dan
    ///   berkas impor lama tetap terbaca.
    ///
    /// Bila medan `hash` ada, isinya wajib cocok dengan hash isi yang
    /// dihitung ulang; ketidakcocokan berarti berkas berubah di luar
    /// aplikasi dan ditolak jujur, tidak dimuat diam-diam.
    pub fn dari_json(nilai: &Nilai) -> Result<Dokumen, String> {
        let Some(data_nilai) = nilai.get("data") else {
            // Bentuk lama: data induk polos.
            return Ok(Dokumen::baru(json::data_dari_json(nilai)?));
        };
        if let Some(versi) = nilai.get("versi_skema_dokumen") {
            match versi.u32() {
                Some(1) | Some(VERSI_SKEMA_DOKUMEN) => {}
                _ => {
                    return Err(format!(
                        "versi_skema_dokumen tidak didukung (dokumen ini versi {VERSI_SKEMA_DOKUMEN})"
                    ))
                }
            }
        }
        let data = json::data_dari_json(data_nilai)?;
        let revisi = match nilai.get("revisi") {
            None | Some(Nilai::Null) => 0,
            Some(v) => v
                .u32()
                .map(|n| n as u64)
                .ok_or("dokumen: 'revisi' harus bilangan bulat >= 0")?,
        };
        let parsial = match nilai.get("parsial") {
            None | Some(Nilai::Null) => false,
            Some(Nilai::Bool(b)) => *b,
            Some(_) => return Err("dokumen: 'parsial' harus boolean".into()),
        };
        let status_validator = match nilai.get("status_validator") {
            None | Some(Nilai::Null) => None,
            Some(s) => Some(StatusValidator {
                sah: matches!(s.get("sah"), Some(Nilai::Bool(true))),
                lengkap: matches!(s.get("lengkap"), Some(Nilai::Bool(true))),
                jumlah_masalah: s
                    .get("jumlah_masalah")
                    .and_then(|v| v.u32())
                    .unwrap_or(0) as usize,
            }),
        };
        let mut penempatan = Vec::new();
        if let Some(daftar) = nilai.get("penempatan") {
            let larik = daftar
                .larik()
                .ok_or("dokumen: 'penempatan' harus larik")?;
            let mut kunci_terlihat: BTreeSet<String> = BTreeSet::new();
            for item in larik {
                let p = json::penempatan_dari_json(item)?;
                let kunci = kunci_unit(&p);
                if !kunci_terlihat.insert(kunci.clone()) {
                    return Err(format!(
                        "dokumen: penempatan duplikat untuk unit yang sama ({})",
                        kunci.replace('\u{1}', " + ")
                    ));
                }
                penempatan.push(p);
            }
        }
        // Kunci sel (v2): daftar kunci unit terurut unik, semuanya
        // harus menunjuk penempatan yang ada. V1 tanpa medan ini
        // dimigrasikan menjadi tanpa kunci.
        let mut kunci: Vec<String> = Vec::new();
        if let Some(daftar) = nilai.get("kunci") {
            let larik = daftar.larik().ok_or("dokumen: 'kunci' harus larik")?;
            let unit_ada: BTreeSet<String> = penempatan.iter().map(kunci_unit).collect();
            for item in larik {
                let k = item
                    .teks()
                    .ok_or("dokumen: 'kunci' harus berisi teks kunci unit")?
                    .to_string();
                if !unit_ada.contains(&k) {
                    return Err(format!(
                        "dokumen: kunci menunjuk unit yang tidak terpasang ({})",
                        k.replace('\u{1}', " + ")
                    ));
                }
                kunci.push(k);
            }
            kunci.sort();
            kunci.dedup();
        }
        let dokumen = Dokumen {
            revisi,
            data,
            penempatan,
            parsial,
            status_validator,
            kunci,
        };
        if let Some(hash_tersimpan) = nilai.get("hash").and_then(|v| v.teks()) {
            if hash_tersimpan != dokumen.hash_isi() {
                return Err(
                    "dokumen: hash isi tidak cocok; berkas berubah di luar aplikasi atau rusak"
                        .into(),
                );
            }
        }
        Ok(dokumen)
    }

    pub fn dari_teks(teks: &str) -> Result<Dokumen, String> {
        Dokumen::dari_json(&json::parse(teks)?)
    }

    pub fn ke_teks(&self) -> String {
        json::serialisasi(&self.ke_json())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contoh;
    use crate::solver::{selesaikan, KonfigurasiSolver};

    fn dokumen_dummy_tersusun() -> Dokumen {
        let data = contoh::dummy();
        let hasil = selesaikan(&data, &KonfigurasiSolver::default());
        assert_eq!(hasil.status, crate::solver::StatusHasil::Berhasil);
        let mut dokumen = Dokumen::baru(data);
        dokumen.penempatan = hasil.penempatan;
        dokumen.revisi = 3;
        dokumen
    }

    #[test]
    fn penempatan_ikut_tersimpan_dan_termuaat() {
        let dokumen = dokumen_dummy_tersusun();
        let teks = dokumen.ke_teks();
        let dimuat = Dokumen::dari_teks(&teks).unwrap();
        assert_eq!(dimuat.penempatan.len(), dokumen.penempatan.len());
        assert!(!dimuat.penempatan.is_empty());
        assert_eq!(dimuat.revisi, 3);
        assert_eq!(dimuat.hash_isi(), dokumen.hash_isi());
        // Urutan kanonis: kunci unit menaik.
        let kunci: Vec<String> = dimuat
            .penempatan_terurut()
            .iter()
            .map(|p| kunci_unit(p))
            .collect();
        let mut terurut = kunci.clone();
        terurut.sort();
        assert_eq!(kunci, terurut);
    }

    #[test]
    fn hash_stabil_terhadap_urutan_larik_dan_berubah_saat_pindah() {
        let mut dokumen = dokumen_dummy_tersusun();
        let hash_awal = dokumen.hash_isi();
        dokumen.penempatan.reverse();
        assert_eq!(dokumen.hash_isi(), hash_awal, "urutan larik bukan isi");
        // Pindah manual satu kartu ke hari lain mengubah hash.
        let hari_lain = dokumen
            .data
            .hari
            .iter()
            .find(|h| h.id != dokumen.penempatan[0].hari_id)
            .unwrap()
            .id
            .clone();
        dokumen.penempatan[0].hari_id = hari_lain;
        assert_ne!(dokumen.hash_isi(), hash_awal);
    }

    #[test]
    fn data_polos_lama_dimigrasikan_tanpa_penempatan() {
        let teks = json::serialisasi(&json::data_ke_json(&contoh::dummy()));
        let dokumen = Dokumen::dari_teks(&teks).unwrap();
        assert_eq!(dokumen.revisi, 0);
        assert!(dokumen.penempatan.is_empty());
        assert!(!dokumen.parsial);
    }

    #[test]
    fn hash_rusak_dan_duplikat_unit_ditolak() {
        let dokumen = dokumen_dummy_tersusun();
        let mut nilai = dokumen.ke_json();
        if let Nilai::Objek(pasangan) = &mut nilai {
            for (k, v) in pasangan.iter_mut() {
                if k == "hash" {
                    *v = Nilai::Teks("0".repeat(64));
                }
            }
        }
        assert!(Dokumen::dari_json(&nilai).is_err());

        let mut ganda = dokumen.clone();
        ganda.penempatan.push(ganda.penempatan[0].clone());
        // Hash dihitung ulang atas isi ganda, jadi penolakan harus
        // berasal dari pemeriksaan duplikat, bukan hash.
        assert!(Dokumen::dari_json(&ganda.ke_json()).is_err());
    }

    #[test]
    fn vektor_hash_bersama_dengan_antarmuka() {
        // Vektor yang sama diuji di app/tests/logic.test.mjs atas
        // dummy-data.js: byte kanonis Rust dan JS wajib identik.
        let dokumen = dokumen_dummy_tersusun();
        assert_eq!(
            dokumen.hash_isi(),
            "f137d57c5f66b952ca2f6dbc47743365a86cc495b9ad41d3c3ee242c44ba8244"
        );
        let kosong = Dokumen::baru(contoh::dummy());
        assert_eq!(
            kosong.hash_isi(),
            "6218db89eb5d916e4e2b8db063a511e5587ca84068ebae2548ef253df0925136"
        );
    }

    #[test]
    fn kunci_sel_tersimpan_dan_v1_dimigrasikan() {
        let mut dokumen = dokumen_dummy_tersusun();
        dokumen.kunci = vec![kunci_unit(&dokumen.penempatan[0])];
        let dimuat = Dokumen::dari_teks(&dokumen.ke_teks()).unwrap();
        assert_eq!(dimuat.kunci, dokumen.kunci);
        assert_eq!(dimuat.hash_isi(), dokumen.hash_isi());
        // Kunci menunjuk unit asing ditolak.
        let mut rusak = dokumen.clone();
        rusak.kunci = vec!["asing\u{1}R1\u{1}0".into()];
        assert!(Dokumen::dari_json(&rusak.ke_json()).is_err());
        // Bentuk v1 (tanpa medan kunci, versi 1) tetap terbaca.
        let mut nilai = dokumen.ke_json();
        if let Nilai::Objek(pasangan) = &mut nilai {
            pasangan.retain(|(k, _)| k != "kunci" && k != "hash");
            for (k, v) in pasangan.iter_mut() {
                if k == "versi_skema_dokumen" {
                    *v = Nilai::Angka(1.0);
                }
            }
        }
        let migrasi = Dokumen::dari_json(&nilai).unwrap();
        assert!(migrasi.kunci.is_empty());
        assert_eq!(migrasi.penempatan.len(), dokumen.penempatan.len());
    }

    #[test]
    fn kunci_unit_stabil_bukan_indeks() {
        let dokumen = dokumen_dummy_tersusun();
        let pertama = &dokumen.penempatan[0];
        let kunci = kunci_unit(pertama);
        // Peserta terbalik urutannya: kunci sama.
        let mut salinan = pertama.clone();
        salinan.peserta.reverse();
        assert_eq!(kunci_unit(&salinan), kunci);
        // Sesi berbeda: kunci berbeda.
        salinan.sesi_ke += 1;
        assert_ne!(kunci_unit(&salinan), kunci);
    }
}
