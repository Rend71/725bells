//! CLI `725bells`: demo, validasi, solve, konversi JSON/CSV, hash versi,
//! diff dry-run, dan perencana sinkronisasi (tanpa jaringan/kredensial).

use bells725_core::benchmark::jalankan_semua;
use bells725_core::contoh::dummy;
use bells725_core::csv::{data_dari_csv, data_ke_csv, penempatan_ke_csv};
use bells725_core::generator::UkuranKasus;
use bells725_core::hash::sha256_hex;
use bells725_core::json::{data_dari_json, data_ke_json, hasil_ke_json, parse, serialisasi};
use bells725_core::model::Data;
use bells725_core::sinkron::{rencanakan, ringkas_diff, VersiDokumen};
use bells725_core::solver::{selesaikan, Hasil, KonfigurasiSolver, StatusHasil};
use bells725_core::validasi::{ada_galat, validasi, Tingkat};
use std::process::ExitCode;

const BANTUAN: &str = "\
725Bells — fondasi penjadwalan pelajaran (clean-room, data dummy generik)

Pemakaian:
  725bells demo [--json|--csv]          selesaikan contoh dummy bawaan
  725bells contoh-json                  cetak contoh dummy sebagai JSON
  725bells contoh-csv                   cetak contoh dummy sebagai CSV ber-seksi
  725bells validasi <berkas.json|.csv>  periksa struktur data
  725bells solve <berkas> [--keluar hasil.json] [--csv hasil.csv]
                        [--batas-node N] [--batas-waktu-detik N]
  725bells benchmark [--seed N] [--ukuran kecil|menengah|besar|sangat_terkendala|mustahil]
                        jalankan suite benchmark dummy deterministik
  725bells konversi <masuk> <keluar>    JSON <-> CSV menurut ekstensi
  725bells hash <berkas>                hash SHA-256 isi berkas (versi dokumen)
  725bells diff <lama> <baru>           ringkasan perbedaan data (dry-run)
  725bells sinkron-rencana --lokal HASH --jauh HASH [--basis HASH]
                                      rencana sinkronisasi tiga arah,
                                      tanpa jaringan dan tanpa kredensial

Kode keluar: 0 berhasil, 1 data tidak valid / jadwal gagal, 2 galat pemakaian/IO.
";

fn baca_data(path: &str) -> Result<Data, String> {
    let ukuran = std::fs::metadata(path)
        .map_err(|e| format!("membaca {path}: {e}"))?
        .len();
    if ukuran > 10 * 1024 * 1024 {
        return Err(format!("{path}: berkas melebihi batas 10 MiB"));
    }
    let isi = std::fs::read_to_string(path).map_err(|e| format!("membaca {path}: {e}"))?;
    if path.ends_with(".json") {
        data_dari_json(&parse(&isi)?)
    } else if path.ends_with(".csv") {
        data_dari_csv(&isi)
    } else {
        Err(format!("{path}: ekstensi harus .json atau .csv"))
    }
}

fn cetak_hasil(data: &Data, hasil: &Hasil) {
    let status = hasil.status.as_str();
    println!(
        "Status: {status} | sesi: {} | node: {} | backtrack: {} | bobot lunak: {}",
        hasil.penempatan.len(),
        hasil.node,
        hasil.backtrack,
        hasil.total_bobot_lunak
    );
    for masalah in &hasil.masalah_validasi {
        let tingkat = match masalah.tingkat {
            Tingkat::Galat => "galat",
            Tingkat::Peringatan => "peringatan",
        };
        println!("[{tingkat}] {}", masalah.pesan);
    }
    if hasil.status != StatusHasil::Berhasil {
        println!("Penempatan parsial terdalam (diagnosis, bukan jadwal jadi):");
    }
    for p in &hasil.penempatan {
        let nama_hari = data
            .hari
            .iter()
            .find(|h| h.id == p.hari_id)
            .map(|h| h.nama.as_str())
            .unwrap_or(&p.hari_id);
        println!(
            "{nama_hari:<7} {:<18} {:<9} {:<5} guru={:<9} peserta={:<14} ruang={}",
            p.slot_ids.join("+"),
            p.alokasi_id,
            p.mapel_id,
            p.guru_ids.join("+"),
            p.peserta.join("+"),
            p.ruang_id.as_deref().unwrap_or("-"),
        );
    }
    if !hasil.pelanggaran_lunak.is_empty() {
        println!("Pelanggaran aturan lunak:");
        for p in &hasil.pelanggaran_lunak {
            println!("  [{} bobot {}] {}", p.aturan_id, p.bobot, p.pesan);
        }
    }
    for alasan in &hasil.alasan_gagal {
        println!("Alasan gagal: {alasan}");
    }
}

