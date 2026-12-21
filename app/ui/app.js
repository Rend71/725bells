// Antarmuka prototipe 725Bells.
// Di dalam Tauri, semua kerja berat lewat perintah Rust (bells725-core).
// Di peramban biasa, mode cadangan memakai data dummy tertanam agar
// tampilan dapat dinilai; solver/benchmark/draf Tauri tidak diklaim jalan.
import {
  bebanGuru,
  deteksiBentrok,
  hariTerurut,
  indeksBentrok,
  nilaiAlamatServer,
  petaId,
  pesertaBentrok,
  polaBlok,
  rencanaPindah,
  slotHari,
} from "./logic.mjs";

const tauri = window.__TAURI__?.core;
const invoke = tauri ? (cmd, args) => tauri.invoke(cmd, args) : null;

const keadaan = {
  data: null,
  penempatan: [],
  parsial: false,
  terpilih: -1,
  hariPonsel: null,
  riwayat: [],
  imporTertunda: null,
  solverJalan: false,
};

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

function spanduk(jenis, pesan) {
  const el = $("#spanduk");
  if (!pesan) {
    el.className = "spanduk tersembunyi";
    el.textContent = "";
    return;
  }
  el.className = `spanduk spanduk-${jenis}`;
  el.textContent = pesan;
}

function namaDari(peta, id) {
  return peta.get(id)?.nama || id;
}

function tintMapel(mapelId) {
  let h = 0;
  for (const c of mapelId) h = (h * 31 + c.charCodeAt(0)) % 997;
  return (h % 5) + 1;
}

// --- Navigasi & tema -----------------------------------------------------
const judulView = {
  jadwal: "Jadwal",
  alokasi: "Alokasi",
  susun: "Susun",
  data: "Data",
  profil: "Profil",
};
function tampilView(nama) {
  $$(".view").forEach((v) => v.classList.toggle("aktif", v.id === `view-${nama}`));
  $$(".nav-butir").forEach((b) => b.classList.toggle("aktif", b.dataset.view === nama));
  $("#judul-view").textContent = judulView[nama];
}
$$(".nav-butir").forEach((b) => b.addEventListener("click", () => tampilView(b.dataset.view)));

function terapkanTema(tema) {
  document.documentElement.dataset.theme = tema;
  $("#tombol-tema").textContent = tema === "gelap" ? "Mode terang" : "Mode gelap";
  try {
    localStorage.setItem("725bells-tema", tema);
  } catch {}
}
$("#tombol-tema").addEventListener("click", () => {
  terapkanTema(document.documentElement.dataset.theme === "gelap" ? "terang" : "gelap");
});
terapkanTema(
  (() => {
    try {
      const dariUrl = new URLSearchParams(location.search).get("tema");
      if (dariUrl === "gelap" || dariUrl === "terang") return dariUrl;
      return (
        localStorage.getItem("725bells-tema") ||
        (matchMedia("(prefers-color-scheme: dark)").matches ? "gelap" : "terang")
      );
    } catch {
      return "terang";
    }
  })(),
);

// --- Grid jadwal -----------------------------------------------------------
function modePonsel() {
  return matchMedia("(max-width: 760px)").matches;
}

function kartuTerlihat(kartu) {
  const filter = $("#filter-peserta").value;
  if (!filter) return true;
  return pesertaBentrok(keadaan.data, kartu.peserta, [filter]);
}

