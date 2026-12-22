//! Logika layanan prototipe di atas `bells725-core`.
//!
//! Modul ini sengaja bebas Tauri: perintah di `main.rs` hanya membungkus
//! fungsi-fungsi ini, sehingga seluruh perilaku (solver, impor/ekspor,
//! draf lokal, validasi alamat server) dapat diuji unit tanpa jendela.
//! Semua pertukaran dengan antarmuka berupa teks JSON skema inti, jadi
//! tidak ada dependensi serialisasi baru dan formatnya sama persis
//! dengan berkas contoh/CLI.
//!
//! Batas prototipe yang disengaja: tidak ada jaringan, tidak ada login,
//! tidak ada token nyata. Profil server hanya divalidasi bentuknya.
//! EN: Prototype service logic on top of bells725-core, deliberately Tauri-free so all behaviour (solver, import/export, local drafts, server-address validation) is unit-testable without a window. Interface exchange is core-schema JSON text. Deliberate prototype limits: no network, no sign-in, no real tokens; server profiles are only shape-validated.

use bells725_core::benchmark;
use bells725_core::contoh;
use bells725_core::csv;
use bells725_core::dokumen::Dokumen;
use bells725_core::generator::UkuranKasus;
use bells725_core::hash::sha256_hex;
use bells725_core::json::{self, Nilai};
use bells725_core::kelayakan::{periksa_kelayakan, TingkatKelayakan};
use bells725_core::model::Data;
use bells725_core::pemeriksa::periksa_penempatan;
use bells725_core::sinkron::ringkas_diff;
use bells725_core::solver::{
    selesaikan_dengan_progres, KonfigurasiSolver, ProgresSolver, StatusHasil, TokenBatal,
};
use bells725_core::validasi::{ada_galat, validasi, Tingkat};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn objek(pasangan: Vec<(&str, Nilai)>) -> Nilai {
    Nilai::Objek(
        pasangan
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

fn teks(s: impl Into<String>) -> Nilai {
    Nilai::Teks(s.into())
}

fn angka(n: u64) -> Nilai {
    Nilai::Angka(n as f64)
}

fn daftar_teks(daftar: &[String]) -> Nilai {
    Nilai::Larik(daftar.iter().map(|s| teks(s.clone())).collect())
}

/// Ringkasan hitungan data untuk bilah status antarmuka.
/// EN: Data-count summary for the interface status bar.
pub fn ringkasan(data: &Data) -> Nilai {
    objek(vec![
        ("hari", angka(data.hari.len() as u64)),
        ("slot", angka(data.slot.len() as u64)),
        ("guru", angka(data.guru.len() as u64)),
        ("mapel", angka(data.mapel.len() as u64)),
        ("rombel", angka(data.rombel.len() as u64)),
        ("kelompok", angka(data.kelompok.len() as u64)),
        ("ruang", angka(data.ruang.len() as u64)),
        ("alokasi", angka(data.alokasi.len() as u64)),
        ("aturan", angka(data.aturan.len() as u64)),
        ("unit", angka(benchmark::jumlah_unit(data) as u64)),
    ])
}

/// Data dummy generik bawaan prototipe (sama dengan contoh CLI).
/// EN: Built-in generic dummy data (same as the CLI example).
pub fn muat_dummy() -> String {
    let data = contoh::dummy();
    let dokumen = Dokumen::baru(data.clone());
    json::serialisasi(&objek(vec![
        ("data", json::data_ke_json(&data)),
        ("dokumen", dokumen.ke_json()),
        ("ringkasan", ringkasan(&data)),
        ("sumber", teks("dummy generik bawaan prototipe")),
        ("sumber_en", teks("built-in generic dummy data")),
    ]))
}

/// Parse teks data JSON skema inti menjadi model. Dokumen kanonis
/// juga diterima: data induknya yang diambil.
/// EN: Parse core-schema JSON data text into the model; a canonical document is also accepted, taking its master data.
pub fn data_dari_teks_json(teks_json: &str) -> Result<Data, String> {
    Ok(dokumen_dari_teks(teks_json)?.data)
}

/// Parse teks dokumen kanonis (atau data polos lama yang dimigrasikan).
/// EN: Parse canonical-document text (or migrated legacy plain data).
pub fn dokumen_dari_teks(teks_json: &str) -> Result<Dokumen, String> {
    Dokumen::dari_teks(teks_json)
}

fn masalah_ke_json(data: &Data) -> (Nilai, bool) {
    let masalah = validasi(data);
    let galat = ada_galat(&masalah);
    let daftar = masalah
        .iter()
        .map(|m| {
            objek(vec![
                (
                    "tingkat",
                    teks(match m.tingkat {
                        Tingkat::Galat => "galat",
                        Tingkat::Peringatan => "peringatan",
                    }),
                ),
                ("pesan", teks(m.pesan.clone())),
            ])
        })
        .collect();
    (Nilai::Larik(daftar), galat)
}

/// Temuan kelayakan sebagai JSON berkode stabil (i18n di antarmuka).
/// EN: Feasibility findings {level, code, subject, need, capacity}; necessary conditions only — no impossible finding is not a guarantee a timetable exists.
fn kelayakan_ke_json(data: &Data) -> Nilai {
    Nilai::Larik(
        periksa_kelayakan(data)
            .iter()
            .map(|t| {
                objek(vec![
                    (
                        "tingkat",
                        teks(match t.tingkat {
                            TingkatKelayakan::Mustahil => "mustahil",
                            TingkatKelayakan::Peringatan => "peringatan",
                        }),
                    ),
                    ("kode", teks(t.kode)),
                    ("subjek", teks(t.subjek.clone())),
                    ("kebutuhan", angka(t.kebutuhan as u64)),
                    ("kapasitas", angka(t.kapasitas as u64)),
                    ("pesan", teks(t.pesan.clone())),
                ])
            })
            .collect(),
    )
}

/// Validasi teks JSON/CSV tanpa mengubah keadaan apa pun.
/// EN: Validate JSON/CSV text without changing any state.
pub fn validasi_teks(format: &str, isi: &str) -> Result<String, String> {
    let data = parse_format(format, isi)?;
    let (masalah, galat) = masalah_ke_json(&data);
    Ok(json::serialisasi(&objek(vec![
        ("ada_galat", Nilai::Bool(galat)),
        ("masalah", masalah),
        ("ringkasan", ringkasan(&data)),
    ])))
}

fn parse_format(format: &str, isi: &str) -> Result<Data, String> {
    match format {
        "json" => data_dari_teks_json(isi),
        "csv" => csv::data_dari_csv(isi),
        lain => Err(format!(
            "format tidak dikenal: {lain} (pakai json atau csv)"
        )),
    }
}

/// Jalankan solver di perangkat atas data JSON yang sedang dibuka.
///
/// `progres` dipanggil berkala dari utas solver; mengembalikan `false`
/// membatalkan pencarian. Hasil selalu memuat putusan validator
/// independen dan label parsial apa adanya.
/// EN: Run the on-device solver over the open JSON data; the progress callback returning false cancels the search, and results always carry the independent validator verdict and an honest partial label.
pub fn selesaikan(
    teks_json: &str,
    batas_waktu_detik: u64,
    token: TokenBatal,
    mut progres: impl FnMut(&ProgresSolver) -> bool,
) -> Result<String, String> {
    // Teks dapat berupa dokumen kanonis: penempatan terkunci (kunci
    // sel) ikut dihormati solver. Data polos lama = tanpa kunci.
    // EN: Text may be a canonical document: locked placements are respected by the solver; legacy plain data means no locks.
    let dokumen = dokumen_dari_teks(teks_json)?;
    let data = dokumen.data.clone();
    let terkunci: Vec<_> = dokumen
        .penempatan
        .iter()
        .filter(|p| dokumen.kunci.contains(&bells725_core::dokumen::kunci_unit(p)))
        .cloned()
        .collect();
    let konfigurasi = KonfigurasiSolver {
        batas_node: 5_000_000,
        batas_waktu: Some(Duration::from_secs(batas_waktu_detik.clamp(1, 300))),
        token_batal: Some(token),
        interval_progres: 200,
        penempatan_terkunci: terkunci,
    };
    let mulai = Instant::now();
    let hasil = selesaikan_dengan_progres(&data, &konfigurasi, &mut progres);
    let waktu_ms = mulai.elapsed().as_millis() as u64;
    let laporan = periksa_penempatan(
        &data,
        &hasil.penempatan,
        hasil.status == StatusHasil::Berhasil,
    );
    let (masalah_validasi, _) = masalah_ke_json(&data);
    Ok(json::serialisasi(&objek(vec![
        ("hasil", json::hasil_ke_json(&hasil)),
        ("waktu_ms", angka(waktu_ms)),
        (
            "validator",
            objek(vec![
                ("sah", Nilai::Bool(laporan.sah)),
                ("lengkap", Nilai::Bool(laporan.lengkap)),
                ("masalah", daftar_teks(&laporan.masalah)),
                ("total_bobot_lunak", angka(laporan.total_bobot_lunak as u64)),
            ]),
        ),
        ("masalah_validasi", masalah_validasi),
        ("kelayakan", kelayakan_ke_json(&data)),
    ])))
}

/// Benchmark dummy satu ukuran (kecil/menengah untuk prototipe).
/// EN: One dummy benchmark size (small/medium for the prototype).
pub fn benchmark_satu(ukuran: &str, seed: u64) -> Result<String, String> {
    let ukuran = UkuranKasus::parse(ukuran)
        .ok_or_else(|| format!("ukuran benchmark tidak dikenal: {ukuran}"))?;
    let baris = benchmark::jalankan(ukuran, seed);
    Ok(json::serialisasi(&objek(vec![
        ("ukuran", teks(baris.ukuran.as_str())),
        ("seed", angka(baris.seed)),
        ("rombel", angka(baris.rombel as u64)),
        ("guru", angka(baris.guru as u64)),
        ("alokasi", angka(baris.alokasi as u64)),
        ("unit", angka(baris.unit as u64)),
        ("total_jp", angka(baris.total_jp as u64)),
        ("status", teks(baris.status.as_str())),
        ("node", angka(baris.node)),
        ("backtrack", angka(baris.backtrack)),
        ("bobot_lunak", angka(baris.bobot_lunak as u64)),
        ("waktu_ms", angka(baris.waktu.as_millis() as u64)),
        ("validator_sah", Nilai::Bool(baris.validator_sah)),
        ("validator_lengkap", Nilai::Bool(baris.validator_lengkap)),
        ("masalah_validator", daftar_teks(&baris.masalah_validator)),
    ])))
}

/// Impor eksplisit sebagai dry-run: parse + validasi + diff terhadap
/// data yang sedang dibuka. Tidak ada yang diterapkan di sini;
/// antarmuka meminta konfirmasi manusia bila diff tidak kosong
/// (konflik berhenti, tidak ditimpa diam-diam).
/// EN: Explicit import as a dry run: parse, validate, and diff against the open data; nothing is applied here and conflicts stop for a human decision.
pub fn impor_dry_run(format: &str, isi: &str, teks_json_sekarang: &str) -> Result<String, String> {
    // Berkas JSON dapat berupa dokumen kanonis (data + penempatan)
    // atau data induk polos; CSV selalu data induk saja.
    // EN: A JSON file may be a canonical document (data + placements) or plain master data; CSV is always master data only.
    let dokumen_baru = if format == "json" {
        Some(dokumen_dari_teks(isi)?)
    } else {
        None
    };
    let baru = match &dokumen_baru {
        Some(d) => d.data.clone(),
        None => parse_format(format, isi)?,
    };
    let sekarang = data_dari_teks_json(teks_json_sekarang)?;
    let diff = ringkas_diff(&sekarang, &baru);
    let (masalah, galat) = masalah_ke_json(&baru);
    let kunci_baru = match &dokumen_baru {
        Some(d) => daftar_teks(&d.kunci),
        None => Nilai::Larik(Vec::new()),
    };
    let (penempatan_baru, parsial_baru, hash_baru) = match &dokumen_baru {
        Some(d) => (
            Nilai::Larik(
                d.penempatan_terurut()
                    .iter()
                    .map(|p| json::penempatan_ke_json(p))
                    .collect(),
            ),
            Nilai::Bool(d.parsial),
            d.hash_isi(),
        ),
        None => (
            Nilai::Null,
            Nilai::Bool(false),
            sha256_hex(json::serialisasi(&json::data_ke_json(&baru)).as_bytes()),
        ),
    };
    Ok(json::serialisasi(&objek(vec![
        (
            "nama_baru",
            match dokumen_baru.as_ref().and_then(|d| d.nama.clone()) {
                Some(nama) => Nilai::Teks(nama),
                None => Nilai::Null,
            },
        ),
        ("data_baru", json::data_ke_json(&baru)),
        ("penempatan_baru", penempatan_baru),
        ("kunci_baru", kunci_baru),
        ("kelayakan", kelayakan_ke_json(&baru)),
        ("parsial_baru", parsial_baru),
        ("diff", daftar_teks(&diff)),
        ("ada_galat", Nilai::Bool(galat)),
        ("masalah", masalah),
        ("ringkasan_baru", ringkasan(&baru)),
        ("hash_baru", teks(hash_baru)),
    ])))
}

/// Ekspor eksplisit dokumen yang sedang dibuka.
/// - `dokumen`: dokumen kanonis utuh (data + penempatan + revisi + hash);
/// - `json`: data induk saja (skema inti lama);
/// - `csv`: data induk ber-seksi;
/// - `csv-matriks`: matriks jadwal dari proyeksi yang sama dengan grid.
/// EN: Explicit export of the open document: full canonical document, master-data JSON, sectioned master-data CSV, or timetable-matrix CSV from the same projection as the grid.
pub fn ekspor_teks(format: &str, teks_json: &str) -> Result<String, String> {
    let dokumen = dokumen_dari_teks(teks_json)?;
    match format {
        "dokumen" => Ok(dokumen.ke_teks()),
        "json" => Ok(json::serialisasi(&json::data_ke_json(&dokumen.data))),
        "csv" => Ok(csv::data_ke_csv(&dokumen.data)),
        "csv-matriks" => Ok(csv::matriks_ke_csv(&dokumen.data, &dokumen.penempatan)),
        lain => Err(format!(
            "format tidak dikenal: {lain} (pakai dokumen, json, csv, atau csv-matriks)"
        )),
    }
}

/// Putusan validator independen atas penempatan dokumen, untuk status
/// validator yang ikut tersimpan. Penempatan parsial diperiksa apa
/// adanya; kelengkapan dilaporkan, bukan dipaksakan.
/// EN: Independent validator verdict over document placements; partial placements are checked as-is and completeness is reported, not forced.
pub fn validasi_dokumen(teks_json: &str) -> Result<String, String> {
    let dokumen = dokumen_dari_teks(teks_json)?;
    let laporan = periksa_penempatan(
        &dokumen.data,
        &dokumen.penempatan,
        !dokumen.parsial && !dokumen.penempatan.is_empty(),
    );
    Ok(json::serialisasi(&objek(vec![
        ("sah", Nilai::Bool(laporan.sah)),
        ("lengkap", Nilai::Bool(laporan.lengkap)),
        ("jumlah_masalah", angka(laporan.masalah.len() as u64)),
        ("masalah", daftar_teks(&laporan.masalah)),
        (
            "total_bobot_lunak",
            angka(laporan.total_bobot_lunak as u64),
        ),
        ("hash", teks(dokumen.hash_isi())),
        ("kelayakan", kelayakan_ke_json(&dokumen.data)),
    ])))
}

// --- Draf lokal offline -------------------------------------------------
//
// Draf adalah berkas JSON skema inti di folder data aplikasi. Nama
// draf disaring ketat agar tidak dapat keluar folder (tanpa pemisah
// jalur, tanpa titik-titik). Tidak ada token/rahasia yang disimpan di
// sini; profil server dan token kelak memakai penyimpanan aman
// platform, bukan berkas teks.
// EN: Offline local drafts: core-schema JSON files in the app data folder, with strictly filtered draft names that cannot escape the folder. No tokens/secrets are stored here; server profiles and tokens will use platform secure storage, not text files.

const BATAS_UKURAN_DRAF: u64 = 10 * 1024 * 1024;

fn nama_draf_aman(nama: &str) -> Result<String, String> {
    let bersih = nama.trim();
    if bersih.is_empty() || bersih.len() > 64 {
        return Err("nama draf harus 1–64 karakter".into());
    }
    if !bersih
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ')
    {
        return Err(
            "nama draf hanya boleh huruf, angka, spasi, tanda hubung, dan garis bawah".into(),
        );
    }
    Ok(bersih.to_string())
}

fn jalur_draf(folder: &Path, nama: &str) -> Result<PathBuf, String> {
    Ok(folder.join(format!("{}.json", nama_draf_aman(nama)?)))
}

pub fn simpan_draf(folder: &Path, nama: &str, teks_json: &str) -> Result<String, String> {
    // Draf adalah dokumen kanonis: data induk + penempatan + revisi.
    // Data polos lama tetap diterima dan dimigrasikan. Yang ditulis
    // adalah bentuk kanonis hasil parse, bukan teks mentah pemanggil,
    // agar hash dan urutan penempatan selalu konsisten.
    // EN: A draft is the canonical document; legacy plain data is accepted and migrated, and the canonical parsed form is written so hash and placement order stay consistent.
    let dokumen = dokumen_dari_teks(teks_json)?;
    let isi = dokumen.ke_teks();
    if isi.len() as u64 > BATAS_UKURAN_DRAF {
        return Err("draf melebihi batas 10 MiB".into());
    }
    std::fs::create_dir_all(folder).map_err(|e| format!("gagal membuat folder draf: {e}"))?;
    let jalur = jalur_draf(folder, nama)?;
    // Tulis ke berkas sementara lalu ganti nama: draf lama tidak rusak
    // bila proses mati di tengah penulisan.
    // EN: Write to a temporary file then rename, so the old draft is not damaged if the process dies mid-write.
    let sementara = jalur.with_extension("json.tmp");
    std::fs::write(&sementara, &isi).map_err(|e| format!("gagal menulis draf: {e}"))?;
    std::fs::rename(&sementara, &jalur).map_err(|e| format!("gagal menyimpan draf: {e}"))?;
    Ok(json::serialisasi(&objek(vec![
        ("nama", teks(nama_draf_aman(nama)?)),
        ("ringkasan", ringkasan(&dokumen.data)),
        ("revisi", angka(dokumen.revisi)),
        ("jumlah_penempatan", angka(dokumen.penempatan.len() as u64)),
        ("hash", teks(dokumen.hash_isi())),
    ])))
}

pub fn muat_draf(folder: &Path, nama: &str) -> Result<String, String> {
    let jalur = jalur_draf(folder, nama)?;
    let metadata =
        std::fs::metadata(&jalur).map_err(|_| format!("draf tidak ditemukan: {}", nama.trim()))?;
    if metadata.len() > BATAS_UKURAN_DRAF {
        return Err("berkas draf melebihi batas 10 MiB".into());
    }
    let isi = std::fs::read_to_string(&jalur).map_err(|e| format!("gagal membaca draf: {e}"))?;
    // Draf lama berisi data polos: dimigrasikan tanpa penempatan.
    // Draf dokumen: penempatan ikut termuat, hash diverifikasi.
    // EN: Legacy drafts hold plain data and migrate without placements; document drafts load placements with hash verification.
    let dokumen = dokumen_dari_teks(&isi)?;
    Ok(json::serialisasi(&objek(vec![
        ("dokumen", dokumen.ke_json()),
        ("data", json::data_ke_json(&dokumen.data)),
        (
            "penempatan",
            Nilai::Larik(
                dokumen
                    .penempatan_terurut()
                    .iter()
                    .map(|p| json::penempatan_ke_json(p))
                    .collect(),
            ),
        ),
        ("revisi", angka(dokumen.revisi)),
        ("parsial", Nilai::Bool(dokumen.parsial)),
        ("kunci", daftar_teks(&dokumen.kunci)),
        ("hash", teks(dokumen.hash_isi())),
        ("ringkasan", ringkasan(&dokumen.data)),
        ("sumber", teks(format!("draf lokal \"{}\"", nama.trim()))),
        (
            "sumber_en",
            teks(format!("local draft \"{}\"", nama.trim())),
        ),
    ])))
}

pub fn daftar_draf(folder: &Path) -> String {
    let mut nama: Vec<String> = Vec::new();
    if let Ok(entri) = std::fs::read_dir(folder) {
        for e in entri.flatten() {
            let jalur = e.path();
            if jalur.extension().is_some_and(|x| x == "json") {
                if let Some(stem) = jalur.file_stem().and_then(|s| s.to_str()) {
                    nama.push(stem.to_string());
                }
            }
        }
    }
    nama.sort();
    json::serialisasi(&objek(vec![("draf", daftar_teks(&nama))]))
}

// --- Profil server (validasi bentuk saja, tanpa jaringan) --------------
//
// Setup aman menurut desain: hanya HTTPS, tanpa kredensial tertanam di
// URL, alamat lokal/privat diberi peringatan tegas, dan identitas
// layanan wajib dikonfirmasi pengguna sebelum kata sandi/token apa pun
// dikirim. Prototipe ini tidak membuka koneksi: ia hanya menilai
// alamat dan menghitung sidik konfigurasi dari alamat ternormalisasi
// agar layar konfirmasi dapat diuji. Verifikasi identitas layanan dan
// versi API yang sesungguhnya adalah pekerjaan backend referensi.
// EN: Server profile (shape validation only, no network): HTTPS only, no embedded URL credentials, explicit warnings for local/private addresses, and service identity must be confirmed before any password/token is sent. The prototype only assesses the address and computes a configuration fingerprint for the confirmation screen.

#[derive(Debug, PartialEq, Eq)]
pub struct PenilaianAlamat {
    pub diterima: bool,
    pub ternormalisasi: String,
    pub host: String,
    pub peringatan: Vec<String>,
    pub galat: Vec<String>,
    pub sidik: String,
}

fn host_privat_atau_lokal(host: &str) -> Option<&'static str> {
    let h = host
        .trim_matches(|c| c == '[' || c == ']')
        .to_ascii_lowercase();
    if h == "localhost" || h.ends_with(".localhost") || h.ends_with(".local") {
        return Some("nama lokal (localhost/.local)");
    }
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                if v4.is_loopback() {
                    Some("alamat loopback")
                } else if v4.is_private() {
                    Some("alamat privat IPv4")
                } else if v4.is_link_local() {
                    Some("alamat link-local")
                } else if v4.is_unspecified() || v4.is_broadcast() {
                    Some("alamat khusus IPv4")
                } else {
                    None
                }
            }
            std::net::IpAddr::V6(v6) => {
                if v6.is_loopback() {
                    Some("alamat loopback IPv6")
                } else if v6.is_unspecified() {
                    Some("alamat khusus IPv6")
                } else if (v6.segments()[0] & 0xfe00) == 0xfc00 {
                    Some("alamat privat IPv6 (unique local)")
                } else if (v6.segments()[0] & 0xffc0) == 0xfe80 {
                    Some("alamat link-local IPv6")
                } else {
                    None
                }
            }
        };
    }
    None
}

