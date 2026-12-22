//! Self-contained JSON (parser + serializer) and model <-> JSON
//! mapping. Schema version 1 is documented in docs/arsitektur.md.
//! Field names and enum values stay Indonesian (the file schema);
//! parse and mapping errors are bilingual, English first.
//!
//! ID: JSON mandiri dan pemetaan model <-> JSON.

use crate::model::*;
use crate::solver::Hasil;

/// Limit on the JSON payload the parser accepts. A reasonable
/// timetable file is far below this limit; a payload beyond it fails
/// honestly instead of exhausting memory or stack.
pub const BATAS_UKURAN_JSON: usize = 10 * 1024 * 1024;
pub const BATAS_KEDALAMAN_JSON: usize = 128;
pub const BATAS_JUMLAH_NILAI_JSON: usize = 1_000_000;
pub const BATAS_PANJANG_TEKS_JSON: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum Nilai {
    Null,
    Bool(bool),
    Angka(f64),
    Teks(String),
    Larik(Vec<Nilai>),
    Objek(Vec<(String, Nilai)>),
}

impl Nilai {
    pub fn get(&self, kunci: &str) -> Option<&Nilai> {
        match self {
            Nilai::Objek(pasangan) => pasangan.iter().find(|(k, _)| k == kunci).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn teks(&self) -> Option<&str> {
        match self {
            Nilai::Teks(s) => Some(s),
            _ => None,
        }
    }
    pub fn u32(&self) -> Option<u32> {
        match self {
            Nilai::Angka(n) if *n >= 0.0 && n.fract() == 0.0 && *n <= u32::MAX as f64 => {
                Some(*n as u32)
            }
            _ => None,
        }
    }
    pub fn larik(&self) -> Option<&[Nilai]> {
        match self {
            Nilai::Larik(v) => Some(v),
            _ => None,
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    kedalaman: usize,
    jumlah_nilai: usize,
}

impl<'a> Parser<'a> {
    fn galat(&self, pesan: &str) -> String {
        format!(
            "invalid JSON at byte {0} / JSON tidak valid pada byte {0}: {pesan}",
            self.pos
        )
    }
    fn lewati_spasi(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }
    fn intip(&mut self) -> Option<u8> {
        self.lewati_spasi();
        self.bytes.get(self.pos).copied()
    }
    fn harapkan(&mut self, b: u8) -> Result<(), String> {
        self.lewati_spasi();
        if self.bytes.get(self.pos) == Some(&b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.galat(&format!("expected '{0}' / mengharapkan '{0}'", b as char)))
        }
    }
    fn kata(&mut self, kata: &str, nilai: Nilai) -> Result<Nilai, String> {
        if self.bytes[self.pos..].starts_with(kata.as_bytes()) {
            self.pos += kata.len();
            Ok(nilai)
        } else {
            Err(self.galat("unknown literal / literal tidak dikenal"))
        }
    }
    fn teks(&mut self) -> Result<String, String> {
        self.harapkan(b'"')?;
        let mut hasil = String::new();
        loop {
            let b = *self
                .bytes
                .get(self.pos)
                .ok_or_else(|| self.galat("unterminated text / teks tidak tertutup"))?;
            self.pos += 1;
            if hasil.len() > BATAS_PANJANG_TEKS_JSON {
                return Err(
                    self.galat("text exceeds the length limit / teks melebihi batas panjang")
                );
            }
            match b {
                b'"' => return Ok(hasil),
                0x00..=0x1F => {
                    return Err(self.galat(
                        "raw control character in text / karakter kontrol mentah dalam teks",
                    ))
                }
                b'\\' => {
                    let e = *self
                        .bytes
                        .get(self.pos)
                        .ok_or_else(|| self.galat("truncated escape / escape terpotong"))?;
                    self.pos += 1;
                    match e {
                        b'"' => hasil.push('"'),
                        b'\\' => hasil.push('\\'),
                        b'/' => hasil.push('/'),
                        b'b' => hasil.push('\u{0008}'),
                        b'f' => hasil.push('\u{000C}'),
                        b'n' => hasil.push('\n'),
                        b'r' => hasil.push('\r'),
                        b't' => hasil.push('\t'),
                        b'u' => {
                            let cp = self.heks4()?;
                            if (0xD800..0xDC00).contains(&cp) {
                                // Surrogate pair.
                                if self.bytes.get(self.pos) == Some(&b'\\')
                                    && self.bytes.get(self.pos + 1) == Some(&b'u')
                                {
                                    self.pos += 2;
                                    let rendah = self.heks4()?;
                                    let gabung =
                                        0x10000 + ((cp - 0xD800) << 10) + (rendah - 0xDC00);
                                    hasil.push(char::from_u32(gabung).ok_or_else(|| {
                                        self.galat("invalid surrogate / surrogate tidak valid")
                                    })?);
                                } else {
                                    return Err(self.galat("high surrogate without a pair / surrogate tinggi tanpa pasangan"));
                                }
                            } else {
                                hasil.push(char::from_u32(cp).ok_or_else(|| {
                                    self.galat("invalid code point / titik kode tidak valid")
                                })?);
                            }
                        }
                        _ => return Err(self.galat("unknown escape / escape tidak dikenal")),
                    }
                }
                _ => {
                    // Copy one whole UTF-8 character.
                    let awal = self.pos - 1;
                    let sisa = &self.bytes[awal..];
                    let s = std::str::from_utf8(sisa)
                        .map_err(|_| self.galat("invalid UTF-8 / UTF-8 tidak valid"))?;
                    let c = s
                        .chars()
                        .next()
                        .ok_or_else(|| self.galat("empty text / teks kosong"))?;
                    hasil.push(c);
                    self.pos = awal + c.len_utf8();
                }
            }
        }
    }
    fn heks4(&mut self) -> Result<u32, String> {
        let mut nilai = 0u32;
        for _ in 0..4 {
            let b = *self
                .bytes
                .get(self.pos)
                .ok_or_else(|| self.galat("truncated \\u / \\u terpotong"))?;
            self.pos += 1;
            let digit = (b as char)
                .to_digit(16)
                .ok_or_else(|| self.galat("\\u is not hex / \\u bukan heks"))?;
            nilai = nilai * 16 + digit;
        }
        Ok(nilai)
    }
    fn angka(&mut self) -> Result<Nilai, String> {
        let awal = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        // Integer part: 0, or a non-zero digit followed by digits.
        match self.bytes.get(self.pos) {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.galat("invalid number / angka tidak valid")),
        }
        // Fraction part.
        if self.bytes.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            if !matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                return Err(self
                    .galat("invalid number: empty fraction / angka tidak valid: pecahan kosong"));
            }
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        // Exponent.
        if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                return Err(self
                    .galat("invalid number: empty exponent / angka tidak valid: eksponen kosong"));
            }
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let teks = std::str::from_utf8(&self.bytes[awal..self.pos])
            .map_err(|_| self.galat("invalid number / angka tidak valid"))?;
        let nilai: f64 = teks
            .parse()
            .map_err(|_| self.galat("invalid number / angka tidak valid"))?;
        if !nilai.is_finite() {
            return Err(
                self.galat("number outside the finite range / angka di luar rentang berhingga")
            );
        }
        Ok(Nilai::Angka(nilai))
    }
    fn nilai(&mut self) -> Result<Nilai, String> {
        self.jumlah_nilai += 1;
        if self.jumlah_nilai > BATAS_JUMLAH_NILAI_JSON {
            return Err(self.galat("value count exceeds the limit / jumlah nilai melebihi batas"));
        }
        match self
            .intip()
            .ok_or_else(|| self.galat("end of input / akhir masukan"))?
        {
            b'{' => {
                self.kedalaman += 1;
                if self.kedalaman > BATAS_KEDALAMAN_JSON {
                    return Err(self.galat(
                        "nesting depth exceeds the limit / kedalaman bersarang melebihi batas",
                    ));
                }
                self.pos += 1;
                let mut pasangan = Vec::new();
                if self.intip() == Some(b'}') {
                    self.pos += 1;
                    self.kedalaman -= 1;
                    return Ok(Nilai::Objek(pasangan));
                }
                loop {
                    let kunci = self.teks()?;
                    if pasangan.iter().any(|(k, _)| k == &kunci) {
                        return Err(self.galat("duplicate object key / kunci objek duplikat"));
                    }
                    self.harapkan(b':')?;
                    let nilai = self.nilai()?;
                    pasangan.push((kunci, nilai));
                    match self.intip() {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            self.kedalaman -= 1;
                            return Ok(Nilai::Objek(pasangan));
                        }
                        _ => {
                            return Err(
                                self.galat("expected ',' or '}' / mengharapkan ',' atau '}'")
                            )
                        }
                    }
                }
            }
            b'[' => {
                self.kedalaman += 1;
                if self.kedalaman > BATAS_KEDALAMAN_JSON {
                    return Err(self.galat(
                        "nesting depth exceeds the limit / kedalaman bersarang melebihi batas",
                    ));
                }
                self.pos += 1;
                let mut isi = Vec::new();
                if self.intip() == Some(b']') {
                    self.pos += 1;
                    self.kedalaman -= 1;
                    return Ok(Nilai::Larik(isi));
                }
                loop {
                    isi.push(self.nilai()?);
                    match self.intip() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            self.kedalaman -= 1;
                            return Ok(Nilai::Larik(isi));
                        }
                        _ => {
                            return Err(
                                self.galat("expected ',' or ']' / mengharapkan ',' atau ']'")
                            )
                        }
                    }
                }
            }
            b'"' => Ok(Nilai::Teks(self.teks()?)),
            b't' => self.kata("true", Nilai::Bool(true)),
            b'f' => self.kata("false", Nilai::Bool(false)),
            b'n' => self.kata("null", Nilai::Null),
            b'-' | b'0'..=b'9' => self.angka(),
            _ => Err(self.galat("unexpected character / karakter tak terduga")),
        }
    }
}