function renderGrid() {
  const data = keadaan.data;
  const grid = $("#grid-jadwal");
  grid.innerHTML = "";
  if (!data) return;
  const semuaHari = hariTerurut(data);
  if (!keadaan.hariPonsel) keadaan.hariPonsel = semuaHari[0]?.id;
  const hariTampil = modePonsel()
    ? semuaHari.filter((h) => h.id === keadaan.hariPonsel)
    : semuaHari;
  grid.classList.toggle("satu-hari", modePonsel());
  const slotContoh = slotHari(data, semuaHari[0].id);
  grid.style.gridTemplateRows = `auto repeat(${slotContoh.length}, minmax(64px, auto))`;

  // Pemilih hari (ponsel).
  const pemilih = $("#pemilih-hari");
  pemilih.innerHTML = "";
  for (const hari of semuaHari) {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = hari.nama;
    b.classList.toggle("aktif", hari.id === keadaan.hariPonsel);
    b.addEventListener("click", () => {
      keadaan.hariPonsel = hari.id;
      renderGrid();
    });
    pemilih.append(b);
  }

  const bentrok = deteksiBentrok(data, keadaan.penempatan);
  const indeksRusak = indeksBentrok(bentrok);

  // Jalur (lane) per hari: kartu paralel pada slot sama (mis. dua
  // kelompok agama) tidak boleh saling menimpa. Pewarnaan interval
  // sederhana: kartu yang tumpang tindih waktunya beda jalur.
  const jalurKartu = new Map();
  const jalurPerHari = new Map();
  for (const hari of hariTampil) {
    const kartuHari = keadaan.penempatan
      .map((kartu, indeks) => ({ kartu, indeks }))
      .filter(({ kartu }) => kartu.hari_id === hari.id && kartuTerlihat(kartu))
      .sort((a, b) => {
        const sa = data.slot.find((s) => s.id === a.kartu.slot_mulai_id)?.urutan ?? 0;
        const sb = data.slot.find((s) => s.id === b.kartu.slot_mulai_id)?.urutan ?? 0;
        return sa - sb || b.kartu.panjang - a.kartu.panjang;
      });
    const akhirJalur = [];
    for (const { kartu, indeks } of kartuHari) {
      const mulai = data.slot.find((s) => s.id === kartu.slot_mulai_id)?.urutan ?? 1;
      const akhir = mulai + kartu.panjang - 1;
      let jalur = akhirJalur.findIndex((akhirLama) => akhirLama < mulai);
      if (jalur < 0) {
        jalur = akhirJalur.length;
        akhirJalur.push(akhir);
      } else {
        akhirJalur[jalur] = akhir;
      }
      jalurKartu.set(indeks, jalur);
    }
    jalurPerHari.set(hari.id, Math.max(1, akhirJalur.length));
  }
  const kolomAwalHari = new Map();
  {
    let kolom = 2;
    for (const hari of hariTampil) {
      kolomAwalHari.set(hari.id, kolom);
      kolom += jalurPerHari.get(hari.id);
    }
    const totalJalur = hariTampil.reduce((n, h) => n + jalurPerHari.get(h.id), 0);
    grid.style.gridTemplateColumns = `64px repeat(${totalJalur}, minmax(104px, 1fr))`;
  }

  // Kepala hari + label jam.
  const sudut = document.createElement("div");
  sudut.className = "sel-kepala";
  sudut.textContent = "Jam";
  grid.append(sudut);
  hariTampil.forEach((hari) => {
    const el = document.createElement("div");
    el.className = "sel-kepala";
    el.style.gridColumn = `${kolomAwalHari.get(hari.id)} / span ${jalurPerHari.get(hari.id)}`;
    el.style.gridRow = "1";
    el.textContent = hari.tanggal ? `${hari.nama} · ${hari.tanggal}` : hari.nama;
    grid.append(el);
  });
  slotContoh.forEach((slot, i) => {
    const el = document.createElement("div");
    el.className = "sel-jam";
    el.style.gridColumn = "1";
    el.style.gridRow = String(i + 2);
    el.innerHTML = slot.jenis === "istirahat"
      ? `<strong>—</strong>${slot.mulai}`
      : `<strong>${slot.urutan}</strong>${slot.mulai}–${slot.selesai}`;
    grid.append(el);
  });

  // Sel slot (target ketuk/seret).
  hariTampil.forEach((hari) => {
    for (const slot of slotHari(data, hari.id)) {
      const el = document.createElement("div");
      el.className = "sel-slot" + (slot.jenis === "istirahat" ? " istirahat" : " tujuan");
      el.style.gridColumn = `${kolomAwalHari.get(hari.id)} / span ${jalurPerHari.get(hari.id)}`;
      el.style.gridRow = String(slot.urutan + 1);
      el.dataset.hari = hari.id;
      el.dataset.urutan = String(slot.urutan);
      if (slot.jenis === "istirahat") el.textContent = "Istirahat";
      el.addEventListener("click", () => ketukSlot(hari.id, slot.urutan));
      el.addEventListener("dragover", (e) => {
        if (slot.jenis !== "belajar") return;
        e.preventDefault();
        el.classList.add("seret-atas");
      });
      el.addEventListener("dragleave", () => el.classList.remove("seret-atas"));
      el.addEventListener("drop", (e) => {
        e.preventDefault();
        el.classList.remove("seret-atas");
        const indeks = Number(e.dataTransfer.getData("text/plain"));
        if (Number.isInteger(indeks)) pindahKartu(indeks, hari.id, slot.urutan);
      });
      grid.append(el);
    }
  });

  // Kartu penempatan.
  const mapel = petaId(data.mapel);
  const guru = petaId(data.guru);
  const ruang = petaId(data.ruang);
  const rombel = petaId(data.rombel);
  const kelompok = petaId(data.kelompok);
  const namaPeserta = (id) => rombel.get(id)?.nama || kelompok.get(id)?.nama || id;
  const alokasi = petaId(data.alokasi);

  keadaan.penempatan.forEach((kartu, indeks) => {
    if (!kartuTerlihat(kartu)) return;
    if (!kolomAwalHari.has(kartu.hari_id)) return;
    const kolom = kolomAwalHari.get(kartu.hari_id) + (jalurKartu.get(indeks) || 0);
    const slotMulai = data.slot.find((s) => s.id === kartu.slot_mulai_id);
    if (!slotMulai) return;
    const el = document.createElement("article");
    el.className = `kartu-jadwal tint-${tintMapel(kartu.mapel_id)}`;
    if (indeks === keadaan.terpilih) el.classList.add("terpilih");
    if (indeksRusak.has(indeks)) el.classList.add("bentrok");
    el.style.gridColumn = String(kolom);
    el.style.gridRow = `${slotMulai.urutan + 1} / span ${kartu.panjang}`;
    el.draggable = true;
    el.tabIndex = 0;
    el.setAttribute("role", "button");
    const modeGabungan = alokasi.get(kartu.alokasi_id)?.mode === "gabungan";
    const pil = [];
    if (kartu.panjang > 1) pil.push(`<span class="pil">▦ Blok ${kartu.panjang} JP</span>`);
    if (modeGabungan) pil.push(`<span class="pil">⇶ Gabungan</span>`);
    if (indeksRusak.has(indeks)) pil.push(`<span class="pil pil-bentrok">⚠ Bentrok</span>`);
    el.innerHTML = `
      <span class="mapel">${namaDari(mapel, kartu.mapel_id)}</span>
      <span class="meta">${kartu.peserta.map(namaPeserta).join(" + ")}</span>
      <span class="meta">${kartu.guru_ids.map((g) => namaDari(guru, g)).join(", ")}${kartu.ruang_id ? ` · ${namaDari(ruang, kartu.ruang_id)}` : ""}</span>
      ${pil.length ? `<span class="lencana-baris">${pil.join("")}</span>` : ""}`;
    el.addEventListener("click", (e) => {
      e.stopPropagation();
      pilihKartu(indeks);
    });
    el.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        pilihKartu(indeks);
      }
    });
    el.addEventListener("dragstart", (e) => {
      e.dataTransfer.setData("text/plain", String(indeks));
      e.dataTransfer.effectAllowed = "move";
      pilihKartu(indeks, false);
    });
    grid.append(el);
  });

  renderBentrok(bentrok);
  renderDetail();
}

