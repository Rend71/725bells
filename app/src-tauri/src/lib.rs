//! Kulit Tauri prototipe 725Bells.
//!
//! Berkas ini hanya membungkus `layanan` menjadi perintah Tauri dan
//! mengelola keadaan pembatalan solver. Seluruh logika jadwal hidup di
//! `bells725-core`; tidak ada jaringan, login, atau token nyata di
//! prototipe ini. Build publik steril: tanpa alamat server, identitas
//! organisasi, atau data pengguna tertanam.
//! EN: 725Bells Tauri prototype shell: wraps the service as Tauri commands and manages solver cancellation state. All scheduling logic lives in bells725-core; no network, sign-in, or real tokens, and the public build embeds no server address, organisation identity, or user data.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod layanan;

use bells725_core::solver::TokenBatal;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

/// Token pembatalan solver yang sedang berjalan, bila ada.
/// EN: Cancellation token of the running solver, if any.
#[derive(Default)]
struct KeadaanSolver {
    token: Mutex<Option<TokenBatal>>,
}

fn folder_draf(app: &AppHandle) -> Result<PathBuf, String> {
    let dasar = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("folder data aplikasi tidak tersedia: {e}"))?;
    Ok(dasar.join("draf"))
}

#[tauri::command]
fn info_aplikasi() -> String {
    format!(
        "{{\"nama\":\"725Bells\",\"versi\":\"{}\",\"prototipe\":true,\"jaringan\":false}}",
        env!("CARGO_PKG_VERSION")
    )
}

#[tauri::command]
fn muat_dummy() -> String {
    layanan::muat_dummy()
}

/// Solver berjalan di utas pekerja agar antarmuka tetap responsif;
/// progres dikirim sebagai event `progres-solver`.
/// EN: The solver runs on a worker thread so the interface stays responsive; progress is sent as progres-solver events.
#[tauri::command]
async fn selesaikan(
    app: AppHandle,
    keadaan: State<'_, KeadaanSolver>,
    data_json: String,
    batas_waktu_detik: u64,
) -> Result<String, String> {
    let token = TokenBatal::baru();
    {
        let mut simpan = keadaan
            .token
            .lock()
            .map_err(|_| "keadaan solver terkunci")?;
        if simpan.is_some() {
            return Err("solver sedang berjalan; batalkan dulu sebelum menjalankan lagi".into());
        }
        *simpan = Some(token.clone());
    }
    let hasil = tauri::async_runtime::spawn_blocking(move || {
        layanan::selesaikan(&data_json, batas_waktu_detik, token, |progres| {
            let _ = app.emit("progres-solver", layanan::progres_ke_json(progres));
            true
        })
    })
    .await
    .map_err(|e| format!("utas solver gagal: {e}"))?;
    if let Ok(mut simpan) = keadaan.token.lock() {
        *simpan = None;
    }
    hasil
}

#[tauri::command]
fn batalkan_solver(keadaan: State<'_, KeadaanSolver>) -> bool {
    if let Ok(simpan) = keadaan.token.lock() {
        if let Some(token) = simpan.as_ref() {
            token.batalkan();
            return true;
        }
    }
    false
}

#[tauri::command]
async fn benchmark(ukuran: String, seed: u64) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || layanan::benchmark_satu(&ukuran, seed))
        .await
        .map_err(|e| format!("utas benchmark gagal: {e}"))?
}

#[tauri::command]
fn validasi_teks(format: String, isi: String) -> Result<String, String> {
    layanan::validasi_teks(&format, &isi)
}

#[tauri::command]
fn impor_dry_run(
    format: String,
    isi: String,
    data_json_sekarang: String,
) -> Result<String, String> {
    layanan::impor_dry_run(&format, &isi, &data_json_sekarang)
}

#[tauri::command]
fn ekspor_teks(format: String, data_json: String) -> Result<String, String> {
    layanan::ekspor_teks(&format, &data_json)
}

#[tauri::command]
fn validasi_dokumen(data_json: String) -> Result<String, String> {
    layanan::validasi_dokumen(&data_json)
}

#[tauri::command]
fn simpan_draf(app: AppHandle, nama: String, data_json: String) -> Result<String, String> {
    layanan::simpan_draf(&folder_draf(&app)?, &nama, &data_json)
}

#[tauri::command]
fn muat_draf(app: AppHandle, nama: String) -> Result<String, String> {
    layanan::muat_draf(&folder_draf(&app)?, &nama)
}

#[tauri::command]
fn daftar_draf(app: AppHandle) -> Result<String, String> {
    Ok(layanan::daftar_draf(&folder_draf(&app)?))
}

#[tauri::command]
fn periksa_alamat_server(alamat: String) -> String {
    layanan::periksa_alamat_server(&alamat)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(KeadaanSolver::default())
        .invoke_handler(tauri::generate_handler![
            info_aplikasi,
            muat_dummy,
            selesaikan,
            batalkan_solver,
            benchmark,
            validasi_teks,
            impor_dry_run,
            ekspor_teks,
            validasi_dokumen,
            simpan_draf,
            muat_draf,
            daftar_draf,
            periksa_alamat_server
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan aplikasi 725Bells / could not start the 725Bells app");
}
