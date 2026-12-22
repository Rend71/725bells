//! Self-contained CSV. Whole data uses one sectioned file:
//!
//! ```text
//! #hari
//! id,nama,urutan
//! H1,Senin,1
//! #slot
//! id,hari_id,urutan,mulai,selesai,jenis
//! ...
//! ```
//!
//! A list inside one cell is separated by `|`. Rule parameters are
//! written `kunci=nilai;kunci=nilai` (key=value). Cells follow the
//! usual CSV quoting rules (RFC 4180): a cell containing a comma, a
//! quote, or a newline is wrapped in double quotes and inner quotes
//! are doubled. Section and column names stay Indonesian (the file
//! schema); parse errors are bilingual, English first.
//!
//! ID: CSV mandiri ber-seksi; nama seksi/kolom adalah skema berkas.

use crate::model::*;
use std::collections::BTreeMap;

/// Limit on the CSV payload the parser accepts.
pub const BATAS_UKURAN_CSV: usize = 10 * 1024 * 1024;
pub const BATAS_BARIS_CSV: usize = 100_000;
pub const BATAS_KOLOM_CSV: usize = 256;
pub const BATAS_PANJANG_SEL_CSV: usize = 64 * 1024;

/// Parse one CSV table into rows of cells.
pub fn parse_tabel(teks: &str) -> Result<Vec<Vec<String>>, String> {
    if teks.len() > BATAS_UKURAN_CSV {
        return Err(format!(
            "CSV exceeds the size limit of {0} bytes / CSV melebihi batas ukuran {0} byte",
            BATAS_UKURAN_CSV
        ));
    }
    let mut baris: Vec<Vec<String>> = Vec::new();
    let mut sel = String::new();
    let mut kolom: Vec<String> = Vec::new();
    let mut dalam_kutip = false;
    let mut baru_tutup_kutip = false;
    let mut chars = teks.chars().peekable();
    let mut ada_isi = false;
    while let Some(c) = chars.next() {
        ada_isi = true;
        if sel.len() > BATAS_PANJANG_SEL_CSV {
            return Err("invalid CSV: a cell exceeds the length limit / CSV tidak valid: sel melebihi batas panjang".into());
        }
        if kolom.len() > BATAS_KOLOM_CSV {
            return Err(
                "invalid CSV: columns exceed the limit / CSV tidak valid: kolom melebihi batas"
                    .into(),
            );
        }
        if baris.len() > BATAS_BARIS_CSV {
            return Err(
                "invalid CSV: rows exceed the limit / CSV tidak valid: baris melebihi batas".into(),
            );
        }
        if dalam_kutip {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    sel.push('"');
                } else {
                    dalam_kutip = false;
                    baru_tutup_kutip = true;
                }
            } else {
                sel.push(c);
            }
        } else if baru_tutup_kutip {
            // After a closing quote only a comma, newline, or CR may follow.
            match c {
                ',' => {
                    kolom.push(std::mem::take(&mut sel));
                    baru_tutup_kutip = false;
                }
                '\n' => {
                    kolom.push(std::mem::take(&mut sel));
                    baris.push(std::mem::take(&mut kolom));
                    baru_tutup_kutip = false;
                }
                '\r' => {}
                _ => return Err("invalid CSV: character after a closing quote / CSV tidak valid: karakter sesudah kutip penutup".into()),
            }
        } else {
            match c {
                '"' if sel.is_empty() => dalam_kutip = true,
                '"' => return Err("invalid CSV: a quote in the middle of an unquoted cell / CSV tidak valid: kutip di tengah sel tanpa kutip".into()),
                ',' => {
                    kolom.push(std::mem::take(&mut sel));
                }
                '\n' => {
                    kolom.push(std::mem::take(&mut sel));
                    baris.push(std::mem::take(&mut kolom));
                }
                '\r' => {}
                _ => sel.push(c),
            }
        }
    }
    if dalam_kutip {
        return Err(
            "invalid CSV: unterminated quote / CSV tidak valid: kutip tidak tertutup".into(),
        );
    }
    if sel.len() > BATAS_PANJANG_SEL_CSV {
        return Err("invalid CSV: a cell exceeds the length limit / CSV tidak valid: sel melebihi batas panjang".into());
    }
    if ada_isi && (!sel.is_empty() || !kolom.is_empty()) {
        kolom.push(sel);
        baris.push(kolom);
    }
    Ok(baris
        .into_iter()
        .filter(|b| !(b.len() == 1 && b[0].is_empty()))
        .collect())
}

