//! The canonical 725Bells document: the single source of truth for a
//! timetable state that can be saved, loaded, exported, and later
//! synchronized.
//!
//! A document holds the master data **and** the placements (solver
//! results or manual moves), a revision number, a partial label, the
//! last validator status, and a content hash. Before this module, a
//! draft stored only the master data, so placements were lost when a
//! draft was reloaded; the document closes that gap.
//!
//! A card's identity is the stable unit key
//! `alokasi + peserta + sesi_ke`, not an array index: the same key
//! names the same session after array order changes, after save/load,
//! and on every interaction path (drag, tap, keyboard, form) that
//! produces the same command.
//!
//! The content hash is SHA-256 over the canonical serialization of
//! `{data, kunci, parsial, penempatan}` with placements sorted by unit
//! key. Revision and validator status are not hashed: the revision is
//! a document-version counter, the status is a derived verdict. The
//! canonical form is a cross-language contract with the interface
//! (app/ui/logic.mjs); a shared test vector locks its bytes. Field
//! names stay Indonesian; read errors are bilingual.
//!
//! ID: Dokumen kanonis 725Bells, sumber kebenaran keadaan jadwal.

use crate::hash::sha256_hex;
use crate::json::{self, Nilai};
use crate::model::{Data, Penempatan};
use std::collections::BTreeSet;

/// Canonical document schema version (the data + placements + locks
/// wrapper). Different from the master data's `versi_skema` inside
/// `data`. Version 1 (without cell locks) is still read and migrated;
/// writing always uses this version.
pub const VERSI_SKEMA_DOKUMEN: u32 = 2;

/// The independent validator's last verdict on the document's
/// placements. `None` in a document means never validated; the
/// interface must not display it as valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusValidator {
    pub sah: bool,
    pub lengkap: bool,
    pub jumlah_masalah: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dokumen {
    /// User-written document/file name shown in the interface and
    /// carried through drafts, exports, and server saves. `None` for
    /// legacy documents; omitted from the content hash when absent so
    /// old hashes stay valid, included when present.
    pub nama: Option<String>,
    /// School-menu settings (identity + period setup) as opaque JSON,
    /// normalized by the interface; carried through save/load/server
    /// and hashed when present, omitted for legacy documents.
    pub sekolah: Option<Nilai>,
    /// Monotonic version counter: it rises on every applied command
    /// (including undo/redo, which produce a new version with an old
    /// hash).
    pub revisi: u64,
    pub data: Data,
    pub penempatan: Vec<Penempatan>,
    /// `true` when the placements are a partial/diagnostic result, not
    /// a finished timetable. This label is stored so it is not lost.
    pub parsial: bool,
    pub status_validator: Option<StatusValidator>,
    /// Unit keys of placements locked by the user (Phase 2 cell locks):
    /// the solver and manual moves must honour them. Sorted and unique;
    /// a lock whose unit is not among the placements is a read error.
    pub kunci: Vec<String>,
}