function renderBentrok(bentrok) {
  const el = $("#isi-bentrok");
  if (!bentrok.length) {
    el.textContent = "✓ Tidak ada bentrok guru, peserta, atau ruang.";
    return;
  }
  el.innerHTML = `<ul class="daftar-bentrok">${bentrok
    .map((b) => `<li>⚠ ${b.pesan}</li>`)
    .join("")}</ul>`;
}

function pilihKartu(indeks, render = true) {
  keadaan.terpilih = keadaan.terpilih === indeks ? -1 : indeks;
  if (render) renderGrid();
}

function renderDetail() {
  const el = $("#detail-kartu");
  const kartu = keadaan.penempatan[keadaan.terpilih];
  if (!kartu) {
    el.innerHTML = `<h2>Kartu terpilih</h2><p class="catatan">Belum ada kartu dipilih. Ketuk satu kartu pada grid.</p>`;
    return;
  }
  const data = keadaan.data;
  const hari = data.hari.find((h) => h.id === kartu.hari_id);
  const slot = data.slot.find((s) => s.id === kartu.slot_mulai_id);
  el.innerHTML = `
    <h2>${namaDari(petaId(data.mapel), kartu.mapel_id)}</h2>
    <dl class="statistik">
      <div><dt>Hari</dt><dd>${hari?.nama || kartu.hari_id}</dd></div>
      <div><dt>Mulai</dt><dd>Jam ${slot?.urutan ?? "?"} · ${slot?.mulai ?? ""}</dd></div>
      <div><dt>Panjang</dt><dd>${kartu.panjang} JP</dd></div>
      <div><dt>Peserta</dt><dd>${kartu.peserta.join(" + ")}</dd></div>
    </dl>
    <p class="catatan">Ketuk slot tujuan pada grid untuk memindah kartu ini sebagai satu kesatuan, atau seret kartunya.</p>`;
}