fn escape_sel(sel: &str) -> String {
    if sel.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", sel.replace('"', "\"\""))
    } else {
        sel.to_string()
    }
}

pub fn tulis_tabel(baris: &[Vec<String>]) -> String {
    let mut keluar = String::new();
    for b in baris {
        keluar.push_str(
            &b.iter()
                .map(|s| escape_sel(s))
                .collect::<Vec<_>>()
                .join(","),
        );
        keluar.push('\n');
    }
    keluar
}

fn gabung(daftar: &[String]) -> String {
    daftar.join("|")
}
fn pisah(sel: &str) -> Vec<String> {
    if sel.is_empty() {
        Vec::new()
    } else {
        sel.split('|').map(|s| s.to_string()).collect()
    }
}
fn opt_teks_sel(sel: &str) -> Option<String> {
    if sel.is_empty() {
        None
    } else {
        Some(sel.to_string())
    }
}
fn opt_u32_sel(sel: &str, konteks: &str) -> Result<Option<u32>, String> {
    if sel.is_empty() {
        Ok(None)
    } else {
        sel.parse::<u32>().map(Some).map_err(|_| {
            format!("{konteks}: '{sel}' is not an integer >= 0 / bukan bilangan bulat >= 0")
        })
    }
}
fn u32_sel(sel: &str, konteks: &str) -> Result<u32, String> {
    opt_u32_sel(sel, konteks)?.ok_or_else(|| format!("{konteks}: empty value / nilai kosong"))
}

fn parameter_aturan(aturan: &Aturan) -> String {
    let opt = |o: &Option<String>| o.clone().unwrap_or_default();
    let optn = |o: &Option<u32>| o.map(|n| n.to_string()).unwrap_or_default();
    match &aturan.jenis {
        AturanJenis::Larangan {
            subjek,
            hari_id,
            slot_id,
        }
        | AturanJenis::Preferensi {
            subjek,
            hari_id,
            slot_id,
        } => format!(
            "subjek={};hari_id={};slot_id={}",
            subjek.encode(),
            opt(hari_id),
            opt(slot_id)
        ),
        AturanJenis::BatasHari { subjek, hari_ids } => {
            format!("subjek={};hari_ids={}", subjek.encode(), gabung(hari_ids))
        }
        AturanJenis::BatasJam {
            subjek,
            urutan_min,
            urutan_maks,
        } => format!(
            "subjek={};urutan_min={};urutan_maks={}",
            subjek.encode(),
            optn(urutan_min),
            optn(urutan_maks)
        ),
        AturanJenis::TidakHariSama { alokasi_ids }
        | AturanJenis::MulaiBersamaan { alokasi_ids } => {
            format!("alokasi_ids={}", gabung(alokasi_ids))
        }
        AturanJenis::Berurutan { sebelum, sesudah } => {
            format!("sebelum={sebelum};sesudah={sesudah}")
        }
        AturanJenis::Distribusi {
            alokasi_id,
            maks_jp_per_hari,
        } => {
            format!("alokasi_id={alokasi_id};maks_jp_per_hari={maks_jp_per_hari}")
        }
        AturanJenis::MaksJp {
            subjek,
            maks_per_hari,
            maks_per_minggu,
        } => format!(
            "subjek={};maks_per_hari={};maks_per_minggu={}",
            subjek.encode(),
            optn(maks_per_hari),
            optn(maks_per_minggu)
        ),
    }
}

