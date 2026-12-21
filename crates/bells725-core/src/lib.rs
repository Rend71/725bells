//! Inti penjadwalan pelajaran: model, validasi, solver deterministik,
//! impor/ekspor JSON dan CSV, serta rencana sinkronisasi yang aman.
//!
//! Implementasi clean-room dari kebutuhan generik penjadwalan sekolah.
//! Tanpa dependensi eksternal; hanya pustaka standar Rust.

pub mod benchmark;
pub mod contoh;
pub mod dokumen;
pub mod csv;
pub mod generator;
pub mod hash;
pub mod json;
pub mod kelayakan;
pub mod model;
pub mod pemeriksa;
pub mod sinkron;
pub mod solver;
pub mod validasi;
