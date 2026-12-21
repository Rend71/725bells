//! Rencana sinkronisasi yang aman antara data induk lokal dan salinan
//! jauh (mis. Google Sheets / berkas Excel versi jadi).
//!
//! Modul ini hanya berisi tipe dan fungsi murni: tidak ada jaringan,
//! tidak ada kredensial, tidak ada token. Keputusan sinkronisasi dibuat
//! tiga arah terhadap versi basis (versi terakhir yang disepakati kedua
//! sisi) sehingga perubahan di kedua sisi terdeteksi sebagai konflik dan
//! tidak pernah ditimpa diam-diam. Desain lengkap: docs/sinkronisasi.md.

use crate::hash::sha256_hex;
use crate::model::Data;
use std::collections::BTreeMap;

/// Scope OAuth tersempit yang dirancang: akses hanya ke berkas yang
/// dibuat/dibuka aplikasi ini sendiri.
pub const SCOPE_DRIVE_FILE: &str = "https://www.googleapis.com/auth/drive.file";
/// Scope lembar kerja yang lebih luas; hanya bila benar-benar perlu
/// membuka spreadsheet lama yang tidak dibuat aplikasi ini.
pub const SCOPE_SPREADSHEETS: &str = "https://www.googleapis.com/auth/spreadsheets";

/// Scope seminimal mungkin untuk kebutuhan yang dinyatakan.
pub fn scope_minimal(perlu_spreadsheet_lama: bool) -> Vec<String> {
    if perlu_spreadsheet_lama {
        vec![SCOPE_DRIVE_FILE.into(), SCOPE_SPREADSHEETS.into()]
    } else {
        vec![SCOPE_DRIVE_FILE.into()]
    }
}

/// Identitas satu versi dokumen. `hash_sha256` atas isi kanonis;
/// `etag`/`revisi` adalah penanda versi dari layanan jauh bila ada.
/// Tidak ada medan token/rahasia di tipe ini, dengan sengaja.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersiDokumen {
    pub hash_sha256: String,
    pub etag: Option<String>,
    pub revisi: Option<String>,
}