pub fn data_ke_csv(data: &Data) -> String {
    let mut keluar = String::new();
    let mut seksi = |nama: &str, baris: Vec<Vec<String>>| {
        keluar.push('#');
        keluar.push_str(nama);
        keluar.push('\n');
        keluar.push_str(&tulis_tabel(&baris));
    };
    let kepala = |kolom: &[&str]| kolom.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    let mut baris = vec![kepala(&["id", "nama", "urutan", "tanggal"])];
    baris.extend(data.hari.iter().map(|h| {
        vec![
            h.id.clone(),
            h.nama.clone(),
            h.urutan.to_string(),
            h.tanggal.clone().unwrap_or_default(),
        ]
    }));
    seksi("hari", baris);

    let mut baris = vec![kepala(&[
        "id", "hari_id", "urutan", "mulai", "selesai", "jenis",
    ])];
    baris.extend(data.slot.iter().map(|s| {
        vec![
            s.id.clone(),
            s.hari_id.clone(),
            s.urutan.to_string(),
            s.mulai.clone(),
            s.selesai.clone(),
            s.jenis.as_str().to_string(),
        ]
    }));
    seksi("slot", baris);

    {
        let mut baris = vec![kepala(&["id", "nama", "kode"])];
        baris.extend(data.guru.iter().map(|g| {
            vec![
                g.id.clone(),
                g.nama.clone(),
                g.kode.clone().unwrap_or_default(),
            ]
        }));
        seksi("guru", baris);
    }
    for (nama, daftar) in [
        (
            "mapel",
            data.mapel
                .iter()
                .map(|m| (m.id.clone(), m.nama.clone()))
                .collect::<Vec<_>>(),
        ),
    ] {
        let mut baris = vec![kepala(&["id", "nama"])];
        baris.extend(daftar.into_iter().map(|(id, nama)| vec![id, nama]));
        seksi(nama, baris);
    }

    let mut baris = vec![kepala(&["id", "nama", "jumlah_peserta"])];
    baris.extend(data.rombel.iter().map(|r| {
        vec![
            r.id.clone(),
            r.nama.clone(),
            r.jumlah_peserta.map(|n| n.to_string()).unwrap_or_default(),
        ]
    }));
    seksi("rombel", baris);

    let mut baris = vec![kepala(&[
        "id",
        "nama",
        "jenis",
        "rombel_ids",
        "jumlah_peserta",
    ])];
    baris.extend(data.kelompok.iter().map(|k| {
        vec![
            k.id.clone(),
            k.nama.clone(),
            k.jenis.clone(),
            gabung(&k.rombel_ids),
            k.jumlah_peserta.map(|n| n.to_string()).unwrap_or_default(),
        ]
    }));
    seksi("kelompok", baris);

    let mut baris = vec![kepala(&["id", "nama", "kapasitas"])];
    baris.extend(data.ruang.iter().map(|r| {
        vec![
            r.id.clone(),
            r.nama.clone(),
            r.kapasitas.map(|n| n.to_string()).unwrap_or_default(),
        ]
    }));
    seksi("ruang", baris);

    let mut baris = vec![kepala(&[
        "id",
        "mapel_id",
        "guru_ids",
        "peserta",
        "ruang_ids",
        "total_jp",
        "blok",
        "skema_blok",
        "mode",
        "grup_paralel",
    ])];
    baris.extend(data.alokasi.iter().map(|a| {
        vec![
            a.id.clone(),
            a.mapel_id.clone(),
            gabung(&a.guru_ids),
            gabung(&a.peserta),
            gabung(&a.ruang_ids),
            a.total_jp.to_string(),
            a.blok.to_string(),
            a.skema_blok.as_str().to_string(),
            a.mode.as_str().to_string(),
            a.grup_paralel.clone().unwrap_or_default(),
        ]
    }));
    seksi("alokasi", baris);

    let mut baris = vec![kepala(&["id", "kekuatan", "bobot", "jenis", "parameter"])];
    baris.extend(data.aturan.iter().map(|a| {
        vec![
            a.id.clone(),
            a.kekuatan.as_str().to_string(),
            a.bobot.to_string(),
            a.jenis.nama().to_string(),
            parameter_aturan(a),
        ]
    }));
    seksi("aturan", baris);

    let mut baris = vec![kepala(&[
        "id",
        "tanggal",
        "subjek",
        "slot_ids",
        "keterangan",
    ])];
    baris.extend(data.pengecualian.iter().map(|p| {
        vec![
            p.id.clone(),
            p.tanggal.clone(),
            p.subjek.as_ref().map(|s| s.encode()).unwrap_or_default(),
            gabung(&p.slot_ids),
            p.keterangan.clone().unwrap_or_default(),
        ]
    }));
    seksi("pengecualian", baris);

    keluar
}