pub fn nilai_alamat_server(alamat: &str) -> PenilaianAlamat {
    let mut galat: Vec<String> = Vec::new();
    let mut peringatan: Vec<String> = Vec::new();
    let mentah = alamat.trim();

    let Some((skema, sisa)) = mentah.split_once("://") else {
        return PenilaianAlamat {
            diterima: false,
            ternormalisasi: String::new(),
            host: String::new(),
            peringatan,
            galat: vec!["alamat harus diawali https://".into()],
            sidik: String::new(),
        };
    };
    if !skema.eq_ignore_ascii_case("https") {
        galat.push(format!(
            "skema \"{skema}\" ditolak: hanya https yang diterima"
        ));
    }
    if sisa.contains(char::is_whitespace) {
        galat.push("alamat tidak boleh memuat spasi".into());
    }
    let (otoritas, jalur) = match sisa.find(['/', '?', '#']) {
        Some(i) => (&sisa[..i], &sisa[i..]),
        None => (sisa, ""),
    };
    if otoritas.contains('@') {
        galat.push(
            "kredensial tertanam di URL (pengguna@host) ditolak; masuk lewat layar login".into(),
        );
    }
    if jalur.contains('?') || jalur.contains('#') {
        galat.push("alamat layanan tidak boleh memuat query atau fragmen".into());
    }
    // Pisahkan host dan port, hormati IPv6 dalam kurung siku.
    // EN: Split host and port, respecting bracketed IPv6.
    let (host, port) = if let Some(akhir) = otoritas.strip_prefix('[').and_then(|s| s.find(']')) {
        let host = &otoritas[..akhir + 2];
        let port = otoritas[akhir + 2..].strip_prefix(':');
        (host.to_string(), port.map(|p| p.to_string()))
    } else if let Some((h, p)) = otoritas.rsplit_once(':') {
        (h.to_string(), Some(p.to_string()))
    } else {
        (otoritas.to_string(), None)
    };
    if host.is_empty() {
        galat.push("host kosong".into());
    }
    if let Some(p) = &port {
        match p.parse::<u32>() {
            Ok(n) if (1..=65535).contains(&n) => {}
            _ => galat.push(format!("port tidak sah: {p}")),
        }
    }
    if let Some(jenis) = host_privat_atau_lokal(&host) {
        peringatan.push(format!(
            "host adalah {jenis}: hanya lanjutkan bila ini memang server Anda sendiri di jaringan ini; kredensial dapat bocor ke perangkat lain bila salah alamat"
        ));
    }
    let jalur_bersih = jalur.trim_end_matches('/');
    let ternormalisasi = if galat.is_empty() {
        format!("https://{}{}", otoritas.to_ascii_lowercase(), jalur_bersih)
    } else {
        String::new()
    };
    let sidik = if ternormalisasi.is_empty() {
        String::new()
    } else {
        sha256_hex(ternormalisasi.as_bytes())[..16].to_string()
    };
    PenilaianAlamat {
        diterima: galat.is_empty(),
        ternormalisasi,
        host,
        peringatan,
        galat,
        sidik,
    }
}

