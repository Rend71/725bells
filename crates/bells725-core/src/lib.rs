//! Lesson-timetabling core: model, validation, a deterministic solver,
//! JSON and CSV import/export, and safe synchronization planning.
//!
//! A clean-room implementation of generic school-timetabling needs.
//! No external dependencies; Rust standard library only.
//!
//! ID: Inti penjadwalan pelajaran — model, validasi, solver
//! deterministik, impor/ekspor JSON/CSV, rencana sinkronisasi aman.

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
