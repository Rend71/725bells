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
import {
  bahasaSah,
  buatPenerjemah,
  KUNCI_BAHASA,
  labelDummy,
  terjemahkanPesanRust,
} from "./i18n.mjs";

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
  bahasa: "id",
  viewAktif: "jadwal",
  dataDummy: false,
  sumber: { kunci: "umum.memuat", parameter: {} },
  lencana: null,
  spanduk: null,
  hasilSolver: null,
  benchmark: [],
  hasilImpor: null,
  statusDraf: null,
  hasilAlamat: null,
  modeProfil: "lokal",
  progres: null,
};

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

let t = buatPenerjemah("id");
const pesanRust = (pesan) => terjemahkanPesanRust(pesan, keadaan.bahasa);
const namaTampil = (nama) => labelDummy(nama, keadaan.bahasa, keadaan.dataDummy);
const galatTampil = (galat) => {
  const teks = String(galat?.message || galat || "");
  return teks.includes(".") && !teks.includes(" ") ? t(teks) : pesanRust(teks);
};

function spanduk(jenis, pesan, parameter = {}) {
  keadaan.spanduk = pesan ? { jenis, kunci: pesan, parameter } : null;
  renderSpanduk();
}
function renderSpanduk() {
  const el = $("#spanduk");
  if (!keadaan.spanduk) {
    el.className = "spanduk tersembunyi";
    el.textContent = "";
    return;
  }
  const { jenis, kunci, parameter } = keadaan.spanduk;
  el.className = `spanduk spanduk-${jenis}`;
  el.textContent = t(kunci, parameter);
}
function renderSumber() {
  const parameter = { ...keadaan.sumber.parameter };
  if (keadaan.sumber.kunci === "sumber.ringkasanDummy") parameter.sumber = t("sumber.dummy");
  $("#sumber-data").textContent = t(keadaan.sumber.kunci, parameter);
}
function renderLencana() {
  const el = $("#lencana-status");
  if (!keadaan.lencana) { el.textContent = "—"; return; }
  el.className = `lencana ${keadaan.lencana.kelas}`;
  el.textContent = t(keadaan.lencana.kunci, keadaan.lencana.parameter);
}
function statusTampil(status) {
  return t(`status.${status === "batas_waktu" ? "batasWaktu" : status === "batas_node" ? "batasNode" : status}`);
}

function namaDari(peta, id) {
  return namaTampil(peta.get(id)?.nama || id);
}

function tintMapel(mapelId) {
  let h = 0;
  for (const c of mapelId) h = (h * 31 + c.charCodeAt(0)) % 997;
  return (h % 5) + 1;
}

// --- Navigasi, tema & bahasa ---------------------------------------------
function tampilView(nama) {
  keadaan.viewAktif = nama;
  $$(".view").forEach((v) => v.classList.toggle("aktif", v.id === `view-${nama}`));
  $$(".nav-butir").forEach((b) => b.classList.toggle("aktif", b.dataset.view === nama));
  $("#judul-view").textContent = t(`nav.${nama}`);
}
$$(".nav-butir").forEach((b) => b.addEventListener("click", () => tampilView(b.dataset.view)));

function terapkanTema(tema) {
  document.documentElement.dataset.theme = tema;
  $("#tombol-tema").textContent = t(tema === "gelap" ? "tema.terang" : "tema.gelap");
  try { localStorage.setItem("725bells-tema", tema); } catch {}
}
$("#tombol-tema").addEventListener("click", () => {
  terapkanTema(document.documentElement.dataset.theme === "gelap" ? "terang" : "gelap");
});