/// Split text into `#nama` sections at line starts (outside CSV quotes).
fn pisah_seksi(teks: &str) -> Result<BTreeMap<String, String>, String> {
    let mut hasil: BTreeMap<String, String> = BTreeMap::new();
    let mut nama: Option<String> = None;
    let mut isi = String::new();
    let mut dalam_kutip = false;
    for baris in teks.split_inclusive('\n') {
        if !dalam_kutip && baris.starts_with('#') {
            if let Some(n) = nama.take() {
                if hasil.insert(n.clone(), std::mem::take(&mut isi)).is_some() {
                    return Err(format!("sectioned CSV: duplicate section #{n} / CSV ber-seksi: seksi #{n} duplikat"));
                }
            }
            nama = Some(baris.trim().trim_start_matches('#').trim().to_string());
            continue;
        }
        // Update the quote state for this line.
        let mut chars = baris.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '"' {
                if dalam_kutip && chars.peek() == Some(&'"') {
                    chars.next();
                } else {
                    dalam_kutip = !dalam_kutip;
                }
            }
        }
        if nama.is_none() {
            if !baris.trim().is_empty() {
                return Err("sectioned CSV must start with a #nama_seksi line / CSV ber-seksi harus diawali baris #nama_seksi".into());
            }
            continue;
        }
        isi.push_str(baris);
    }
    if let Some(n) = nama.take() {
        if hasil.insert(n.clone(), isi).is_some() {
            return Err(format!(
                "sectioned CSV: duplicate section #{n} / CSV ber-seksi: seksi #{n} duplikat"
            ));
        }
    }
    if hasil.is_empty() {
        return Err("empty sectioned CSV / CSV ber-seksi kosong".into());
    }
    Ok(hasil)
}

fn tabel_seksi(
    seksi: &BTreeMap<String, String>,
    nama: &str,
    kepala: &[&str],
) -> Result<Vec<Vec<String>>, String> {
    let Some(teks) = seksi.get(nama) else {
        return Ok(Vec::new());
    };
    let baris = parse_tabel(teks)?;
    let Some((pertama, sisa)) = baris.split_first() else {
        return Ok(Vec::new());
    };
    let diharapkan: Vec<String> = kepala.iter().map(|s| s.to_string()).collect();
    if *pertama != diharapkan {
        return Err(format!(
            "section/seksi #{nama}: the header must be '{0}', found '{1}' / kepala kolom harus '{0}', ditemukan '{1}'",
            diharapkan.join(","),
            pertama.join(",")
        ));
    }
    for b in sisa {
        if b.len() != kepala.len() {
            return Err(format!(
                "section/seksi #{nama}: row {b:?} has {0} columns, expected {1} / baris {b:?} punya {0} kolom, diharapkan {1}",
                b.len(),
                kepala.len()
            ));
        }
    }
    Ok(sisa.to_vec())
}

/// Like `tabel_seksi`, but accepts several valid headers (the new
/// header and the old header from before an added field). Returns the
/// data rows and the index of the matching header choice.
fn tabel_seksi_pilihan(
    seksi: &BTreeMap<String, String>,
    nama: &str,
    pilihan: &[&[&str]],
) -> Result<(Vec<Vec<String>>, usize), String> {
    let Some(teks) = seksi.get(nama) else {
        return Ok((Vec::new(), 0));
    };
    let baris = parse_tabel(teks)?;
    let Some((pertama, sisa)) = baris.split_first() else {
        return Ok((Vec::new(), 0));
    };
    for (indeks, kepala) in pilihan.iter().enumerate() {
        let diharapkan: Vec<String> = kepala.iter().map(|s| s.to_string()).collect();
        if *pertama == diharapkan {
            for b in sisa {
                if b.len() != kepala.len() {
                    return Err(format!(
                        "section/seksi #{nama}: row {b:?} has {0} columns, expected {1} / baris {b:?} punya {0} kolom, diharapkan {1}",
                        b.len(),
                        kepala.len()
                    ));
                }
            }
            return Ok((sisa.to_vec(), indeks));
        }
    }
    Err(format!(
        "section/seksi #{nama}: unknown header '{0}' / kepala kolom '{0}' tidak dikenal",
        pertama.join(",")
    ))
}

