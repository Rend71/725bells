use std::process::Command;

fn jadwal(args: &[&str]) -> (bool, String) {
    let keluaran = Command::new(env!("CARGO_BIN_EXE_jadwal"))
        .args(args)
        .output()
        .expect("menjalankan biner jadwal");
    (
        keluaran.status.success(),
        String::from_utf8_lossy(&keluaran.stdout).to_string(),
    )
}

#[test]
fn demo_berhasil() {
    let (sukses, teks) = jadwal(&["demo"]);
    assert!(sukses, "{teks}");
    assert!(teks.contains("Status: berhasil"), "{teks}");
    assert!(teks.contains("A-AGM-A"), "{teks}");
}

#[test]
fn contoh_dan_sinkron_rencana() {
    let (sukses, teks) = jadwal(&["contoh-json"]);
    assert!(sukses);
    assert!(teks.contains("\"A-MAT\""));

    let (sukses, teks) = jadwal(&[
        "sinkron-rencana",
        "--lokal",
        "bbb",
        "--jauh",
        "ccc",
        "--basis",
        "aaa",
    ]);
    assert!(sukses);
    assert!(teks.contains("Konflik"), "{teks}");
    assert!(teks.contains("butuh_konfirmasi: ya"), "{teks}");
}