impl VersiDokumen {
    pub fn dari_isi(isi: &[u8], etag: Option<String>, revisi: Option<String>) -> Self {
        VersiDokumen {
            hash_sha256: sha256_hex(isi),
            etag,
            revisi,
        }
    }
    pub fn dari_hash(hash_sha256: &str) -> Self {
        VersiDokumen {
            hash_sha256: hash_sha256.to_string(),
            etag: None,
            revisi: None,
        }
    }
    /// Isi sama bila hash sama, apa pun penanda revisinya.
    pub fn isi_sama(&self, lain: &VersiDokumen) -> bool {
        self.hash_sha256 == lain.hash_sha256
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rencana {
    TidakBerubah,
    /// Hanya lokal berubah dari basis: aman mengunggah.
    Unggah,
    /// Hanya jauh berubah dari basis: aman mengunduh.
    Unduh,
    /// Kedua sisi berubah dari basis dengan isi berbeda: berhenti,
    /// tunjukkan diff, manusia memutuskan. Tidak menimpa diam-diam.
    Konflik,
    /// Tidak ada basis dan isi berbeda: arah tidak dapat dipastikan.
    PerluTinjau,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeputusanSinkron {
    pub rencana: Rencana,
    pub alasan: String,
    /// True bila manusia harus menyetujui sebelum ada penulisan.
    pub butuh_konfirmasi: bool,
}

/// Rencanakan sinkronisasi tiga arah. Fungsi murni; pemanggil yang
/// melakukan jaringan sesudah dry-run/diff ditampilkan dan disetujui.
pub fn rencanakan(
    lokal: &VersiDokumen,
    jauh: &VersiDokumen,
    basis: Option<&VersiDokumen>,
) -> KeputusanSinkron {
    if lokal.isi_sama(jauh) {
        return KeputusanSinkron {
            rencana: Rencana::TidakBerubah,
            alasan: "hash isi lokal dan jauh sama".into(),
            butuh_konfirmasi: false,
        };
    }
    match basis {
        None => KeputusanSinkron {
            rencana: Rencana::PerluTinjau,
            alasan: "isi berbeda dan tidak ada versi basis; arah perubahan tidak pasti".into(),
            butuh_konfirmasi: true,
        },
        Some(basis) => {
            let lokal_berubah = !lokal.isi_sama(basis);
            let jauh_berubah = !jauh.isi_sama(basis);
            match (lokal_berubah, jauh_berubah) {
                (true, false) => KeputusanSinkron {
                    rencana: Rencana::Unggah,
                    alasan: "hanya lokal berubah dari basis".into(),
                    butuh_konfirmasi: false,
                },
                (false, true) => KeputusanSinkron {
                    rencana: Rencana::Unduh,
                    alasan: "hanya jauh berubah dari basis".into(),
                    butuh_konfirmasi: false,
                },
                (true, true) => KeputusanSinkron {
                    rencana: Rencana::Konflik,
                    alasan: "lokal dan jauh sama-sama berubah dari basis dengan isi berbeda".into(),
                    butuh_konfirmasi: true,
                },
                (false, false) => KeputusanSinkron {
                    // Tidak tercapai karena isi lokal != jauh, tetapi
                    // jangan pernah menebak arah.
                    rencana: Rencana::PerluTinjau,
                    alasan: "keadaan versi tidak konsisten".into(),
                    butuh_konfirmasi: true,
                },
            }
        }
    }
}

/// Ringkasan diff per entitas untuk dry-run: yang ditambah, dihapus, dan
/// diubah (id sama, isi berbeda). Tanpa nilai rahasia; data jadwal saja.
pub fn ringkas_diff(lama: &Data, baru: &Data) -> Vec<String> {
    fn peta<T: std::fmt::Debug>(daftar: &[T], id: impl Fn(&T) -> &str) -> BTreeMap<String, String> {
        daftar
            .iter()
            .map(|x| (id(x).to_string(), format!("{x:?}")))
            .collect()
    }
    let mut hasil = Vec::new();
    let mut banding = |nama: &str, a: BTreeMap<String, String>, b: BTreeMap<String, String>| {
        for id in b.keys() {
            match a.get(id) {
                None => hasil.push(format!("{nama} +{id}")),
                Some(isi) if isi != &b[id] => hasil.push(format!("{nama} ~{id}")),
                _ => {}
            }
        }
        for id in a.keys() {
            if !b.contains_key(id) {
                hasil.push(format!("{nama} -{id}"));
            }
        }
    };
    banding(
        "hari",
        peta(&lama.hari, |x| &x.id),
        peta(&baru.hari, |x| &x.id),
    );
    banding(
        "slot",
        peta(&lama.slot, |x| &x.id),
        peta(&baru.slot, |x| &x.id),
    );
    banding(
        "guru",
        peta(&lama.guru, |x| &x.id),
        peta(&baru.guru, |x| &x.id),
    );
    banding(
        "mapel",
        peta(&lama.mapel, |x| &x.id),
        peta(&baru.mapel, |x| &x.id),
    );
    banding(
        "rombel",
        peta(&lama.rombel, |x| &x.id),
        peta(&baru.rombel, |x| &x.id),
    );
    banding(
        "kelompok",
        peta(&lama.kelompok, |x| &x.id),
        peta(&baru.kelompok, |x| &x.id),
    );
    banding(
        "ruang",
        peta(&lama.ruang, |x| &x.id),
        peta(&baru.ruang, |x| &x.id),
    );
    banding(
        "alokasi",
        peta(&lama.alokasi, |x| &x.id),
        peta(&baru.alokasi, |x| &x.id),
    );
    banding(
        "aturan",
        peta(&lama.aturan, |x| &x.id),
        peta(&baru.aturan, |x| &x.id),
    );
    banding(
        "pengecualian",
        peta(&lama.pengecualian, |x| &x.id),
        peta(&baru.pengecualian, |x| &x.id),
    );
    hasil
}

/// Samarkan nilai bila kuncinya berbau rahasia. Dipakai audit log agar
/// token tidak pernah tertulis walau pemanggil ceroboh.
pub fn samarkan(kunci: &str, nilai: &str) -> String {
    let k = kunci.to_lowercase();
    if [
        "token",
        "secret",
        "password",
        "authorization",
        "kunci",
        "credential",
    ]
    .iter()
    .any(|penanda| k.contains(penanda))
    {
        "***".into()
    } else {
        nilai.to_string()
    }
}

/// Satu entri audit sinkronisasi. Medannya sengaja hanya metadata versi;
/// tidak ada tempat untuk token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntriAudit {
    pub waktu: String,
    pub aktor: String,
    pub aksi: String,
    pub hash_sebelum: Option<String>,
    pub hash_sesudah: Option<String>,
    pub hasil: String,
}

impl EntriAudit {
    pub fn ke_baris_log(&self) -> String {
        let pasangan: Vec<(&str, String)> = vec![
            ("waktu", self.waktu.clone()),
            ("aktor", self.aktor.clone()),
            ("aksi", self.aksi.clone()),
            (
                "hash_sebelum",
                self.hash_sebelum.clone().unwrap_or_default(),
            ),
            (
                "hash_sesudah",
                self.hash_sesudah.clone().unwrap_or_default(),
            ),
            ("hasil", self.hasil.clone()),
        ];
        pasangan
            .iter()
            .map(|(k, v)| format!("{k}={}", samarkan(k, v)))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Kebijakan sinkronisasi bawaan: dry-run dulu, scope minimal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KebijakanSinkron {
    pub dry_run: bool,
    pub scope: Vec<String>,
    /// Tulis hanya bila ETag/revisi jauh masih sama seperti saat dibaca
    /// (optimistic concurrency); bila berubah, batalkan dan rencanakan ulang.
    pub wajib_etag_cocok: bool,
}

impl Default for KebijakanSinkron {
    fn default() -> Self {
        KebijakanSinkron {
            dry_run: true,
            scope: scope_minimal(false),
            wajib_etag_cocok: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contoh::dummy;

    fn v(hash: &str) -> VersiDokumen {
        VersiDokumen::dari_hash(hash)
    }

    #[test]
    fn rencana_tiga_arah() {
        assert_eq!(
            rencanakan(&v("a"), &v("a"), None).rencana,
            Rencana::TidakBerubah
        );
        assert_eq!(
            rencanakan(&v("b"), &v("a"), Some(&v("a"))).rencana,
            Rencana::Unggah
        );
        assert_eq!(
            rencanakan(&v("a"), &v("b"), Some(&v("a"))).rencana,
            Rencana::Unduh
        );
        let konflik = rencanakan(&v("b"), &v("c"), Some(&v("a")));
        assert_eq!(konflik.rencana, Rencana::Konflik);
        assert!(konflik.butuh_konfirmasi);
        assert_eq!(
            rencanakan(&v("b"), &v("c"), None).rencana,
            Rencana::PerluTinjau
        );
    }

    #[test]
    fn hash_versi_dari_isi() {
        let versi = VersiDokumen::dari_isi(b"abc", Some("etag-1".into()), None);
        assert_eq!(
            versi.hash_sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(versi.isi_sama(&v(&versi.hash_sha256.clone())));
    }

    #[test]
    fn audit_tanpa_rahasia() {
        assert_eq!(samarkan("access_token", "rahasia"), "***");
        assert_eq!(samarkan("Authorization", "Bearer x"), "***");
        assert_eq!(samarkan("aksi", "unggah"), "unggah");
        let entri = EntriAudit {
            waktu: "2026-01-01T00:00:00Z".into(),
            aktor: "pemilik".into(),
            aksi: "unggah".into(),
            hash_sebelum: Some("a".into()),
            hash_sesudah: Some("b".into()),
            hasil: "berhasil".into(),
        };
        assert!(entri.ke_baris_log().contains("aksi=unggah"));
    }

    #[test]
    fn diff_ringkas() {
        let lama = dummy();
        assert!(ringkas_diff(&lama, &lama).is_empty());
        let mut baru = lama.clone();
        baru.guru[0].nama = "Nama Baru".into();
        baru.ruang.push(crate::model::Ruang {
            id: "LAB-2".into(),
            nama: "Laboratorium 2".into(),
            kapasitas: None,
        });
        let diff = ringkas_diff(&lama, &baru);
        assert!(diff.contains(&"guru ~G-MAT".to_string()), "{diff:?}");
        assert!(diff.contains(&"ruang +LAB-2".to_string()), "{diff:?}");
    }

    #[test]
    fn scope_minimal_bawaan() {
        assert_eq!(scope_minimal(false), vec![SCOPE_DRIVE_FILE.to_string()]);
        assert_eq!(scope_minimal(true).len(), 2);
        assert!(KebijakanSinkron::default().dry_run);
    }
}