function simpanRiwayat() {
  keadaan.riwayat.push(JSON.stringify(keadaan.penempatan));
  if (keadaan.riwayat.length > 50) keadaan.riwayat.shift();
  $("#tombol-urungkan").disabled = false;
}

function pindahKartu(indeks, hariId, urutan) {
  const kartu = keadaan.penempatan[indeks];
  if (!kartu) return;
  const rencana = rencanaPindah(keadaan.data, kartu, hariId, urutan);
  if (!rencana.ok) {
    spanduk("awas", `⚠ ${rencana.alasan}`);
    return;
  }
  simpanRiwayat();
  keadaan.penempatan[indeks] = rencana.kartuBaru;
  keadaan.terpilih = indeks;
  const bentrok = deteksiBentrok(keadaan.data, keadaan.penempatan);
  spanduk(
    bentrok.length ? "awas" : "sukses",
    bentrok.length
      ? `⚠ Kartu dipindah, tetapi ada ${bentrok.length} bentrok. Lihat panel Bentrok.`
      : "✓ Kartu dipindah tanpa bentrok.",
  );
  renderGrid();
}

function ketukSlot(hariId, urutan) {
  if (keadaan.terpilih >= 0) pindahKartu(keadaan.terpilih, hariId, urutan);
}

$("#tombol-urungkan").addEventListener("click", () => {
  const sebelum = keadaan.riwayat.pop();
  if (!sebelum) return;
  keadaan.penempatan = JSON.parse(sebelum);
  keadaan.terpilih = -1;
  $("#tombol-urungkan").disabled = keadaan.riwayat.length === 0;
  spanduk("info", "Pemindahan terakhir diurungkan.");
  renderGrid();
});
$("#filter-peserta").addEventListener("change", renderGrid);
matchMedia("(max-width: 760px)").addEventListener("change", renderGrid);

// --- Alokasi ---------------------------------------------------------------
function renderAlokasi() {
  const data = keadaan.data;
  if (!data) return;
  const mapel = petaId(data.mapel);
  const guru = petaId(data.guru);
  const ruang = petaId(data.ruang);
  const rombel = petaId(data.rombel);
  const kelompok = petaId(data.kelompok);
  const namaPeserta = (id) => rombel.get(id)?.nama || kelompok.get(id)?.nama || id;
  $("#tabel-alokasi tbody").innerHTML = data.alokasi
    .map(
      (a) => `<tr>
        <td><strong>${namaDari(mapel, a.mapel_id)}</strong></td>
        <td>${a.guru_ids.map((g) => namaDari(guru, g)).join(", ")}</td>
        <td>${a.peserta.map(namaPeserta).join(" + ")}</td>
        <td>${a.ruang_ids.length ? a.ruang_ids.map((r) => namaDari(ruang, r)).join(", ") : "—"}</td>
        <td>${a.total_jp}</td><td>${a.blok}</td><td>${polaBlok(a.total_jp, a.blok)}</td>
        <td>${a.mode === "gabungan" ? "⇶ Gabungan" : "Terpisah"}</td></tr>`,
    )
    .join("");
  const beban = bebanGuru(data);
  $("#daftar-beban").innerHTML = data.guru
    .map(
      (g) =>
        `<li><span>${g.nama}</span><strong>${beban.get(g.id) || 0} JP/minggu</strong></li>`,
    )
    .join("");
  const filter = $("#filter-peserta");
  const nilaiLama = filter.value;
  filter.innerHTML =
    `<option value="">Semua peserta</option>` +
    [...data.rombel, ...data.kelompok]
      .map((p) => `<option value="${p.id}">${p.nama}</option>`)
      .join("");
  filter.value = nilaiLama;
}