pub fn parse(teks: &str) -> Result<Nilai, String> {
    if teks.len() > BATAS_UKURAN_JSON {
        return Err(format!(
            "JSON exceeds the size limit of {0} bytes / JSON melebihi batas ukuran {0} byte",
            BATAS_UKURAN_JSON
        ));
    }
    let mut parser = Parser {
        bytes: teks.as_bytes(),
        pos: 0,
        kedalaman: 0,
        jumlah_nilai: 0,
    };
    let nilai = parser.nilai()?;
    parser.lewati_spasi();
    if parser.pos != parser.bytes.len() {
        return Err(
            parser.galat("leftover input after the JSON value / sisa masukan sesudah nilai JSON")
        );
    }
    Ok(nilai)
}

fn tulis_teks(s: &str, keluar: &mut String) {
    keluar.push('"');
    for c in s.chars() {
        match c {
            '"' => keluar.push_str("\\\""),
            '\\' => keluar.push_str("\\\\"),
            '\n' => keluar.push_str("\\n"),
            '\r' => keluar.push_str("\\r"),
            '\t' => keluar.push_str("\\t"),
            c if (c as u32) < 0x20 => keluar.push_str(&format!("\\u{:04x}", c as u32)),
            c => keluar.push(c),
        }
    }
    keluar.push('"');
}