fn aturan_dari_csv(baris: &[String]) -> Result<Aturan, String> {
    let (id, kekuatan_teks, bobot_teks, jenis_teks, parameter) =
        (&baris[0], &baris[1], &baris[2], &baris[3], &baris[4]);
    let kekuatan = Kekuatan::parse(kekuatan_teks)
        .ok_or_else(|| format!("rule/aturan {id}: unknown kekuatan '{kekuatan_teks}' / kekuatan '{kekuatan_teks}' tidak dikenal"))?;
    let bobot = if bobot_teks.is_empty() {
        1
    } else {
        u32_sel(bobot_teks, "rule/aturan bobot")?
    };
    let mut param: BTreeMap<String, String> = BTreeMap::new();
    for pasangan in parameter.split(';').filter(|s| !s.is_empty()) {
        let (k, v) = pasangan.split_once('=').ok_or_else(|| {
            format!(
                "rule/aturan {id}: parameter '{pasangan}' is not kunci=nilai / bukan kunci=nilai"
            )
        })?;
        if param.insert(k.to_string(), v.to_string()).is_some() {
            return Err(format!(
                "rule/aturan {id}: duplicate parameter '{k}' / parameter '{k}' duplikat"
            ));
        }
    }
    let ambil = |kunci: &str| param.get(kunci).cloned().unwrap_or_default();
    let subjek = || -> Result<Subjek, String> {
        let s = ambil("subjek");
        Subjek::parse(&s).ok_or_else(|| {
            format!("rule/aturan {id}: unknown subjek '{s}' / subjek '{s}' tidak dikenal")
        })
    };
    let jenis = match jenis_teks.as_str() {
        "larangan" => AturanJenis::Larangan {
            subjek: subjek()?,
            hari_id: opt_teks_sel(&ambil("hari_id")),
            slot_id: opt_teks_sel(&ambil("slot_id")),
        },
        "preferensi" => AturanJenis::Preferensi {
            subjek: subjek()?,
            hari_id: opt_teks_sel(&ambil("hari_id")),
            slot_id: opt_teks_sel(&ambil("slot_id")),
        },
        "batas_hari" => AturanJenis::BatasHari {
            subjek: subjek()?,
            hari_ids: pisah(&ambil("hari_ids")),
        },
        "batas_jam" => AturanJenis::BatasJam {
            subjek: subjek()?,
            urutan_min: opt_u32_sel(&ambil("urutan_min"), "time bound/batas_jam")?,
            urutan_maks: opt_u32_sel(&ambil("urutan_maks"), "time bound/batas_jam")?,
        },
        "tidak_hari_sama" => AturanJenis::TidakHariSama {
            alokasi_ids: pisah(&ambil("alokasi_ids")),
        },
        "mulai_bersamaan" => AturanJenis::MulaiBersamaan {
            alokasi_ids: pisah(&ambil("alokasi_ids")),
        },
        "berurutan" => AturanJenis::Berurutan {
            sebelum: ambil("sebelum"),
            sesudah: ambil("sesudah"),
        },
        "distribusi" => AturanJenis::Distribusi {
            alokasi_id: ambil("alokasi_id"),
            maks_jp_per_hari: u32_sel(&ambil("maks_jp_per_hari"), "distribution/distribusi")?,
        },
        "maks_jp" => AturanJenis::MaksJp {
            subjek: subjek()?,
            maks_per_hari: opt_u32_sel(&ambil("maks_per_hari"), "period maximum/maks_jp")?,
            maks_per_minggu: opt_u32_sel(&ambil("maks_per_minggu"), "period maximum/maks_jp")?,
        },
        lain => {
            return Err(format!(
                "rule/aturan {id}: unknown jenis '{lain}' / jenis '{lain}' tidak dikenal"
            ))
        }
    };
    Ok(Aturan {
        id: id.clone(),
        kekuatan,
        bobot,
        jenis,
    })
}