pub fn periksa_alamat_server(alamat: &str) -> String {
    let p = nilai_alamat_server(alamat);
    json::serialisasi(&objek(vec![
        ("diterima", Nilai::Bool(p.diterima)),
        ("ternormalisasi", teks(p.ternormalisasi)),
        ("host", teks(p.host)),
        ("peringatan", daftar_teks(&p.peringatan)),
        ("galat", daftar_teks(&p.galat)),
        ("sidik_konfigurasi", teks(p.sidik)),
        (
            "catatan",
            teks(
                "prototipe tidak membuka koneksi: identitas layanan dan versi API belum diverifikasi; jangan masukkan kata sandi sebelum layar konfirmasi identitas pada backend nyata",
            ),
        ),
        (
            "catatan_en",
            teks(
                "the prototype opens no connection: the service identity and API version are not verified yet; do not enter a password before the identity confirmation screen in the real backend",
            ),
        ),
    ]))
}

/// Potret progres sebagai teks JSON untuk event antarmuka. Fase
/// bernama jujur ("mencari" selama pencarian berjalan); antarmuka
/// tidak mengubah kedalaman menjadi persen selesai.
/// EN: Progress snapshot as JSON text for interface events; the phase is honestly named and depth is never turned into a completion percentage.
pub fn progres_ke_json(p: &ProgresSolver) -> String {
    json::serialisasi(&objek(vec![
        ("fase", teks("mencari")),
        ("node", angka(p.node)),
        ("backtrack", angka(p.backtrack)),
        ("total_unit", angka(p.total_unit as u64)),
        ("kedalaman", angka(p.kedalaman as u64)),
        ("terdalam", angka(p.terdalam as u64)),
        ("berlalu_ms", angka(p.berlalu.as_millis() as u64)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data_dummy_json() -> String {
        json::serialisasi(&json::data_ke_json(&contoh::dummy()))
    }

    #[test]
    fn dummy_dan_solver_berhasil_tervalidasi() {
        let dummy = muat_dummy();
        assert!(dummy.contains("\"sumber\""));
        assert!(dummy.contains("\"sumber_en\""));
        let hasil = selesaikan(&data_dummy_json(), 10, TokenBatal::baru(), |_| true).unwrap();
        let nilai = json::parse(&hasil).unwrap();
        assert_eq!(
            nilai
                .get("hasil")
                .and_then(|h| h.get("status"))
                .and_then(|s| s.teks()),
            Some("berhasil")
        );
        assert_eq!(
            nilai.get("validator").and_then(|v| v.get("sah")),
            Some(&Nilai::Bool(true))
        );
        assert_eq!(
            nilai.get("validator").and_then(|v| v.get("lengkap")),
            Some(&Nilai::Bool(true))
        );
    }

    #[test]
    fn pembatalan_menghasilkan_parsial_berlabel() {
        // Token dibatalkan sebelum mulai: status harus dibatalkan dan
        // penempatan berlabel parsial, bukan jadwal jadi.
        // EN: Token cancelled before starting: status must be cancelled and placements labelled partial, not a finished timetable.
        let token = TokenBatal::baru();
        token.batalkan();
        let hasil = selesaikan(&data_dummy_json(), 10, token, |_| true).unwrap();
        let nilai = json::parse(&hasil).unwrap();
        let h = nilai.get("hasil").unwrap();
        assert_eq!(h.get("status").and_then(|s| s.teks()), Some("dibatalkan"));
        assert_eq!(h.get("penempatan_parsial"), Some(&Nilai::Bool(true)));
    }

    #[test]
    fn benchmark_kecil_dan_menengah() {
        for ukuran in ["kecil", "menengah"] {
            let teks = benchmark_satu(ukuran, 725).unwrap();
            let nilai = json::parse(&teks).unwrap();
            assert_eq!(nilai.get("status").and_then(|s| s.teks()), Some("berhasil"));
            assert_eq!(nilai.get("validator_sah"), Some(&Nilai::Bool(true)));
        }
        assert!(benchmark_satu("raksasa", 725).is_err());
    }

    #[test]
    fn impor_dry_run_diff_dan_ekspor_round_trip() {
        let sekarang = data_dummy_json();
        let csv_teks = ekspor_teks("csv", &sekarang).unwrap();
        let kering = impor_dry_run("csv", &csv_teks, &sekarang).unwrap();
        let nilai = json::parse(&kering).unwrap();
        assert_eq!(
            nilai.get("diff").and_then(|d| d.larik()).map(|d| d.len()),
            Some(0),
            "round-trip CSV tidak boleh menghasilkan diff"
        );
        // Ubah satu nama guru: diff harus menyebutnya, tanpa menerapkan.
        // EN: Change one teacher name: the diff must name it, without applying.
        let diubah = sekarang.replacen("Guru Matematika", "Guru Matematika Cadangan", 1);
        let kering2 = impor_dry_run("json", &diubah, &sekarang).unwrap();
        let nilai2 = json::parse(&kering2).unwrap();
        let diff = nilai2.get("diff").and_then(|d| d.larik()).unwrap();
        assert_eq!(diff.len(), 1);
        assert!(diff[0].teks().unwrap().contains("guru"));
        assert!(impor_dry_run("json", "{ rusak", &sekarang).is_err());
        assert!(ekspor_teks("xlsx", &sekarang).is_err());
    }

    #[test]
    fn draf_simpan_muat_dan_nama_aman() {
        let folder = std::env::temp_dir().join(format!("725bells-draf-uji-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let isi = data_dummy_json();
        simpan_draf(&folder, "draf contoh", &isi).unwrap();
        let dimuat = muat_draf(&folder, "draf contoh").unwrap();
        assert!(dimuat.contains("draf lokal"));
        let daftar = daftar_draf(&folder);
        assert!(daftar.contains("draf contoh"));
        // Nama yang mencoba keluar folder ditolak.
        // EN: Names trying to escape the folder are rejected.
        assert!(simpan_draf(&folder, "../jahat", &isi).is_err());
        assert!(muat_draf(&folder, "../../etc/passwd").is_err());
        assert!(simpan_draf(&folder, "rusak", "{ bukan json").is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn draf_dokumen_penempatan_ikut_tersimpan_dan_termuaat() {
        let folder =
            std::env::temp_dir().join(format!("725bells-draf-dokumen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        // Susun jadwal, pindah manual satu kartu, simpan sebagai draf.
        // EN: Build a timetable, move one card manually, save as a draft.
        let hasil_teks = selesaikan(&data_dummy_json(), 10, TokenBatal::baru(), |_| true).unwrap();
        let hasil = json::parse(&hasil_teks).unwrap();
        let penempatan = hasil
            .get("hasil")
            .and_then(|h| h.get("penempatan"))
            .cloned()
            .unwrap();
        let mut dokumen = Dokumen::baru(contoh::dummy());
        dokumen.penempatan = penempatan
            .larik()
            .unwrap()
            .iter()
            .map(|p| json::penempatan_dari_json(p).unwrap())
            .collect();
        dokumen.revisi = 7;
        let jumlah = dokumen.penempatan.len();
        assert!(jumlah > 0);
        let hash = dokumen.hash_isi();
        simpan_draf(&folder, "dengan penempatan", &dokumen.ke_teks()).unwrap();

        let dimuat = json::parse(&muat_draf(&folder, "dengan penempatan").unwrap()).unwrap();
        assert_eq!(
            dimuat
                .get("penempatan")
                .and_then(|p| p.larik())
                .map(|p| p.len()),
            Some(jumlah),
            "penempatan hasil solver wajib ikut termuat dari draf"
        );
        assert_eq!(dimuat.get("revisi"), Some(&Nilai::Angka(7.0)));
        assert_eq!(dimuat.get("hash").and_then(|h| h.teks()), Some(hash.as_str()));

        // Ekspor dokumen dan validasi dokumen atas isi yang sama.
        // EN: Document export and document validation over the same content.
        let ekspor = ekspor_teks("dokumen", &dokumen.ke_teks()).unwrap();
        assert_eq!(Dokumen::dari_teks(&ekspor).unwrap().hash_isi(), hash);
        let validasi = json::parse(&validasi_dokumen(&dokumen.ke_teks()).unwrap()).unwrap();
        assert_eq!(validasi.get("sah"), Some(&Nilai::Bool(true)));
        assert_eq!(validasi.get("lengkap"), Some(&Nilai::Bool(true)));

        // Impor dokumen: penempatan baru terbawa untuk konfirmasi.
        // EN: Document import: new placements are carried for confirmation.
        let kering = impor_dry_run("json", &dokumen.ke_teks(), &data_dummy_json()).unwrap();
        let kering = json::parse(&kering).unwrap();
        assert_eq!(
            kering
                .get("penempatan_baru")
                .and_then(|p| p.larik())
                .map(|p| p.len()),
            Some(jumlah)
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn solver_menghormati_kunci_dan_ekspor_matriks() {
        // Susun, kunci satu kartu, susun ulang dari dokumen: posisi
        // terkunci wajib dipertahankan persis.
        // EN: Build, lock one card, rebuild from the document: the locked position must be kept exactly.
        let hasil = json::parse(
            &selesaikan(&data_dummy_json(), 10, TokenBatal::baru(), |_| true).unwrap(),
        )
        .unwrap();
        let mut dokumen = Dokumen::baru(contoh::dummy());
        dokumen.penempatan = hasil
            .get("hasil")
            .and_then(|h| h.get("penempatan"))
            .and_then(|p| p.larik())
            .unwrap()
            .iter()
            .map(|p| json::penempatan_dari_json(p).unwrap())
            .collect();
        let terkunci = dokumen.penempatan[0].clone();
        dokumen.kunci = vec![bells725_core::dokumen::kunci_unit(&terkunci)];
        let hasil2 = json::parse(
            &selesaikan(&dokumen.ke_teks(), 10, TokenBatal::baru(), |_| true).unwrap(),
        )
        .unwrap();
        let penempatan2: Vec<_> = hasil2
            .get("hasil")
            .and_then(|h| h.get("penempatan"))
            .and_then(|p| p.larik())
            .unwrap()
            .iter()
            .map(|p| json::penempatan_dari_json(p).unwrap())
            .collect();
        assert!(penempatan2.contains(&terkunci));
        assert!(hasil2.get("kelayakan").is_some());
        // Ekspor matriks: kepala hari + baris urutan.
        // EN: Matrix export: day header plus order rows.
        let matriks = ekspor_teks("csv-matriks", &dokumen.ke_teks()).unwrap();
        assert!(matriks.starts_with("urutan,mulai,selesai,jenis,Senin,"));
        assert!(matriks.lines().count() > 5);
        // Impor dokumen membawa kunci untuk konfirmasi manusia.
        // EN: Document import carries locks for human confirmation.
        let kering = json::parse(
            &impor_dry_run("json", &dokumen.ke_teks(), &data_dummy_json()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            kering.get("kunci_baru").and_then(|k| k.larik()).map(|k| k.len()),
            Some(1)
        );
    }

    #[test]
    fn alamat_server_https_dan_peringatan_privat() {
        let publik = nilai_alamat_server("https://jadwal.contoh.org/");
        assert!(publik.diterima, "{:?}", publik.galat);
        assert_eq!(publik.ternormalisasi, "https://jadwal.contoh.org");
        assert!(publik.peringatan.is_empty());
        assert_eq!(publik.sidik.len(), 16);

        let http = nilai_alamat_server("http://jadwal.contoh.org");
        assert!(!http.diterima);

        let kredensial = nilai_alamat_server("https://pengguna:sandi@jadwal.contoh.org");
        assert!(!kredensial.diterima);

        for lokal in [
            "https://localhost:8443",
            "https://192.168.1.10",
            "https://10.0.0.5/jadwal",
            "https://[::1]",
            "https://server.local",
        ] {
            let p = nilai_alamat_server(lokal);
            assert!(p.diterima, "{lokal}: {:?}", p.galat);
            assert!(!p.peringatan.is_empty(), "{lokal} wajib diperingatkan");
        }

        assert!(!nilai_alamat_server("jadwal.contoh.org").diterima);
        assert!(!nilai_alamat_server("https://jadwal.contoh.org:99999").diterima);
        assert!(!nilai_alamat_server("https://jadwal.contoh.org?token=x").diterima);
    }
}