fn tulis(nilai: &Nilai, indent: usize, keluar: &mut String) {
    match nilai {
        Nilai::Null => keluar.push_str("null"),
        Nilai::Bool(b) => keluar.push_str(if *b { "true" } else { "false" }),
        Nilai::Angka(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                keluar.push_str(&format!("{}", *n as i64));
            } else {
                keluar.push_str(&format!("{n}"));
            }
        }
        Nilai::Teks(s) => tulis_teks(s, keluar),
        Nilai::Larik(isi) => {
            if isi.is_empty() {
                keluar.push_str("[]");
                return;
            }
            keluar.push_str("[\n");
            for (i, item) in isi.iter().enumerate() {
                keluar.push_str(&"  ".repeat(indent + 1));
                tulis(item, indent + 1, keluar);
                if i + 1 < isi.len() {
                    keluar.push(',');
                }
                keluar.push('\n');
            }
            keluar.push_str(&"  ".repeat(indent));
            keluar.push(']');
        }
        Nilai::Objek(pasangan) => {
            if pasangan.is_empty() {
                keluar.push_str("{}");
                return;
            }
            keluar.push_str("{\n");
            for (i, (kunci, nilai)) in pasangan.iter().enumerate() {
                keluar.push_str(&"  ".repeat(indent + 1));
                tulis_teks(kunci, keluar);
                keluar.push_str(": ");
                tulis(nilai, indent + 1, keluar);
                if i + 1 < pasangan.len() {
                    keluar.push(',');
                }
                keluar.push('\n');
            }
            keluar.push_str(&"  ".repeat(indent));
            keluar.push('}');
        }
    }
}

pub fn serialisasi(nilai: &Nilai) -> String {
    let mut keluar = String::new();
    tulis(nilai, 0, &mut keluar);
    keluar.push('\n');
    keluar
}

/// Canonical serialization for the document content hash: compact
/// with no spaces, object keys sorted ascending, text escaping exactly
/// as in `tulis_teks`, integers without a fraction. This form is a
/// cross-language contract: the interface implementation (logic.mjs)
/// must produce the same bytes for the same value, proven by a shared
/// test vector on the dummy document.
pub fn serialisasi_kanonis(nilai: &Nilai) -> String {
    let mut keluar = String::new();
    tulis_kanonis(nilai, &mut keluar);
    keluar
}

fn tulis_kanonis(nilai: &Nilai, keluar: &mut String) {
    match nilai {
        Nilai::Null => keluar.push_str("null"),
        Nilai::Bool(b) => keluar.push_str(if *b { "true" } else { "false" }),
        Nilai::Angka(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                keluar.push_str(&format!("{}", *n as i64));
            } else {
                keluar.push_str(&format!("{n}"));
            }
        }
        Nilai::Teks(s) => tulis_teks(s, keluar),
        Nilai::Larik(isi) => {
            keluar.push('[');
            for (i, item) in isi.iter().enumerate() {
                if i > 0 {
                    keluar.push(',');
                }
                tulis_kanonis(item, keluar);
            }
            keluar.push(']');
        }
        Nilai::Objek(pasangan) => {
            let mut terurut: Vec<&(String, Nilai)> = pasangan.iter().collect();
            terurut.sort_by(|a, b| a.0.cmp(&b.0));
            keluar.push('{');
            for (i, (kunci, nilai)) in terurut.iter().enumerate() {
                if i > 0 {
                    keluar.push(',');
                }
                tulis_teks(kunci, keluar);
                keluar.push(':');
                tulis_kanonis(nilai, keluar);
            }
            keluar.push('}');
        }
    }
}

// ---------- Model mapping / Pemetaan model ----------

