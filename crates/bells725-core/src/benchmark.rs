//! Suite benchmark solver: jalankan kasus dummy berjenjang, catat ukuran,
//! node, backtrack, status, bobot lunak, waktu jalan, dan putusan
//! validator independen. Waktu adalah laporan, bukan asersi; yang
//! mengikat adalah batas node dan batas waktu tiap kasus.

use crate::generator::{hasilkan, UkuranKasus};
use crate::model::{Data, ModeAlokasi};
use crate::pemeriksa::periksa_penempatan;
use crate::solver::{selesaikan, KonfigurasiSolver, StatusHasil};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct BarisBenchmark {
    pub ukuran: UkuranKasus,
    pub seed: u64,
    pub rombel: usize,
    pub guru: usize,
    pub alokasi: usize,
    pub unit: usize,
    pub total_jp: u32,
    pub status: StatusHasil,
    pub node: u64,
    pub backtrack: u64,
    pub bobot_lunak: u32,
    pub waktu: Duration,
    pub validator_sah: bool,
    pub validator_lengkap: bool,
    pub masalah_validator: Vec<String>,
}

/// Jumlah unit sesi sesudah alokasi dikembangkan (mode terpisah per
/// peserta, mode gabungan satu unit per sesi).
pub fn jumlah_unit(data: &Data) -> usize {
    data.alokasi
        .iter()
        .map(|a| {
            let sesi = a.panjang_sesi().len();
            match a.mode {
                ModeAlokasi::Gabungan => sesi,
                ModeAlokasi::Terpisah => sesi * a.peserta.len(),
            }
        })
        .sum()
}

/// Batas pencarian tiap ukuran: cukup longgar untuk membuktikan kasus
/// yang memang dapat diselesaikan, cukup tegas agar benchmark tidak
/// menggantung tanpa akhir.
pub fn konfigurasi_benchmark(ukuran: UkuranKasus) -> KonfigurasiSolver {
    let (batas_node, detik) = match ukuran {
        UkuranKasus::Kecil => (200_000, 10),
        UkuranKasus::Menengah => (1_000_000, 30),
        UkuranKasus::Besar => (5_000_000, 120),
        UkuranKasus::SangatTerkendala => (5_000_000, 120),
        UkuranKasus::Mustahil => (1_000_000, 30),
    };
    KonfigurasiSolver {
        batas_node,
        batas_waktu: Some(Duration::from_secs(detik)),
        ..KonfigurasiSolver::default()
    }
}

pub fn jalankan(ukuran: UkuranKasus, seed: u64) -> BarisBenchmark {
    let data = hasilkan(ukuran, seed);
    let unit = jumlah_unit(&data);
    let total_jp: u32 = data
        .alokasi
        .iter()
        .map(|a| {
            a.total_jp
                * match a.mode {
                    ModeAlokasi::Gabungan => 1,
                    ModeAlokasi::Terpisah => a.peserta.len() as u32,
                }
        })
        .sum();
    let mulai = Instant::now();
    let hasil = selesaikan(&data, &konfigurasi_benchmark(ukuran));
    let waktu = mulai.elapsed();
    let laporan = periksa_penempatan(
        &data,
        &hasil.penempatan,
        hasil.status == StatusHasil::Berhasil,
    );
    BarisBenchmark {
        ukuran,
        seed,
        rombel: data.rombel.len(),
        guru: data.guru.len(),
        alokasi: data.alokasi.len(),
        unit,
        total_jp,
        status: hasil.status,
        node: hasil.node,
        backtrack: hasil.backtrack,
        bobot_lunak: hasil.total_bobot_lunak,
        waktu,
        validator_sah: laporan.sah,
        validator_lengkap: laporan.lengkap,
        masalah_validator: laporan.masalah,
    }
}

pub fn jalankan_semua(seed: u64) -> Vec<BarisBenchmark> {
    UkuranKasus::semua()
        .into_iter()
        .map(|ukuran| jalankan(ukuran, seed))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kecil_dan_menengah_berhasil_tervalidasi() {
        for ukuran in [UkuranKasus::Kecil, UkuranKasus::Menengah] {
            let baris = jalankan(ukuran, 725);
            assert_eq!(
                baris.status,
                StatusHasil::Berhasil,
                "{}: node {} backtrack {}",
                ukuran.as_str(),
                baris.node,
                baris.backtrack
            );
            assert!(baris.validator_sah, "{:?}", baris.masalah_validator);
            assert!(baris.validator_lengkap);
        }
    }

    #[test]
    fn mustahil_terbukti_gagal() {
        let baris = jalankan(UkuranKasus::Mustahil, 725);
        assert_eq!(baris.status, StatusHasil::Gagal);
        assert!(baris.validator_sah, "{:?}", baris.masalah_validator);
        assert!(!baris.validator_lengkap);
    }
}
