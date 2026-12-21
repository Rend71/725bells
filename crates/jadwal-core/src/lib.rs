//! Inti penjadwalan pelajaran: model, validasi, solver deterministik,
//! impor/ekspor JSON dan CSV, serta rencana sinkronisasi yang aman.
//!
//! Implementasi clean-room dari kebutuhan generik penjadwalan sekolah.
//! Tanpa dependensi eksternal; hanya pustaka standar Rust.

pub mod hash;
pub mod model;
pub mod solver;
pub mod validasi;
