use std::process::Command;

fn bells725(args: &[&str]) -> (bool, String) {
    let keluaran = Command::new(env!("CARGO_BIN_EXE_725bells"))
        .args(args)
        .output()
        .expect("menjalankan biner 725bells");
    (
        keluaran.status.success(),
        String::from_utf8_lossy(&keluaran.stdout).to_string(),
    )
}

#[test]
fn demo_berhasil() {
    let (sukses, teks) = bells725(&["demo"]);
    assert!(sukses, "{teks}");
    assert!(teks.contains("Status: berhasil"), "{teks}");
    assert!(teks.contains("A-AGM-A"), "{teks}");
}

#[test]
fn contoh_dan_sinkron_rencana() {
    let (sukses, teks) = bells725(&["contoh-json"]);
    assert!(sukses);
    assert!(teks.contains("\"A-MAT\""));

    let (sukses, teks) = bells725(&[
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