// --- Solver & benchmark ------------------------------------------------------
function statistikSolver(html) {
  $("#statistik-solver").innerHTML = html;
}

async function jalankanSolver() {
  if (!keadaan.data || keadaan.solverJalan) return;
  if (!invoke) {
    spanduk(
      "awas",
      "⚠ Mode peramban: solver Tauri tidak tersedia. Grid menampilkan hasil demo dummy tertanam.",
    );
    tampilView("jadwal");
    return;
  }
  keadaan.solverJalan = true;
  $("#tombol-susun").disabled = true;
  $("#tombol-susun-cepat").disabled = true;
  $("#tombol-batal").disabled = false;
  $("#progres-solver").classList.remove("tersembunyi");
  $("#progres-teks").textContent = "Solver berjalan di perangkat…";
  $("#progres-isi").style.width = "5%";
  try {
    const teks = await invoke("selesaikan", {
      dataJson: JSON.stringify(keadaan.data),
      batasWaktuDetik: Number($("#batas-waktu").value || 30),
    });
    const hasil = JSON.parse(teks);
    keadaan.penempatan = hasil.hasil.penempatan;
    keadaan.parsial = hasil.hasil.penempatan_parsial;
    keadaan.terpilih = -1;
    keadaan.riwayat = [];
    $("#tombol-urungkan").disabled = true;
    const h = hasil.hasil;
    statistikSolver(`
      <div><dt>Status</dt><dd>${h.status}</dd></div>
      <div><dt>Sesi terpasang</dt><dd>${h.penempatan.length}</dd></div>
      <div><dt>Node</dt><dd>${h.node}</dd></div>
      <div><dt>Backtrack</dt><dd>${h.backtrack}</dd></div>
      <div><dt>Bobot lunak</dt><dd>${h.total_bobot_lunak}</dd></div>
      <div><dt>Waktu</dt><dd>${hasil.waktu_ms} ms</dd></div>
      <div><dt>Validator</dt><dd>${hasil.validator.sah ? "✓ sah" : "✗ masalah"}${hasil.validator.lengkap ? " + lengkap" : ""}</dd></div>`);
    const pelanggaran = h.pelanggaran_lunak || [];
    $("#pelanggaran").innerHTML = pelanggaran.length
      ? `<h3>Pelanggaran lunak</h3><ul>${pelanggaran.map((p) => `<li>${p.pesan} (bobot ${p.bobot})</li>`).join("")}</ul>`
      : `<p class="catatan">Tidak ada pelanggaran aturan lunak.</p>`;
    const lencana = $("#lencana-status");
    if (h.status === "berhasil") {
      lencana.className = "lencana lencana-sukses";
      lencana.textContent = `✓ Berhasil · ${h.penempatan.length} sesi`;
      spanduk("sukses", "✓ Solver berhasil dan validator independen menyatakan sah + lengkap.");
    } else {
      lencana.className = "lencana lencana-awas";
      lencana.textContent = `⚠ ${h.status} · parsial`;
      spanduk(
        "awas",
        `⚠ Status ${h.status}: penempatan parsial untuk diagnosis, bukan jadwal jadi. ${(h.alasan_gagal || []).join("; ")}`,
      );
    }
    renderGrid();
  } catch (e) {
    spanduk("bahaya", `✗ Solver gagal dijalankan: ${e}`);
  } finally {
    keadaan.solverJalan = false;
    $("#tombol-susun").disabled = false;
    $("#tombol-susun-cepat").disabled = false;
    $("#tombol-batal").disabled = true;
    $("#progres-solver").classList.add("tersembunyi");
  }
}
$("#tombol-susun").addEventListener("click", jalankanSolver);
$("#tombol-susun-cepat").addEventListener("click", async () => {
  tampilView("susun");
  await jalankanSolver();
  tampilView("jadwal");
});
$("#tombol-batal").addEventListener("click", async () => {
  if (invoke) await invoke("batalkan_solver");
  $("#progres-teks").textContent = "Pembatalan diminta…";
});
if (window.__TAURI__?.event) {
  window.__TAURI__.event.listen("progres-solver", (e) => {
    try {
      const p = typeof e.payload === "string" ? JSON.parse(e.payload) : e.payload;
      const persen = p.total_unit ? Math.round((p.terdalam / p.total_unit) * 100) : 0;
      $("#progres-isi").style.width = `${Math.max(5, persen)}%`;
      $("#progres-teks").textContent =
        `Node ${p.node} · terdalam ${p.terdalam}/${p.total_unit} unit · ${p.berlalu_ms} ms`;
    } catch {}
  });
}