pub fn data_dari_csv(teks: &str) -> Result<Data, String> {
    if teks.len() > BATAS_UKURAN_CSV {
        return Err(format!(
            "CSV exceeds the size limit of {0} bytes / CSV melebihi batas ukuran {0} byte",
            BATAS_UKURAN_CSV
        ));
    }
    let seksi = pisah_seksi(teks)?;
    const DIKENAL: [&str; 10] = [
        "hari",
        "slot",
        "guru",
        "mapel",
        "rombel",
        "kelompok",
        "ruang",
        "alokasi",
        "aturan",
        "pengecualian",
    ];
    for nama in seksi.keys() {
        if !DIKENAL.contains(&nama.as_str()) {
            return Err(format!("sectioned CSV: unknown section #{nama} / CSV ber-seksi: seksi #{nama} tidak dikenal"));
        }
    }
    let mut data = Data::default();
    let (baris_hari, _) = tabel_seksi_pilihan(
        &seksi,
        "hari",
        &[
            &["id", "nama", "urutan", "tanggal"],
            &["id", "nama", "urutan"],
        ],
    )?;
    for b in baris_hari {
        data.hari.push(Hari {
            id: b[0].clone(),
            nama: b[1].clone(),
            urutan: u32_sel(&b[2], "day/hari urutan")?,
            tanggal: b.get(3).and_then(|x| opt_teks_sel(x)),
        });
    }
    for b in tabel_seksi(
        &seksi,
        "slot",
        &["id", "hari_id", "urutan", "mulai", "selesai", "jenis"],
    )? {
        data.slot.push(Slot {
            id: b[0].clone(),
            hari_id: b[1].clone(),
            urutan: u32_sel(&b[2], "slot position/urutan")?,
            mulai: b[3].clone(),
            selesai: b[4].clone(),
            jenis: JenisSlot::parse(&b[5]).ok_or_else(|| {
                format!(
                    "slot {0}: unknown jenis '{1}' / jenis '{1}' tidak dikenal",
                    b[0], b[5]
                )
            })?,
        });
    }
    let (baris_guru, pilihan_guru) = tabel_seksi_pilihan(
        &seksi,
        "guru",
        &[&["id", "nama", "kode"], &["id", "nama"]],
    )?;
    for b in baris_guru {
        data.guru.push(Guru {
            id: b[0].clone(),
            nama: b[1].clone(),
            kode: if pilihan_guru == 0 {
                opt_teks_sel(&b[2])
            } else {
                None
            },
        });
    }
    for b in tabel_seksi(&seksi, "mapel", &["id", "nama"])? {
        data.mapel.push(Mapel {
            id: b[0].clone(),
            nama: b[1].clone(),
        });
    }
    let (baris_rombel, _) = tabel_seksi_pilihan(
        &seksi,
        "rombel",
        &[&["id", "nama", "jumlah_peserta"], &["id", "nama"]],
    )?;
    for b in baris_rombel {
        data.rombel.push(Rombel {
            id: b[0].clone(),
            nama: b[1].clone(),
            jumlah_peserta: match b.get(2) {
                Some(sel) => opt_u32_sel(sel, "class group/rombel jumlah_peserta")?,
                None => None,
            },
        });
    }
    let (baris_kelompok, _) = tabel_seksi_pilihan(
        &seksi,
        "kelompok",
        &[
            &["id", "nama", "jenis", "rombel_ids", "jumlah_peserta"],
            &["id", "nama", "jenis", "rombel_ids"],
        ],
    )?;
    for b in baris_kelompok {
        data.kelompok.push(Kelompok {
            id: b[0].clone(),
            nama: b[1].clone(),
            jenis: b[2].clone(),
            rombel_ids: pisah(&b[3]),
            jumlah_peserta: match b.get(4) {
                Some(sel) => opt_u32_sel(sel, "group/kelompok jumlah_peserta")?,
                None => None,
            },
        });
    }
    for b in tabel_seksi(&seksi, "ruang", &["id", "nama", "kapasitas"])? {
        data.ruang.push(Ruang {
            id: b[0].clone(),
            nama: b[1].clone(),
            kapasitas: opt_u32_sel(&b[2], "room/ruang kapasitas")?,
        });
    }
    // New header carries skema_blok; the old header (bare blok =
    // harus) stays readable.
    let (baris_alokasi, pilihan_alokasi) = tabel_seksi_pilihan(
        &seksi,
        "alokasi",
        &[
            &[
                "id",
                "mapel_id",
                "guru_ids",
                "peserta",
                "ruang_ids",
                "total_jp",
                "blok",
                "skema_blok",
                "mode",
                "grup_paralel",
            ],
            &[
                "id",
                "mapel_id",
                "guru_ids",
                "peserta",
                "ruang_ids",
                "total_jp",
                "blok",
                "mode",
                "grup_paralel",
            ],
        ],
    )?;
    for b in baris_alokasi {
        let (skema_blok, mode_idx, grup_idx) = if pilihan_alokasi == 0 {
            let skema = if b[7].is_empty() {
                SkemaBlok::Harus
            } else {
                SkemaBlok::parse(&b[7]).ok_or_else(|| {
                    format!(
                        "allocation/alokasi {0}: unknown skema_blok '{1}' / skema_blok '{1}' tidak dikenal",
                        b[0], b[7]
                    )
                })?
            };
            (skema, 8, 9)
        } else {
            (SkemaBlok::Harus, 7, 8)
        };
        data.alokasi.push(Alokasi {
            id: b[0].clone(),
            mapel_id: b[1].clone(),
            guru_ids: pisah(&b[2]),
            peserta: pisah(&b[3]),
            ruang_ids: pisah(&b[4]),
            total_jp: u32_sel(&b[5], "allocation/alokasi total_jp")?,
            blok: u32_sel(&b[6], "allocation/alokasi blok")?,
            skema_blok,
            mode: ModeAlokasi::parse(&b[mode_idx]).ok_or_else(|| {
                format!(
                    "allocation/alokasi {0}: unknown mode '{1}' / mode '{1}' tidak dikenal",
                    b[0], b[mode_idx]
                )
            })?,
            grup_paralel: opt_teks_sel(&b[grup_idx]),
        });
    }
    for b in tabel_seksi(
        &seksi,
        "aturan",
        &["id", "kekuatan", "bobot", "jenis", "parameter"],
    )? {
        data.aturan.push(aturan_dari_csv(&b)?);
    }
    // Added section; old files without #pengecualian stay valid.
    for b in tabel_seksi(
        &seksi,
        "pengecualian",
        &["id", "tanggal", "subjek", "slot_ids", "keterangan"],
    )? {
        let subjek = if b[2].is_empty() {
            None
        } else {
            Some(Subjek::parse(&b[2]).ok_or_else(|| {
                format!(
                    "exception/pengecualian {0}: unknown subjek '{1}' / subjek '{1}' tidak dikenal",
                    b[0], b[2]
                )
            })?)
        };
        data.pengecualian.push(PengecualianTanggal {
            id: b[0].clone(),
            tanggal: b[1].clone(),
            subjek,
            slot_ids: pisah(&b[3]),
            keterangan: opt_teks_sel(&b[4]),
        });
    }
    Ok(data)
}