fn teks_nilai(s: &str) -> Nilai {
    Nilai::Teks(s.to_string())
}
fn opt_teks(s: &Option<String>) -> Nilai {
    match s {
        Some(x) => teks_nilai(x),
        None => Nilai::Null,
    }
}
fn opt_u32(n: &Option<u32>) -> Nilai {
    match n {
        Some(x) => Nilai::Angka(*x as f64),
        None => Nilai::Null,
    }
}
fn daftar_teks(daftar: &[String]) -> Nilai {
    Nilai::Larik(daftar.iter().map(|s| teks_nilai(s)).collect())
}
fn objek(pasangan: Vec<(&str, Nilai)>) -> Nilai {
    Nilai::Objek(
        pasangan
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

pub fn data_ke_json(data: &Data) -> Nilai {
    objek(vec![
        ("versi_skema", Nilai::Angka(1.0)),
        (
            "hari",
            Nilai::Larik(
                data.hari
                    .iter()
                    .map(|h| {
                        objek(vec![
                            ("id", teks_nilai(&h.id)),
                            ("nama", teks_nilai(&h.nama)),
                            ("urutan", Nilai::Angka(h.urutan as f64)),
                            ("tanggal", opt_teks(&h.tanggal)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "slot",
            Nilai::Larik(
                data.slot
                    .iter()
                    .map(|s| {
                        objek(vec![
                            ("id", teks_nilai(&s.id)),
                            ("hari_id", teks_nilai(&s.hari_id)),
                            ("urutan", Nilai::Angka(s.urutan as f64)),
                            ("mulai", teks_nilai(&s.mulai)),
                            ("selesai", teks_nilai(&s.selesai)),
                            ("jenis", teks_nilai(s.jenis.as_str())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "guru",
            Nilai::Larik(
                data.guru
                    .iter()
                    .map(|g| {
                        // kode omitted when absent: old hashes stay valid.
                        let mut medan = vec![
                            ("id", teks_nilai(&g.id)),
                            ("nama", teks_nilai(&g.nama)),
                        ];
                        if let Some(kode) = g.kode.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
                            medan.push(("kode", teks_nilai(kode)));
                        }
                        objek(medan)
                    })
                    .collect(),
            ),
        ),
        (
            "mapel",
            Nilai::Larik(
                data.mapel
                    .iter()
                    .map(|m| {
                        objek(vec![
                            ("id", teks_nilai(&m.id)),
                            ("nama", teks_nilai(&m.nama)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "rombel",
            Nilai::Larik(
                data.rombel
                    .iter()
                    .map(|r| {
                        objek(vec![
                            ("id", teks_nilai(&r.id)),
                            ("nama", teks_nilai(&r.nama)),
                            ("jumlah_peserta", opt_u32(&r.jumlah_peserta)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "kelompok",
            Nilai::Larik(
                data.kelompok
                    .iter()
                    .map(|k| {
                        objek(vec![
                            ("id", teks_nilai(&k.id)),
                            ("nama", teks_nilai(&k.nama)),
                            ("jenis", teks_nilai(&k.jenis)),
                            ("rombel_ids", daftar_teks(&k.rombel_ids)),
                            ("jumlah_peserta", opt_u32(&k.jumlah_peserta)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "ruang",
            Nilai::Larik(
                data.ruang
                    .iter()
                    .map(|r| {
                        objek(vec![
                            ("id", teks_nilai(&r.id)),
                            ("nama", teks_nilai(&r.nama)),
                            ("kapasitas", opt_u32(&r.kapasitas)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "alokasi",
            Nilai::Larik(
                data.alokasi
                    .iter()
                    .map(|a| {
                        // skema_blok "harus" is the legacy meaning of a
                        // bare blok number; omit it so old documents
                        // keep their canonical hash.
                        let mut medan = vec![
                            ("id", teks_nilai(&a.id)),
                            ("mapel_id", teks_nilai(&a.mapel_id)),
                            ("guru_ids", daftar_teks(&a.guru_ids)),
                            ("peserta", daftar_teks(&a.peserta)),
                            ("ruang_ids", daftar_teks(&a.ruang_ids)),
                            ("total_jp", Nilai::Angka(a.total_jp as f64)),
                            ("blok", Nilai::Angka(a.blok as f64)),
                        ];
                        if a.skema_blok != SkemaBlok::Harus {
                            medan.push(("skema_blok", teks_nilai(a.skema_blok.as_str())));
                        }
                        medan.push(("mode", teks_nilai(a.mode.as_str())));
                        medan.push(("grup_paralel", opt_teks(&a.grup_paralel)));
                        objek(medan)
                    })
                    .collect(),
            ),
        ),
        (
            "aturan",
            Nilai::Larik(data.aturan.iter().map(aturan_ke_json).collect()),
        ),
        (
            "pengecualian",
            Nilai::Larik(
                data.pengecualian
                    .iter()
                    .map(|p| {
                        objek(vec![
                            ("id", teks_nilai(&p.id)),
                            ("tanggal", teks_nilai(&p.tanggal)),
                            (
                                "subjek",
                                match &p.subjek {
                                    Some(subjek) => teks_nilai(&subjek.encode()),
                                    None => Nilai::Null,
                                },
                            ),
                            ("slot_ids", daftar_teks(&p.slot_ids)),
                            ("keterangan", opt_teks(&p.keterangan)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn aturan_ke_json(aturan: &Aturan) -> Nilai {
    let mut pasangan: Vec<(&str, Nilai)> = vec![
        ("id", teks_nilai(&aturan.id)),
        ("kekuatan", teks_nilai(aturan.kekuatan.as_str())),
        ("bobot", Nilai::Angka(aturan.bobot as f64)),
        ("jenis", teks_nilai(aturan.jenis.nama())),
    ];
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
        } => {
            pasangan.push(("subjek", teks_nilai(&subjek.encode())));
            pasangan.push(("hari_id", opt_teks(hari_id)));
            pasangan.push(("slot_id", opt_teks(slot_id)));
        }
        AturanJenis::BatasHari { subjek, hari_ids } => {
            pasangan.push(("subjek", teks_nilai(&subjek.encode())));
            pasangan.push(("hari_ids", daftar_teks(hari_ids)));
        }
        AturanJenis::BatasJam {
            subjek,
            urutan_min,
            urutan_maks,
        } => {
            pasangan.push(("subjek", teks_nilai(&subjek.encode())));
            pasangan.push(("urutan_min", opt_u32(urutan_min)));
            pasangan.push(("urutan_maks", opt_u32(urutan_maks)));
        }
        AturanJenis::TidakHariSama { alokasi_ids }
        | AturanJenis::MulaiBersamaan { alokasi_ids } => {
            pasangan.push(("alokasi_ids", daftar_teks(alokasi_ids)));
        }
        AturanJenis::Berurutan { sebelum, sesudah } => {
            pasangan.push(("sebelum", teks_nilai(sebelum)));
            pasangan.push(("sesudah", teks_nilai(sesudah)));
        }
        AturanJenis::Distribusi {
            alokasi_id,
            maks_jp_per_hari,
        } => {
            pasangan.push(("alokasi_id", teks_nilai(alokasi_id)));
            pasangan.push(("maks_jp_per_hari", Nilai::Angka(*maks_jp_per_hari as f64)));
        }
        AturanJenis::MaksJp {
            subjek,
            maks_per_hari,
            maks_per_minggu,
        } => {
            pasangan.push(("subjek", teks_nilai(&subjek.encode())));
            pasangan.push(("maks_per_hari", opt_u32(maks_per_hari)));
            pasangan.push(("maks_per_minggu", opt_u32(maks_per_minggu)));
        }
    }
    objek(pasangan)
}

fn wajib_teks(nilai: &Nilai, kunci: &str, konteks: &str) -> Result<String, String> {
    nilai
        .get(kunci)
        .and_then(|v| v.teks())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("{konteks}: '{kunci}' must be text / harus teks"))
}
fn wajib_u32(nilai: &Nilai, kunci: &str, konteks: &str) -> Result<u32, String> {
    nilai.get(kunci).and_then(|v| v.u32()).ok_or_else(|| {
        format!("{konteks}: '{kunci}' must be an integer >= 0 / harus bilangan bulat >= 0")
    })
}
/// Optional field: absent or null means `None`; present with the
/// wrong type is an honest error, not silently treated as empty.
fn opsional_teks(nilai: &Nilai, kunci: &str) -> Result<Option<String>, String> {
    match nilai.get(kunci) {
        None | Some(Nilai::Null) => Ok(None),
        Some(v) => v
            .teks()
            .map(|s| Some(s.to_string()))
            .ok_or_else(|| format!("'{kunci}' must be text or null / harus teks atau null")),
    }
}
fn opsional_u32(nilai: &Nilai, kunci: &str) -> Result<Option<u32>, String> {
    match nilai.get(kunci) {
        None | Some(Nilai::Null) => Ok(None),
        Some(v) => v.u32().map(Some).ok_or_else(|| {
            format!(
                "'{kunci}' must be an integer >= 0 or null / harus bilangan bulat >= 0 atau null"
            )
        }),
    }
}
fn wajib_daftar_teks(nilai: &Nilai, kunci: &str, konteks: &str) -> Result<Vec<String>, String> {
    let larik = nilai.get(kunci).and_then(|v| v.larik()).ok_or_else(|| {
        format!("{konteks}: '{kunci}' must be an array of text / harus larik teks")
    })?;
    larik
        .iter()
        .map(|v| {
            v.teks().map(|s| s.to_string()).ok_or_else(|| {
                format!("{konteks}: '{kunci}' must be an array of text / harus larik teks")
            })
        })
        .collect()
}
fn daftar_objek<'a>(nilai: &'a Nilai, kunci: &str) -> Result<&'a [Nilai], String> {
    nilai
        .get(kunci)
        .and_then(|v| v.larik())
        .ok_or_else(|| format!("data: '{kunci}' must be an array / harus larik"))
}

pub fn data_dari_json(nilai: &Nilai) -> Result<Data, String> {
    if let Nilai::Objek(pasangan) = nilai {
        const DIKENAL: [&str; 11] = [
            "versi_skema",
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
        for (kunci, _) in pasangan {
            if !DIKENAL.contains(&kunci.as_str()) {
                return Err(format!(
                    "data: unknown key '{kunci}' / kunci '{kunci}' tidak dikenal"
                ));
            }
        }
    } else {
        return Err("data: the JSON value must be an object / nilai JSON harus objek".into());
    }
    if let Some(versi) = nilai.get("versi_skema") {
        if versi.u32() != Some(1) {
            return Err(
                "unsupported versi_skema (only 1) / versi_skema tidak didukung (hanya 1)".into(),
            );
        }
    }
    let mut data = Data::default();
    for h in daftar_objek(nilai, "hari")? {
        data.hari.push(Hari {
            id: wajib_teks(h, "id", "day/hari")?,
            nama: wajib_teks(h, "nama", "day/hari")?,
            urutan: wajib_u32(h, "urutan", "day/hari")?,
            tanggal: opsional_teks(h, "tanggal")?,
        });
    }
    for s in daftar_objek(nilai, "slot")? {
        let jenis_teks = wajib_teks(s, "jenis", "slot")?;
        data.slot.push(Slot {
            id: wajib_teks(s, "id", "slot")?,
            hari_id: wajib_teks(s, "hari_id", "slot")?,
            urutan: wajib_u32(s, "urutan", "slot")?,
            mulai: wajib_teks(s, "mulai", "slot")?,
            selesai: wajib_teks(s, "selesai", "slot")?,
            jenis: JenisSlot::parse(&jenis_teks).ok_or_else(|| {
                format!("slot: unknown jenis '{jenis_teks}' / jenis '{jenis_teks}' tidak dikenal")
            })?,
        });
    }
    for g in daftar_objek(nilai, "guru")? {
        data.guru.push(Guru {
            id: wajib_teks(g, "id", "teacher/guru")?,
            nama: wajib_teks(g, "nama", "teacher/guru")?,
            kode: opsional_teks(g, "kode")?.filter(|k| !k.trim().is_empty()),
        });
    }
    for m in daftar_objek(nilai, "mapel")? {
        data.mapel.push(Mapel {
            id: wajib_teks(m, "id", "subject/mapel")?,
            nama: wajib_teks(m, "nama", "subject/mapel")?,
        });
    }
    for r in daftar_objek(nilai, "rombel")? {
        data.rombel.push(Rombel {
            id: wajib_teks(r, "id", "class group/rombel")?,
            nama: wajib_teks(r, "nama", "class group/rombel")?,
            jumlah_peserta: opsional_u32(r, "jumlah_peserta")?,
        });
    }
    for k in daftar_objek(nilai, "kelompok")? {
        data.kelompok.push(Kelompok {
            id: wajib_teks(k, "id", "group/kelompok")?,
            nama: wajib_teks(k, "nama", "group/kelompok")?,
            jenis: wajib_teks(k, "jenis", "group/kelompok")?,
            rombel_ids: wajib_daftar_teks(k, "rombel_ids", "group/kelompok")?,
            jumlah_peserta: opsional_u32(k, "jumlah_peserta")?,
        });
    }
    for r in daftar_objek(nilai, "ruang")? {
        data.ruang.push(Ruang {
            id: wajib_teks(r, "id", "room/ruang")?,
            nama: wajib_teks(r, "nama", "room/ruang")?,
            kapasitas: opsional_u32(r, "kapasitas")?,
        });
    }
    for a in daftar_objek(nilai, "alokasi")? {
        let mode_teks = wajib_teks(a, "mode", "allocation/alokasi")?;
        data.alokasi.push(Alokasi {
            id: wajib_teks(a, "id", "allocation/alokasi")?,
            mapel_id: wajib_teks(a, "mapel_id", "allocation/alokasi")?,
            guru_ids: wajib_daftar_teks(a, "guru_ids", "allocation/alokasi")?,
            peserta: wajib_daftar_teks(a, "peserta", "allocation/alokasi")?,
            ruang_ids: wajib_daftar_teks(a, "ruang_ids", "allocation/alokasi")?,
            total_jp: wajib_u32(a, "total_jp", "allocation/alokasi")?,
            blok: wajib_u32(a, "blok", "allocation/alokasi")?,
            skema_blok: match opsional_teks(a, "skema_blok")? {
                None => SkemaBlok::Harus,
                Some(teks) => SkemaBlok::parse(&teks).ok_or_else(|| {
                    format!("allocation/alokasi: unknown skema_blok '{teks}' / skema_blok '{teks}' tidak dikenal")
                })?,
            },
            mode: ModeAlokasi::parse(&mode_teks)
                .ok_or_else(|| format!("allocation/alokasi: unknown mode '{mode_teks}' / mode '{mode_teks}' tidak dikenal"))?,
            grup_paralel: opsional_teks(a, "grup_paralel")?,
        });
    }
    for a in daftar_objek(nilai, "aturan")? {
        data.aturan.push(aturan_dari_json(a)?);
    }
    // Added schema-v1 field: old files without "pengecualian" stay valid.
    if let Some(daftar) = nilai.get("pengecualian") {
        let daftar = daftar
            .larik()
            .ok_or_else(|| "data: 'pengecualian' must be an array / harus larik".to_string())?;
        for p in daftar {
            let subjek = match opsional_teks(p, "subjek")? {
                Some(teks) => Some(
                    Subjek::parse(&teks)
                        .ok_or_else(|| format!("exception/pengecualian: unknown subjek '{teks}' / subjek '{teks}' tidak dikenal"))?,
                ),
                None => None,
            };
            data.pengecualian.push(PengecualianTanggal {
                id: wajib_teks(p, "id", "exception/pengecualian")?,
                tanggal: wajib_teks(p, "tanggal", "exception/pengecualian")?,
                subjek,
                slot_ids: wajib_daftar_teks(p, "slot_ids", "exception/pengecualian")?,
                keterangan: opsional_teks(p, "keterangan")?,
            });
        }
    }
    Ok(data)
}

fn aturan_dari_json(nilai: &Nilai) -> Result<Aturan, String> {
    let id = wajib_teks(nilai, "id", "rule/aturan")?;
    let kekuatan_teks = wajib_teks(nilai, "kekuatan", "rule/aturan")?;
    let kekuatan = Kekuatan::parse(&kekuatan_teks)
        .ok_or_else(|| format!("rule/aturan {id}: unknown kekuatan '{kekuatan_teks}' / kekuatan '{kekuatan_teks}' tidak dikenal"))?;
    let bobot = opsional_u32(nilai, "bobot")?.unwrap_or(1);
    let jenis_teks = wajib_teks(nilai, "jenis", "rule/aturan")?;
    let subjek = |nilai: &Nilai| -> Result<Subjek, String> {
        let s = wajib_teks(nilai, "subjek", "rule/aturan")?;
        Subjek::parse(&s).ok_or_else(|| {
            format!("rule/aturan: unknown subjek '{s}' / subjek '{s}' tidak dikenal")
        })
    };
    let jenis = match jenis_teks.as_str() {
        "larangan" => AturanJenis::Larangan {
            subjek: subjek(nilai)?,
            hari_id: opsional_teks(nilai, "hari_id")?,
            slot_id: opsional_teks(nilai, "slot_id")?,
        },
        "preferensi" => AturanJenis::Preferensi {
            subjek: subjek(nilai)?,
            hari_id: opsional_teks(nilai, "hari_id")?,
            slot_id: opsional_teks(nilai, "slot_id")?,
        },
        "batas_hari" => AturanJenis::BatasHari {
            subjek: subjek(nilai)?,
            hari_ids: wajib_daftar_teks(nilai, "hari_ids", "rule/aturan")?,
        },
        "batas_jam" => AturanJenis::BatasJam {
            subjek: subjek(nilai)?,
            urutan_min: opsional_u32(nilai, "urutan_min")?,
            urutan_maks: opsional_u32(nilai, "urutan_maks")?,
        },
        "tidak_hari_sama" => AturanJenis::TidakHariSama {
            alokasi_ids: wajib_daftar_teks(nilai, "alokasi_ids", "rule/aturan")?,
        },
        "mulai_bersamaan" => AturanJenis::MulaiBersamaan {
            alokasi_ids: wajib_daftar_teks(nilai, "alokasi_ids", "rule/aturan")?,
        },
        "berurutan" => AturanJenis::Berurutan {
            sebelum: wajib_teks(nilai, "sebelum", "rule/aturan")?,
            sesudah: wajib_teks(nilai, "sesudah", "rule/aturan")?,
        },
        "distribusi" => AturanJenis::Distribusi {
            alokasi_id: wajib_teks(nilai, "alokasi_id", "rule/aturan")?,
            maks_jp_per_hari: wajib_u32(nilai, "maks_jp_per_hari", "rule/aturan")?,
        },
        "maks_jp" => AturanJenis::MaksJp {
            subjek: subjek(nilai)?,
            maks_per_hari: opsional_u32(nilai, "maks_per_hari")?,
            maks_per_minggu: opsional_u32(nilai, "maks_per_minggu")?,
        },
        lain => {
            return Err(format!(
                "rule/aturan {id}: unknown jenis '{lain}' / jenis '{lain}' tidak dikenal"
            ))
        }
    };
    Ok(Aturan {
        id,
        kekuatan,
        bobot,
        jenis,
    })
}

/// One placement as a JSON value. Its fields and their order are the
/// document-schema contract (see dokumen.rs); the interface writes
/// exactly the same shape.
pub fn penempatan_ke_json(p: &Penempatan) -> Nilai {
    objek(vec![
        ("alokasi_id", teks_nilai(&p.alokasi_id)),
        ("mapel_id", teks_nilai(&p.mapel_id)),
        ("guru_ids", daftar_teks(&p.guru_ids)),
        ("peserta", daftar_teks(&p.peserta)),
        ("ruang_id", opt_teks(&p.ruang_id)),
        ("hari_id", teks_nilai(&p.hari_id)),
        ("slot_mulai_id", teks_nilai(&p.slot_mulai_id)),
        ("slot_ids", daftar_teks(&p.slot_ids)),
        ("sesi_ke", Nilai::Angka(p.sesi_ke as f64)),
        ("panjang", Nilai::Angka(p.panjang as f64)),
    ])
}

/// Read one placement from JSON with strict shape checking. Fit
/// against the master data (known allocation, consecutive block,
/// conflicts) is the independent validator's job, not this parser's.
pub fn penempatan_dari_json(nilai: &Nilai) -> Result<Penempatan, String> {
    let konteks = "placement/penempatan";
    let slot_ids = wajib_daftar_teks(nilai, "slot_ids", konteks)?;
    if slot_ids.is_empty() {
        return Err(
            "placement/penempatan: 'slot_ids' must not be empty / tidak boleh kosong".into(),
        );
    }
    let panjang = wajib_u32(nilai, "panjang", konteks)?;
    if panjang == 0 {
        return Err("placement/penempatan: 'panjang' must be >= 1 / harus >= 1".into());
    }
    Ok(Penempatan {
        alokasi_id: wajib_teks(nilai, "alokasi_id", konteks)?,
        mapel_id: wajib_teks(nilai, "mapel_id", konteks)?,
        guru_ids: wajib_daftar_teks(nilai, "guru_ids", konteks)?,
        peserta: wajib_daftar_teks(nilai, "peserta", konteks)?,
        ruang_id: opsional_teks(nilai, "ruang_id")?,
        hari_id: wajib_teks(nilai, "hari_id", konteks)?,
        slot_mulai_id: wajib_teks(nilai, "slot_mulai_id", konteks)?,
        slot_ids,
        sesi_ke: wajib_u32(nilai, "sesi_ke", konteks)?,
        panjang,
    })
}

pub fn hasil_ke_json(hasil: &Hasil) -> Nilai {
    objek(vec![
        ("status", teks_nilai(hasil.status.as_str())),
        ("penempatan_parsial", Nilai::Bool(hasil.penempatan_parsial)),
        ("node", Nilai::Angka(hasil.node as f64)),
        ("backtrack", Nilai::Angka(hasil.backtrack as f64)),
        (
            "total_bobot_lunak",
            Nilai::Angka(hasil.total_bobot_lunak as f64),
        ),
        (
            "penempatan",
            Nilai::Larik(hasil.penempatan.iter().map(penempatan_ke_json).collect()),
        ),
        (
            "pelanggaran_lunak",
            Nilai::Larik(
                hasil
                    .pelanggaran_lunak
                    .iter()
                    .map(|p| {
                        objek(vec![
                            ("aturan_id", teks_nilai(&p.aturan_id)),
                            ("bobot", Nilai::Angka(p.bobot as f64)),
                            ("pesan", teks_nilai(&p.pesan)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("alasan_gagal", daftar_teks(&hasil.alasan_gagal)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_dan_serialisasi() {
        let nilai = parse(r#"{"a":[1,-2.5,true,null,"x\né😀"],"b":{}}"#).unwrap();
        let teks = serialisasi(&nilai);
        assert_eq!(parse(&teks).unwrap(), nilai);
    }

    #[test]
    fn parse_galat() {
        assert!(parse("{").is_err());
        assert!(parse("[1,]").is_err());
        assert!(parse("{} sisa").is_err());
        assert!(parse(r#""\uD800x""#).is_err());
        assert!(
            parse(r#"{"a":1,"a":2}"#).is_err(),
            "duplicate key / kunci duplikat"
        );
        assert!(parse("01").is_err(), "leading zero / nol di depan");
        assert!(parse("1.").is_err());
        assert!(parse("1e").is_err());
        assert!(
            parse("1e999").is_err(),
            "non-finite number / angka tak berhingga"
        );
        assert!(parse("-").is_err());
        assert!(parse("+1").is_err());
        assert!(parse("NaN").is_err());
        assert!(parse("Infinity").is_err());
        assert!(
            parse(&format!("\"a{}b\"", '\u{1}')).is_err(),
            "raw control / kontrol mentah"
        );
        assert!(
            parse(r#""\uDC00""#).is_err(),
            "orphan low surrogate / surrogate rendah yatim"
        );
    }

    #[test]
    fn batas_payload_json() {
        let dalam = "[".repeat(BATAS_KEDALAMAN_JSON + 50) + &"]".repeat(BATAS_KEDALAMAN_JSON + 50);
        assert!(
            parse(&dalam).is_err(),
            "nested too deeply / bersarang terlalu dalam"
        );
        let besar = format!("\"{}\"", "x".repeat(BATAS_UKURAN_JSON));
        assert!(
            parse(&besar).is_err(),
            "exceeds the size limit / melebihi batas ukuran"
        );
        let teks_panjang = format!("\"{}\"", "x".repeat(BATAS_PANJANG_TEKS_JSON + 1));
        assert!(
            parse(&teks_panjang).is_err(),
            "text exceeds the limit / teks melebihi batas"
        );
    }

    #[test]
    fn mutasi_acak_tidak_panic() {
        // Deterministic fuzz: byte mutations of a valid JSON example;
        // the parser may accept or reject, but must not panic or hang.
        let contoh = serialisasi(&data_ke_json(&crate::contoh::dummy()));
        let mut keadaan = 0x725B_E11Au64;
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
                let _ = parse(&teks).map(|n| data_dari_json(&n));
            }
        }
    }
}