function terapkanBahasa(bahasa, simpan = true) {
  keadaan.bahasa = bahasaSah(bahasa);
  t = buatPenerjemah(keadaan.bahasa);
  document.documentElement.lang = keadaan.bahasa;
  document.title = "725Bells — Seven to Five Bells";
  const dinamis = new Set(["judul-view", "sumber-data", "lencana-mode", "isi-bentrok", "hasil-impor", "progres-teks"]);
  $$("[data-i18n]").forEach((el) => {
    if (!dinamis.has(el.id)) el.textContent = t(el.dataset.i18n);
  });
  $$("[data-i18n-aria]").forEach((el) => el.setAttribute("aria-label", t(el.dataset.i18nAria)));
  $$("[data-i18n-placeholder]").forEach((el) => { el.placeholder = t(el.dataset.i18nPlaceholder); });
  $$("[data-bahasa]").forEach((b) => {
    const aktif = b.dataset.bahasa === keadaan.bahasa;
    b.setAttribute("aria-pressed", String(aktif));
    b.title = t(aktif ? `bahasa.${b.dataset.bahasa}` : b.dataset.bahasa === "en" ? "bahasa.gantiKeEn" : "bahasa.gantiKeId");
    b.setAttribute("aria-label", b.title);
  });
  if (simpan) {
    try { localStorage.setItem(KUNCI_BAHASA, keadaan.bahasa); } catch {}
  }
  terapkanTema(document.documentElement.dataset.theme || "terang");
  tampilView(keadaan.viewAktif);
  renderSumber();
  renderLencana();
  renderSpanduk();
  $("#lencana-mode").textContent = t(keadaan.modeProfil === "server" ? "mode.serverBelum" : "mode.lokalOffline");
  if (keadaan.data) {
    renderAlokasi();
    renderGrid();
  }
  renderHasilSolver();
  renderBenchmark();
  renderHasilImpor();
  renderStatusDraf();
  renderHasilAlamat();
  segarkanDaftarDraf();
}
$$("[data-bahasa]").forEach((b) => b.addEventListener("click", () => terapkanBahasa(b.dataset.bahasa)));
keadaan.bahasa = bahasaSah((() => {
  try {
    return new URLSearchParams(location.search).get("lang") || localStorage.getItem(KUNCI_BAHASA) || "id";
  } catch { return "id"; }
})());
t = buatPenerjemah(keadaan.bahasa);
terapkanTema((() => {
  try {
    const dariUrl = new URLSearchParams(location.search).get("tema");
    if (dariUrl === "gelap" || dariUrl === "terang") return dariUrl;
    return localStorage.getItem("725bells-tema") ||
      (matchMedia("(prefers-color-scheme: dark)").matches ? "gelap" : "terang");
  } catch { return "terang"; }
})());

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
    b.textContent = namaTampil(hari.nama);
    b.setAttribute("aria-selected", String(hari.id === keadaan.hariPonsel));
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
  sudut.textContent = t("jadwal.jam");
  grid.append(sudut);
  hariTampil.forEach((hari) => {
    const el = document.createElement("div");
    el.className = "sel-kepala";
    el.style.gridColumn = `${kolomAwalHari.get(hari.id)} / span ${jalurPerHari.get(hari.id)}`;
    el.style.gridRow = "1";
    el.textContent = hari.tanggal ? `${namaTampil(hari.nama)} · ${hari.tanggal}` : namaTampil(hari.nama);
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
      if (slot.jenis === "istirahat") el.textContent = t("jadwal.istirahat");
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
  const namaPeserta = (id) => namaTampil(rombel.get(id)?.nama || kelompok.get(id)?.nama || id);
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
    if (kartu.panjang > 1) pil.push(`<span class="pil">${t("jadwal.blok", { panjang: kartu.panjang })}</span>`);
    if (modeGabungan) pil.push(`<span class="pil">${t("jadwal.gabungan")}</span>`);
    if (indeksRusak.has(indeks)) pil.push(`<span class="pil pil-bentrok">${t("jadwal.bentrokPil")}</span>`);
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
    el.textContent = t("jadwal.tidakAdaBentrok");
    return;
  }
  el.innerHTML = `<ul class="daftar-bentrok">${bentrok
    .map((b) => `<li>⚠ ${t(b.kode, Object.fromEntries(Object.entries(b.parameter).map(([k, v]) => [k, namaTampil(v)])))}</li>`)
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
    el.innerHTML = `<h2>${t("jadwal.kartuTerpilih")}</h2><p class="catatan">${t("jadwal.belumDipilih")}</p>`;
    return;
  }
  const data = keadaan.data;
  const hari = data.hari.find((h) => h.id === kartu.hari_id);
  const slot = data.slot.find((s) => s.id === kartu.slot_mulai_id);
  el.innerHTML = `
    <h2>${namaDari(petaId(data.mapel), kartu.mapel_id)}</h2>
    <dl class="statistik">
      <div><dt>${t("detail.hari")}</dt><dd>${namaTampil(hari?.nama || kartu.hari_id)}</dd></div>
      <div><dt>${t("detail.mulai")}</dt><dd>${t("detail.jamKe", { urutan: slot?.urutan ?? "?", mulai: slot?.mulai ?? "" })}</dd></div>
      <div><dt>${t("detail.panjang")}</dt><dd>${kartu.panjang} ${keadaan.bahasa === "en" ? "periods" : "JP"}</dd></div>
      <div><dt>${t("detail.peserta")}</dt><dd>${kartu.peserta.join(" + ")}</dd></div>
    </dl>
    <p class="catatan">${t("detail.petunjuk")}</p>`;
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
    spanduk("awas", "pindah.alasan", { alasan: t(rencana.kode) });
    return;
  }
  simpanRiwayat();
  keadaan.penempatan[indeks] = rencana.kartuBaru;
  keadaan.terpilih = indeks;
  const bentrok = deteksiBentrok(keadaan.data, keadaan.penempatan);
  spanduk(
    bentrok.length ? "awas" : "sukses",
    bentrok.length ? "pindah.berhasilBentrok" : "pindah.berhasil",
    { jumlah: bentrok.length },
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
  spanduk("info", "pindah.diurungkan");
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
  const namaPeserta = (id) => namaTampil(rombel.get(id)?.nama || kelompok.get(id)?.nama || id);
  $("#tabel-alokasi tbody").innerHTML = data.alokasi
    .map(
      (a) => `<tr>
        <td><strong>${namaDari(mapel, a.mapel_id)}</strong></td>
        <td>${a.guru_ids.map((g) => namaDari(guru, g)).join(", ")}</td>
        <td>${a.peserta.map(namaPeserta).join(" + ")}</td>
        <td>${a.ruang_ids.length ? a.ruang_ids.map((r) => namaDari(ruang, r)).join(", ") : "—"}</td>
        <td>${a.total_jp}</td><td>${a.blok}</td><td>${polaBlok(a.total_jp, a.blok)}</td>
        <td>${t(a.mode === "gabungan" ? "alokasi.gabungan" : "alokasi.terpisah")}</td></tr>`,
    )
    .join("");
  const beban = bebanGuru(data);
  $("#daftar-beban").innerHTML = data.guru
    .map(
      (g) =>
        `<li><span>${namaTampil(g.nama)}</span><strong>${t("alokasi.jpPerMinggu", { jp: beban.get(g.id) || 0 })}</strong></li>`,
    )
    .join("");
  const filter = $("#filter-peserta");
  const nilaiLama = filter.value;
  filter.innerHTML =
    `<option value="">${t("jadwal.semuaPeserta")}</option>` +
    [...data.rombel, ...data.kelompok]
      .map((p) => `<option value="${p.id}">${namaTampil(p.nama)}</option>`)
      .join("");
  filter.value = nilaiLama;
}

// --- Solver & benchmark ------------------------------------------------------
function renderHasilSolver() {
  const hasil = keadaan.hasilSolver;
  if (!hasil) {
    $("#statistik-solver").innerHTML = "";
    $("#pelanggaran").innerHTML = "";
    return;
  }
  const h = hasil.hasil;
  $("#statistik-solver").innerHTML = `
    <div><dt>${t("susun.status")}</dt><dd>${statusTampil(h.status)}</dd></div>
    <div><dt>${t("susun.sesiTerpasang")}</dt><dd>${h.penempatan.length}</dd></div>
    <div><dt>${t("susun.node")}</dt><dd>${h.node}</dd></div>
    <div><dt>${t("susun.backtrack")}</dt><dd>${h.backtrack}</dd></div>
    <div><dt>${t("susun.bobotLunak")}</dt><dd>${h.total_bobot_lunak}</dd></div>
    <div><dt>${t("susun.waktu")}</dt><dd>${hasil.waktu_ms} ms</dd></div>
    <div><dt>${t("susun.validator")}</dt><dd>${t(hasil.validator.sah ? "susun.sah" : "susun.masalah")}${hasil.validator.lengkap ? t("susun.lengkap") : ""}</dd></div>`;
  const pelanggaran = h.pelanggaran_lunak || [];
  $("#pelanggaran").innerHTML = pelanggaran.length
    ? `<h3>${t("susun.pelanggaranLunak")}</h3><ul>${pelanggaran.map((p) => `<li>${pesanRust(p.pesan)} (${t("susun.bobot", { bobot: p.bobot })})</li>`).join("")}</ul>`
    : `<p class="catatan">${t("susun.tidakAdaPelanggaran")}</p>`;
}
function renderProgres() {
  if (!keadaan.progres) return;
  const p = keadaan.progres;
  $("#progres-teks").textContent = p.kunci
    ? t(p.kunci)
    : t("susun.progres", { node: p.node, terdalam: p.terdalam, total: p.total_unit, ms: p.berlalu_ms });
}
async function jalankanSolver() {
  if (!keadaan.data || keadaan.solverJalan) return;
  if (!invoke) {
    spanduk("awas", "susun.modePeramban");
    tampilView("jadwal");
    return;
  }
  keadaan.solverJalan = true;
  $("#tombol-susun").disabled = true;
  $("#tombol-susun-cepat").disabled = true;
  $("#tombol-batal").disabled = false;
  $("#progres-solver").classList.remove("tersembunyi");
  keadaan.progres = { kunci: "susun.berjalan" };
  renderProgres();
  $("#progres-isi").style.width = "5%";
  try {
    const teks = await invoke("selesaikan", {
      dataJson: JSON.stringify(keadaan.data),
      batasWaktuDetik: Number($("#batas-waktu").value || 30),
    });
    const hasil = JSON.parse(teks);
    keadaan.hasilSolver = hasil;
    keadaan.penempatan = hasil.hasil.penempatan;
    keadaan.parsial = hasil.hasil.penempatan_parsial;
    keadaan.terpilih = -1;
    keadaan.riwayat = [];
    $("#tombol-urungkan").disabled = true;
    const h = hasil.hasil;
    renderHasilSolver();
    if (h.status === "berhasil") {
      keadaan.lencana = { kelas: "lencana-sukses", kunci: "susun.berhasil", parameter: { jumlah: h.penempatan.length } };
      spanduk("sukses", "susun.berhasilPesan");
    } else {
      keadaan.lencana = { kelas: "lencana-awas", kunci: "susun.parsial", parameter: { status: statusTampil(h.status) } };
      spanduk("awas", "susun.parsialPesan", {
        status: statusTampil(h.status),
        alasan: (h.alasan_gagal || []).map(pesanRust).join("; "),
      });
    }
    renderLencana();
    renderGrid();
  } catch (e) {
    spanduk("bahaya", "susun.gagal", { galat: galatTampil(e) });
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
  keadaan.progres = { kunci: "susun.pembatalan" };
  renderProgres();
});
if (window.__TAURI__?.event) {
  window.__TAURI__.event.listen("progres-solver", (e) => {
    try {
      const p = typeof e.payload === "string" ? JSON.parse(e.payload) : e.payload;
      keadaan.progres = p;
      const persen = p.total_unit ? Math.round((p.terdalam / p.total_unit) * 100) : 0;
      $("#progres-isi").style.width = `${Math.max(5, persen)}%`;
      renderProgres();
    } catch {}
  });
}
function renderBenchmark() {
  const tbody = $("#tabel-benchmark tbody");
  tbody.innerHTML = keadaan.benchmark.length
    ? keadaan.benchmark.map((baris) => `<tr><td>${t(`ukuran.${baris.ukuran}`)}</td><td>${baris.unit}</td><td>${statusTampil(baris.status)}</td><td>${baris.node}</td><td>${baris.bobot_lunak}</td><td>${baris.waktu_ms} ms</td><td>${t(baris.validator_sah ? "susun.sah" : "susun.masalah")}${baris.validator_lengkap ? t("susun.lengkap") : ""}</td></tr>`).join("")
    : `<tr><td colspan="7" class="catatan">${t("benchmark.belum")}</td></tr>`;
}
$$("[data-benchmark]").forEach((tombol) =>
  tombol.addEventListener("click", async () => {
    if (!invoke) {
      spanduk("awas", "benchmark.perluTauri");
      return;
    }
    tombol.disabled = true;
    try {
      const baris = JSON.parse(await invoke("benchmark", { ukuran: tombol.dataset.benchmark, seed: 725 }));
      keadaan.benchmark.push(baris);
      renderBenchmark();
    } catch (e) {
      spanduk("bahaya", "benchmark.gagal", { galat: galatTampil(e) });
    } finally {
      tombol.disabled = false;
    }
  }),
);

// --- Data: impor/ekspor/draf -------------------------------------------------
$("#berkas-impor").addEventListener("change", (e) => {
  const berkas = e.target.files[0];
  if (berkas) $("#format-impor").value = berkas.name.toLowerCase().endsWith(".csv") ? "csv" : "json";
});
function renderHasilImpor() {
  const el = $("#hasil-impor");
  const hasil = keadaan.hasilImpor;
  if (!hasil) { el.textContent = t("data.belumDiperiksa"); return; }
  if (hasil.galat) {
    el.textContent = t("data.imporDitolak", { galat: galatTampil(hasil.galat) });
    return;
  }
  el.innerHTML = `
    <p>${t(hasil.ada_galat ? "data.adaGalat" : "data.valid")}
    ${t("data.perbedaan", { jumlah: hasil.diff.length })}</p>
    ${hasil.masalah?.length ? `<ul>${hasil.masalah.map((m) => `<li>[${t(`tingkat.${m.tingkat}`)}] ${pesanRust(m.pesan)}</li>`).join("")}</ul>` : ""}
    ${hasil.diff.length ? `<div class="diff-daftar">${hasil.diff.map((d) => d === "__diff_peramban__" ? t("data.diffPeramban") : pesanRust(d)).join("<br>")}</div>` : `<p>${t("data.tidakAdaPerbedaan")}</p>`}
    <p>${t("data.belumDiterapkan")}</p>`;
}
$("#tombol-dry-run").addEventListener("click", async () => {
  const berkas = $("#berkas-impor").files[0];
  if (!berkas) { spanduk("awas", "data.pilihBerkas"); return; }
  const isi = await berkas.text();
  const format = $("#format-impor").value;
  try {
    let hasil;
    if (invoke) {
      hasil = JSON.parse(await invoke("impor_dry_run", {
        format, isi, dataJsonSekarang: JSON.stringify(keadaan.data),
      }));
    } else if (format === "json") {
      hasil = { data_baru: JSON.parse(isi), diff: ["__diff_peramban__"], ada_galat: false, masalah: [] };
    } else {
      throw new Error("data.csvPerluTauri");
    }
    keadaan.hasilImpor = hasil;
    keadaan.imporTertunda = hasil.ada_galat ? null : hasil.data_baru;
    $("#tombol-terapkan").disabled = !keadaan.imporTertunda;
    renderHasilImpor();
  } catch (e) {
    keadaan.imporTertunda = null;
    keadaan.hasilImpor = { galat: String(e?.message || e) };
    $("#tombol-terapkan").disabled = true;
    renderHasilImpor();
  }
});
$("#tombol-terapkan").addEventListener("click", () => {
  if (!keadaan.imporTertunda) return;
  keadaan.data = keadaan.imporTertunda;
  keadaan.dataDummy = false;
  keadaan.imporTertunda = null;
  keadaan.penempatan = [];
  keadaan.terpilih = -1;
  $("#tombol-terapkan").disabled = true;
  keadaan.sumber = { kunci: "data.sumberImpor", parameter: {} };
  keadaan.lencana = { kelas: "lencana-awas", kunci: "data.belumDisusun", parameter: {} };
  renderSumber(); renderLencana(); renderAlokasi(); renderGrid();
  spanduk("info", "data.diterapkan");
  tampilView("susun");
});
async function ekspor(format) {
  try {
    const isi = invoke
      ? await invoke("ekspor_teks", { format, dataJson: JSON.stringify(keadaan.data) })
      : format === "json"
        ? JSON.stringify(keadaan.data, null, 2)
        : (() => { throw new Error("data.eksporCsvPerluTauri"); })();
    const url = URL.createObjectURL(new Blob([isi], { type: format === "json" ? "application/json" : "text/csv" }));
    const a = document.createElement("a");
    a.href = url; a.download = `725bells-data.${format}`; a.click();
    URL.revokeObjectURL(url);
  } catch (e) {
    spanduk("bahaya", "data.eksporGagal", { galat: galatTampil(e) });
  }
}
$("#ekspor-json").addEventListener("click", () => ekspor("json"));
$("#ekspor-csv").addEventListener("click", () => ekspor("csv"));
async function segarkanDaftarDraf() {
  const pilih = $("#daftar-draf");
  const nilaiLama = pilih.value;
  try {
    const nama = invoke
      ? JSON.parse(await invoke("daftar_draf")).draf
      : JSON.parse(localStorage.getItem("725bells-draf-nama") || "[]");
    pilih.innerHTML = nama.length
      ? nama.map((n) => `<option value="${n}">${n}</option>`).join("")
      : `<option value="">${t("draf.belumAda")}</option>`;
    if (nama.includes(nilaiLama)) pilih.value = nilaiLama;
  } catch {
    pilih.innerHTML = `<option value="">${t("draf.tidakTerbaca")}</option>`;
  }
}
function renderStatusDraf() {
  $("#status-draf").textContent = keadaan.statusDraf
    ? t(keadaan.statusDraf.kunci, keadaan.statusDraf.parameter)
    : "—";
}
$("#tombol-simpan-draf").addEventListener("click", async () => {
  const nama = $("#nama-draf").value.trim();
  if (!nama) { spanduk("awas", "draf.isiNama"); return; }
  try {
    if (invoke) {
      await invoke("simpan_draf", { nama, dataJson: JSON.stringify(keadaan.data) });
    } else {
      localStorage.setItem(`725bells-draf:${nama}`, JSON.stringify(keadaan.data));
      const daftar = JSON.parse(localStorage.getItem("725bells-draf-nama") || "[]");
      if (!daftar.includes(nama)) daftar.push(nama);
      localStorage.setItem("725bells-draf-nama", JSON.stringify(daftar));
    }
    keadaan.statusDraf = { kunci: "draf.tersimpan", parameter: { nama } };
    renderStatusDraf();
    await segarkanDaftarDraf();
  } catch (e) {
    keadaan.statusDraf = { kunci: "draf.gagalSimpan", parameter: { galat: galatTampil(e) } };
    renderStatusDraf();
  }
});
$("#tombol-muat-draf").addEventListener("click", async () => {
  const nama = $("#daftar-draf").value;
  if (!nama) return;
  try {
    const hasil = invoke
      ? JSON.parse(await invoke("muat_draf", { nama }))
      : { data: JSON.parse(localStorage.getItem(`725bells-draf:${nama}`)) };
    keadaan.data = hasil.data;
    keadaan.dataDummy = false;
    keadaan.penempatan = [];
    keadaan.sumber = { kunci: "draf.sumber", parameter: { nama } };
    renderSumber(); renderAlokasi(); renderGrid();
    keadaan.statusDraf = { kunci: "draf.dimuat", parameter: { nama } };
    renderStatusDraf();
  } catch (e) {
    keadaan.statusDraf = { kunci: "draf.gagalMuat", parameter: { galat: galatTampil(e) } };
    renderStatusDraf();
  }
});

// --- Profil server -------------------------------------------------------------
$$('input[name="mode-profil"]').forEach((radio) =>
  radio.addEventListener("change", () => {
    keadaan.modeProfil = radio.checked ? radio.value : keadaan.modeProfil;
    const server = keadaan.modeProfil === "server";
    $("#form-server").classList.toggle("tersembunyi", !server);
    $("#lencana-mode").textContent = t(server ? "mode.serverBelum" : "mode.lokalOffline");
  }),
);
function pesanAlamat(pesan) {
  return pesan.includes(".") && !pesan.includes(" ") ? t(pesan) : pesanRust(pesan);
}
function renderHasilAlamat() {
  const hasil = keadaan.hasilAlamat;
  const el = $("#hasil-alamat");
  if (!hasil) { el.innerHTML = ""; return; }
  el.innerHTML = `
    ${hasil.galat.length ? `<p class="spanduk spanduk-bahaya">✗ ${hasil.galat.map(pesanAlamat).join(" ")}</p>` : ""}
    ${hasil.peringatan.map((p) => `<p class="spanduk spanduk-awas">⚠ ${pesanAlamat(p)}</p>`).join("")}
    ${hasil.diterima ? `<p class="spanduk spanduk-info">${t("profil.alamatDiterima", { catatan: hasil.catatanKunci ? t(hasil.catatanKunci) : pesanRust(hasil.catatan) })}</p>` : ""}`;
  const konfirmasi = $("#konfirmasi-identitas");
  konfirmasi.classList.toggle("tersembunyi", !hasil.diterima);
  if (hasil.diterima) {
    $("#konf-alamat").textContent = hasil.ternormalisasi;
    $("#konf-sidik").textContent = hasil.sidikKunci ? t(hasil.sidikKunci) : hasil.sidik_konfigurasi;
  }
}
$("#tombol-periksa-alamat").addEventListener("click", async () => {
  const alamat = $("#alamat-server").value;
  const cermin = nilaiAlamatServer(alamat);
  try {
    keadaan.hasilAlamat = invoke
      ? JSON.parse(await invoke("periksa_alamat_server", { alamat }))
      : {
          diterima: cermin.diterima,
          ternormalisasi: alamat.trim().replace(/\/$/, ""),
          host: cermin.host || "",
          peringatan: cermin.peringatan,
          galat: cermin.galat,
          sidikKunci: "profil.sidikPeramban",
          catatanKunci: "profil.catatanPeramban",
        };
  } catch (e) {
    spanduk("bahaya", "profil.pemeriksaanGagal", { galat: galatTampil(e) });
    return;
  }
  renderHasilAlamat();
  if (keadaan.hasilAlamat.diterima) {
    $("#centang-konfirmasi").checked = false;
    $("#tombol-login").disabled = true;
  }
});
$("#centang-konfirmasi").addEventListener("change", (e) => {
  $("#tombol-login").disabled = true;
  if (e.target.checked) spanduk("info", "profil.konfirmasiDicatat");
});

// --- Muat awal -------------------------------------------------------------------
async function muatAwal() {
  terapkanBahasa(keadaan.bahasa, false);
  try {
    if (invoke) {
      const hasil = JSON.parse(await invoke("muat_dummy"));
      keadaan.data = hasil.data;
      keadaan.dataDummy = true;
      keadaan.sumber = {
        kunci: "sumber.ringkasanDummy",
        parameter: { sumber: t("sumber.dummy"), alokasi: hasil.ringkasan.alokasi, unit: hasil.ringkasan.unit },
      };
      renderSumber(); renderAlokasi(); renderGrid();
      await segarkanDaftarDraf();
      await jalankanSolver();
    } else {
      keadaan.data = structuredClone(window.DUMMY_725);
      keadaan.dataDummy = true;
      keadaan.penempatan = structuredClone(window.HASIL_DEMO_725.penempatan);
      keadaan.sumber = { kunci: "sumber.modePeramban", parameter: {} };
      keadaan.lencana = { kelas: "lencana-sukses", kunci: "sumber.demo", parameter: { jumlah: keadaan.penempatan.length } };
      renderSumber(); renderLencana(); renderAlokasi(); renderGrid();
      await segarkanDaftarDraf();
    }
  } catch (e) {
    spanduk("bahaya", "sumber.gagalMuat", { galat: galatTampil(e) });
  }
}
muatAwal();