$$("[data-benchmark]").forEach((tombol) =>
  tombol.addEventListener("click", async () => {
    if (!invoke) {
      spanduk("awas", "⚠ Benchmark memerlukan aplikasi Tauri (solver Rust di perangkat).");
      return;
    }
    tombol.disabled = true;
    try {
      const baris = JSON.parse(
        await invoke("benchmark", { ukuran: tombol.dataset.benchmark, seed: 725 }),
      );
      const tbody = $("#tabel-benchmark tbody");
      if (tbody.querySelector("td[colspan]")) tbody.innerHTML = "";
      tbody.insertAdjacentHTML(
        "beforeend",
        `<tr><td>${baris.ukuran}</td><td>${baris.unit}</td><td>${baris.status}</td><td>${baris.node}</td><td>${baris.bobot_lunak}</td><td>${baris.waktu_ms} ms</td><td>${baris.validator_sah ? "✓ sah" : "✗"}${baris.validator_lengkap ? " + lengkap" : ""}</td></tr>`,
      );
    } catch (e) {
      spanduk("bahaya", `✗ Benchmark gagal: ${e}`);
    } finally {
      tombol.disabled = false;
    }
  }),
);

// --- Data: impor/ekspor/draf -------------------------------------------------
$("#berkas-impor").addEventListener("change", (e) => {
  const berkas = e.target.files[0];
  if (berkas) {
    $("#format-impor").value = berkas.name.toLowerCase().endsWith(".csv") ? "csv" : "json";
  }
});

$("#tombol-dry-run").addEventListener("click", async () => {
  const berkas = $("#berkas-impor").files[0];
  if (!berkas) {
    spanduk("awas", "⚠ Pilih berkas JSON/CSV dulu.");
    return;
  }
  const isi = await berkas.text();
  const format = $("#format-impor").value;
  try {
    let hasil;
    if (invoke) {
      hasil = JSON.parse(
        await invoke("impor_dry_run", {
          format,
          isi,
          dataJsonSekarang: JSON.stringify(keadaan.data),
        }),
      );
    } else if (format === "json") {
      const dataBaru = JSON.parse(isi);
      hasil = { data_baru: dataBaru, diff: ["(mode peramban: diff rinci memerlukan Tauri)"], ada_galat: false, masalah: [] };
    } else {
      throw new Error("impor CSV memerlukan aplikasi Tauri");
    }
    keadaan.imporTertunda = hasil.ada_galat ? null : hasil.data_baru;
    $("#tombol-terapkan").disabled = !keadaan.imporTertunda;
    $("#hasil-impor").innerHTML = `
      <p>${hasil.ada_galat ? "✗ Ada galat validasi; impor ditolak." : "✓ Terbaca dan valid."}
      Perbedaan terhadap data sekarang: <strong>${hasil.diff.length}</strong> entri.</p>
      ${hasil.masalah?.length ? `<ul>${hasil.masalah.map((m) => `<li>[${m.tingkat}] ${m.pesan}</li>`).join("")}</ul>` : ""}
      ${hasil.diff.length ? `<div class="diff-daftar">${hasil.diff.join("<br>")}</div>` : "<p>Tidak ada perbedaan.</p>"}
      <p>Belum diterapkan. Periksa diff, lalu tekan Terapkan bila setuju.</p>`;
  } catch (e) {
    keadaan.imporTertunda = null;
    $("#tombol-terapkan").disabled = true;
    $("#hasil-impor").textContent = `✗ Impor ditolak: ${e}`;
  }
});