/// Export placement results as flat CSV (one row per session), ready
/// to open in a spreadsheet application.
pub fn penempatan_ke_csv(penempatan: &[Penempatan]) -> String {
    let mut baris = vec![vec![
        "hari_id".into(),
        "slot_mulai_id".into(),
        "slot_ids".into(),
        "alokasi_id".into(),
        "mapel_id".into(),
        "guru_ids".into(),
        "peserta".into(),
        "ruang_id".into(),
        "sesi_ke".into(),
        "panjang".into(),
    ]];
    baris.extend(penempatan.iter().map(|p| {
        vec![
            p.hari_id.clone(),
            p.slot_mulai_id.clone(),
            gabung(&p.slot_ids),
            p.alokasi_id.clone(),
            p.mapel_id.clone(),
            gabung(&p.guru_ids),
            gabung(&p.peserta),
            p.ruang_id.clone().unwrap_or_default(),
            p.sesi_ke.to_string(),
            p.panjang.to_string(),
        ]
    }));
    tulis_tabel(&baris)
}

/// Timetable-matrix CSV from the same projection as the grid/print:
/// rows are slot positions, columns are days, and a cell holds the
/// cards starting in that slot ("Subject (Participants; Teacher;
/// Room)", parallel cards separated by " | "). An exact mirror of
/// `csvMatriks` in app/ui/logic.mjs; the equivalence test compares
/// cell by cell. Header names stay Indonesian (the file schema).
pub fn matriks_ke_csv(data: &crate::model::Data, penempatan: &[Penempatan]) -> String {
    use crate::model::JenisSlot;
    let hari = data.hari_terurut();
    let nama = |daftar: &[(&String, &String)], id: &str| -> String {
        daftar
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, n)| (*n).clone())
            .unwrap_or_else(|| id.to_string())
    };
    let mapel: Vec<(&String, &String)> = data.mapel.iter().map(|m| (&m.id, &m.nama)).collect();
    let guru: Vec<(&String, &String)> = data.guru.iter().map(|g| (&g.id, &g.nama)).collect();
    let ruang: Vec<(&String, &String)> = data.ruang.iter().map(|r| (&r.id, &r.nama)).collect();
    let peserta_nama = |id: &str| -> String {
        data.rombel
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.nama.clone())
            .or_else(|| {
                data.kelompok
                    .iter()
                    .find(|k| k.id == id)
                    .map(|k| k.nama.clone())
            })
            .unwrap_or_else(|| id.to_string())
    };
    let urutan_maks = data.slot.iter().map(|s| s.urutan).max().unwrap_or(0);
    let mut kepala = vec![
        "urutan".to_string(),
        "mulai".to_string(),
        "selesai".to_string(),
        "jenis".to_string(),
    ];
    kepala.extend(hari.iter().map(|h| h.nama.clone()));
    let mut baris = vec![kepala];
    for urutan in 1..=urutan_maks {
        // Reference time/kind from the first day that has this position.
        let acuan = hari.iter().find_map(|h| {
            data.slot_hari(&h.id)
                .into_iter()
                .find(|s| s.urutan == urutan)
        });
        let mut sel = vec![
            urutan.to_string(),
            acuan.map(|s| s.mulai.clone()).unwrap_or_default(),
            acuan.map(|s| s.selesai.clone()).unwrap_or_default(),
            acuan
                .map(|s| s.jenis.as_str().to_string())
                .unwrap_or_default(),
        ];
        for h in &hari {
            let slot_mulai = data
                .slot_hari(&h.id)
                .into_iter()
                .find(|s| s.urutan == urutan && s.jenis == JenisSlot::Belajar);
            let isi = match slot_mulai {
                None => String::new(),
                Some(slot) => {
                    let mut kartu: Vec<String> = penempatan
                        .iter()
                        .filter(|p| p.hari_id == h.id && p.slot_mulai_id == slot.id)
                        .map(|p| {
                            let mut bagian = vec![
                                p.peserta
                                    .iter()
                                    .map(|x| peserta_nama(x))
                                    .collect::<Vec<_>>()
                                    .join(" + "),
                                p.guru_ids
                                    .iter()
                                    .map(|g| nama(&guru, g))
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            ];
                            if let Some(r) = &p.ruang_id {
                                bagian.push(nama(&ruang, r));
                            }
                            format!("{} ({})", nama(&mapel, &p.mapel_id), bagian.join("; "))
                        })
                        .collect();
                    kartu.sort();
                    kartu.join(" | ")
                }
            };
            sel.push(isi);
        }
        baris.push(sel);
    }
    tulis_tabel(&baris)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabel_kutip() {
        let baris = vec![
            vec!["a".into(), "b,c".into(), "d\"e".into()],
            vec!["baris\nbaru".into(), "".into(), "f".into()],
        ];
        let teks = tulis_tabel(&baris);
        assert_eq!(parse_tabel(&teks).unwrap(), baris);
    }

    #[test]
    fn tabel_galat() {
        assert!(parse_tabel("\"tidak tertutup").is_err());
        assert!(data_dari_csv("tanpa seksi").is_err());
        assert!(
            parse_tabel("\"a\"x,b").is_err(),
            "character after a quote / karakter sesudah kutip"
        );
        assert!(
            parse_tabel("a\"b,c").is_err(),
            "quote in the middle of a cell / kutip di tengah sel"
        );
        assert!(
            data_dari_csv("#hari\nid,nama,urutan\n#hari\nid,nama,urutan\n").is_err(),
            "duplicate section / seksi duplikat"
        );
        assert!(
            data_dari_csv("#asing\na,b\n").is_err(),
            "unknown section / seksi tidak dikenal"
        );
    }

    #[test]
    fn batas_payload_csv() {
        let besar = "x".repeat(BATAS_UKURAN_CSV + 1);
        assert!(parse_tabel(&besar).is_err());
        let sel_panjang = "x".repeat(BATAS_PANJANG_SEL_CSV + 1);
        assert!(parse_tabel(&sel_panjang).is_err());
        let banyak_kolom = vec!["a"; BATAS_KOLOM_CSV + 2].join(",");
        assert!(parse_tabel(&banyak_kolom).is_err());
    }

    #[test]
    fn mutasi_acak_tidak_panic() {
        let contoh = data_ke_csv(&crate::contoh::dummy());
        let mut keadaan = 0x725B_E11Bu64;
        let mut acak = move || {
            keadaan ^= keadaan << 13;
            keadaan ^= keadaan >> 7;
            keadaan ^= keadaan << 17;
            keadaan
        };
        for _ in 0..500 {
            let mut bytes = contoh.clone().into_bytes();
            for _ in 0..8 {
                let pos = (acak() as usize) % bytes.len();
                bytes[pos] = (acak() % 128) as u8;
            }
            if let Ok(teks) = String::from_utf8(bytes) {
                let _ = data_dari_csv(&teks);
            }
        }
    }
}