/// The stable unit key of one placement: allocation + participants +
/// session. Participants are sorted so writing order does not change
/// identity. The `\u{1}` separator does not occur in reasonable ids;
/// an id containing it stays unique because sesi_ke is always the last,
/// numeric component.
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
            nama: None,
            sekolah: None,
            revisi: 0,
            data,
            penempatan: Vec::new(),
            parsial: false,
            status_validator: None,
            kunci: Vec::new(),
        }
    }

    /// Placements sorted by unit key: the canonical order for saving,
    /// hashing, and cross-path comparison.
    pub fn penempatan_terurut(&self) -> Vec<&Penempatan> {
        let mut v: Vec<&Penempatan> = self.penempatan.iter().collect();
        v.sort_by_key(|p| kunci_unit(p));
        v
    }

    fn nilai_isi(&self) -> Nilai {
        let mut medan = Vec::new();
        if let Some(nama) = self.nama.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            medan.push(("nama".into(), Nilai::Teks(nama.to_string())));
        }
        if let Some(sekolah) = &self.sekolah {
            medan.push(("sekolah".into(), sekolah.clone()));
        }
        medan.extend([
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
        ]);
        Nilai::Objek(medan)
    }

    /// Document content hash (SHA-256 hex over the canonical content serialization).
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
        let mut medan = Vec::new();
        if let Some(nama) = self.nama.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            medan.push(("nama".into(), Nilai::Teks(nama.to_string())));
        }
        if let Some(sekolah) = &self.sekolah {
            medan.push(("sekolah".into(), sekolah.clone()));
        }
        medan.extend([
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
        ]);
        Nilai::Objek(medan)
    }

    /// Read a document from a JSON value.
    ///
    /// Two shapes are accepted:
    /// - the canonical document (`versi_skema_dokumen` + `data` +
    ///   `penempatan`);
    /// - plain master data in the old schema (no wrapper), migrated to
    ///   a revision-0 document without placements, so old drafts and
    ///   import files stay readable.
    ///
    /// When a `hash` field is present, it must match the recomputed
    /// content hash; a mismatch means the file changed outside the
    /// application and is honestly rejected, not silently loaded.
    pub fn dari_json(nilai: &Nilai) -> Result<Dokumen, String> {
        let Some(data_nilai) = nilai.get("data") else {
            // Old shape: plain master data.
            return Ok(Dokumen::baru(json::data_dari_json(nilai)?));
        };
        if let Some(versi) = nilai.get("versi_skema_dokumen") {
            match versi.u32() {
                Some(1) | Some(VERSI_SKEMA_DOKUMEN) => {}
                _ => {
                    return Err(format!(
                        "unsupported versi_skema_dokumen (this document is version {VERSI_SKEMA_DOKUMEN}) / versi_skema_dokumen tidak didukung (dokumen ini versi {VERSI_SKEMA_DOKUMEN})"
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
                .ok_or("document/dokumen: 'revisi' must be an integer >= 0 / harus bilangan bulat >= 0")?,
        };
        let parsial = match nilai.get("parsial") {
            None | Some(Nilai::Null) => false,
            Some(Nilai::Bool(b)) => *b,
            Some(_) => return Err("document/dokumen: 'parsial' must be a boolean / harus boolean".into()),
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
                .ok_or("document/dokumen: 'penempatan' must be an array / harus larik")?;
            let mut kunci_terlihat: BTreeSet<String> = BTreeSet::new();
            for item in larik {
                let p = json::penempatan_dari_json(item)?;
                let kunci = kunci_unit(&p);
                if !kunci_terlihat.insert(kunci.clone()) {
                    return Err(format!(
                        "document: duplicate placement for the same unit ({0}) / dokumen: penempatan duplikat untuk unit yang sama ({0})",
                        kunci.replace('\u{1}', " + ")
                    ));
                }
                penempatan.push(p);
            }
        }
        // Cell locks (v2): a sorted unique list of unit keys, all of
        // which must name an existing placement. V1 without this field
        // migrates to no locks.
        let mut kunci: Vec<String> = Vec::new();
        if let Some(daftar) = nilai.get("kunci") {
            let larik = daftar.larik().ok_or("document/dokumen: 'kunci' must be an array / harus larik")?;
            let unit_ada: BTreeSet<String> = penempatan.iter().map(kunci_unit).collect();
            for item in larik {
                let k = item
                    .teks()
                    .ok_or("document/dokumen: 'kunci' must contain unit-key text / harus berisi teks kunci unit")?
                    .to_string();
                if !unit_ada.contains(&k) {
                    return Err(format!(
                        "document: a lock names a unit that is not placed ({0}) / dokumen: kunci menunjuk unit yang tidak terpasang ({0})",
                        k.replace('\u{1}', " + ")
                    ));
                }
                kunci.push(k);
            }
            kunci.sort();
            kunci.dedup();
        }
        let nama = match nilai.get("nama") {
            None | Some(Nilai::Null) => None,
            Some(v) => Some(
                v.teks()
                    .ok_or("document/dokumen: 'nama' must be text / harus teks")?
                    .trim()
                    .to_string(),
            )
            .filter(|n| !n.is_empty()),
        };
        let sekolah = match nilai.get("sekolah") {
            None | Some(Nilai::Null) => None,
            Some(v @ Nilai::Objek(_)) => Some(v.clone()),
            Some(_) => return Err("document/dokumen: 'sekolah' must be an object / harus objek".into()),
        };
        let dokumen = Dokumen {
            nama,
            sekolah,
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
                    "document: content hash does not match; the file changed outside the application or is damaged / dokumen: hash isi tidak cocok; berkas berubah di luar aplikasi atau rusak"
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
    fn nama_dokumen_roundtrip_dan_hash_lama_utuh() {
        let mut dokumen = dokumen_dummy_tersusun();
        let hash_tanpa_nama = dokumen.hash_isi();
        dokumen.nama = Some("Jadwal Genap".into());
        assert_ne!(dokumen.hash_isi(), hash_tanpa_nama);
        let dimuat = Dokumen::dari_teks(&dokumen.ke_teks()).unwrap();
        assert_eq!(dimuat.nama.as_deref(), Some("Jadwal Genap"));
        assert_eq!(dimuat.hash_isi(), dokumen.hash_isi());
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
        // Canonical order: unit keys ascending.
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
        assert_eq!(dokumen.hash_isi(), hash_awal, "array order is not content / urutan larik bukan isi");
        // Manually moving one card to another day changes the hash.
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
        // The hash is recomputed over the doubled content, so the
        // rejection must come from the duplicate check, not the hash.
        assert!(Dokumen::dari_json(&ganda.ke_json()).is_err());
    }

    #[test]
    fn vektor_hash_bersama_dengan_antarmuka() {
        // The same vector is tested in app/tests/logic.test.mjs over
        // dummy-data.js: the Rust and JS canonical bytes must be identical.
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
        // A lock naming a foreign unit is rejected.
        let mut rusak = dokumen.clone();
        rusak.kunci = vec!["asing\u{1}R1\u{1}0".into()];
        assert!(Dokumen::dari_json(&rusak.ke_json()).is_err());
        // The v1 shape (no lock field, version 1) stays readable.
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
        // Participants in reversed order: the same key.
        let mut salinan = pertama.clone();
        salinan.peserta.reverse();
        assert_eq!(kunci_unit(&salinan), kunci);
        // A different session: a different key.
        salinan.sesi_ke += 1;
        assert_ne!(kunci_unit(&salinan), kunci);
    }
}