fn argumen_nilai(args: &[String], nama: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == nama).map(|w| w[1].clone())
}

fn jalankan(args: &[String]) -> Result<u8, String> {
    let Some(perintah) = args.first().map(|s| s.as_str()) else {
        print!("{BANTUAN}");
        return Ok(2);
    };
    match perintah {
        "--help" | "-h" | "help" => {
            print!("{BANTUAN}");
            Ok(0)
        }
        "demo" => {
            let data = dummy();
            let hasil = selesaikan(&data, &KonfigurasiSolver::default());
            if args.iter().any(|a| a == "--json") {
                print!("{}", serialisasi(&hasil_ke_json(&hasil)));
            } else if args.iter().any(|a| a == "--csv") {
                print!("{}", penempatan_ke_csv(&hasil.penempatan));
            } else {
                cetak_hasil(&data, &hasil);
            }
            Ok(if hasil.status == StatusHasil::Berhasil {
                0
            } else {
                1
            })
        }
        "contoh-json" => {
            print!("{}", serialisasi(&data_ke_json(&dummy())));
            Ok(0)
        }
        "contoh-csv" => {
            print!("{}", data_ke_csv(&dummy()));
            Ok(0)
        }
        "validasi" => {
            let path = args.get(1).ok_or("validasi butuh <berkas>")?;
            let data = baca_data(path)?;
            let masalah = validasi(&data);
            if masalah.is_empty() {
                println!("{path}: valid, tanpa masalah");
            }
            for m in &masalah {
                let tingkat = match m.tingkat {
                    Tingkat::Galat => "galat",
                    Tingkat::Peringatan => "peringatan",
                };
                println!("[{tingkat}] {}", m.pesan);
            }
            Ok(if ada_galat(&masalah) { 1 } else { 0 })
        }
        "solve" => {
            let path = args.get(1).ok_or("solve butuh <berkas>")?;
            let data = baca_data(path)?;
            let batas_node = match argumen_nilai(args, "--batas-node") {
                Some(n) => n
                    .parse::<u64>()
                    .map_err(|_| "--batas-node harus bilangan")?,
                None => KonfigurasiSolver::default().batas_node,
            };
            let batas_waktu = match argumen_nilai(args, "--batas-waktu-detik") {
                Some(n) => Some(std::time::Duration::from_secs(
                    n.parse::<u64>()
                        .map_err(|_| "--batas-waktu-detik harus bilangan")?,
                )),
                None => None,
            };
            let hasil = selesaikan(
                &data,
                &KonfigurasiSolver {
                    batas_node,
                    batas_waktu,
                    ..KonfigurasiSolver::default()
                },
            );
            cetak_hasil(&data, &hasil);
            if let Some(keluar) = argumen_nilai(args, "--keluar") {
                std::fs::write(&keluar, serialisasi(&hasil_ke_json(&hasil)))
                    .map_err(|e| format!("menulis {keluar}: {e}"))?;
                println!("Hasil JSON ditulis ke {keluar}");
            }
            if let Some(keluar) = argumen_nilai(args, "--csv") {
                std::fs::write(&keluar, penempatan_ke_csv(&hasil.penempatan))
                    .map_err(|e| format!("menulis {keluar}: {e}"))?;
                println!("Hasil CSV ditulis ke {keluar}");
            }
            Ok(if hasil.status == StatusHasil::Berhasil {
                0
            } else {
                1
            })
        }
        "benchmark" => {
            let seed = match argumen_nilai(args, "--seed") {
                Some(n) => n.parse::<u64>().map_err(|_| "--seed harus bilangan")?,
                None => 725,
            };
            let baris = match argumen_nilai(args, "--ukuran") {
                Some(nama) => {
                    let ukuran = UkuranKasus::parse(&nama)
                        .ok_or_else(|| format!("ukuran '{nama}' tidak dikenal"))?;
                    vec![bells725_core::benchmark::jalankan(ukuran, seed)]
                }
                None => jalankan_semua(seed),
            };
            println!(
                "{:<18} {:>6} {:>6} {:>8} {:>6} {:>7} {:<16} {:>9} {:>10} {:>6} {:>10} {:<9}",
                "ukuran",
                "rombel",
                "guru",
                "alokasi",
                "unit",
                "totalJP",
                "status",
                "node",
                "backtrack",
                "bobot",
                "waktu_ms",
                "validator"
            );
            let mut semua_sah = true;
            for b in &baris {
                // Validator menilai penempatan apa adanya: hasil parsial
                // yang konsisten tetap sah sebagai diagnosis, tetapi
                // statusnya menunjukkan belum jadi jadwal.
                let validator = if b.validator_sah {
                    if b.validator_lengkap {
                        "sah+lengkap"
                    } else {
                        "sah-parsial"
                    }
                } else {
                    semua_sah = false;
                    "GAGAL"
                };
                println!(
                    "{:<18} {:>6} {:>6} {:>8} {:>6} {:>7} {:<16} {:>9} {:>10} {:>6} {:>10.1} {:<9}",
                    b.ukuran.as_str(),
                    b.rombel,
                    b.guru,
                    b.alokasi,
                    b.unit,
                    b.total_jp,
                    b.status.as_str(),
                    b.node,
                    b.backtrack,
                    b.bobot_lunak,
                    b.waktu.as_secs_f64() * 1000.0,
                    validator
                );
                for masalah in &b.masalah_validator {
                    println!("  validator: {masalah}");
                }
            }
            println!("seed: {seed} (data dummy generik, deterministik)");
            Ok(if semua_sah { 0 } else { 1 })
        }
        "konversi" => {
            let masuk = args.get(1).ok_or("konversi butuh <masuk> <keluar>")?;
            let keluar = args.get(2).ok_or("konversi butuh <masuk> <keluar>")?;
            let data = baca_data(masuk)?;
            let isi = if keluar.ends_with(".json") {
                serialisasi(&data_ke_json(&data))
            } else if keluar.ends_with(".csv") {
                data_ke_csv(&data)
            } else {
                return Err(format!("{keluar}: ekstensi harus .json atau .csv"));
            };
            std::fs::write(keluar, isi).map_err(|e| format!("menulis {keluar}: {e}"))?;
            println!("{masuk} -> {keluar}");
            Ok(0)
        }
        "hash" => {
            let path = args.get(1).ok_or("hash butuh <berkas>")?;
            let isi = std::fs::read(path).map_err(|e| format!("membaca {path}: {e}"))?;
            println!("{}", sha256_hex(&isi));
            Ok(0)
        }
        "diff" => {
            let lama = baca_data(args.get(1).ok_or("diff butuh <lama> <baru>")?)?;
            let baru = baca_data(args.get(2).ok_or("diff butuh <lama> <baru>")?)?;
            let diff = ringkas_diff(&lama, &baru);
            if diff.is_empty() {
                println!("tidak ada perbedaan");
            }
            for baris in diff {
                println!("{baris}");
            }
            Ok(0)
        }
        "sinkron-rencana" => {
            let lokal = argumen_nilai(args, "--lokal").ok_or("butuh --lokal HASH")?;
            let jauh = argumen_nilai(args, "--jauh").ok_or("butuh --jauh HASH")?;
            let basis = argumen_nilai(args, "--basis").map(|h| VersiDokumen::dari_hash(&h));
            let keputusan = rencanakan(
                &VersiDokumen::dari_hash(&lokal),
                &VersiDokumen::dari_hash(&jauh),
                basis.as_ref(),
            );
            println!("rencana: {:?}", keputusan.rencana);
            println!("alasan: {}", keputusan.alasan);
            println!(
                "butuh_konfirmasi: {}",
                if keputusan.butuh_konfirmasi {
                    "ya"
                } else {
                    "tidak"
                }
            );
            Ok(0)
        }
        lain => Err(format!("perintah '{lain}' tidak dikenal; lihat --help")),
    }
}

fn main() -> ExitCode {
    // Pipa tertutup (mis. `725bells demo | head`) harus mengakhiri proses
    // dengan tenang, bukan panic broken-pipe dari println!.
    #[cfg(unix)]
    unsafe {
        extern "C" {
            fn signal(signum: i32, handler: usize) -> usize;
        }
        signal(13, 0); // SIGPIPE -> SIG_DFL
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match jalankan(&args) {
        Ok(kode) => ExitCode::from(kode),
        Err(pesan) => {
            eprintln!("galat: {pesan}");
            ExitCode::from(2)
        }
    }
}