$("#tombol-terapkan").addEventListener("click", () => {
  if (!keadaan.imporTertunda) return;
  keadaan.data = keadaan.imporTertunda;
  keadaan.imporTertunda = null;
  keadaan.penempatan = [];
  keadaan.terpilih = -1;
  $("#tombol-terapkan").disabled = true;
  $("#sumber-data").textContent = "Data hasil impor eksplisit (belum disusun)";
  $("#lencana-status").className = "lencana lencana-awas";
  $("#lencana-status").textContent = "⚠ Belum disusun";
  renderAlokasi();
  renderGrid();
  spanduk("info", "Data impor diterapkan atas konfirmasi Anda. Jalankan solver dari tab Susun.");
  tampilView("susun");
});

async function ekspor(format) {
  try {
    const isi = invoke
      ? await invoke("ekspor_teks", { format, dataJson: JSON.stringify(keadaan.data) })
      : format === "json"
        ? JSON.stringify(keadaan.data, null, 2)
        : (() => { throw new Error("ekspor CSV memerlukan aplikasi Tauri"); })();
    const url = URL.createObjectURL(
      new Blob([isi], { type: format === "json" ? "application/json" : "text/csv" }),
    );
    const a = document.createElement("a");
    a.href = url;
    a.download = `725bells-data.${format}`;
    a.click();
    URL.revokeObjectURL(url);
  } catch (e) {
    spanduk("bahaya", `✗ Ekspor gagal: ${e}`);
  }
}
$("#ekspor-json").addEventListener("click", () => ekspor("json"));
$("#ekspor-csv").addEventListener("click", () => ekspor("csv"));

async function segarkanDaftarDraf() {
  const pilih = $("#daftar-draf");
  try {
    const nama = invoke
      ? JSON.parse(await invoke("daftar_draf")).draf
      : JSON.parse(localStorage.getItem("725bells-draf-nama") || "[]");
    pilih.innerHTML = nama.length
      ? nama.map((n) => `<option value="${n}">${n}</option>`).join("")
      : `<option value="">(belum ada draf)</option>`;
  } catch {
    pilih.innerHTML = `<option value="">(daftar draf tidak terbaca)</option>`;
  }
}
$("#tombol-simpan-draf").addEventListener("click", async () => {
  const nama = $("#nama-draf").value.trim();
  if (!nama) {
    spanduk("awas", "⚠ Isi nama draf dulu.");
    return;
  }
  try {
    if (invoke) {
      await invoke("simpan_draf", { nama, dataJson: JSON.stringify(keadaan.data) });
    } else {
      localStorage.setItem(`725bells-draf:${nama}`, JSON.stringify(keadaan.data));
      const daftar = JSON.parse(localStorage.getItem("725bells-draf-nama") || "[]");
      if (!daftar.includes(nama)) daftar.push(nama);
      localStorage.setItem("725bells-draf-nama", JSON.stringify(daftar));
    }
    $("#status-draf").textContent = `✓ Draf "${nama}" tersimpan lokal (offline).`;
    await segarkanDaftarDraf();
  } catch (e) {
    $("#status-draf").textContent = `✗ Gagal menyimpan draf: ${e}`;
  }
});
$("#tombol-muat-draf").addEventListener("click", async () => {
  const nama = $("#daftar-draf").value;
  if (!nama) return;
  try {
    const hasil = invoke
      ? JSON.parse(await invoke("muat_draf", { nama }))
      : { data: JSON.parse(localStorage.getItem(`725bells-draf:${nama}`)), sumber: `draf peramban "${nama}"` };
    keadaan.data = hasil.data;
    keadaan.penempatan = [];
    $("#sumber-data").textContent = hasil.sumber;
    renderAlokasi();
    renderGrid();
    $("#status-draf").textContent = `✓ Draf "${nama}" dimuat. Jalankan solver untuk menyusun jadwal.`;
  } catch (e) {
    $("#status-draf").textContent = `✗ Gagal memuat draf: ${e}`;
  }
});

