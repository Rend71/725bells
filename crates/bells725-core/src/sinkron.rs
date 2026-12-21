//! Safe synchronization planning between local master data and a
//! remote copy (e.g. Google Sheets / a finished Excel file).
//!
//! This module holds only pure types and functions: no network, no
//! credentials, no tokens. The synchronization decision is made
//! three ways against the base version (the last version both sides
//! agreed on), so changes on both sides are detected as a conflict
//! and never silently overwritten. Full design: docs/sinkronisasi.md.
//! Decision reasons are bilingual: English first, then Indonesian.
//!
//! ID: Rencana sinkronisasi aman tiga arah terhadap versi basis.

use crate::hash::sha256_hex;
use crate::model::Data;
use std::collections::BTreeMap;

/// The narrowest designed OAuth scope: access only to files this
/// application itself created or opened.
pub const SCOPE_DRIVE_FILE: &str = "https://www.googleapis.com/auth/drive.file";
/// The broader spreadsheet scope; only when an old spreadsheet not
/// created by this application really must be opened.
pub const SCOPE_SPREADSHEETS: &str = "https://www.googleapis.com/auth/spreadsheets";

/// The smallest possible scope for the stated need.
pub fn scope_minimal(perlu_spreadsheet_lama: bool) -> Vec<String> {
    if perlu_spreadsheet_lama {
        vec![SCOPE_DRIVE_FILE.into(), SCOPE_SPREADSHEETS.into()]
    } else {
        vec![SCOPE_DRIVE_FILE.into()]
    }
}

/// Identity of one document version. `hash_sha256` is over the
/// canonical content; `etag`/`revisi` are the remote service's version
/// markers when present. This type deliberately has no token/secret
/// field.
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
    /// Same content when the hash is the same, whatever the revision markers.
    pub fn isi_sama(&self, lain: &VersiDokumen) -> bool {
        self.hash_sha256 == lain.hash_sha256
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rencana {
    TidakBerubah,
    /// Only the local side changed from the base: safe to upload.
    Unggah,
    /// Only the remote side changed from the base: safe to download.
    Unduh,
    /// Both sides changed from the base with different content: stop,
    /// show the diff, let a human decide. Never silently overwrite.
    Konflik,
    /// No base and the contents differ: the direction cannot be determined.
    PerluTinjau,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeputusanSinkron {
    pub rencana: Rencana,
    pub alasan: String,
    /// True when a human must approve before anything is written.
    pub butuh_konfirmasi: bool,
}

/// Plan a three-way synchronization. A pure function; the caller does
/// the networking after the dry-run/diff has been shown and approved.
pub fn rencanakan(
    lokal: &VersiDokumen,
    jauh: &VersiDokumen,
    basis: Option<&VersiDokumen>,
) -> KeputusanSinkron {
    if lokal.isi_sama(jauh) {
        return KeputusanSinkron {
            rencana: Rencana::TidakBerubah,
            alasan: "local and remote content hashes are the same / hash isi lokal dan jauh sama".into(),
            butuh_konfirmasi: false,
        };
    }
    match basis {
        None => KeputusanSinkron {
            rencana: Rencana::PerluTinjau,
            alasan: "contents differ and there is no base version; the direction of change is uncertain / isi berbeda dan tidak ada versi basis; arah perubahan tidak pasti".into(),
            butuh_konfirmasi: true,
        },
        Some(basis) => {
            let lokal_berubah = !lokal.isi_sama(basis);
            let jauh_berubah = !jauh.isi_sama(basis);
            match (lokal_berubah, jauh_berubah) {
                (true, false) => KeputusanSinkron {
                    rencana: Rencana::Unggah,
                    alasan: "only the local side changed from the base / hanya lokal berubah dari basis".into(),
                    butuh_konfirmasi: false,
                },
                (false, true) => KeputusanSinkron {
                    rencana: Rencana::Unduh,
                    alasan: "only the remote side changed from the base / hanya jauh berubah dari basis".into(),
                    butuh_konfirmasi: false,
                },
                (true, true) => KeputusanSinkron {
                    rencana: Rencana::Konflik,
                    alasan: "local and remote both changed from the base with different contents / lokal dan jauh sama-sama berubah dari basis dengan isi berbeda".into(),
                    butuh_konfirmasi: true,
                },
                (false, false) => KeputusanSinkron {
                    // Unreachable because local content != remote, but
                    // never guess a direction.
                    rencana: Rencana::PerluTinjau,
                    alasan: "inconsistent version state / keadaan versi tidak konsisten".into(),
                    butuh_konfirmasi: true,
                },
            }
        }
    }
}

/// Per-entity diff summary for a dry run: what was added, removed,
/// and changed (same id, different content). No secret values;
/// timetable data only. Entity labels are bilingual.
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
        "day/hari",
        peta(&lama.hari, |x| &x.id),
        peta(&baru.hari, |x| &x.id),
    );
    banding(
        "slot",
        peta(&lama.slot, |x| &x.id),
        peta(&baru.slot, |x| &x.id),
    );
    banding(
        "teacher/guru",
        peta(&lama.guru, |x| &x.id),
        peta(&baru.guru, |x| &x.id),
    );
    banding(
        "subject/mapel",
        peta(&lama.mapel, |x| &x.id),
        peta(&baru.mapel, |x| &x.id),
    );
    banding(
        "class group/rombel",
        peta(&lama.rombel, |x| &x.id),
        peta(&baru.rombel, |x| &x.id),
    );
    banding(
        "group/kelompok",
        peta(&lama.kelompok, |x| &x.id),
        peta(&baru.kelompok, |x| &x.id),
    );
    banding(
        "room/ruang",
        peta(&lama.ruang, |x| &x.id),
        peta(&baru.ruang, |x| &x.id),
    );
    banding(
        "allocation/alokasi",
        peta(&lama.alokasi, |x| &x.id),
        peta(&baru.alokasi, |x| &x.id),
    );
    banding(
        "rule/aturan",
        peta(&lama.aturan, |x| &x.id),
        peta(&baru.aturan, |x| &x.id),
    );
    banding(
        "exception/pengecualian",
        peta(&lama.pengecualian, |x| &x.id),
        peta(&baru.pengecualian, |x| &x.id),
    );
    hasil
}

/// Mask a value when its key smells secret. Used by the audit log so
/// a token is never written down even if the caller is careless.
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

/// One synchronization audit entry. Its fields are deliberately only
/// version metadata; there is nowhere for a token.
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

/// Default synchronization policy: dry run first, minimal scope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KebijakanSinkron {
    pub dry_run: bool,
    pub scope: Vec<String>,
    /// Write only when the remote ETag/revision is still the same as
    /// when it was read (optimistic concurrency); when it changed,
    /// cancel and plan again.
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
        assert!(diff.contains(&"teacher/guru ~G-MAT".to_string()), "{diff:?}");
        assert!(diff.contains(&"room/ruang +LAB-2".to_string()), "{diff:?}");
    }

    #[test]
    fn scope_minimal_bawaan() {
        assert_eq!(scope_minimal(false), vec![SCOPE_DRIVE_FILE.to_string()]);
        assert_eq!(scope_minimal(true).len(), 2);
        assert!(KebijakanSinkron::default().dry_run);
    }
}
