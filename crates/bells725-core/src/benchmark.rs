//! Solver benchmark suite: run graded dummy cases and record size,
//! nodes, backtracks, status, soft weight, run time, and the verdict
//! of the independent validator. Time is reported, not asserted; what
//! binds is each case's node limit and time limit.
//!
//! ID: Suite benchmark solver atas kasus dummy berjenjang.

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

/// Number of session units after allocations are expanded
/// (separate mode: per participant; combined mode: one unit per
/// session).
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

/// Search limits per size: loose enough to prove cases that really
/// can be solved, firm enough that the benchmark never hangs forever.
pub fn konfigurasi_benchmark(ukuran: UkuranKasus) -> KonfigurasiSolver {
    let (batas_node, detik) = match ukuran {
        UkuranKasus::Kecil => (200_000, 10),
        UkuranKasus::Menengah => (1_000_000, 30),
        UkuranKasus::Besar => (5_000_000, 60),
        UkuranKasus::SangatTerkendala => (5_000_000, 30),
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
            assert!(baris.validator_sah, "validator problems / masalah validator: {:?}", baris.masalah_validator);
            assert!(baris.validator_lengkap);
        }
    }

    #[test]
    fn mustahil_terbukti_gagal() {
        let baris = jalankan(UkuranKasus::Mustahil, 725);
        assert_eq!(baris.status, StatusHasil::Gagal);
        assert!(baris.validator_sah, "validator problems / masalah validator: {:?}", baris.masalah_validator);
        assert!(!baris.validator_lengkap);
    }
}