// --- Profil server -------------------------------------------------------------
$$('input[name="mode-profil"]').forEach((radio) =>
  radio.addEventListener("change", () => {
    const server = radio.value === "server" && radio.checked;
    $("#form-server").classList.toggle("tersembunyi", !server);
    $("#lencana-mode").textContent = server ? "Profil server (belum terhubung)" : "Mode lokal · offline";
  }),
);
$("#tombol-periksa-alamat").addEventListener("click", async () => {
  const alamat = $("#alamat-server").value;
  const cermin = nilaiAlamatServer(alamat);
  let hasil;
  try {
    hasil = invoke
      ? JSON.parse(await invoke("periksa_alamat_server", { alamat }))
      : {
          diterima: cermin.diterima,
          ternormalisasi: alamat.trim().replace(/\/$/, ""),
          host: cermin.host || "",
          peringatan: cermin.peringatan,
          galat: cermin.galat,
          sidik_konfigurasi: "(dihitung Rust di aplikasi Tauri)",
          catatan: "Mode peramban: penilaian cermin lokal; keputusan akhir dari Rust.",
        };
  } catch (e) {
    spanduk("bahaya", `✗ Pemeriksaan alamat gagal: ${e}`);
    return;
  }
  $("#hasil-alamat").innerHTML = `
    ${hasil.galat.length ? `<p class="spanduk spanduk-bahaya">✗ ${hasil.galat.join(" ")}</p>` : ""}
    ${hasil.peringatan.map((p) => `<p class="spanduk spanduk-awas">⚠ ${p}</p>`).join("")}
    ${hasil.diterima ? `<p class="spanduk spanduk-info">Alamat diterima bentuknya. ${hasil.catatan}</p>` : ""}`;
  const konfirmasi = $("#konfirmasi-identitas");
  konfirmasi.classList.toggle("tersembunyi", !hasil.diterima);
  if (hasil.diterima) {
    $("#konf-alamat").textContent = hasil.ternormalisasi;
    $("#konf-sidik").textContent = hasil.sidik_konfigurasi;
    $("#centang-konfirmasi").checked = false;
    $("#tombol-login").disabled = true;
  }
});
$("#centang-konfirmasi").addEventListener("change", (e) => {
  // Tetap nonaktif: login jaringan belum ada pada prototipe, centang
  // hanya membuktikan alur konfirmasi sebelum kredensial.
  $("#tombol-login").disabled = true;
  if (e.target.checked) {
    spanduk("info", "Konfirmasi dicatat pada layar ini. Login jaringan belum ada pada prototipe; tidak ada kredensial yang dikirim.");
  }
});

// --- Muat awal -------------------------------------------------------------------
async function muatAwal() {
  try {
    if (invoke) {
      const hasil = JSON.parse(await invoke("muat_dummy"));
      keadaan.data = hasil.data;
      $("#sumber-data").textContent = `${hasil.sumber} · ${hasil.ringkasan.alokasi} alokasi · ${hasil.ringkasan.unit} unit`;
      renderAlokasi();
      renderGrid();
      await segarkanDaftarDraf();
      await jalankanSolver();
    } else {
      keadaan.data = structuredClone(window.DUMMY_725);
      keadaan.penempatan = structuredClone(window.HASIL_DEMO_725.penempatan);
      $("#sumber-data").textContent = "Mode peramban · data dummy generik + hasil demo tertanam";
      $("#lencana-status").className = "lencana lencana-sukses";
      $("#lencana-status").textContent = `✓ Demo · ${keadaan.penempatan.length} sesi`;
      renderAlokasi();
      renderGrid();
      await segarkanDaftarDraf();
    }
  } catch (e) {
    spanduk("bahaya", `✗ Gagal memuat data awal: ${e}`);
  }
}
muatAwal();
