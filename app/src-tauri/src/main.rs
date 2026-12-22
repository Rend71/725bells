//! Titik masuk desktop 725Bells; logika aplikasi hidup di lib.rs
//! agar target mobile (Android) memakai pintu yang sama.
//! EN: Desktop entry point; the app lives in lib.rs so mobile targets share it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    bells725_app_lib::run();
}
