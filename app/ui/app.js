// Antarmuka 725Bells (Fase 0+1: fondasi dokumen + interaksi satu perintah).
// Keadaan jadwal hidup di dokumen kanonis (data + penempatan + revisi);
// semua jalur pindah — seret Pointer Events, ketuk-pindah, keyboard,
// formulir "Pindah ke…", tukar eksplisit — menghasilkan perintah yang
// sama lewat mesin perintah di logic.mjs, sehingga undo/redo, validator,
// dan simpan draf tidak bercabang. Di dalam Tauri kerja berat lewat
// perintah Rust; di peramban biasa mode cadangan memakai data dummy
// tertanam dan menyatakan solver Tauri tidak tersedia secara jujur.
// EN: 725Bells interface: timetable state lives in the canonical document; every move path produces the same command via logic.mjs, so undo/redo, validation, and drafts never diverge. Heavy work goes through Rust in Tauri; plain browsers use embedded dummy data and honestly state the Tauri solver is unavailable.
import {
  bebanGuru,
  csvMatriks,
  daftarBelumTerpasang,
  idBaru,
  KOLOM_IMPOR_MASSAL,
  matriksBeban,
  matriksJadwal,
  periksaKelayakan,
  rencanaImporMassal,
  rujukanEntitas,
  uraiImporMassal,
  halamanCetak,
  diffCerminMatriks,
  klienServer,
  pasanganPkce,
  payloadCerminSheets,
  urlOtorisasiSheets,
  rencanaSinkronServer,
  pdfJadwal,
  ringkasanTeks,
  xlsxJadwal,
  buatDokumen,
  buatIndeksBentrok,
  buatMesinPerintah,
  csvPenempatan,
  deteksiBentrok,
  dokumenDariTeks,
  dokumenKeTeks,
  hariTerurut,
  hashDokumen,
  kunciUnit,
  lolosHtml,
  nilaiAlamatServer,
  petaId,
  polaBlok,
  pratinjauPindah,
  proyeksiTampilan,
  slotHari,
  statusValidatorLokal,
  terapkanPerintah,
  ulangiPerintah,
  unitDiharapkan,
  urungkanPerintah,
  kopSekolah,
  normalisasiSekolah,
  sekolahDariData,
} from "./logic.mjs";
import {
  bahasaSah,
  buatPenerjemah,
  KUNCI_BAHASA,
  labelDummy,
  labelDummyTeks,
  terjemahkanPesanRust,
} from "./i18n.mjs";
import { VERSI_BUILD } from "./build-version.mjs";
import { rencanaImporAsc, uraiBerkasAsc, uraiTeksAsc } from "./asc.mjs";

document.querySelectorAll("#versi-build, #versi-build-profil").forEach((el) => { el.textContent = VERSI_BUILD; });
const tauri = window.__TAURI__?.core;
const invoke = tauri ? (cmd, args) => tauri.invoke(cmd, args) : null;
const gerakDikurangi = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

const keadaan = {
  mesin: null, // mesin perintah; dokumen = mesin.dokumen / command engine; document = mesin.dokumen
  terpilihKunci: null,
  modeAmbilKunci: null, // keyboard: kartu sedang diambil / keyboard: card picked up
  tabKunci: null, // roving tabindex kartu / card roving tabindex
  hariPonsel: null,
  imporTertunda: null,
  solverJalan: false,
  generasiSolver: 0,
  pratinjauSolver: null, // hasil solver belum diterapkan / solver result not yet applied
  bahasa: "id",
  viewAktif: "jadwal",
  dataDummy: false,
  sumber: { kunci: "umum.memuat", parameter: {} },
  spanduk: null,
  hasilSolver: null,
  benchmark: [],
  hasilImpor: null,
  statusDraf: null,
  hasilAlamat: null,
  modeProfil: "lokal",
  progres: null,
  konfirmasiTertunda: null,
  generasiValidasi: 0,
  entitasEditor: "guru",
  suntingId: null,
  hapusTertunda: null,
  imporMassalTertunda: null,
  ascTertunda: null,
  autosaveAktif: false,
  autosaveTimer: null,
  statusAutosave: null,
};

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];
const dokumen = () => keadaan.mesin.dokumen;
// Hash dokumen di-cache per objek dokumen: pada grid 1.200 kartu
// hitung ulang penuh terukur ±50 ms, terlalu mahal untuk tiap render.
// EN: Document hash is cached per document object; full recomputation on a 1,200-card grid costs ~50 ms, too much per render.
const cacheHash = new WeakMap();
function hashDokumenCache(dok) {
  if (!cacheHash.has(dok)) cacheHash.set(dok, hashDokumen(dok));
  return cacheHash.get(dok);
}
// Pekerjaan berat yang tidak menghalangi interaksi (hash tampilan,
// serialisasi validator Rust) ditunda ke waktu idle peramban.
// EN: Heavy work that does not block interaction (display hash, Rust validator serialization) is deferred to browser idle time.
const tundaKeIdle = (fn) => {
  if (typeof requestIdleCallback === "function") {
    requestIdleCallback(fn, { timeout: 500 });
  } else {
    setTimeout(fn, 0);
  }
};
// Di atas ambang ini animasi FLIP dan hash sinkron dilewati/ditunda:
// membaca rect dan meng-hash dokumen besar memaksa layout/kerja CPU
// di tengah penangan perintah. Interaksi tidak berubah.
// EN: Above this threshold FLIP animation and synchronous hashing are skipped/deferred: reading rects and hashing a large document force layout/CPU work inside the command handler. Interaction is unchanged.
const AMBANG_GRID_BESAR = 400;
const gridBesar = () => keadaan.mesin && penempatanAktif().length > AMBANG_GRID_BESAR;

const dataAktif = () => dokumen().data;
const penempatanAktif = () => dokumen().penempatan;
const kunciSet = () => new Set(dokumen().kunci || []);

// Keadaan render inkremental grid (Fase 3): proyeksi+indeks dipakai
// ulang selama data/penempatan/filter/kunci sama, simpul kartu dan
// statis dipakai ulang per kunci/sidik, panel lain di-skip bila
// ketergantungannya tidak berubah. Perilaku interaksi tidak berubah.
// EN: Incremental grid-render state (Phase 3): projection+index are reused while data/placements/filter/locks are unchanged, card and static nodes are reused per key/signature, and other panels skip when their dependencies are unchanged. Interaction behaviour is unchanged.
let proyeksiTerakhir = null;
let indeksTerakhir = null;
let cacheProyeksi = null;
let kolomAwalHariTerakhir = new Map();
const elemenPerKunci = new Map();
let statisGrid = { sidik: null, simpul: [], slotPerKunci: new Map() };
let pemilihHariCache = { sidik: null, tombol: [], hariAktif: null };
let gayaGridTerakhir = { kolom: "", baris: "", kolomHari: "" };
let sidikRenderGridTerakhir = null;
let cacheBentrokPanel = { bentrok: null, sidik: null };
let sidikDetailTerakhir = null;
let autosaveDokumenTerakhir = null;
let dokumenTersimpanRef = null;

let t = buatPenerjemah("id");
const pesanRust = (pesan) => terjemahkanPesanRust(pesan, keadaan.bahasa);
const namaTampil = (nama) => labelDummy(nama, keadaan.bahasa, keadaan.dataDummy);
const labelEkspor = (teks) => labelDummyTeks(teks, keadaan.bahasa, keadaan.dataDummy);
// EN: Download file names follow the interface language.
const namaBerkas = (id, en) => (keadaan.bahasa === "en" ? en : id);
const galatTampil = (galat) => {
  const teks = String(galat?.message || galat || "");
  if (teks.includes(".") && !teks.includes(" ")) {
    const hasil = t(teks);
    return hasil === teks ? t("dokumen.bentukTidakSah") : hasil;
  }
  // Galat pemrograman mentah tidak ditampilkan ke pengguna.
  // EN: Raw programming errors are never shown to the user.
  if (/^(Cannot|TypeError|ReferenceError|SyntaxError|Unexpected)/.test(teks)) {
    return t("dokumen.bentukTidakSah");
  }
  return pesanRust(teks);
};
const umumkan = (teks) => { $("#pengumuman").textContent = teks; };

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
  let teks = t(keadaan.sumber.kunci, parameter);
  if (keadaan.mesin) {
    const dok = dokumen();
    if (cacheHash.has(dok) || !gridBesar()) {
      teks += ` · ${t("detail.revisiHash", {
        revisi: dok.revisi,
        hash: hashDokumenCache(dok).slice(0, 8),
      })}`;
    } else {
      // Hash dokumen besar dihitung saat idle; sampai itu tampil "…",
      // bukan hash lama yang basi.
      // EN: A large document's hash is computed at idle; until then "…" shows, not a stale old hash.
      teks += ` · ${t("detail.revisiHash", { revisi: dok.revisi, hash: "…" })}`;
      tundaKeIdle(() => {
        if (keadaan.mesin && dokumen() === dok) {
          hashDokumenCache(dok);
          renderSumber();
        }
      });
    }
  }
  $("#sumber-data").textContent = teks;
  renderNamaDokumen();
}

let namaDokumenTerakhirDirender = null;
function renderNamaDokumen() {
  const input = $("#nama-dokumen");
  if (!input || !keadaan.mesin) return;
  const dok = dokumen();
  // Jangan timpa ketikan yang belum dikomit; tetapi bila isi input
  // masih nama lama yang dirender, nama baru (muat draf/server) tampil.
  const sedangMengetik = document.activeElement === input &&
    namaDokumenTerakhirDirender !== null && input.value !== namaDokumenTerakhirDirender;
  if (!sedangMengetik && input.value !== (dok.nama || "")) {
    input.value = dok.nama || "";
  }
  namaDokumenTerakhirDirender = dok.nama || "";
  const tanda = $("#tanda-tersimpan");
  if (tanda) {
    const kotor = dokumenTersimpanRef !== null && dok !== dokumenTersimpanRef;
    tanda.textContent = kotor ? t("dokumen.belumTersimpan") : t("dokumen.tersimpan");
    tanda.classList.toggle("kotor", kotor);
  }
}

/// Lencana status dari status validator dokumen (lokal atau Rust),
/// bukan dari klaim solver semata.
/// EN: Status badge from the document validator status (local or Rust), not from solver claims alone.
$("#nama-dokumen")?.addEventListener("change", (e) => {
  if (!keadaan.mesin) return;
  const nama = e.target.value.trim();
  if ((dokumen().nama || "") === nama) { renderNamaDokumen(); return; }
  jalankanPerintah({ jenis: "ganti-nama", nama: nama || null });
});
$("#nama-dokumen")?.addEventListener("keydown", (e) => {
  if (e.key === "Enter") { e.preventDefault(); e.target.blur(); }
});

function renderLencana() {
  const el = $("#lencana-status");
  if (!keadaan.mesin) { el.textContent = "—"; return; }
  const dok = dokumen();
  const sesi = dok.penempatan.length;
  const status = dok.statusValidator;
  let kelas = "lencana";
  let teks;
  if (dok.parsial) {
    kelas += " lencana-awas";
    teks = t("validator.parsial", { sesi });
  } else if (sesi === 0) {
    teks = t("validator.kosong");
  } else if (status && !status.sah) {
    kelas += " lencana-bahaya";
    teks = t("validator.bentrok", { jumlah: status.jumlah_masalah, sesi });
  } else if (status && status.lengkap) {
    kelas += " lencana-sukses";
    teks = t("validator.sahLengkap", { jumlah: sesi });
  } else {
    kelas += " lencana-awas";
    teks = t("validator.belumLengkap", { sesi, total: unitDiharapkan(dok.data).length });
  }
  el.className = kelas;
  el.textContent = teks;
}

function statusTampil(status) {
  return t(`status.${status === "batas_waktu" ? "batasWaktu" : status === "batas_node" ? "batasNode" : status}`);
}
function namaDari(peta, id) {
  return namaTampil(peta.get(id)?.nama || id);
}
const cacheTintMapel = new Map();
function tintMapel(mapelId) {
  let tint = cacheTintMapel.get(mapelId);
  if (tint === undefined) {
    let h = 0;
    for (const c of mapelId) h = (h * 31 + c.charCodeAt(0)) % 997;
    tint = (h % 5) + 1;
    cacheTintMapel.set(mapelId, tint);
  }
  return tint;
}

// --- Toast dengan tombol Urungkan -------------------------------------------
// EN: Toast with an Undo button.
function toast(jenis, kunci, parameter = {}, opsi = {}) {
  const wadah = $("#toast-wadah");
  const el = document.createElement("div");
  el.className = `toast ${jenis}`;
  const teks = document.createElement("span");
  teks.textContent = t(kunci, parameter);
  el.append(teks);
  let timer = null;
  const tutup = () => { clearTimeout(timer); el.remove(); };
  if (opsi.urungkan) {
    const tombol = document.createElement("button");
    tombol.type = "button";
    tombol.className = "tombol";
    tombol.textContent = t("umum.urungkan");
    tombol.addEventListener("click", () => { tutup(); lakukanUrung(); });
    el.append(tombol);
  }
  wadah.append(el);
  while (wadah.children.length > 3) wadah.firstChild.remove();
  const jadwalTutup = () => { timer = setTimeout(tutup, 7000); };
  jadwalTutup();
  el.addEventListener("pointerenter", () => clearTimeout(timer));
  el.addEventListener("pointerleave", jadwalTutup);
  el.addEventListener("focusin", () => clearTimeout(timer));
  el.addEventListener("focusout", jadwalTutup);
  umumkan(teks.textContent);
}


// --- Menu Sekolah ------------------------------------------------------------
// EN: School menu form: identity + period setup from the document.
function barisIstirahatHtml(x = { sesudah_jam: 3, durasi: 15 }) {
  return `<div class="baris-form sekolah-istirahat-baris">
    <label><span>${lolosHtml(t("sekolah.istirahatSesudah"))}</span>
      <input type="number" min="1" max="15" value="${x.sesudah_jam}" data-istirahat="sesudah"></label>
    <label><span>${lolosHtml(t("sekolah.istirahatDurasi"))}</span>
      <input type="number" min="0" max="120" value="${x.durasi}" data-istirahat="durasi"></label>
    <button type="button" class="tombol" data-hapus-istirahat>${lolosHtml(t("sekolah.hapus"))}</button>
  </div>`;
}
function renderSekolah() {
  if (!keadaan.mesin) return;
  const dok = dokumen();
  const s = normalisasiSekolah(dok.sekolah) || sekolahDariData(dok.data);
  $("#sekolah-nama").value = s.nama;
  $("#sekolah-semester").value = s.semester;
  $("#sekolah-tahun").value = s.tahun_ajaran;
  $("#sekolah-kop").value = s.kop;
  $("#sekolah-jam-mulai").value = s.jam_mulai;
  $("#sekolah-durasi").value = s.durasi_jp;
  $("#sekolah-apel-pagi").value = s.apel_pagi_menit;
  $("#sekolah-apel-siang").value = s.apel_siang_menit;
  $("#sekolah-hari").innerHTML = s.hari.map((h) => `
    <div class="baris-form sekolah-hari-baris" data-hari="${h.id}">
      <label class="centang"><input type="checkbox" data-hari-aktif ${h.aktif ? "checked" : ""}>
        <span>${lolosHtml(namaTampil(h.nama))}</span></label>
      <label><span>${lolosHtml(t("sekolah.jpHari"))}</span>
        <input type="number" min="0" max="16" value="${h.jp}" data-hari-jp></label>
    </div>`).join("");
  $("#sekolah-istirahat").innerHTML =
    (s.istirahat.length ? s.istirahat : [{ sesudah_jam: 3, durasi: 15 }])
      .map(barisIstirahatHtml).join("");
  $("#sekolah-kewiraan-aktif").checked = s.kewiraan.aktif;
  $("#sekolah-kewiraan-label").value = s.kewiraan.label;
  $("#sekolah-kewiraan-hari").innerHTML = s.hari.map((h) =>
    `<option value="${h.id}"${h.id === s.kewiraan.hari_id ? " selected" : ""}>${lolosHtml(namaTampil(h.nama))}</option>`).join("");
  $("#sekolah-kewiraan-mulai").value = s.kewiraan.jam_mulai;
  $("#sekolah-kewiraan-jumlah").value = s.kewiraan.jumlah_jp;
}
$("#sekolah-tambah-istirahat")?.addEventListener("click", () => {
  $("#sekolah-istirahat").insertAdjacentHTML("beforeend", barisIstirahatHtml());
});
$("#sekolah-istirahat")?.addEventListener("click", (e) => {
  const tombol = e.target.closest("[data-hapus-istirahat]");
  if (tombol) tombol.closest(".sekolah-istirahat-baris").remove();
});
$("#sekolah-terapkan")?.addEventListener("click", () => {
  if (!keadaan.mesin) return;
  const sekolah = {
    nama: $("#sekolah-nama").value, semester: $("#sekolah-semester").value,
    tahun_ajaran: $("#sekolah-tahun").value, kop: $("#sekolah-kop").value,
    jam_mulai: $("#sekolah-jam-mulai").value,
    durasi_jp: Number($("#sekolah-durasi").value),
    apel_pagi_menit: Number($("#sekolah-apel-pagi").value),
    apel_siang_menit: Number($("#sekolah-apel-siang").value),
    hari: [...document.querySelectorAll(".sekolah-hari-baris")].map((baris) => ({
      id: baris.dataset.hari,
      nama: baris.querySelector(".centang span").textContent,
      aktif: baris.querySelector("[data-hari-aktif]").checked,
      jp: Number(baris.querySelector("[data-hari-jp]").value),
    })),
    istirahat: [...document.querySelectorAll(".sekolah-istirahat-baris")].map((baris) => ({
      sesudah_jam: Number(baris.querySelector('[data-istirahat="sesudah"]').value),
      durasi: Number(baris.querySelector('[data-istirahat="durasi"]').value),
    })),
    kewiraan: {
      aktif: $("#sekolah-kewiraan-aktif").checked,
      label: $("#sekolah-kewiraan-label").value,
      hari_id: $("#sekolah-kewiraan-hari").value,
      jam_mulai: Number($("#sekolah-kewiraan-mulai").value),
      jumlah_jp: Number($("#sekolah-kewiraan-jumlah").value),
    },
  };
  const hasil = jalankanPerintah({ jenis: "ganti-sekolah", sekolah });
  const dok = dokumen();
  $("#sekolah-status").textContent = t("sekolah.diterapkan", {
    hari: dok.data.hari.length, slot: dok.data.slot.length,
    dibuang: hasil?.dibuang ?? 0,
  });
  renderSekolah();
});

// --- Navigasi, tema & bahasa ---------------------------------------------
// EN: Navigation, theme, and language.
function tampilView(nama) {
  keadaan.viewAktif = nama;
  $$(".view").forEach((v) => v.classList.toggle("aktif", v.id === `view-${nama}`));
  $$(".nav-butir").forEach((b) => b.classList.toggle("aktif", b.dataset.view === nama));
  $("#judul-view").textContent = t(`nav.${nama}`);
  // Panel editor/alokasi dirender saat view-nya dibuka; selama
  // tersembunyi render-nya ditunda (isi sama saat dibuka).
  // EN: Editor/allocation panels render when their view opens; while hidden their rendering is deferred (same content on open).
  if (nama === "sekolah" && keadaan.mesin) renderSekolah();
  if (nama === "alokasi" && keadaan.mesin) {
    renderAlokasi();
    renderPanelFase2();
  }
}
$$(".nav-butir").forEach((b) => b.addEventListener("click", () => tampilView(b.dataset.view)));

function terapkanTema(tema) {
  document.documentElement.dataset.theme = tema;
  const label = t(tema === "gelap" ? "tema.terang" : "tema.gelap");
  $("#tombol-tema").textContent = label;
  $("#tombol-tema-ponsel").textContent = label;
  try { localStorage.setItem("725bells-tema", tema); } catch {}
}
const gantiTema = () =>
  terapkanTema(document.documentElement.dataset.theme === "gelap" ? "terang" : "gelap");
$("#tombol-tema").addEventListener("click", gantiTema);
$("#tombol-tema-ponsel").addEventListener("click", gantiTema);

// Ciutkan/bentangkan sidebar di layar lebar agar jadwal memakai
// lebar penuh; pilihan diingat selama sesi (sessionStorage).
// EN: Collapse/expand the sidebar on wide screens so the timetable
// uses the full width; the choice is remembered for the session.
let menuCiut = false;
try { menuCiut = sessionStorage.getItem("725bells-menu-ciut") === "1"; } catch {}
function renderCiutMenu() {
  document.body.classList.toggle("menu-ciut", menuCiut);
  const tombol = $("#tombol-ciutkan-menu");
  if (!tombol) return;
  tombol.setAttribute("aria-expanded", String(!menuCiut));
  const label = t(menuCiut ? "nav.bentangkan" : "nav.ciutkan");
  tombol.setAttribute("aria-label", label);
  tombol.title = label;
  const ikon = $("#ikon-ciutkan-menu");
  if (ikon) ikon.textContent = menuCiut ? "»" : "«";
}
function alihkanCiutMenu() {
  menuCiut = !menuCiut;
  try { sessionStorage.setItem("725bells-menu-ciut", menuCiut ? "1" : "0"); } catch {}
  renderCiutMenu();
}
$("#tombol-ciutkan-menu")?.addEventListener("click", alihkanCiutMenu);
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key === "\\" &&
      !e.target.matches?.("input, textarea, select")) {
    e.preventDefault();
    alihkanCiutMenu();
  }
});

function terapkanBahasa(bahasa, simpan = true) {
  keadaan.bahasa = bahasaSah(bahasa);
  t = buatPenerjemah(keadaan.bahasa);
  document.documentElement.lang = keadaan.bahasa;
  document.title = "725Bells — Seven to Five Bells";
  const dinamis = new Set(["judul-view", "sumber-data", "lencana-mode", "isi-bentrok", "hasil-impor", "progres-teks", "progres-fase", "konfirmasi-isi", "dialog-kartu", "dialog-pratinjau", "pratinjau-ringkasan"]);
  $$("[data-i18n]").forEach((el) => {
    if (!dinamis.has(el.id)) el.textContent = t(el.dataset.i18n);
  });
  $$("[data-i18n-aria]").forEach((el) => el.setAttribute("aria-label", t(el.dataset.i18nAria)));
  $$("[data-i18n-placeholder]").forEach((el) => { el.placeholder = t(el.dataset.i18nPlaceholder); });
  $$("[data-i18n-content]").forEach((el) => el.setAttribute("content", t(el.dataset.i18nContent)));
  $$(".sakelar-bahasa").forEach((b) => {
    const en = keadaan.bahasa === "en";
    b.setAttribute("aria-checked", String(en));
    b.dataset.bahasaAktif = keadaan.bahasa;
    b.title = t(en ? "bahasa.gantiKeId" : "bahasa.gantiKeEn");
    b.setAttribute("aria-label", `${t("bahasa.label")}: ${t(en ? "bahasa.en" : "bahasa.id")}. ${b.title}`);
  });
  if (simpan) {
    try { localStorage.setItem(KUNCI_BAHASA, keadaan.bahasa); } catch {}
  }
  terapkanTema(document.documentElement.dataset.theme || "terang");
  renderCiutMenu();
  tampilView(keadaan.viewAktif);
  renderSumber();
  renderLencana();
  renderSpanduk();
  $("#lencana-mode").textContent = t(keadaan.modeProfil === "server" ? "mode.serverBelum" : "mode.lokalOffline");
  if (keadaan.mesin) {
    renderAlokasi();
    renderPanelFase2();
    renderGrid();
  }
  renderHasilSolver();
  renderPratinjauSolver();
  renderBenchmark();
  renderHasilImpor();
  renderImporMassalHasil();
  renderStatusDraf();
  renderStatusAutosave();
  renderHasilAlamat();
  segarkanDaftarDraf();
  if (keadaan.mesin) segarkanOpsiCetak();
}
$$(".sakelar-bahasa").forEach((b) => {
  b.addEventListener("click", () =>
    terapkanBahasa(keadaan.bahasa === "en" ? "id" : "en"));
  b.addEventListener("keydown", (e) => {
    if (e.key === "ArrowLeft") { e.preventDefault(); terapkanBahasa("id"); }
    if (e.key === "ArrowRight") { e.preventDefault(); terapkanBahasa("en"); }
  });
});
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

// --- Keadaan dokumen: sesudah setiap perintah --------------------------------
// EN: Document state after every command.

function segarkanTombolRiwayat() {
  $("#tombol-urungkan").disabled = !keadaan.mesin || keadaan.mesin.tumpukanUrung.length === 0;
  $("#tombol-ulangi").disabled = !keadaan.mesin || keadaan.mesin.tumpukanUlang.length === 0;
}

/// Status validator: hitung lokal seketika; di Tauri minta putusan
/// validator independen Rust (generasi menjaga hasil basi dibuang).
/// EN: Validator status: computed locally at once; in Tauri the independent Rust validator decides (generation discards stale results).
function segarkanStatusValidator() {
  const dok = dokumen();
  // Bentrok dari proyeksi render terakhir atas penempatan yang sama
  // dipakai ulang; deteksi penuh hanya bila belum ada proyeksi cocok.
  // EN: Conflicts from the last render projection over the same placements are reused; full detection only when no matching projection exists.
  const bentrok = cacheProyeksi && cacheProyeksi.penempatan === dok.penempatan
    ? cacheProyeksi.proyeksi.bentrok
    : deteksiBentrok(dok.data, dok.penempatan);
  dok.statusValidator = statusValidatorLokal(dok.data, dok.penempatan, bentrok);
  renderLencana();
  if (!invoke) return;
  const generasi = ++keadaan.generasiValidasi;
  // Serialisasi untuk validator Rust ditunda ke idle; status lokal di
  // atas sudah tampil seketika dan generasi membuang hasil basi.
  // EN: Serialization for the Rust validator is deferred to idle; the local status above already shows at once and the generation discards stale results.
  tundaKeIdle(() => {
    if (generasi !== keadaan.generasiValidasi) return;
    const teksDokumen = dokumenKeTeks(dok);
    invoke("validasi_dokumen", { dataJson: teksDokumen })
    .then((hasilTeks) => {
      if (generasi !== keadaan.generasiValidasi) return;
      const hasil = JSON.parse(hasilTeks);
      if (hasil.hash !== hashDokumenCache(dokumen())) return;
      dokumen().statusValidator = {
        sah: hasil.sah, lengkap: hasil.lengkap,
        jumlah_masalah: hasil.jumlah_masalah, sumber: "rust",
      };
      renderLencana();
    })
      .catch(() => { /* status lokal tetap tampil; tidak dikarang / local status stays shown; nothing invented */ });
  });
}

function sesudahDokumenBerubah(opsi = {}) {
  sembunyikanKonfirmasi();
  renderSumber();
  segarkanTombolRiwayat();
  renderAlokasi();
  renderPanelFase2();
  renderGrid(opsi);
  segarkanStatusValidator();
  if (!opsi.tanpaAutosave) jadwalkanAutosave();
}

// Autosave draf dokumen kanonis (Fase 2): debounce sesudah perintah
// pengguna. Muat awal dummy tidak mengaktifkan autosave agar autosave
// sesi sebelumnya tidak tertimpa sebelum pengguna memilih memuatnya.
// EN: Canonical-document draft autosave, debounced after user commands; initial dummy load does not enable autosave, so a previous session's autosave is not overwritten before the user chooses to load it.
function jadwalkanAutosave() {
  if (!keadaan.autosaveAktif || !keadaan.mesin) return;
  clearTimeout(keadaan.autosaveTimer);
  keadaan.autosaveTimer = setTimeout(simpanAutosave, 800);
}
async function simpanAutosave() {
  if (!keadaan.mesin || dokumen() === autosaveDokumenTerakhir) return;
  const dokDisimpan = dokumen();
  try {
    const teksDokumen = dokumenKeTeks(dokumen());
    if (invoke) {
      await invoke("simpan_draf", { nama: "autosave", dataJson: teksDokumen });
    } else {
      localStorage.setItem("725bells-draf:autosave", teksDokumen);
      const daftar = JSON.parse(localStorage.getItem("725bells-draf-nama") || "[]");
      if (!daftar.includes("autosave")) daftar.push("autosave");
      localStorage.setItem("725bells-draf-nama", JSON.stringify(daftar));
    }
    autosaveDokumenTerakhir = dokDisimpan;
    if (dokumen() === dokDisimpan) dokumenTersimpanRef = dokDisimpan;
    renderNamaDokumen();
    keadaan.statusAutosave = {
      kunci: "draf.autosaveStatus",
      parameter: {
        waktu: new Date().toLocaleTimeString(keadaan.bahasa === "en" ? "en-GB" : "id-ID"),
        revisi: dokDisimpan.revisi,
      },
    };
  } catch (e) {
    keadaan.statusAutosave = {
      kunci: "draf.autosaveGagal",
      parameter: { galat: galatTampil(e) },
    };
  }
  renderStatusAutosave();
}
function renderStatusAutosave() {
  const el = $("#status-autosave");
  if (!el) return;
  el.textContent = keadaan.statusAutosave
    ? t(keadaan.statusAutosave.kunci, keadaan.statusAutosave.parameter)
    : "";
}

/// Terapkan perintah lewat mesin; animasi FLIP kartu yang berpindah.
/// EN: Apply a command through the engine, with FLIP animation for moved cards.
function jalankanPerintah(perintah, opsi = {}) {
  // Perintah ganti-data membawa kunci sebagai daftar kunci sel, bukan
  // kunci unit satu kartu; hanya kunci string yang memilih kartu.
  // EN: Replace-data commands carry kunci as the cell-lock list, not one card's unit key; only a string key selects a card.
  const kunciPerintah = typeof perintah.kunci === "string" ? perintah.kunci : null;
  const kunciAnimasi = opsi.kunciAnimasi || kunciPerintah;
  const sebelum = kunciAnimasi && !gridBesar() ? elemenKartu(kunciAnimasi)?.getBoundingClientRect() : null;
  const hasil = terapkanPerintah(keadaan.mesin, perintah);
  if (!hasil.ok) {
    toast("awas", "pindah.alasan", { alasan: t(hasil.kode) });
    return hasil;
  }
  if (!opsi.sistem) keadaan.autosaveAktif = true;
  if (hasil.dibuang) {
    toast("awas", "editor.kartuGugur", { jumlah: hasil.dibuang }, { urungkan: true });
  }
  if (kunciPerintah) keadaan.terpilihKunci = kunciPerintah;
  sesudahDokumenBerubah({ fokusKunci: opsi.fokusKunci ?? keadaan.terpilihKunci, tanpaAutosave: Boolean(opsi.sistem) });
  animasikanDari(kunciAnimasi, sebelum);
  return hasil;
}

function lakukanUrung() {
  keadaan.autosaveAktif = true;
  const kunci = keadaan.terpilihKunci;
  const sebelum = kunci && !gridBesar() ? elemenKartu(kunci)?.getBoundingClientRect() : null;
  const hasil = urungkanPerintah(keadaan.mesin);
  if (!hasil.ok) return;
  sesudahDokumenBerubah({ fokusKunci: kunci });
  animasikanDari(kunci, sebelum);
  toast("info", "pindah.diurungkan");
}
function lakukanUlang() {
  keadaan.autosaveAktif = true;
  const kunci = keadaan.terpilihKunci;
  const sebelum = kunci && !gridBesar() ? elemenKartu(kunci)?.getBoundingClientRect() : null;
  const hasil = ulangiPerintah(keadaan.mesin);
  if (!hasil.ok) return;
  sesudahDokumenBerubah({ fokusKunci: kunci });
  animasikanDari(kunci, sebelum);
  toast("info", "pindah.diulangi");
}
let generasiAnimasiFlip = 0;
function animasikanDari(kunci, sebelum) {
  if (!kunci || !sebelum || gerakDikurangi()) return;
  // Rect sesudah dibaca pada frame lukisan berikutnya, berbagi layout
  // dengan lukisan itu; membaca sinkron di sini memaksa layout grid
  // besar di tengah penangan perintah. Perintah berikutnya membatalkan
  // animasi tertunda agar delta tidak basi.
  // EN: The after-rect is read on the next paint frame, sharing layout with that paint; reading it synchronously here forces large-grid layout inside the command handler. A newer command cancels the pending animation so the delta cannot go stale.
  const generasi = ++generasiAnimasiFlip;
  requestAnimationFrame(() => {
    if (generasi !== generasiAnimasiFlip) return;
    const el = elemenKartu(kunci);
    if (!el) return;
    const sesudah = el.getBoundingClientRect();
    const dx = sebelum.left - sesudah.left;
    const dy = sebelum.top - sesudah.top;
    if (dx || dy) {
      el.animate(
        [{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }],
        { duration: 220, easing: "ease-out" },
      );
    }
  });
}
$("#tombol-urungkan").addEventListener("click", lakukanUrung);
$("#tombol-ulangi").addEventListener("click", lakukanUlang);
document.addEventListener("keydown", (e) => {
  const sasaran = e.target;
  if (sasaran.matches?.("input, textarea, select") || sasaran.isContentEditable) return;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
    e.preventDefault();
    if (e.shiftKey) lakukanUlang(); else lakukanUrung();
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
    e.preventDefault();
    lakukanUlang();
  }
});

// --- Grid jadwal -----------------------------------------------------------
// EN: Timetable grid.
function modePonsel() {
  return matchMedia("(max-width: 760px)").matches;
}
function elemenKartu(kunci) {
  if (typeof kunci !== "string") return null;
  const catatan = elemenPerKunci.get(kunci);
  if (catatan && catatan.el.parentNode === $("#grid-jadwal")) return catatan.el;
  return $(`.kartu-jadwal[data-kunci="${CSS.escape(kunci)}"]`);
}
function elemenSlot(hariId, urutan) {
  return statisGrid.slotPerKunci.get(`${hariId}\u0001${urutan}`) ||
    $(`.sel-slot[data-hari="${CSS.escape(hariId)}"][data-urutan="${urutan}"]`);
}

/// Proyeksi + indeks untuk keadaan dokumen sekarang, dipakai ulang
/// selama data/penempatan/filter/kunci sel tidak berubah referensinya.
/// EN: Projection + index for the current document state, reused while data/placements/filter/cell-locks keep their references.
function proyeksiSekarang() {
  const data = dataAktif();
  const penempatan = penempatanAktif();
  const filter = $("#filter-peserta").value;
  const kunciRef = dokumen().kunci || [];
  if (
    cacheProyeksi &&
    cacheProyeksi.data === data &&
    cacheProyeksi.penempatan === penempatan &&
    cacheProyeksi.filter === filter &&
    cacheProyeksi.kunciRef === kunciRef
  ) {
    return cacheProyeksi;
  }
  const indeks = buatIndeksBentrok(data, penempatan);
  const bentrok = deteksiBentrok(data, penempatan, indeks);
  const proyeksi = proyeksiTampilan(data, penempatan, {
    filterPeserta: filter,
    kunciSet: new Set(kunciRef),
    indeks,
    bentrok,
  });
  const kartuPerKunci = new Map();
  for (const hari of proyeksi.hari) {
    for (const kartu of hari.kartu) kartuPerKunci.set(kartu.kunci, kartu);
  }
  const bentrokPerKunci = new Map();
  for (const b of bentrok) {
    for (const k of b.kunci) {
      const daftar = bentrokPerKunci.get(k);
      if (daftar) daftar.push(b);
      else bentrokPerKunci.set(k, [b]);
    }
  }
  cacheProyeksi = {
    data, penempatan, filter, kunciRef, indeks, proyeksi,
    kartuPerKunci, bentrokPerKunci,
    kunciPenempatan: new Set(indeks.kunci),
  };
  proyeksiTerakhir = proyeksi;
  indeksTerakhir = indeks;
  // Pangkas simpul kartu dokumen lama agar cache tidak tumbuh tanpa batas.
  // EN: Prune card nodes from older documents so the cache cannot grow without bound.
  if (elemenPerKunci.size > penempatan.length * 2 + 100) {
    for (const kunci of elemenPerKunci.keys()) {
      if (!cacheProyeksi.kunciPenempatan.has(kunci)) elemenPerKunci.delete(kunci);
    }
  }
  return cacheProyeksi;
}

/// Selaraskan urutan anak wadah ke urutan yang diinginkan dengan
/// memindah sesedikit mungkin simpul: suburutan menaik terpanjang
/// (LIS) dari urutan sekarang tetap di tempat, sisanya disisipkan.
/// Pindah satu kartu jauh hanya memindah simpul kartu itu, bukan
/// semua simpul yang bergeser. Simpul basi dibuang.
/// EN: Reconcile a container's child order to the desired order moving as few nodes as possible: the longest increasing subsequence (LIS) of the current order stays put, the rest are inserted. Moving one card far moves only that card's node, not every shifted node. Stale nodes are removed.
function selaraskanUrutan(wadah, diinginkan) {
  const diinginkanSet = new Set(diinginkan);
  for (const simpul of [...wadah.childNodes]) {
    if (!diinginkanSet.has(simpul)) simpul.remove();
  }
  const posisi = new Map();
  [...wadah.childNodes].forEach((simpul, i) => posisi.set(simpul, i));
  const urutan = diinginkan.map((simpul) => posisi.get(simpul) ?? -1);
  // LIS atas posisi yang sudah ada di wadah.
  // EN: LIS over positions already in the container.
  const ekor = []; // indeks ke diinginkan / indices into diinginkan
  const pendahulu = new Array(diinginkan.length).fill(-1);
  for (let i = 0; i < urutan.length; i++) {
    if (urutan[i] < 0) continue;
    let lo = 0;
    let hi = ekor.length;
    while (lo < hi) {
      const tengah = (lo + hi) >> 1;
      if (urutan[ekor[tengah]] < urutan[i]) lo = tengah + 1;
      else hi = tengah;
    }
    if (lo > 0) pendahulu[i] = ekor[lo - 1];
    ekor[lo] = i;
  }
  const tetap = new Set();
  for (let i = ekor.length ? ekor[ekor.length - 1] : -1; i >= 0; i = pendahulu[i]) {
    tetap.add(i);
  }
  for (let i = diinginkan.length - 1; i >= 0; i--) {
    if (urutan[i] >= 0 && tetap.has(i)) continue;
    wadah.insertBefore(diinginkan[i], diinginkan[i + 1] || null);
  }
}

let generasiFokusGrid = 0;
function jadwalkanFokusGrid(el) {
  if (!el || document.activeElement === el) return;
  // focus() sinkron memaksa layout grid besar di tengah penangan
  // perintah; tunda ke frame lukisan berikutnya (berbagi layout
  // dengannya). Bila pengguna sudah memindah fokus sendiri sebelum
  // frame itu, fokus tertunda dibatalkan.
  // EN: Synchronous focus() forces large-grid layout inside the command handler; defer to the next paint frame (sharing its layout). If the user already moved focus themselves before that frame, the deferred focus is cancelled.
  const fokusSaatJadwal = document.activeElement;
  const generasi = ++generasiFokusGrid;
  requestAnimationFrame(() => {
    if (generasi !== generasiFokusGrid) return;
    if (document.activeElement !== fokusSaatJadwal) return;
    if (el.isConnected) el.focus({ preventScroll: true });
  });
}

function fokusSesudahRenderGrid(opsi, fokusDiGrid) {
  // Fokus tidak hancur oleh render ulang.
  // EN: Focus survives re-rendering.
  if (opsi.fokusKunci) {
    jadwalkanFokusGrid(elemenKartu(opsi.fokusKunci));
  } else if (opsi.fokusSlot) {
    jadwalkanFokusGrid(elemenSlot(opsi.fokusSlot.hari_id, opsi.fokusSlot.urutan));
  } else if (fokusDiGrid && keadaan.terpilihKunci) {
    jadwalkanFokusGrid(elemenKartu(keadaan.terpilihKunci));
  }
}

/// Render grid inkremental: simpul statis (kepala/jam/slot) dan kartu
/// dipakai ulang; hanya kartu yang sidik posisi/kelas/isi/aria/tab-nya
/// berubah yang disentuh, simpul basi dibuang, urutan DOM diselaraskan
/// tanpa memindah simpul yang sudah di tempatnya. Render dengan sidik
/// keseluruhan sama tidak menyentuh DOM grid sama sekali.
/// EN: Incremental grid render: static nodes (headers/times/slots) and cards are reused; only cards whose position/class/content/aria/tab signature changed are touched, stale nodes are removed, and DOM order is reconciled without moving nodes already in place. A render with an identical overall signature does not touch the grid DOM at all.
function renderGrid(opsi = {}) {
  const grid = $("#grid-jadwal");
  if (!keadaan.mesin) {
    grid.innerHTML = "";
    elemenPerKunci.clear();
    statisGrid = { sidik: null, simpul: [], slotPerKunci: new Map() };
    cacheProyeksi = null;
    proyeksiTerakhir = null;
    indeksTerakhir = null;
    sidikRenderGridTerakhir = null;
    return;
  }
  const data = dataAktif();
  const penempatan = penempatanAktif();
  const cache = proyeksiSekarang();
  const proyeksi = cache.proyeksi;
  const semuaHari = hariTerurut(data);
  if (!keadaan.hariPonsel || !semuaHari.some((h) => h.id === keadaan.hariPonsel)) {
    keadaan.hariPonsel = semuaHari[0]?.id;
  }
  const ponsel = modePonsel();
  const hariTampil = ponsel
    ? proyeksi.hari.filter((h) => h.id === keadaan.hariPonsel)
    : proyeksi.hari;
  if (!keadaan.tabKunci || !cache.kunciPenempatan.has(keadaan.tabKunci)) {
    keadaan.tabKunci = penempatan.length ? kunciUnit(penempatan[0]) : null;
  }

  // Jalur cepat: tidak ada yang berubah untuk grid.
  // EN: Fast path: nothing changed for the grid.
  const sidikRender = [
    cache, ponsel, keadaan.hariPonsel, keadaan.bahasa, keadaan.dataDummy,
    keadaan.terpilihKunci, keadaan.modeAmbilKunci, keadaan.tabKunci,
    hariTampil.map((h) => h.id).join("\u0001"),
  ];
  const fokusSebelumnya = document.activeElement;
  const fokusDiGrid = grid.contains(fokusSebelumnya);
  if (
    sidikRenderGridTerakhir &&
    sidikRender.every((nilai, i) => nilai === sidikRenderGridTerakhir[i]) &&
    grid.childElementCount > 0
  ) {
    renderBentrok(proyeksi.bentrok);
    renderDetail();
    fokusSesudahRenderGrid(opsi, fokusDiGrid);
    return;
  }
  sidikRenderGridTerakhir = sidikRender;

  grid.classList.toggle("satu-hari", ponsel);
  const slotContoh = slotHari(data, semuaHari[0].id);
  const barisGaya = `auto repeat(${slotContoh.length}, minmax(64px, auto))`;
  if (gayaGridTerakhir.baris !== barisGaya) {
    grid.style.gridTemplateRows = barisGaya;
    gayaGridTerakhir.baris = barisGaya;
  }

  // Pemilih hari (ponsel): tombol dipakai ulang, hanya keadaan aktif berubah.
  // EN: Day picker (phone): buttons are reused, only the active state changes.
  const pemilih = $("#pemilih-hari");
  const sidikPemilih = `${keadaan.bahasa}\u0001${keadaan.dataDummy}\u0001${
    semuaHari.map((h) => `${h.id}\u0002${namaTampil(h.nama)}`).join("\u0001")}`;
  if (pemilihHariCache.sidik !== sidikPemilih) {
    pemilih.innerHTML = "";
    pemilihHariCache = { sidik: sidikPemilih, tombol: [], hariAktif: null };
    for (const hari of semuaHari) {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = namaTampil(hari.nama);
      b.addEventListener("click", () => {
        keadaan.hariPonsel = hari.id;
        renderGrid();
      });
      pemilih.append(b);
      pemilihHariCache.tombol.push({ hariId: hari.id, el: b });
    }
  }
  if (pemilihHariCache.hariAktif !== keadaan.hariPonsel) {
    pemilihHariCache.hariAktif = keadaan.hariPonsel;
    for (const { hariId, el } of pemilihHariCache.tombol) {
      el.setAttribute("aria-selected", String(hariId === keadaan.hariPonsel));
      el.classList.toggle("aktif", hariId === keadaan.hariPonsel);
    }
  }

  const kolomAwalHari = new Map();
  let kolom = 2;
  for (const hari of hariTampil) {
    kolomAwalHari.set(hari.id, kolom);
    kolom += hari.jumlahJalur;
  }
  kolomAwalHariTerakhir = kolomAwalHari;
  const totalJalur = hariTampil.reduce((n, h) => n + h.jumlahJalur, 0);
  const kolomGaya = `64px repeat(${totalJalur}, minmax(104px, 1fr))`;
  if (gayaGridTerakhir.kolom !== kolomGaya) {
    grid.style.gridTemplateColumns = kolomGaya;
    gayaGridTerakhir.kolom = kolomGaya;
  }
  const kolomHariTeks = JSON.stringify([...kolomAwalHari.entries()]);
  if (gayaGridTerakhir.kolomHari !== kolomHariTeks) {
    grid.dataset.kolomHari = kolomHariTeks;
    gayaGridTerakhir.kolomHari = kolomHariTeks;
  }

  // Simpul statis: sudut, kepala hari, jam, sel slot (target
  // ketuk/seret/keyboard, termasuk di bawah kartu).
  // EN: Static nodes: corner, day headers, times, slot cells (tap/drag/keyboard targets, including under cards).
  const sidikStatis = [
    keadaan.bahasa, keadaan.dataDummy,
    hariTampil.map((h) => [
      h.id, namaTampil(h.nama), h.jumlahJalur, kolomAwalHari.get(h.id),
      h.slot.map((s) => `${s.urutan}:${s.jenis}`).join(","),
    ].join("\u0002")).join("\u0001"),
    slotContoh.map((s) => `${s.urutan}:${s.jenis}:${s.mulai}:${s.selesai}`).join("\u0001"),
  ].join("\u0003");
  if (statisGrid.sidik !== sidikStatis) {
    const simpul = [];
    const slotPerKunci = new Map();
    const sudut = document.createElement("div");
    sudut.className = "sel-kepala";
    sudut.textContent = t("jadwal.jam");
    simpul.push(sudut);
    for (const hari of hariTampil) {
      const el = document.createElement("div");
      el.className = "sel-kepala";
      el.style.gridColumn = `${kolomAwalHari.get(hari.id)} / span ${hari.jumlahJalur}`;
      el.style.gridRow = "1";
      // Kepala hari cukup nama hari; tanggal tidak ditampilkan.
      // EN: Day headers show the day name only; no date.
      el.textContent = namaTampil(hari.nama);
      simpul.push(el);
    }
    slotContoh.forEach((slot, i) => {
      const el = document.createElement("div");
      el.className = "sel-jam";
      el.style.gridColumn = "1";
      el.style.gridRow = String(i + 2);
      el.innerHTML = slot.jenis === "istirahat"
        ? `<strong>—</strong>${lolosHtml(slot.mulai)}`
        : `<strong>${slot.urutan}</strong>${lolosHtml(slot.mulai)}–${lolosHtml(slot.selesai)}`;
      simpul.push(el);
    });
    for (const hari of hariTampil) {
      for (const slot of hari.slot) {
        const el = document.createElement("div");
        el.className = "sel-slot" + (slot.jenis !== "belajar" ? " istirahat" : " tujuan");
        el.style.gridColumn = `${kolomAwalHari.get(hari.id)} / span ${hari.jumlahJalur}`;
        el.style.gridRow = String(slot.urutan + 1);
        el.dataset.hari = hari.id;
        el.dataset.urutan = String(slot.urutan);
        el.tabIndex = -1;
        if (slot.jenis === "istirahat") el.textContent = t("jadwal.istirahat");
        if (slot.jenis === "kegiatan") el.textContent =
          dokumen().sekolah?.kewiraan?.label || t("jadwal.kegiatan");
        simpul.push(el);
        slotPerKunci.set(`${hari.id}\u0001${slot.urutan}`, el);
      }
    }
    statisGrid = { sidik: sidikStatis, simpul, slotPerKunci };
  }

  // Kartu dari proyeksi bersama, dipakai ulang per kunci unit.
  // Medan dibandingkan satu-satu terhadap catatan render terakhir;
  // hanya medan yang berubah yang ditulis ke DOM.
  // EN: Cards from the shared projection, reused per unit key. Fields are compared one by one against the last-render record; only changed fields are written to the DOM.
  const diinginkan = [...statisGrid.simpul];
  const samaDaftar = (a, b) =>
    a === b || (a && b && a.length === b.length && a.every((nilai, i) => nilai === b[i]));
  for (const hari of hariTampil) {
    for (const kartu of hari.kartu) {
      let catatan = elemenPerKunci.get(kartu.kunci);
      if (!catatan) {
        const el = document.createElement("article");
        el.dataset.kunci = kartu.kunci;
        el.setAttribute("role", "button");
        catatan = { el };
        elemenPerKunci.set(kartu.kunci, catatan);
      }
      const el = catatan.el;
      const kelas = `kartu-jadwal tint-${tintMapel(kartu.mapel_id)}` +
        (kartu.kunci === keadaan.terpilihKunci ? " terpilih" : "") +
        (kartu.kunci === keadaan.modeAmbilKunci ? " diambil" : "") +
        (kartu.bentrok ? " bentrok" : "") +
        (kartu.terkunci ? " terkunci" : "");
      if (catatan.kelas !== kelas) {
        el.className = kelas;
        catatan.kelas = kelas;
      }
      const kolomKartu = kolomAwalHari.get(hari.id) + kartu.jalur;
      if (catatan.kolom !== kolomKartu || catatan.urutanMulai !== kartu.urutanMulai ||
          catatan.panjangPosisi !== kartu.panjang || catatan.hariId !== hari.id) {
        el.style.gridColumn = String(kolomKartu);
        el.style.gridRow = `${kartu.urutanMulai + 1} / span ${kartu.panjang}`;
        el.dataset.hari = hari.id;
        el.dataset.urutan = String(kartu.urutanMulai);
        catatan.kolom = kolomKartu;
        catatan.urutanMulai = kartu.urutanMulai;
        catatan.panjangPosisi = kartu.panjang;
        catatan.hariId = hari.id;
      }
      const tab = kartu.kunci === keadaan.tabKunci ? 0 : -1;
      if (catatan.tab !== tab) {
        el.tabIndex = tab;
        catatan.tab = tab;
      }
      // Isi dasar (nama) dan pil (label bahasa/keadaan) dipisah:
      // ganti bahasa hanya menulis ulang baris pil, bukan seluruh kartu.
      // EN: Base content (names) and pills (language/state labels) are separate: a language switch rewrites only the pill row, not the whole card.
      const bahasaIsi = keadaan.dataDummy ? keadaan.bahasa : "";
      const isiBerubah =
        catatan.bahasaIsi !== bahasaIsi || catatan.dummy !== keadaan.dataDummy ||
        catatan.mapelNama !== kartu.mapelNama ||
        !samaDaftar(catatan.pesertaNama, kartu.pesertaNama) ||
        !samaDaftar(catatan.guruNama, kartu.guruNama) ||
        catatan.ruangNama !== (kartu.ruangNama || "") ||
        catatan.terkunciIsi !== kartu.terkunci;
      const pilBerubah =
        catatan.pilBahasa !== keadaan.bahasa || catatan.panjang !== kartu.panjang ||
        catatan.gabungan !== kartu.gabungan || catatan.bentrok !== kartu.bentrok ||
        catatan.terkunci !== kartu.terkunci;
      const buatPil = () => {
        const pil = [];
        if (kartu.panjang > 1) pil.push(`<span class="pil">${lolosHtml(t("jadwal.blok", { panjang: kartu.panjang }))}</span>`);
        if (kartu.gabungan) pil.push(`<span class="pil">${lolosHtml(t("jadwal.gabungan"))}</span>`);
        if (kartu.bentrok) pil.push(`<span class="pil pil-bentrok">${lolosHtml(t("jadwal.bentrokPil"))}</span>`);
        if (kartu.terkunci) pil.push(`<span class="pil pil-kunci">${lolosHtml(t("kunci.pil"))}</span>`);
        return pil;
      };
      if (isiBerubah) {
        const pil = buatPil();
        el.innerHTML = `
        ${kartu.terkunci ? "" : '<span class="pegangan-seret" data-pegangan="1" aria-hidden="true">⠿</span>'}
        <span class="mapel">${lolosHtml(namaTampil(kartu.mapelNama))}</span>
        <span class="meta">${lolosHtml(kartu.pesertaNama.map(namaTampil).join(" + "))}</span>
        <span class="meta">${lolosHtml(kartu.guruNama.map(namaTampil).join(", "))}${kartu.ruangNama ? ` · ${lolosHtml(namaTampil(kartu.ruangNama))}` : ""}</span>
        ${pil.length ? `<span class="lencana-baris">${pil.join("")}</span>` : ""}`;
        catatan.bahasaIsi = bahasaIsi;
        catatan.dummy = keadaan.dataDummy;
        catatan.mapelNama = kartu.mapelNama;
        catatan.pesertaNama = kartu.pesertaNama;
        catatan.guruNama = kartu.guruNama;
        catatan.ruangNama = kartu.ruangNama || "";
        catatan.terkunciIsi = kartu.terkunci;
      } else if (pilBerubah) {
        const pil = buatPil();
        let barisPil = el.querySelector(".lencana-baris");
        if (!pil.length) {
          barisPil?.remove();
        } else {
          if (!barisPil) {
            barisPil = document.createElement("span");
            barisPil.className = "lencana-baris";
            el.append(barisPil);
          }
          barisPil.innerHTML = pil.join("");
        }
      }
      if (pilBerubah || isiBerubah) {
        catatan.pilBahasa = keadaan.bahasa;
        catatan.panjang = kartu.panjang;
        catatan.gabungan = kartu.gabungan;
        catatan.bentrok = kartu.bentrok;
        catatan.terkunci = kartu.terkunci;
      }
      if (isiBerubah || pilBerubah || catatan.ariaHariNama !== hari.nama ||
          catatan.mulai !== kartu.mulai || catatan.selesai !== kartu.selesai) {
        el.setAttribute(
          "aria-label",
          `${namaTampil(kartu.mapelNama)}, ${kartu.pesertaNama.map(namaTampil).join(" + ")}, ${namaTampil(hari.nama)} ${kartu.mulai}–${kartu.selesai}${kartu.terkunci ? `, ${t("kunci.pil")}` : ""}`,
        );
        catatan.ariaHariNama = hari.nama;
        catatan.mulai = kartu.mulai;
        catatan.selesai = kartu.selesai;
      }
      diinginkan.push(el);
    }
  }
  // Pratinjau snap seret bukan milik render; pertahankan di akhir grid.
  // EN: The drag snap preview is not owned by render; keep it at the grid end.
  if (seret.snap && seret.snap.parentNode === grid) diinginkan.push(seret.snap);

  selaraskanUrutan(grid, diinginkan);

  renderBentrok(proyeksi.bentrok);
  renderDetail();
  fokusSesudahRenderGrid(opsi, fokusDiGrid);
}

function renderBentrok(bentrok) {
  const el = $("#isi-bentrok");
  if (cacheBentrokPanel.bentrok === bentrok &&
      cacheBentrokPanel.bahasa === keadaan.bahasa &&
      cacheBentrokPanel.dummy === keadaan.dataDummy) return;
  const sidik = `${keadaan.bahasa}\u0001${keadaan.dataDummy}\u0001${bentrok
    .map((b) => `${b.kode}\u0002${Object.values(b.parameter).join("\u0002")}`)
    .join("\u0001")}`;
  if (cacheBentrokPanel.sidik === sidik && el.childElementCount > 0) {
    cacheBentrokPanel = { ...cacheBentrokPanel, bentrok, bahasa: keadaan.bahasa, dummy: keadaan.dataDummy };
    return;
  }
  if (!bentrok.length) {
    el.textContent = t("jadwal.tidakAdaBentrok");
    cacheBentrokPanel = { bentrok, sidik, bahasa: keadaan.bahasa, dummy: keadaan.dataDummy, kolam: new Map() };
    return;
  }
  // Simpul li dipakai ulang per teks baris: daftar bentrok besar tidak
  // diurai ulang dari innerHTML pada setiap pindah.
  // EN: li nodes are reused per row text: a large conflict list is not reparsed from innerHTML on every move.
  let daftar = el.querySelector("ul.daftar-bentrok");
  if (!daftar) {
    el.innerHTML = '<ul class="daftar-bentrok"></ul>';
    daftar = el.querySelector("ul.daftar-bentrok");
    cacheBentrokPanel = { ...cacheBentrokPanel, kolam: new Map() };
  }
  const kolamLama = cacheBentrokPanel.kolam || new Map();
  const kolamBaru = new Map();
  const diinginkan = bentrok.map((b) => {
    const teks = `⚠ ${t(b.kode, Object.fromEntries(
      Object.entries(b.parameter).map(([k, v]) => [k, namaTampil(v)])))}`;
    const tersedia = kolamLama.get(teks);
    const li = tersedia && tersedia.length ? tersedia.pop() : null;
    const simpul = li || document.createElement("li");
    if (!li) simpul.textContent = teks;
    const simpan = kolamBaru.get(teks);
    if (simpan) simpan.push(simpul);
    else kolamBaru.set(teks, [simpul]);
    return simpul;
  });
  selaraskanUrutan(daftar, diinginkan);
  cacheBentrokPanel = {
    bentrok, sidik, bahasa: keadaan.bahasa, dummy: keadaan.dataDummy, kolam: kolamBaru,
  };
}

function kartuProyeksi(kunci) {
  return cacheProyeksi?.kartuPerKunci.get(kunci) || null;
}

function renderDetail() {
  const el = $("#detail-kartu");
  const kartu = keadaan.terpilihKunci ? kartuProyeksi(keadaan.terpilihKunci) : null;
  const bentrokKartu = kartu
    ? cacheProyeksi?.bentrokPerKunci.get(kartu.kunci) || []
    : [];
  const sidik = kartu
    ? [keadaan.bahasa, keadaan.dataDummy, kartu.kunci, kartu.mapelNama,
       kartu.hariNama, kartu.urutanMulai, kartu.mulai, kartu.selesai,
       kartu.panjang, kartu.pesertaNama.join(" + "), kartu.guruNama.join(", "),
       kartu.ruangNama || "", kartu.terkunci,
       bentrokKartu.map((b) => `${b.kode}\u0002${Object.values(b.parameter).join("\u0002")}`).join("\u0001"),
      ].join("\u0003")
    : `kosong\u0001${keadaan.bahasa}`;
  if (sidikDetailTerakhir === sidik && el.childElementCount > 0) return;
  sidikDetailTerakhir = sidik;
  el.classList.toggle("detail-kosong", !kartu);
  if (!kartu) {
    el.innerHTML = `<h2>${lolosHtml(t("jadwal.kartuTerpilih"))}</h2><p class="catatan">${lolosHtml(t("jadwal.belumDipilih"))}</p>`;
    return;
  }
  el.innerHTML = `
    <h2>${lolosHtml(namaTampil(kartu.mapelNama))}</h2>
    <dl class="statistik">
      <div><dt>${lolosHtml(t("detail.hari"))}</dt><dd>${lolosHtml(namaTampil(kartu.hariNama))}</dd></div>
      <div><dt>${lolosHtml(t("detail.mulai"))}</dt><dd class="waktu-detail"><span class="pil">${lolosHtml(t("detail.jamKeSaja", { urutan: kartu.urutanMulai }))}</span> ${lolosHtml(t("detail.jamRentang", { mulai: kartu.mulai, selesai: kartu.selesai }))}</dd></div>
      <div><dt>${lolosHtml(t("detail.panjang"))}</dt><dd>${kartu.panjang} ${keadaan.bahasa === "en" ? "periods" : "JP"}</dd></div>
      <div><dt>${lolosHtml(t("detail.peserta"))}</dt><dd>${lolosHtml(kartu.pesertaNama.map(namaTampil).join(" + "))}</dd></div>
      <div><dt>${lolosHtml(t("detail.guru"))}</dt><dd>${lolosHtml(kartu.guruNama.map(namaTampil).join(", "))}</dd></div>
      ${kartu.ruangNama ? `<div><dt>${lolosHtml(t("detail.ruang"))}</dt><dd>${lolosHtml(namaTampil(kartu.ruangNama))}</dd></div>` : ""}
    </dl>
    ${bentrokKartu.length
      ? `<ul class="detail-bentrok">${bentrokKartu.map((b) => `<li>⚠ ${lolosHtml(t(b.kode, Object.fromEntries(Object.entries(b.parameter).map(([k, v]) => [k, namaTampil(v)]))))}</li>`).join("")}</ul>`
      : `<p class="catatan">${lolosHtml(t("detail.tidakBentrok"))}</p>`}
    <p class="catatan">${lolosHtml(t(kartu.terkunci ? "kunci.catatanDetail" : "detail.petunjuk"))}</p>
    <div class="detail-aksi">
      <button type="button" class="tombol" id="tombol-pindah-ke" ${kartu.terkunci ? "disabled" : ""}>${lolosHtml(t("detail.pindahKe"))}</button>
      <button type="button" class="tombol" id="tombol-kunci" aria-pressed="${kartu.terkunci}">${lolosHtml(t(kartu.terkunci ? "kunci.buka" : "kunci.kunci"))}</button>
    </div>`;
  $("#tombol-pindah-ke").addEventListener("click", () => bukaDialogPindah(kartu.kunci));
  $("#tombol-kunci").addEventListener("click", () => {
    const hasil = jalankanPerintah(
      { jenis: "kunci", kunci: kartu.kunci, terkunci: !kartu.terkunci },
      { fokusKunci: kartu.kunci },
    );
    if (hasil.ok) toast("sukses", kartu.terkunci ? "kunci.dibuka" : "kunci.dikunci", {}, { urungkan: true });
  });
}

/// Pilih/lepas kartu tanpa render grid penuh: hanya kelas terpilih/
/// diambil, roving tabindex, dan panel detail yang berubah. Simpul
/// kartu yang sama bertahan, jadi fokus dan seret tekan-tahan utuh.
/// EN: Select/deselect a card without a full grid render: only the selected/picked-up classes, roving tabindex, and detail panel change. The same card node survives, so focus and press-and-hold drag stay intact.
function pilihKartu(kunci, opsi = {}) {
  const kunciLama = keadaan.terpilihKunci;
  const ambilLama = keadaan.modeAmbilKunci;
  const tabLama = keadaan.tabKunci;
  keadaan.terpilihKunci = kunci;
  if (kunci) keadaan.tabKunci = kunci;
  for (const k of new Set([kunciLama, ambilLama, tabLama, kunci])) {
    if (!k) continue;
    const catatan = elemenPerKunci.get(k);
    if (!catatan) continue;
    catatan.el.classList.toggle("terpilih", k === keadaan.terpilihKunci);
    catatan.el.classList.toggle("diambil", k === keadaan.modeAmbilKunci);
    const tab = k === keadaan.tabKunci ? 0 : -1;
    if (catatan.tab !== tab) {
      catatan.el.tabIndex = tab;
      catatan.tab = tab;
    }
    // Samakan catatan kelas agar renderGrid berikutnya tidak menulis ulang.
    // EN: Keep the class record in sync so the next renderGrid does not rewrite it.
    if (catatan.kelas) {
      catatan.kelas = catatan.el.className;
    }
  }
  // Sidik render keseluruhan ikut berubah agar jalur cepat tidak basi.
  // EN: The overall render signature changes too so the fast path cannot go stale.
  sidikRenderGridTerakhir = null;
  renderDetail();
  if (opsi.fokusKunci) jadwalkanFokusGrid(elemenKartu(opsi.fokusKunci));
}

// --- Percobaan pindah: satu pintu untuk semua jalur --------------------------
// EN: Move attempts: one door for every path.

function teksAlasan(pratinjau) {
  return pratinjau.alasan
    .map((a) => t(a.kode, Object.fromEntries(Object.entries(a.parameter || {}).map(([k, v]) => [k, namaTampil(v)]))))
    .join(" ");
}

/// Coba pindah; pratinjau menentukan bersih/lunak/keras.
/// opsi.konfirmasiLunak: jalur seret (pratinjau chip sudah terlihat
/// selama seret) dan tombol "Tetap pindah" melewati strip konfirmasi.
/// EN: Try a move; the preview decides clean/soft/hard. Drag and the Move-anyway button skip the confirmation strip.
function cobaPindah(kunci, hariId, urutan, opsi = {}) {
  const pratinjau = pratinjauPindah(dataAktif(), penempatanAktif(), kunci, hariId, urutan, indeksTerakhir, kunciSet());
  if (pratinjau.sama) {
    keadaan.modeAmbilKunci = null;
    renderGrid({ fokusKunci: kunci });
    return pratinjau;
  }
  if (pratinjau.keadaan === "keras") {
    toast("awas", "pindah.alasan", { alasan: teksAlasan(pratinjau) });
    renderGrid({ fokusKunci: kunci });
    return pratinjau;
  }
  if (pratinjau.keadaan === "lunak" && !opsi.konfirmasiLunak) {
    tampilkanKonfirmasi(kunci, hariId, urutan, pratinjau);
    return pratinjau;
  }
  keadaan.modeAmbilKunci = null;
  const hasil = jalankanPerintah(
    { jenis: "pindah", kunci, hari_id: hariId, urutan },
    { fokusKunci: kunci },
  );
  if (hasil.ok) {
    const bentrok = cacheProyeksi && cacheProyeksi.penempatan === penempatanAktif()
      ? cacheProyeksi.proyeksi.bentrok
      : deteksiBentrok(dataAktif(), penempatanAktif());
    if (bentrok.length) {
      toast("awas", "pindah.berhasilBentrok", { jumlah: bentrok.length }, { urungkan: true });
    } else {
      toast("sukses", "pindah.berhasil", {}, { urungkan: true });
    }
  }
  return pratinjau;
}

function tampilkanKonfirmasi(kunci, hariId, urutan, pratinjau) {
  keadaan.konfirmasiTertunda = { kunci, hariId, urutan, pratinjau };
  const strip = $("#konfirmasi-pindah");
  let isi = teksAlasan(pratinjau);
  if (pratinjau.tawaranTukar) {
    isi += ` ${t("konfirmasi.tukarCatatan", { jumlah: pratinjau.tawaranTukar.bentrokSesudah })}`;
  }
  $("#konfirmasi-isi").textContent = isi;
  $("#konfirmasi-tukar").classList.toggle("tersembunyi", !pratinjau.tawaranTukar);
  strip.classList.remove("tersembunyi");
  umumkan(`${t("konfirmasi.judul")}. ${isi}`);
  $("#konfirmasi-tetap").focus();
}
function sembunyikanKonfirmasi() {
  keadaan.konfirmasiTertunda = null;
  $("#konfirmasi-pindah").classList.add("tersembunyi");
}
$("#konfirmasi-batal").addEventListener("click", () => {
  const kunci = keadaan.konfirmasiTertunda?.kunci;
  sembunyikanKonfirmasi();
  keadaan.modeAmbilKunci = null;
  renderGrid({ fokusKunci: kunci });
  toast("info", "pindah.dibatalkan");
});
$("#konfirmasi-tetap").addEventListener("click", () => {
  const tertunda = keadaan.konfirmasiTertunda;
  if (!tertunda) return;
  sembunyikanKonfirmasi();
  cobaPindah(tertunda.kunci, tertunda.hariId, tertunda.urutan, { konfirmasiLunak: true });
});
$("#konfirmasi-tukar").addEventListener("click", () => {
  const tertunda = keadaan.konfirmasiTertunda;
  if (!tertunda?.pratinjau.tawaranTukar) return;
  sembunyikanKonfirmasi();
  keadaan.modeAmbilKunci = null;
  const hasil = jalankanPerintah(
    { jenis: "tukar", kunci: tertunda.kunci, kunciLain: tertunda.pratinjau.tawaranTukar.kunciLain },
    { fokusKunci: tertunda.kunci },
  );
  if (hasil.ok) toast("sukses", "pindah.berhasil", {}, { urungkan: true });
});

// --- Tooltip hover/fokus + peek tekan-tahan ---------------------------------
// Informasi penting tidak hanya hidup di tooltip: panel detail memuat
// isi yang sama. Jeda hover pertama 450 ms, mode hangat 80 ms.
// EN: Hover/focus tooltip plus press-and-hold peek; important information also lives in the detail panel. First hover delay 450 ms, warm mode 80 ms.
const tooltip = { timer: null, kunci: null, terakhirTutup: 0 };
function isiTooltip(kunci) {
  const kartu = kartuProyeksi(kunci);
  if (!kartu) return null;
  const bentrokKartu = cacheProyeksi?.bentrokPerKunci.get(kunci) || [];
  return `
    <strong>${lolosHtml(namaTampil(kartu.mapelNama))}</strong>
    ${lolosHtml(namaTampil(kartu.hariNama))} · ${lolosHtml(t("detail.jamRentang", { mulai: kartu.mulai, selesai: kartu.selesai }))} (${t("detail.panjangJp", { panjang: kartu.panjang })})<br>
    ${lolosHtml(kartu.pesertaNama.map(namaTampil).join(" + "))}<br>
    ${lolosHtml(kartu.guruNama.map(namaTampil).join(", "))}${kartu.ruangNama ? ` · ${lolosHtml(namaTampil(kartu.ruangNama))}` : ""}
    ${bentrokKartu.map((b) => `<br><span class="tooltip-bentrok">⚠ ${lolosHtml(t(b.kode, Object.fromEntries(Object.entries(b.parameter).map(([k, v]) => [k, namaTampil(v)]))))}</span>`).join("")}`;
}
function tampilkanTooltip(kunci, jangkar) {
  const isi = isiTooltip(kunci);
  if (!isi) return;
  const el = $("#tooltip");
  el.innerHTML = isi;
  el.classList.remove("tersembunyi");
  tooltip.kunci = kunci;
  const rect = jangkar.getBoundingClientRect();
  const lebar = el.offsetWidth;
  const tinggi = el.offsetHeight;
  let x = Math.min(rect.left, innerWidth - lebar - 10);
  let y = rect.bottom + 8;
  if (y + tinggi > innerHeight - 10) y = rect.top - tinggi - 8;
  el.style.transform = `translate(${Math.max(8, x)}px, ${Math.max(8, y)}px)`;
  jangkar.setAttribute("aria-describedby", "tooltip");
}
function sembunyikanTooltip() {
  clearTimeout(tooltip.timer);
  tooltip.timer = null;
  if (tooltip.kunci) {
    elemenKartu(tooltip.kunci)?.removeAttribute("aria-describedby");
    tooltip.kunci = null;
    tooltip.terakhirTutup = performance.now();
  }
  $("#tooltip").classList.add("tersembunyi");
}
function jadwalkanTooltip(kunci, jangkar) {
  clearTimeout(tooltip.timer);
  const hangat = performance.now() - tooltip.terakhirTutup < 600;
  tooltip.timer = setTimeout(() => tampilkanTooltip(kunci, jangkar), hangat ? 80 : 450);
}

// --- Pointer Events: seret mouse/sentuh/pena satu jalur ----------------------
// Ponsel: ketuk-pindah pola utama; seret sentuh hanya dari pegangan
// kartu (>=44px, touch-action:none di pegangan saja) sehingga geser di
// badan kartu selalu menggulir halaman. Tekan-tahan sentuh dicabut.
// Mouse/pena desktop tetap ambang gerak 4 px di seluruh kartu.
// Esc/pointercancel membatalkan bersih.
// EN: Pointer Events: one drag path for mouse/touch/pen. On phones
// tap-to-move is primary; touch dragging starts only from the card
// handle (>=44px, touch-action:none on the handle only) so swiping the
// card body always scrolls the page. Touch press-and-hold is removed.
// Desktop mouse/pen keeps the 4px threshold anywhere on the card.
const seret = {
  aktif: false, menunggu: false, pointerId: null, kunci: null,
  jenisPointer: null, awalX: 0, awalY: 0, timerTahan: null,
  ghost: null, chip: null, snap: null, target: null, pratinjau: null,
  geserX: 0, geserY: 0, rafGulir: null, rafGerak: null,
  terakhirX: 0, terakhirY: 0, rectBungkus: null, ukuranJendela: "",
  klikDitekan: false,
};

function bersihkanSeret() {
  cancelAnimationFrame(seret.rafGulir);
  cancelAnimationFrame(seret.rafGerak);
  seret.rafGerak = null;
  seret.rectBungkus = null;
  seret.ghost?.remove();
  seret.chip?.remove();
  seret.snap?.remove();
  document.querySelector(".kartu-jadwal.asal-seret")?.classList.remove("asal-seret");
  Object.assign(seret, {
    aktif: false, menunggu: false, pointerId: null, kunci: null,
    ghost: null, chip: null, snap: null, target: null, pratinjau: null,
  });
}

function mulaiSeret(e, elKartu) {
  seret.aktif = true;
  seret.menunggu = false;
  sembunyikanTooltip();
  keadaan.terpilihKunci = seret.kunci;
  keadaan.tabKunci = seret.kunci;
  const rect = elKartu.getBoundingClientRect();
  seret.geserX = e.clientX - rect.left;
  seret.geserY = e.clientY - rect.top;
  const ghost = elKartu.cloneNode(true);
  ghost.className = elKartu.className.replace("terpilih", "").trim() + " ghost-seret";
  ghost.removeAttribute("id");
  ghost.style.width = `${rect.width}px`;
  ghost.style.height = `${rect.height}px`;
  document.body.append(ghost);
  seret.ghost = ghost;
  const chip = document.createElement("div");
  chip.className = "chip-tujuan";
  document.body.append(chip);
  seret.chip = chip;
  elKartu.classList.add("asal-seret");
  seret.rectBungkus = $(".grid-bungkus").getBoundingClientRect();
  seret.ukuranJendela = `${innerWidth}x${innerHeight}`;
  pindahGhost(e.clientX, e.clientY);
  perbaruiTargetSeret(e.clientX, e.clientY);
  gulirTepi();
}

function pindahGhost(x, y) {
  if (!seret.ghost) return;
  seret.ghost.style.transform =
    `translate(${x - seret.geserX}px, ${y - seret.geserY}px) scale(1.03)`;
  if (seret.chip) {
    seret.chip.style.transform = `translate(${x + 14}px, ${y + 18}px)`;
  }
}

function perbaruiTargetSeret(x, y) {
  const diBawah = document.elementFromPoint(x, y);
  const sel = diBawah?.closest?.("[data-hari][data-urutan]");
  const grid = $("#grid-jadwal");
  if (!sel || !grid.contains(sel)) {
    seret.target = null;
    seret.pratinjau = null;
    seret.snap?.remove();
    seret.snap = null;
    if (seret.chip) {
      seret.chip.className = "chip-tujuan keras";
      seret.chip.textContent = t("pratinjau.keras");
    }
    return;
  }
  const hariId = sel.dataset.hari;
  const urutan = Number(sel.dataset.urutan);
  if (seret.target?.hariId === hariId && seret.target?.urutan === urutan) return;
  seret.target = { hariId, urutan };
  const pratinjau = pratinjauPindah(
    dataAktif(), penempatanAktif(), seret.kunci, hariId, urutan, indeksTerakhir, kunciSet(),
  );
  seret.pratinjau = pratinjau;
  // Snap preview sepanjang blok pada kolom hari tujuan.
  // EN: Snap preview along the block in the destination day column.
  seret.snap?.remove();
  const kartu = kartuProyeksi(seret.kunci);
  const hari = proyeksiTerakhir.hari.find((h) => h.id === hariId);
  const kolomHari = kolomAwalHariTerakhir;
  if (kartu && hari && kolomHari.has(hariId)) {
    const snap = document.createElement("div");
    snap.className = `snap-pratinjau ${pratinjau.keadaan}`;
    snap.style.gridColumn = `${kolomHari.get(hariId)} / span ${hari.jumlahJalur}`;
    snap.style.gridRow = `${urutan + 1} / span ${kartu.panjang}`;
    const label = document.createElement("span");
    label.className = "snap-label";
    label.textContent = t(`pratinjau.${pratinjau.keadaan}`);
    snap.append(label);
    grid.append(snap);
    seret.snap = snap;
  }
  const slot = slotHari(dataAktif(), hariId).find((s) => s.urutan === urutan);
  const slotAkhir = slotHari(dataAktif(), hariId)
    .find((s) => s.urutan === urutan + (kartu?.panjang || 1) - 1);
  if (seret.chip) {
    seret.chip.className = `chip-tujuan ${pratinjau.keadaan}`;
    const tujuan = t("pratinjau.tujuan", {
      hari: namaTampil(hari?.nama || hariId), urutan,
      mulai: slot?.mulai || "", selesai: slotAkhir?.selesai || slot?.selesai || "",
    });
    const alasan = pratinjau.keadaan === "bersih" ? "" : ` · ${teksAlasan(pratinjau)}`;
    seret.chip.textContent = `${t(`pratinjau.${pratinjau.keadaan}`)} · ${tujuan}${alasan}`;
  }
}

function gulirTepi() {
  if (!seret.aktif) return;
  const bungkus = $(".grid-bungkus");
  // Rect wadah di-cache selama seret agar tulis scroll tidak memaksa
  // layout tiap frame; disegarkan hanya bila jendela berubah ukuran.
  // EN: The container rect is cached during a drag so scroll writes do not force layout every frame; refreshed only when the window resizes.
  const ukuran = `${innerWidth}x${innerHeight}`;
  if (!seret.rectBungkus || seret.ukuranJendela !== ukuran) {
    seret.rectBungkus = bungkus.getBoundingClientRect();
    seret.ukuranJendela = ukuran;
  }
  const rect = seret.rectBungkus;
  const tepi = 48;
  const langkah = 14;
  if (innerWidth <= 760) {
    // Ponsel: halaman pemilik gulir vertikal.
    // EN: Phone: the page owns vertical scrolling.
    if (seret.terakhirY < tepi) window.scrollBy(0, -langkah);
    else if (seret.terakhirY > innerHeight - tepi) window.scrollBy(0, langkah);
  } else {
    if (seret.terakhirY < rect.top + tepi) bungkus.scrollTop -= langkah;
    else if (seret.terakhirY > rect.bottom - tepi) bungkus.scrollTop += langkah;
  }
  if (seret.terakhirX < rect.left + tepi) bungkus.scrollLeft -= langkah;
  else if (seret.terakhirX > rect.right - tepi) bungkus.scrollLeft += langkah;
  seret.rafGulir = requestAnimationFrame(gulirTepi);
}

function akhiriSeret(e, batal) {
  const { kunci, target, pratinjau } = seret;
  const ghost = seret.ghost;
  const asal = elemenKartu(kunci);
  if (!batal && target && pratinjau && pratinjau.keadaan !== "keras") {
    bersihkanSeret();
    seret.klikDitekan = true;
    // Chip pratinjau terlihat selama seret: drop adalah konfirmasi.
    // EN: The preview chip is visible while dragging: dropping is the confirmation.
    cobaPindah(kunci, target.hariId, target.urutan, { konfirmasiLunak: true });
    return;
  }
  // Batal/invalid: ghost meluncur pulang, lalu keadaan bersih.
  // EN: Cancel/invalid: the ghost glides home, then state is clean.
  if (ghost && asal && !gerakDikurangi()) {
    const rectAsal = asal.getBoundingClientRect();
    const sekarang = ghost.getBoundingClientRect();
    const animasi = ghost.animate(
      [
        { transform: ghost.style.transform, opacity: 0.94 },
        {
          transform: `translate(${rectAsal.left}px, ${rectAsal.top}px) scale(1)`,
          opacity: 0.4,
        },
      ],
      { duration: 180, easing: "ease-out" },
    );
    void sekarang;
    animasi.onfinish = () => bersihkanSeret();
    seret.aktif = false;
    seret.snap?.remove();
    seret.snap = null;
    seret.chip?.remove();
    seret.chip = null;
    asal.classList.remove("asal-seret");
  } else {
    bersihkanSeret();
  }
  seret.klikDitekan = true;
  if (batal) toast("info", "pindah.dibatalkan");
  else if (pratinjau?.keadaan === "keras") {
    toast("awas", "pindah.alasan", { alasan: teksAlasan(pratinjau) });
  }
  renderGrid({ fokusKunci: kunci });
}

const gridEl = $("#grid-jadwal");
gridEl.addEventListener("pointerdown", (e) => {
  const elKartu = e.target.closest?.(".kartu-jadwal");
  if (!elKartu || e.button > 0) return;
  if (kunciSet().has(elKartu.dataset.kunci)) {
    pilihKartu(elKartu.dataset.kunci);
    toast("awas", "kunci.terkunci");
    return;
  }
  seret.pointerId = e.pointerId;
  seret.kunci = elKartu.dataset.kunci;
  seret.jenisPointer = e.pointerType;
  seret.awalX = e.clientX;
  seret.awalY = e.clientY;
  seret.terakhirX = e.clientX;
  seret.terakhirY = e.clientY;
  // Sentuh di luar pegangan bukan seret: biarkan halaman menggulir,
  // ketuk biasa memilih kartu lewat click.
  // EN: Touch outside the handle is not a drag: let the page scroll;
  // a plain tap selects the card via click.
  if (e.pointerType === "touch" && !e.target.closest?.("[data-pegangan]")) return;
  seret.menunggu = true;
});
gridEl.addEventListener("pointermove", (e) => {
  if (e.pointerId !== seret.pointerId) return;
  seret.terakhirX = e.clientX;
  seret.terakhirY = e.clientY;
  if (seret.aktif) {
    e.preventDefault();
    // Gerak digabung per frame: ghost/target hanya diperbarui sekali
    // per lukisan, posisi terakhir tetap yang dipakai.
    // EN: Moves are coalesced per frame: ghost/target update once per paint, using the latest position.
    if (!seret.rafGerak) {
      seret.rafGerak = requestAnimationFrame(() => {
        seret.rafGerak = null;
        if (!seret.aktif) return;
        pindahGhost(seret.terakhirX, seret.terakhirY);
        perbaruiTargetSeret(seret.terakhirX, seret.terakhirY);
      });
    }
    return;
  }
  if (!seret.menunggu) return;
  const jarak = Math.hypot(e.clientX - seret.awalX, e.clientY - seret.awalY);
  if (jarak > 4) {
    const elKartu = elemenKartu(seret.kunci);
    if (elKartu) {
      mulaiSeret(e, elKartu);
      if (seret.jenisPointer === "touch") navigator.vibrate?.(15);
    }
  }
});
// Cegah gulir sesudah kartu sentuh terambil.
// EN: Prevent scrolling once a touch card is picked up.
gridEl.addEventListener("touchmove", (e) => {
  if (seret.aktif) e.preventDefault();
}, { passive: false });
gridEl.addEventListener("pointerup", (e) => {
  if (e.pointerId !== seret.pointerId) return;
  if (seret.aktif) {
    // Sinkronkan target ke posisi lepas persis sebelum drop diputus.
    // EN: Sync the target to the exact release position before deciding the drop.
    cancelAnimationFrame(seret.rafGerak);
    seret.rafGerak = null;
    seret.terakhirX = e.clientX;
    seret.terakhirY = e.clientY;
    pindahGhost(e.clientX, e.clientY);
    perbaruiTargetSeret(e.clientX, e.clientY);
    akhiriSeret(e, false);
  }
  seret.menunggu = false;
  seret.pointerId = null;
});
gridEl.addEventListener("pointercancel", (e) => {
  if (e.pointerId !== seret.pointerId) return;
  if (seret.aktif) akhiriSeret(e, true);
  seret.menunggu = false;
  seret.pointerId = null;
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && seret.aktif) {
    akhiriSeret(e, true);
    seret.pointerId = null;
  } else if (e.key === "Escape") {
    sembunyikanTooltip();
  }
});
$(".grid-bungkus").addEventListener("scroll", sembunyikanTooltip, { passive: true });

// Ketuk-pindah permanen (jalur cadangan satu pointer, WCAG 2.5.7).
// EN: Permanent tap-to-move (single-pointer fallback path, WCAG 2.5.7).
gridEl.addEventListener("click", (e) => {
  if (seret.klikDitekan) { seret.klikDitekan = false; return; }
  const elKartu = e.target.closest?.(".kartu-jadwal");
  const elSlot = e.target.closest?.(".sel-slot");
  if (elKartu) {
    const kunci = elKartu.dataset.kunci;
    if (keadaan.terpilihKunci && keadaan.terpilihKunci !== kunci) {
      // Slot terisi dapat dituju: pindah ke posisi kartu itu.
      // EN: Occupied slots can be targeted: move onto that card's position.
      cobaPindah(keadaan.terpilihKunci, elKartu.dataset.hari, Number(elKartu.dataset.urutan));
    } else if (keadaan.terpilihKunci === kunci) {
      keadaan.modeAmbilKunci = null;
      pilihKartu(null);
    } else {
      pilihKartu(kunci);
    }
    return;
  }
  if (elSlot && keadaan.terpilihKunci) {
    cobaPindah(keadaan.terpilihKunci, elSlot.dataset.hari, Number(elSlot.dataset.urutan));
  }
});

// Hover tooltip (mouse/pena saja) + fokus keyboard.
// EN: Hover tooltip (mouse/pen only) plus keyboard focus.
gridEl.addEventListener("pointerover", (e) => {
  if (e.pointerType === "touch" || seret.aktif) return;
  const elKartu = e.target.closest?.(".kartu-jadwal");
  if (elKartu) jadwalkanTooltip(elKartu.dataset.kunci, elKartu);
});
gridEl.addEventListener("pointerout", (e) => {
  if (e.target.closest?.(".kartu-jadwal")) sembunyikanTooltip();
});
gridEl.addEventListener("focusin", (e) => {
  const elKartu = e.target.closest?.(".kartu-jadwal");
  if (elKartu) {
    keadaan.tabKunci = elKartu.dataset.kunci;
    tampilkanTooltip(elKartu.dataset.kunci, elKartu);
  }
});
gridEl.addEventListener("focusout", (e) => {
  if (e.target.closest?.(".kartu-jadwal")) sembunyikanTooltip();
});

// --- Keyboard penuh -----------------------------------------------------------
// EN: Full keyboard support.
function posisiFokus(el) {
  return {
    hariId: el.dataset.hari,
    urutan: Number(el.dataset.urutan),
  };
}
function fokusKe(hariId, urutan) {
  const kartuDiSlot = penempatanAktif().find((k) => {
    if (k.hari_id !== hariId) return false;
    const slot = dataAktif().slot.find((s) => s.id === k.slot_mulai_id);
    return slot && urutan >= slot.urutan && urutan < slot.urutan + k.panjang;
  });
  if (kartuDiSlot) {
    const kunci = kunciUnit(kartuDiSlot);
    // Roving tabindex: hanya kartu tab lama dan baru yang disentuh.
    // EN: Roving tabindex: only the old and new tab cards are touched.
    const tabLama = keadaan.tabKunci;
    keadaan.tabKunci = kunci;
    for (const k of new Set([tabLama, kunci])) {
      const catatan = k && elemenPerKunci.get(k);
      if (!catatan) continue;
      const tab = k === kunci ? 0 : -1;
      if (catatan.tab !== tab) {
        catatan.el.tabIndex = tab;
        catatan.tab = tab;
      }
    }
    sidikRenderGridTerakhir = null;
    elemenKartu(kunci)?.focus();
    return { hariId, urutan, kunci };
  }
  elemenSlot(hariId, urutan)?.focus();
  return { hariId, urutan, kunci: null };
}
gridEl.addEventListener("keydown", (e) => {
  const elKartu = e.target.closest?.(".kartu-jadwal");
  const elSlot = e.target.closest?.(".sel-slot");
  const el = elKartu || elSlot;
  if (!el) return;
  const { hariId, urutan } = posisiFokus(el);
  const hari = hariTerurut(dataAktif());
  const indeksHari = hari.findIndex((h) => h.id === hariId);
  const slotMaks = Math.max(...slotHari(dataAktif(), hariId).map((s) => s.urutan));
  const umumkanTujuan = (tujuan) => {
    if (!keadaan.modeAmbilKunci) return;
    const pratinjau = pratinjauPindah(
      dataAktif(), penempatanAktif(), keadaan.modeAmbilKunci,
      tujuan.hariId, tujuan.urutan, indeksTerakhir, kunciSet(),
    );
    const namaHari = hari.find((h) => h.id === tujuan.hariId)?.nama || tujuan.hariId;
    umumkan(t("pindah.tujuan", {
      hari: namaTampil(namaHari), urutan: tujuan.urutan,
      keadaan: `${t(`pratinjau.${pratinjau.keadaan}`)}${pratinjau.keadaan === "bersih" ? "" : ` · ${teksAlasan(pratinjau)}`}`,
    }));
  };
  if (e.key.startsWith("Arrow")) {
    e.preventDefault();
    sembunyikanTooltip();
    let tujuan = { hariId, urutan };
    if (e.key === "ArrowDown") tujuan.urutan = Math.min(slotMaks, urutan + 1);
    if (e.key === "ArrowUp") tujuan.urutan = Math.max(1, urutan - 1);
    if (e.key === "ArrowRight" && indeksHari < hari.length - 1) {
      tujuan.hariId = hari[indeksHari + 1].id;
      if (modePonsel()) { keadaan.hariPonsel = tujuan.hariId; renderGrid(); }
    }
    if (e.key === "ArrowLeft" && indeksHari > 0) {
      tujuan.hariId = hari[indeksHari - 1].id;
      if (modePonsel()) { keadaan.hariPonsel = tujuan.hariId; renderGrid(); }
    }
    umumkanTujuan(fokusKe(tujuan.hariId, tujuan.urutan));
    return;
  }
  if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    if (keadaan.modeAmbilKunci) {
      // Letakkan pada slot yang sedang difokus.
      // EN: Drop on the currently focused slot.
      cobaPindah(keadaan.modeAmbilKunci, hariId, urutan);
      return;
    }
    if (elKartu) {
      const kunci = elKartu.dataset.kunci;
      if (kunciSet().has(kunci)) {
        keadaan.terpilihKunci = kunci;
        renderGrid({ fokusKunci: kunci });
        toast("awas", "kunci.terkunci");
        return;
      }
      keadaan.terpilihKunci = kunci;
      keadaan.modeAmbilKunci = kunci;
      renderGrid({ fokusKunci: kunci });
      const kartu = kartuProyeksi(kunci);
      umumkan(t("pindah.diambil", { mapel: namaTampil(kartu?.mapelNama || "") }));
    } else if (keadaan.terpilihKunci) {
      cobaPindah(keadaan.terpilihKunci, hariId, urutan);
    }
    return;
  }
  if (e.key === "Escape") {
    e.preventDefault();
    if (keadaan.modeAmbilKunci) {
      const kunci = keadaan.modeAmbilKunci;
      keadaan.modeAmbilKunci = null;
      renderGrid({ fokusKunci: kunci });
      toast("info", "pindah.dibatalkan");
    } else if (keadaan.terpilihKunci) {
      pilihKartu(null);
    }
  }
});
$("#filter-peserta").addEventListener("change", () => renderGrid());
matchMedia("(max-width: 760px)").addEventListener("change", () => renderGrid());

// --- Dialog "Pindah ke…" -------------------------------------------------------
// EN: The "Move to…" dialog.
let dialogKunci = null;
function bukaDialogPindah(kunci) {
  dialogKunci = kunci;
  const kartu = kartuProyeksi(kunci);
  if (!kartu) return;
  $("#dialog-kartu").textContent =
    `${namaTampil(kartu.mapelNama)} · ${kartu.pesertaNama.map(namaTampil).join(" + ")}`;
  const pilihHari = $("#dialog-hari");
  pilihHari.innerHTML = hariTerurut(dataAktif())
    .map((h) => `<option value="${lolosHtml(h.id)}">${lolosHtml(namaTampil(h.nama))}</option>`)
    .join("");
  pilihHari.value = kartu.hari_id;
  segarkanDialogJam(kartu.urutanMulai);
  $("#dialog-pindah").showModal();
  segarkanPratinjauDialog();
}
function segarkanDialogJam(urutanPilih) {
  const hariId = $("#dialog-hari").value;
  const pilihJam = $("#dialog-jam");
  pilihJam.innerHTML = slotHari(dataAktif(), hariId)
    .filter((s) => s.jenis === "belajar")
    .map((s) => `<option value="${s.urutan}">${s.urutan} · ${lolosHtml(s.mulai)}–${lolosHtml(s.selesai)}</option>`)
    .join("");
  if (urutanPilih) pilihJam.value = String(urutanPilih);
}
function segarkanPratinjauDialog() {
  if (!dialogKunci) return;
  const pratinjau = pratinjauPindah(
    dataAktif(), penempatanAktif(), dialogKunci,
    $("#dialog-hari").value, Number($("#dialog-jam").value), indeksTerakhir, kunciSet(),
  );
  const el = $("#dialog-pratinjau");
  el.className = pratinjau.keadaan;
  el.textContent = pratinjau.sama
    ? t("pratinjau.bersih")
    : `${t(`pratinjau.${pratinjau.keadaan}`)}${pratinjau.keadaan === "bersih" ? "" : ` · ${teksAlasan(pratinjau)}`}`;
  $("#dialog-terapkan").disabled = pratinjau.keadaan === "keras";
}
$("#dialog-hari").addEventListener("change", () => { segarkanDialogJam(); segarkanPratinjauDialog(); });
$("#dialog-jam").addEventListener("change", segarkanPratinjauDialog);
$("#dialog-batal").addEventListener("click", () => $("#dialog-pindah").close());
$("#dialog-terapkan").addEventListener("click", () => {
  const kunci = dialogKunci;
  const hariId = $("#dialog-hari").value;
  const urutan = Number($("#dialog-jam").value);
  $("#dialog-pindah").close();
  if (kunci) cobaPindah(kunci, hariId, urutan);
});

// Panel di luar grid hanya bergantung pada data/bahasa/keadaan editor
// tertentu; perintah pindah tidak mengubahnya, jadi render ulang panel
// besar (tabel alokasi, matriks guru×peserta, editor) dilewati bila
// ketergantungannya sama persis. Isi panel tidak berubah karenanya.
// EN: Panels outside the grid depend only on specific data/language/editor state; a move command does not change them, so re-rendering large panels (allocation table, teacher×participant matrix, editor) is skipped when dependencies are identical. Panel content is unchanged by this.
const cachePanel = {};
const panelAlokasiTerlihat = () => keadaan.viewAktif === "alokasi";
function panelSama(nama, ketergantungan) {
  const lama = cachePanel[nama];
  if (lama && lama.length === ketergantungan.length &&
      lama.every((nilai, i) => nilai === ketergantungan[i])) return true;
  cachePanel[nama] = ketergantungan;
  return false;
}

// --- Alokasi ---------------------------------------------------------------
// EN: Allocations.
function renderAlokasi() {
  if (!keadaan.mesin) return;
  const data = dataAktif();
  // Filter peserta hidup di toolbar jadwal: opsinya selalu disegarkan,
  // walau tabel alokasi di view tersembunyi ditunda.
  // EN: The participant filter lives in the timetable toolbar: its options always refresh, even while the allocation table in the hidden view is deferred.
  if (!panelSama("filterPeserta", [data, keadaan.bahasa, keadaan.dataDummy])) {
    const filter = $("#filter-peserta");
    const nilaiLama = filter.value;
    filter.innerHTML =
      `<option value="">${lolosHtml(t("jadwal.semuaPeserta"))}</option>` +
      [...data.rombel, ...data.kelompok]
        .map((x) => `<option value="${lolosHtml(x.id)}">${lolosHtml(namaTampil(x.nama))}</option>`)
        .join("");
    filter.value = nilaiLama;
  }
  if (!panelAlokasiTerlihat()) return;
  if (panelSama("alokasi", [data, keadaan.bahasa, keadaan.dataDummy])) return;
  const mapel = petaId(data.mapel);
  const guru = petaId(data.guru);
  const ruang = petaId(data.ruang);
  const rombel = petaId(data.rombel);
  const kelompok = petaId(data.kelompok);
  const namaPeserta = (id) => namaTampil(rombel.get(id)?.nama || kelompok.get(id)?.nama || id);
  $("#tabel-alokasi tbody").innerHTML = data.alokasi
    .map(
      (a) => `<tr>
        <td><strong>${lolosHtml(namaDari(mapel, a.mapel_id))}</strong></td>
        <td>${lolosHtml(a.guru_ids.map((g) => namaDari(guru, g)).join(", "))}</td>
        <td>${lolosHtml(a.peserta.map(namaPeserta).join(" + "))}</td>
        <td>${a.ruang_ids.length ? lolosHtml(a.ruang_ids.map((r) => namaDari(ruang, r)).join(", ")) : "—"}</td>
        <td>${a.total_jp}</td><td><span class="skema-sel">${IKON_SKEMA[a.skema_blok || "harus"]}${lolosHtml(labelSkemaBlok(a))}</span></td><td>${polaBlok(a.total_jp, a.blok, a.skema_blok || "harus")}</td>
        <td>${lolosHtml(t(a.mode === "gabungan" ? "alokasi.gabungan" : "alokasi.terpisah"))}</td></tr>`,
    )
    .join("");
  const beban = bebanGuru(data);
  $("#daftar-beban").innerHTML = data.guru
    .map(
      (g) =>
        `<li><span>${lolosHtml(namaTampil(g.nama))}</span><strong>${lolosHtml(t("alokasi.jpPerMinggu", { jp: beban.get(g.id) || 0 }))}</strong></li>`,
    )
    .join("");
}

// --- Fase 2: editor data induk + alokasi, kelayakan, matriks, impor massal ---
// EN: Phase 2: master-data and allocation editor, feasibility, matrix, bulk import.
const ENTITAS_EDITOR = ["guru", "mapel", "rombel", "kelompok", "ruang", "alokasi"];
const AWALAN_ID = { guru: "G", mapel: "M", rombel: "R", kelompok: "K", ruang: "RUANG", alokasi: "A" };

function namaSubjekKelayakan(subjek) {
  const data = dataAktif();
  for (const daftar of [data.guru, data.rombel, data.kelompok, data.ruang, data.mapel]) {
    const x = daftar.find((e) => e.id === subjek);
    if (x) return namaTampil(x.nama);
  }
  const alokasi = data.alokasi.find((a) => a.id === subjek);
  if (alokasi) {
    const mapel = data.mapel.find((m) => m.id === alokasi.mapel_id);
    return `${subjek} (${namaTampil(mapel?.nama || alokasi.mapel_id)})`;
  }
  return subjek;
}

function renderKelayakan() {
  const el = $("#isi-kelayakan");
  if (!keadaan.mesin) { el.innerHTML = ""; cachePanel.kelayakan = null; return; }
  if (!panelAlokasiTerlihat()) return;
  if (panelSama("kelayakan", [dataAktif(), keadaan.bahasa, keadaan.dataDummy])) return;
  const temuan = periksaKelayakan(dataAktif());
  if (!temuan.length) {
    const kapasitas = dataAktif().slot.filter((s) => s.jenis === "belajar").length;
    el.innerHTML = `<p class="catatan">${lolosHtml(t("kelayakan.aman", { kapasitas }))}</p>`;
    return;
  }
  el.innerHTML = `<ul class="daftar-temuan">${temuan.map((x) =>
    `<li class="${x.tingkat}">${x.tingkat === "mustahil" ? "⊘" : "⚠"} ${lolosHtml(t(`kelayakan.${x.tingkat}`))}: ${lolosHtml(t(x.kode, {
      subjek: namaSubjekKelayakan(x.subjek), kebutuhan: x.kebutuhan, kapasitas: x.kapasitas,
    }))}</li>`).join("")}</ul>`;
}

function renderBelum() {
  const el = $("#isi-belum");
  if (!keadaan.mesin) return;
  const belum = daftarBelumTerpasang(dataAktif(), penempatanAktif());
  // Daftar belum hanya berubah bila himpunan unit terpasang berubah,
  // bukan bila kartu berpindah posisi.
  // EN: The unplaced list changes only when the placed-unit set changes, not when a card moves position.
  const sidikBelum = belum.map((u) => `${u.kunci}\u0002${u.panjang}`).join("\u0001");
  if (panelSama("belum", [dataAktif(), keadaan.bahasa, keadaan.dataDummy, sidikBelum])) return;
  if (!belum.length) {
    el.innerHTML = `<p class="catatan">${lolosHtml(t("belum.aman"))}</p>`;
    return;
  }
  const data = dataAktif();
  const mapel = petaId(data.mapel);
  const rombel = petaId(data.rombel);
  const kelompok = petaId(data.kelompok);
  const namaPeserta = (id) => namaTampil(rombel.get(id)?.nama || kelompok.get(id)?.nama || id);
  el.innerHTML = `<p class="catatan">${lolosHtml(t("belum.jumlah", { jumlah: belum.length }))}</p>
    <ul class="daftar-belum">${belum.map((u) => `<li>${lolosHtml(t("belum.baris", {
      mapel: namaDari(mapel, u.mapel_id), peserta: u.peserta.map(namaPeserta).join(" + "),
      sesi: u.sesi_ke + 1, panjang: u.panjang,
    }))}</li>`).join("")}</ul>`;
}

function ringkasanEntitas(jenis, e) {
  const data = dataAktif();
  const mapel = petaId(data.mapel);
  const guru = petaId(data.guru);
  const ruang = petaId(data.ruang);
  const rombel = petaId(data.rombel);
  const kelompok = petaId(data.kelompok);
  const namaPeserta = (id) => namaTampil(rombel.get(id)?.nama || kelompok.get(id)?.nama || id);
  switch (jenis) {
    case "guru": return [namaTampil(e.nama), e.kode || "—"];
    case "mapel": return [namaTampil(e.nama)];
    case "rombel": return [namaTampil(e.nama), e.jumlah_peserta ?? "—"];
    case "ruang": return [namaTampil(e.nama), e.kapasitas ?? "—"];
    case "kelompok": return [namaTampil(e.nama), namaTampil(e.jenis),
      e.rombel_ids.map((id) => namaDari(rombel, id)).join(", ") || "—", e.jumlah_peserta ?? "—"];
    case "alokasi": return [
      namaDari(mapel, e.mapel_id),
      e.guru_ids.map((id) => namaDari(guru, id)).join(", "),
      e.peserta.map(namaPeserta).join(" + "),
      e.ruang_ids.length ? e.ruang_ids.map((id) => namaDari(ruang, id)).join(", ") : "—",
      e.total_jp, labelSkemaBlok(e), polaBlok(e.total_jp, e.blok, e.skema_blok || "harus"),
      t(e.mode === "gabungan" ? "alokasi.gabungan" : "alokasi.terpisah"),
    ];
    default: return [e.id];
  }
}

const KEPALA_EDITOR = {
  guru: ["editor.nama", "editor.kodeGuru"], mapel: ["editor.nama"],
  rombel: ["editor.nama", "editor.jumlahPeserta"],
  ruang: ["editor.nama", "editor.kapasitas"],
  kelompok: ["editor.nama", "editor.jenisKelompok", "editor.rombelAsal", "editor.jumlahPeserta"],
  alokasi: ["alokasi.mapel", "alokasi.guru", "alokasi.peserta", "alokasi.ruang",
    "alokasi.jpMinggu", "alokasi.blok", "alokasi.pola", "alokasi.mode"],
};

function renderEditor() {
  if (!keadaan.mesin) return;
  const jenis = keadaan.entitasEditor;
  if (!panelAlokasiTerlihat()) return;
  if (panelSama("editor", [
    dataAktif(), keadaan.bahasa, keadaan.dataDummy,
    jenis, keadaan.suntingId, keadaan.hapusTertunda,
  ])) {
    segarkanKolomImporMassal();
    return;
  }
  const segmen = $("#segmen-entitas");
  segmen.innerHTML = ENTITAS_EDITOR.map((e) =>
    `<button type="button" data-entitas="${e}" aria-pressed="${e === jenis}">${lolosHtml(t(`entitas.${e}`))}</button>`).join("");
  const tabel = $("#tabel-editor");
  const kepala = ["editor.id", ...KEPALA_EDITOR[jenis], "editor.aksi"];
  tabel.querySelector("thead").innerHTML =
    `<tr>${kepala.map((k) => `<th>${lolosHtml(t(k))}</th>`).join("")}</tr>`;
  const daftar = dataAktif()[jenis] || [];
  tabel.querySelector("tbody").innerHTML = daftar.length
    ? daftar.map((e) => `<tr>
        <td><code>${lolosHtml(e.id)}</code></td>
        ${ringkasanEntitas(jenis, e).map((sel) => `<td>${lolosHtml(sel)}</td>`).join("")}
        <td class="aksi-sel">
          <button type="button" class="tombol" data-ubah="${lolosHtml(e.id)}">${lolosHtml(t("editor.ubah"))}</button>
          <button type="button" class="tombol tombol-bahaya" data-hapus="${lolosHtml(e.id)}">${lolosHtml(t(keadaan.hapusTertunda === e.id ? "editor.yakinHapus" : "editor.hapus"))}</button>
        </td></tr>`).join("")
    : `<tr><td colspan="${kepala.length}" class="catatan">${lolosHtml(t("editor.kosong"))}</td></tr>`;
  renderFormEditor();
  // Pilihan entitas impor massal mengikuti bahasa.
  // EN: Bulk-import entity choices follow the language.
  const pilihImpor = $("#impor-massal-entitas");
  const nilaiImpor = pilihImpor.value || "guru";
  pilihImpor.innerHTML = ENTITAS_EDITOR.map((e) =>
    `<option value="${e}">${lolosHtml(t(`entitas.${e}`))}</option>`).join("");
  pilihImpor.value = nilaiImpor;
  segarkanKolomImporMassal();
}

function centangDaftar(nama, daftar, terpilih) {
  return `<fieldset class="pilih-banyak"><legend>${lolosHtml(t(nama))}</legend>
    <div class="daftar-centang">${daftar.map((e) =>
      `<label><input type="checkbox" name="${nama}" value="${lolosHtml(e.id)}" ${terpilih.includes(e.id) ? "checked" : ""}> ${lolosHtml(namaTampil(e.nama))}</label>`).join("")}
    </div></fieldset>`;
}

const IKON_SKEMA = {
  harus: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="7" width="18" height="10" rx="2" fill="currentColor"/><path d="M8 12l2.5 2.5L16 9" fill="none" stroke="var(--surface)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  usahakan: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="7" width="18" height="10" rx="2" fill="none" stroke="currentColor" stroke-width="2" stroke-dasharray="4 3"/></svg>',
  bagi_rata: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="7" width="5" height="10" rx="1" fill="currentColor"/><rect x="9.5" y="7" width="5" height="10" rx="1" fill="currentColor" opacity=".65"/><rect x="16" y="7" width="5" height="10" rx="1" fill="currentColor" opacity=".4"/></svg>',
  auto: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z" fill="currentColor"/><path d="M19 15l.9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9z" fill="currentColor" opacity=".6"/></svg>',
};

function labelSkemaBlok(a) {
  const skema = a.skema_blok || "harus";
  return `${t(`skema.${skema}`)} ${a.blok}`;
}

function renderFormEditor() {
  const form = $("#form-editor");
  const jenis = keadaan.entitasEditor;
  const data = dataAktif();
  const sunting = keadaan.suntingId
    ? (data[jenis] || []).find((e) => e.id === keadaan.suntingId)
    : null;
  if (keadaan.suntingId && !sunting) keadaan.suntingId = null;
  const idNilai = sunting ? sunting.id : idBaru(data, AWALAN_ID[jenis]);
  const medanId = `<label><span>${lolosHtml(t("editor.id"))}</span>
    <input name="id" required maxlength="64" value="${lolosHtml(idNilai)}" ${sunting ? "readonly" : ""}></label>`;
  const medanNama = `<label><span>${lolosHtml(t("editor.nama"))}</span>
    <input name="nama" required maxlength="120" value="${lolosHtml(sunting?.nama || "")}"></label>`;
  let isi = "";
  if (jenis === "guru") {
    isi = `<div class="form-kisi">${medanId}${medanNama}
      <label><span>${lolosHtml(t("editor.kodeGuru"))}</span>
      <input name="kode" maxlength="24" value="${lolosHtml(sunting?.kode || "")}">
      <small class="catatan">${lolosHtml(t("editor.kodeGuruCatatan"))}</small></label></div>`;
  } else if (jenis === "mapel") {
    isi = `<div class="form-kisi">${medanId}${medanNama}</div>`;
  } else if (jenis === "rombel") {
    isi = `<div class="form-kisi">${medanId}${medanNama}
      <label><span>${lolosHtml(t("editor.jumlahPeserta"))}</span>
      <input name="jumlah_peserta" type="number" min="0" max="10000" value="${sunting?.jumlah_peserta ?? ""}"></label></div>`;
  } else if (jenis === "ruang") {
    isi = `<div class="form-kisi">${medanId}${medanNama}
      <label><span>${lolosHtml(t("editor.kapasitas"))}</span>
      <input name="kapasitas" type="number" min="0" max="100000" value="${sunting?.kapasitas ?? ""}"></label></div>`;
  } else if (jenis === "kelompok") {
    isi = `<div class="form-kisi">${medanId}${medanNama}
      <label><span>${lolosHtml(t("editor.jenisKelompok"))}</span>
      <input name="jenis" required maxlength="64" value="${lolosHtml(sunting?.jenis || "")}"></label>
      <label><span>${lolosHtml(t("editor.jumlahPeserta"))}</span>
      <input name="jumlah_peserta" type="number" min="0" max="10000" value="${sunting?.jumlah_peserta ?? ""}"></label></div>
      <div class="form-kisi" style="margin-top:12px">${centangDaftar("editor.rombelAsal", data.rombel, sunting?.rombel_ids || [])}</div>`;
  } else if (jenis === "alokasi") {
    const totalJp = sunting?.total_jp ?? 2;
    const blok = sunting?.blok ?? 0;
    const skemaBlok = sunting?.skema_blok || "harus";
    isi = `<div class="form-kisi">${medanId}
      <label><span>${lolosHtml(t("editor.mapel"))}</span>
      <select name="mapel_id" required>${data.mapel.map((m) =>
        `<option value="${lolosHtml(m.id)}" ${sunting?.mapel_id === m.id ? "selected" : ""}>${lolosHtml(namaTampil(m.nama))}</option>`).join("")}</select></label>
      <label><span>${lolosHtml(t("editor.totalJp"))}</span>
      <input name="total_jp" type="number" min="1" max="200" required value="${totalJp}"></label>
      <label><span>${lolosHtml(t("editor.blokAngka"))}</span>
      <input name="blok" type="number" min="0" max="20" required value="${blok}" ${skemaBlok === "auto" ? "disabled" : ""}>
      <small class="catatan">${lolosHtml(t("editor.blokCatatan"))}</small></label>
      <label><span>${lolosHtml(t("editor.grupParalel"))}</span>
      <input name="grup_paralel" maxlength="64" value="${lolosHtml(sunting?.grup_paralel || "")}"></label>
      </div>
      <fieldset class="pilih-banyak skema-blok" style="margin-top:12px"><legend>${lolosHtml(t("editor.skemaBlok"))}</legend>
        <div class="skema-kisi">
          ${["harus", "usahakan", "bagi_rata", "auto"].map((skema) => `
          <label class="skema-kartu">
            <input type="radio" name="skema_blok" value="${skema}" ${skemaBlok === skema ? "checked" : ""}>
            <span class="skema-ikon">${IKON_SKEMA[skema]}</span>
            <span class="skema-nama">${lolosHtml(t(`skema.${skema}`))}</span>
            <small>${lolosHtml(t(`skema.${skema}Catatan`))}</small>
          </label>`).join("")}
        </div>
      </fieldset>
      <fieldset class="pilih-banyak" style="margin-top:12px"><legend>${lolosHtml(t("editor.mode"))}</legend>
        <div class="daftar-centang">
          <label><input type="radio" name="mode" value="terpisah" ${!sunting || sunting.mode === "terpisah" ? "checked" : ""}> ${lolosHtml(t("alokasi.terpisah"))}</label>
          <label><input type="radio" name="mode" value="gabungan" ${sunting?.mode === "gabungan" ? "checked" : ""}> ${lolosHtml(t("alokasi.gabungan"))}</label>
        </div>
        <p class="catatan">${lolosHtml(t("editor.modeTerpisahCatatan"))} ${lolosHtml(t("editor.modeGabunganCatatan"))}</p>
        <p class="catatan" id="pola-pratinjau">${lolosHtml(t("editor.polaSkema", { pola: polaBlok(totalJp, blok, skemaBlok), skema: t(`skema.${skemaBlok}`), blok }))}</p>
      </fieldset>
      <div class="form-kisi" style="margin-top:12px">
        ${centangDaftar("editor.guruPilih", data.guru, sunting?.guru_ids || [])}
        ${centangDaftar("editor.pesertaPilih", [...data.rombel, ...data.kelompok], sunting?.peserta || [])}
        ${centangDaftar("editor.ruangPilih", data.ruang, sunting?.ruang_ids || [])}
      </div>`;
  }
  form.innerHTML = `${isi}
    <div class="form-aksi">
      <button type="submit" class="tombol tombol-utama">${lolosHtml(t(sunting ? "editor.simpan" : "editor.tambah"))}</button>
      ${sunting ? `<button type="button" class="tombol" id="editor-batal">${lolosHtml(t("editor.batalSunting"))}</button>` : ""}
    </div>`;
  $("#editor-batal")?.addEventListener("click", () => {
    keadaan.suntingId = null;
    renderFormEditor();
  });
  const segarkanPola = () => {
    const el = $("#pola-pratinjau");
    if (!el) return;
    const total = Number(form.elements.total_jp?.value || 0);
    const blokNilai = Number(form.elements.blok?.value || 0);
    const skema = form.querySelector('input[name="skema_blok"]:checked')?.value || "harus";
    if (form.elements.blok) form.elements.blok.disabled = skema === "auto";
    el.textContent = total > 0
      ? t("editor.polaSkema", { pola: polaBlok(total, blokNilai, skema), skema: t(`skema.${skema}`), blok: blokNilai })
      : "—";
  };
  form.elements.total_jp?.addEventListener("input", segarkanPola);
  form.elements.blok?.addEventListener("input", segarkanPola);
  form.querySelectorAll('input[name="skema_blok"]').forEach((r) =>
    r.addEventListener("change", segarkanPola));
}

function entitasDariForm() {
  const form = $("#form-editor");
  const jenis = keadaan.entitasEditor;
  const nilai = (nama) => form.elements[nama]?.value?.trim() ?? "";
  const angka = (nama) => {
    const v = nilai(nama);
    return v === "" ? null : Number(v);
  };
  const centang = (nama) =>
    [...form.querySelectorAll(`input[name="${nama}"]:checked`)].map((i) => i.value);
  const id = nilai("id");
  if (!id) return null;
  if (jenis === "guru") {
    return nilai("nama")
      ? { id, nama: nilai("nama"), ...(nilai("kode") ? { kode: nilai("kode") } : {}) }
      : null;
  }
  if (jenis === "mapel") {
    return nilai("nama") ? { id, nama: nilai("nama") } : null;
  }
  if (jenis === "rombel") {
    return nilai("nama") ? { id, nama: nilai("nama"), jumlah_peserta: angka("jumlah_peserta") } : null;
  }
  if (jenis === "ruang") {
    return nilai("nama") ? { id, nama: nilai("nama"), kapasitas: angka("kapasitas") } : null;
  }
  if (jenis === "kelompok") {
    return nilai("nama") && nilai("jenis") ? {
      id, nama: nilai("nama"), jenis: nilai("jenis"),
      rombel_ids: centang("editor.rombelAsal"), jumlah_peserta: angka("jumlah_peserta"),
    } : null;
  }
  const guruIds = centang("editor.guruPilih");
  const peserta = centang("editor.pesertaPilih");
  const totalJp = angka("total_jp");
  if (!nilai("mapel_id") || !guruIds.length || !peserta.length || !totalJp || totalJp < 1) return null;
  const skemaBlok = form.querySelector('input[name="skema_blok"]:checked')?.value || "harus";
  return {
    id, mapel_id: nilai("mapel_id"), guru_ids: guruIds, peserta,
    ruang_ids: centang("editor.ruangPilih"), total_jp: totalJp,
    blok: angka("blok") ?? 0,
    ...(skemaBlok !== "harus" ? { skema_blok: skemaBlok } : {}),
    mode: nilai("mode") || "terpisah",
    grup_paralel: nilai("grup_paralel") || null,
  };
}

$("#segmen-entitas").addEventListener("click", (e) => {
  const tombol = e.target.closest?.("[data-entitas]");
  if (!tombol) return;
  keadaan.entitasEditor = tombol.dataset.entitas;
  keadaan.suntingId = null;
  keadaan.hapusTertunda = null;
  renderEditor();
});
$("#tabel-editor").addEventListener("click", (e) => {
  const ubah = e.target.closest?.("[data-ubah]");
  const hapus = e.target.closest?.("[data-hapus]");
  const jenis = keadaan.entitasEditor;
  if (ubah) {
    keadaan.suntingId = ubah.dataset.ubah;
    keadaan.hapusTertunda = null;
    renderFormEditor();
    $("#form-editor").scrollIntoView({ block: "nearest", behavior: gerakDikurangi() ? "auto" : "smooth" });
    return;
  }
  if (!hapus) return;
  const id = hapus.dataset.hapus;
  const entitas = (dataAktif()[jenis] || []).find((x) => x.id === id);
  const nama = namaTampil(entitas?.nama || id);
  const rujukan = rujukanEntitas(dataAktif(), jenis, id);
  if (rujukan.length) {
    toast("bahaya", "editor.hapusDitolak", {
      nama, rujukan: rujukan.map((r) => `${t(`entitas.${r.jenis}`)} ${r.id}`).join(", "),
    });
    return;
  }
  if (keadaan.hapusTertunda !== id) {
    keadaan.hapusTertunda = id;
    renderEditor();
    return;
  }
  keadaan.hapusTertunda = null;
  if (keadaan.suntingId === id) keadaan.suntingId = null;
  const dataBaru = structuredClone(dataAktif());
  dataBaru[jenis] = dataBaru[jenis].filter((x) => x.id !== id);
  const hasil = jalankanPerintah({ jenis: "sunting-data", data: dataBaru });
  if (hasil.ok) toast("sukses", "editor.dihapus", { nama }, { urungkan: true });
});
$("#form-editor").addEventListener("submit", (e) => {
  e.preventDefault();
  const jenis = keadaan.entitasEditor;
  const entitas = entitasDariForm();
  if (!entitas) { toast("awas", "editor.isiWajib"); return; }
  const dataBaru = structuredClone(dataAktif());
  const posisi = dataBaru[jenis].findIndex((x) => x.id === entitas.id);
  if (!keadaan.suntingId && posisi >= 0) { toast("awas", "editor.idDipakai"); return; }
  if (posisi >= 0) dataBaru[jenis][posisi] = entitas;
  else dataBaru[jenis].push(entitas);
  keadaan.suntingId = null;
  const hasil = jalankanPerintah({ jenis: "sunting-data", data: dataBaru });
  if (hasil.ok) {
    toast("sukses", "editor.tersimpan", { nama: namaTampil(entitas.nama || entitas.id) }, { urungkan: true });
  }
});

function renderMatriks() {
  if (!keadaan.mesin) return;
  if (!panelAlokasiTerlihat()) return;
  if (panelSama("matriks", [dataAktif(), keadaan.bahasa, keadaan.dataDummy])) return;
  const matriks = matriksBeban(dataAktif());
  $("#matriks-catatan").textContent = t("matriks.catatan", { kapasitas: matriks.kapasitas });
  $("#tabel-matriks").innerHTML =
    `<thead><tr><th>${lolosHtml(t("matriks.guru"))}</th>${matriks.peserta.map((p) =>
      `<th>${lolosHtml(namaTampil(p.nama))}</th>`).join("")}<th>${lolosHtml(t("matriks.total"))}</th></tr></thead>
     <tbody>${matriks.guru.map((g) => `<tr><td>${lolosHtml(namaTampil(g.nama))}</td>${matriks.peserta.map((p) => {
        const nilai = matriks.sel(g.id, p.id);
        return `<td class="${nilai ? "" : "nol"}">${nilai || "·"}</td>`;
      }).join("")}<td class="${g.total > matriks.kapasitas ? "lebih" : ""}"><strong>${g.total}</strong></td></tr>`).join("")}</tbody>`;
  $("#tabel-beban-peserta").innerHTML =
    `<thead><tr><th>${lolosHtml(t("matriks.peserta"))}</th><th>${lolosHtml(t("matriks.kebutuhan"))}</th><th>${lolosHtml(t("matriks.sisa"))}</th></tr></thead>
     <tbody>${matriks.peserta.map((p) => `<tr><td>${lolosHtml(namaTampil(p.nama))}</td>
       <td class="${p.total > matriks.kapasitas ? "lebih" : ""}">${p.total}</td>
       <td class="${p.total > matriks.kapasitas ? "lebih" : ""}">${matriks.kapasitas - p.total}</td></tr>`).join("")}</tbody>`;
}

// Impor massal: dry-run diff, terapkan hanya atas konfirmasi manusia.
// EN: Bulk import: dry-run diff, applied only on human confirmation.
function segarkanKolomImporMassal() {
  const jenis = $("#impor-massal-entitas").value || "guru";
  $("#impor-massal-kolom").textContent =
    t("imporMassal.kolom", { kolom: KOLOM_IMPOR_MASSAL[jenis].join(",") });
}
function renderImporMassalHasil() {
  const el = $("#impor-massal-hasil");
  const tertunda = keadaan.imporMassalTertunda;
  if (!tertunda) { el.innerHTML = ""; return; }
  if (tertunda.galat) {
    el.innerHTML = `<p class="spanduk spanduk-bahaya">✗ ${lolosHtml(galatTampil(tertunda.galat))}</p>`;
    return;
  }
  const hitung = { tambah: 0, ubah: 0, tetap: 0, galat: 0 };
  for (const d of tertunda.rencana.diff) hitung[d.aksi]++;
  el.innerHTML = `<p>${lolosHtml(t("imporMassal.hasil", hitung))}</p>
    <div class="tabel-bungkus"><table class="tabel diff-tabel"><tbody>
    ${tertunda.rencana.diff.map((d) => `<tr>
      <td>${lolosHtml(t("imporMassal.baris", { nomor: d.nomor }))}</td>
      <td class="aksi-${d.aksi}">${lolosHtml(t(`aksi.${d.aksi}`))}</td>
      <td>${lolosHtml(d.id || "")}${d.galat ? ` — ${lolosHtml(d.galat.map((g) => t(g)).join("; "))}` : ""}${d.rujukan?.length ? `: ${lolosHtml(d.rujukan.join(", "))}` : ""}</td>
    </tr>`).join("")}
    </tbody></table></div>`;
}
$("#impor-massal-entitas").addEventListener("change", segarkanKolomImporMassal);
$("#impor-massal-berkas").addEventListener("change", async (e) => {
  const berkas = e.target.files[0];
  if (!berkas) return;
  $("#impor-massal-format").value = berkas.name.toLowerCase().endsWith(".csv") ? "csv" : "json";
  $("#impor-massal-tempel").value = await berkas.text();
});
$("#impor-massal-periksa").addEventListener("click", () => {
  const jenis = $("#impor-massal-entitas").value;
  const format = $("#impor-massal-format").value;
  const isi = $("#impor-massal-tempel").value;
  try {
    const baris = uraiImporMassal(jenis, format, isi);
    const rencana = rencanaImporMassal(dataAktif(), jenis, baris);
    keadaan.imporMassalTertunda = { jenis, rencana };
    $("#impor-massal-terapkan").disabled = rencana.adaGalat;
    if (rencana.adaGalat) toast("awas", "imporMassal.ditolakGalat");
  } catch (e) {
    keadaan.imporMassalTertunda = { galat: String(e?.message || e) };
    $("#impor-massal-terapkan").disabled = true;
  }
  renderImporMassalHasil();
});
$("#impor-massal-terapkan").addEventListener("click", () => {
  const tertunda = keadaan.imporMassalTertunda;
  if (!tertunda?.rencana || tertunda.rencana.adaGalat) return;
  keadaan.imporMassalTertunda = null;
  $("#impor-massal-terapkan").disabled = true;
  const hasil = jalankanPerintah({ jenis: "sunting-data", data: tertunda.rencana.dataBaru });
  renderImporMassalHasil();
  if (hasil.ok) toast("sukses", "imporMassal.diterapkan", {}, { urungkan: true });
});

function renderPanelFase2() {
  renderKelayakan();
  renderEditor();
  renderMatriks();
  renderBelum();
}

// --- Solver: progres jujur + pratinjau Pakai/Buang -----------------------------
// EN: Solver: honest progress plus Use/Discard preview.
function renderHasilSolver() {
  const hasil = keadaan.hasilSolver;
  if (!hasil) {
    $("#statistik-solver").innerHTML = "";
    $("#pelanggaran").innerHTML = "";
    return;
  }
  const h = hasil.hasil;
  $("#statistik-solver").innerHTML = `
    <div><dt>${lolosHtml(t("susun.status"))}</dt><dd>${lolosHtml(statusTampil(h.status))}</dd></div>
    <div><dt>${lolosHtml(t("susun.sesiTerpasang"))}</dt><dd>${h.penempatan.length}</dd></div>
    <div><dt>${lolosHtml(t("susun.node"))}</dt><dd>${h.node}</dd></div>
    <div><dt>${lolosHtml(t("susun.backtrack"))}</dt><dd>${h.backtrack}</dd></div>
    <div><dt>${lolosHtml(t("susun.bobotLunak"))}</dt><dd>${h.total_bobot_lunak}</dd></div>
    <div><dt>${lolosHtml(t("susun.waktu"))}</dt><dd>${hasil.waktu_ms} ms</dd></div>
    <div><dt>${lolosHtml(t("susun.validator"))}</dt><dd>${lolosHtml(t(hasil.validator.sah ? "susun.sah" : "susun.masalah"))}${hasil.validator.lengkap ? lolosHtml(t("susun.lengkap")) : ""}</dd></div>`;
  const pelanggaran = h.pelanggaran_lunak || [];
  $("#pelanggaran").innerHTML = pelanggaran.length
    ? `<h3>${lolosHtml(t("susun.pelanggaranLunak"))}</h3><ul>${pelanggaran.map((p) => `<li>${lolosHtml(pesanRust(p.pesan))} (${lolosHtml(t("susun.bobot", { bobot: p.bobot }))})</li>`).join("")}</ul>`
    : `<p class="catatan">${lolosHtml(t("susun.tidakAdaPelanggaran"))}</p>`;
}

function renderProgres() {
  const p = keadaan.progres;
  if (!p) return;
  const faseKunci = {
    menyiapkan: "susun.faseMenyiapkan",
    mencari: "susun.faseMencari",
    memvalidasi: "susun.faseMemvalidasi",
    selesai: "susun.faseSelesai",
    parsial: "susun.faseParsial",
  }[p.fase || "mencari"];
  $("#progres-fase").textContent = t(faseKunci);
  if (p.kunci) {
    $("#progres-teks").textContent = t(p.kunci);
    return;
  }
  // Batang kedalaman pencarian saat ini vs terdalam — bukan persen selesai.
  // EN: Current vs deepest search-depth bar — not a completion percentage.
  const total = Math.max(1, p.total_unit || 1);
  $("#progres-isi").style.transform = `scaleX(${Math.min(1, (p.kedalaman || 0) / total)})`;
  $("#progres-terdalam").style.transform = `scaleX(${Math.min(1, (p.terdalam || 0) / total)})`;
  $("#progres-teks").textContent = t("susun.progresRinci", {
    node: p.node, backtrack: p.backtrack,
    kedalaman: p.kedalaman, total: p.total_unit, terdalam: p.terdalam,
    detik: Math.round((p.berlalu_ms || 0) / 100) / 10,
    batas: Number($("#batas-waktu").value || 30),
  });
}

function renderPratinjauSolver() {
  const panel = $("#pratinjau-solver");
  const pratinjau = keadaan.pratinjauSolver;
  panel.classList.toggle("tersembunyi", !pratinjau);
  if (!pratinjau) return;
  const h = pratinjau.hasil.hasil;
  $("#pratinjau-ringkasan").textContent =
    t("susun.ringkasanSesi", { status: statusTampil(h.status), jumlah: h.penempatan.length }) +
    ` · ${t("susun.validator")}: ${t(pratinjau.hasil.validator.sah ? "susun.sah" : "susun.masalah")}` +
    `${pratinjau.hasil.validator.lengkap ? t("susun.lengkap") : ""}` +
    (h.penempatan_parsial ? ` · ${t("susun.faseParsial")}` : "") +
    (dokumen().kunci?.length ? ` · ${t("susun.kunciCatatan", { jumlah: dokumen().kunci.length })}` : "");
}

async function jalankanSolver(opsi = {}) {
  if (!keadaan.mesin || keadaan.solverJalan) return;
  if (!invoke) {
    spanduk("awas", "susun.modePeramban");
    tampilView("jadwal");
    return;
  }
  const generasi = ++keadaan.generasiSolver;
  keadaan.solverJalan = true;
  keadaan.pratinjauSolver = null;
  renderPratinjauSolver();
  $("#tombol-susun").disabled = true;
  $("#tombol-susun-cepat").disabled = true;
  $("#tombol-batal").disabled = false;
  $("#progres-solver").classList.remove("tersembunyi");
  keadaan.progres = { fase: "menyiapkan", kunci: "susun.menyiapkan" };
  $("#progres-isi").style.transform = "scaleX(0)";
  $("#progres-terdalam").style.transform = "scaleX(0)";
  renderProgres();
  try {
    const teks = await invoke("selesaikan", {
      dataJson: dokumenKeTeks(dokumen()),
      batasWaktuDetik: Number($("#batas-waktu").value || 30),
    });
    if (generasi !== keadaan.generasiSolver) return; // hasil basi dibuang / stale result discarded
    keadaan.progres = { fase: "memvalidasi", kunci: "susun.faseMemvalidasi" };
    renderProgres();
    const hasil = JSON.parse(teks);
    keadaan.hasilSolver = hasil;
    renderHasilSolver();
    const h = hasil.hasil;
    keadaan.progres = {
      fase: h.status === "berhasil" ? "selesai" : "parsial",
      kunci: h.status === "berhasil" ? "susun.berhasilPesan" : "susun.parsialPesan",
    };
    if (h.status !== "berhasil") {
      keadaan.progres = { fase: "parsial", kunci: null, node: h.node, backtrack: h.backtrack, kedalaman: h.penempatan.length, terdalam: h.penempatan.length, total_unit: unitDiharapkan(dataAktif()).length, berlalu_ms: hasil.waktu_ms };
    }
    renderProgres();
    // Hasil masuk sebagai pratinjau Pakai/Buang — tidak menimpa draf
    // diam-diam. Pengecualian jujur: grid masih kosong (muat awal),
    // hasil langsung diterapkan sebagai perintah yang bisa diurungkan.
    // EN: Results arrive as a Use/Discard preview and never silently overwrite the draft; on an empty grid (initial load) they apply directly as an undoable command.
    if (opsi.terapkanLangsung || penempatanAktif().length === 0) {
      terapkanHasilSolver(hasil, { sistem: Boolean(opsi.terapkanLangsung) });
    } else {
      keadaan.pratinjauSolver = { hasil };
      renderPratinjauSolver();
      spanduk(h.status === "berhasil" ? "sukses" : "awas",
        h.status === "berhasil" ? "susun.berhasilPesan" : "susun.parsialPesan",
        h.status === "berhasil" ? {} : {
          status: statusTampil(h.status),
          alasan: (h.alasan_gagal || []).map(pesanRust).join("; "),
        });
    }
  } catch (e) {
    if (generasi === keadaan.generasiSolver) {
      spanduk("bahaya", "susun.gagal", { galat: galatTampil(e) });
    }
  } finally {
    if (generasi === keadaan.generasiSolver) {
      keadaan.solverJalan = false;
      $("#tombol-susun").disabled = false;
      $("#tombol-susun-cepat").disabled = false;
      $("#tombol-batal").disabled = true;
    }
  }
}

function terapkanHasilSolver(hasil, opsi = {}) {
  const h = hasil.hasil;
  const perintah = {
    jenis: "terapkan-penempatan",
    penempatan: h.penempatan,
    parsial: h.penempatan_parsial,
    sumber: "solver",
  };
  const terapan = jalankanPerintah(perintah, { sistem: Boolean(opsi.sistem) });
  if (!terapan.ok) return;
  // Putusan validator Rust atas hasil ini ikut tersimpan di dokumen.
  // EN: The Rust validator verdict on this result is stored in the document.
  dokumen().statusValidator = {
    sah: hasil.validator.sah,
    lengkap: hasil.validator.lengkap,
    jumlah_masalah: hasil.validator.masalah.length,
    sumber: "rust",
  };
  renderLencana();
  if (h.status === "berhasil") {
    spanduk("sukses", "susun.berhasilPesan");
  } else {
    spanduk("awas", "susun.parsialPesan", {
      status: statusTampil(h.status),
      alasan: (h.alasan_gagal || []).map(pesanRust).join("; "),
    });
  }
  toast(h.status === "berhasil" ? "sukses" : "awas", "susun.hasilDipakai", {}, { urungkan: true });
}

$("#tombol-pakai-hasil").addEventListener("click", () => {
  const pratinjau = keadaan.pratinjauSolver;
  if (!pratinjau) return;
  keadaan.pratinjauSolver = null;
  renderPratinjauSolver();
  terapkanHasilSolver(pratinjau.hasil);
  tampilView("jadwal");
});
$("#tombol-buang-hasil").addEventListener("click", () => {
  keadaan.pratinjauSolver = null;
  renderPratinjauSolver();
  toast("info", "susun.hasilDibuang");
});
$("#tombol-susun").addEventListener("click", () => jalankanSolver());
$("#tombol-susun-cepat").addEventListener("click", async () => {
  tampilView("susun");
  await jalankanSolver();
  if (!keadaan.pratinjauSolver) tampilView("jadwal");
});
$("#tombol-batal").addEventListener("click", async () => {
  if (invoke) await invoke("batalkan_solver");
  keadaan.progres = { fase: "mencari", kunci: "susun.pembatalan" };
  renderProgres();
});
if (window.__TAURI__?.event) {
  window.__TAURI__.event.listen("progres-solver", (e) => {
    try {
      const p = typeof e.payload === "string" ? JSON.parse(e.payload) : e.payload;
      if (!keadaan.solverJalan) return;
      keadaan.progres = { ...p, fase: p.fase || "mencari" };
      renderProgres();
    } catch {}
  });
}
function renderBenchmark() {
  const kartuEl = $("#benchmark-kartu");
  if (kartuEl) {
    kartuEl.innerHTML = keadaan.benchmark.length
      ? keadaan.benchmark.map((baris) => `<article class="benchmark-satu">
          <strong>${lolosHtml(t(`ukuran.${baris.ukuran}`))} · ${lolosHtml(statusTampil(baris.status))}</strong>
          <dl>
            <div><dt>${lolosHtml(t("benchmark.unit"))}</dt><dd>${baris.unit}</dd></div>
            <div><dt>${lolosHtml(t("benchmark.node"))}</dt><dd>${baris.node}</dd></div>
            <div><dt>${lolosHtml(t("benchmark.bobot"))}</dt><dd>${baris.bobot_lunak}</dd></div>
            <div><dt>${lolosHtml(t("benchmark.waktu"))}</dt><dd>${baris.waktu_ms} ms</dd></div>
            <div><dt>${lolosHtml(t("benchmark.validator"))}</dt><dd>${lolosHtml(t(baris.validator_sah ? "susun.sah" : "susun.masalah"))}${baris.validator_lengkap ? lolosHtml(t("susun.lengkap")) : ""}</dd></div>
          </dl></article>`).join("")
      : `<p class="catatan">${lolosHtml(t("benchmark.belum"))}</p>`;
  }
  const tbody = $("#tabel-benchmark tbody");
  tbody.innerHTML = keadaan.benchmark.length
    ? keadaan.benchmark.map((baris) => `<tr><td>${lolosHtml(t(`ukuran.${baris.ukuran}`))}</td><td>${baris.unit}</td><td>${lolosHtml(statusTampil(baris.status))}</td><td>${baris.node}</td><td>${baris.bobot_lunak}</td><td>${baris.waktu_ms} ms</td><td>${lolosHtml(t(baris.validator_sah ? "susun.sah" : "susun.masalah"))}${baris.validator_lengkap ? lolosHtml(t("susun.lengkap")) : ""}</td></tr>`).join("")
    : `<tr><td colspan="7" class="catatan">${lolosHtml(t("benchmark.belum"))}</td></tr>`;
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

// --- Impor aSc: dry-run diff, terapkan hanya atas konfirmasi manusia --------
// EN: aSc import: dry-run diff, applied only on human confirmation.
function renderAscHasil() {
  const el = $("#asc-hasil");
  const tertunda = keadaan.ascTertunda;
  if (!tertunda) { el.innerHTML = ""; return; }
  if (tertunda.galat) {
    el.innerHTML = `<p class="spanduk spanduk-awas">${lolosHtml(galatTampil(tertunda.galat))}</p>`;
    return;
  }
  const { rencana } = tertunda;
  const d = rencana.diff;
  const baru = Object.entries(d.entitasBaru)
    .flatMap(([jenis, daftar]) => daftar.map((nama) => `${t(`entitas.${jenis}`)}: ${nama}`));
  el.innerHTML = `
    <p>${lolosHtml(t("asc.hasil", {
      sumber: d.sumber, alokasi: d.alokasi, kartu: d.kartuImpor,
      tambah: d.penempatanTambah, hapus: d.penempatanHapus,
      sama: d.penempatanSama, bentrok: d.bentrok,
    }))}</p>
    <p class="catatan">${lolosHtml(baru.length
      ? t("asc.entitasBaru", { daftar: baru.join("; ") })
      : t("asc.tidakAdaEntitasBaru"))}</p>
    ${rencana.peringatan.map((k) =>
      `<p class="spanduk spanduk-awas">⚠ ${lolosHtml(t(k))}</p>`).join("")}
    ${rencana.galat.map((k) =>
      `<p class="spanduk spanduk-bahaya">✗ ${lolosHtml(t(k))}</p>`).join("")}`;
}
$("#asc-periksa").addEventListener("click", async () => {
  try {
    const berkas = $("#asc-berkas").files[0];
    const tempel = $("#asc-tempel").value.trim();
    let hasilAsc;
    if (berkas) {
      hasilAsc = await uraiBerkasAsc(new Uint8Array(await berkas.arrayBuffer()), berkas.name);
    } else if (tempel) {
      hasilAsc = uraiTeksAsc(tempel);
    } else {
      spanduk("awas", "data.pilihBerkas");
      return;
    }
    const rencana = rencanaImporAsc(dataAktif(), penempatanAktif(), hasilAsc, {
      gantiSemua: $("#asc-ganti-semua").checked,
      kunci: $("#asc-kunci").checked,
    });
    keadaan.ascTertunda = { rencana };
    $("#asc-terapkan").disabled = rencana.adaGalat;
  } catch (e) {
    keadaan.ascTertunda = { galat: String(e?.message || e) };
    $("#asc-terapkan").disabled = true;
  }
  renderAscHasil();
});
$("#asc-terapkan").addEventListener("click", () => {
  const tertunda = keadaan.ascTertunda;
  if (!tertunda?.rencana || tertunda.rencana.adaGalat) return;
  const { rencana } = tertunda;
  keadaan.ascTertunda = null;
  $("#asc-terapkan").disabled = true;
  keadaan.dataDummy = false;
  const hasil = jalankanPerintah({
    jenis: "ganti-data", data: rencana.dataBaru,
    penempatan: rencana.penempatanBaru, parsial: false,
    kunci: rencana.kunciBaru,
  });
  renderAscHasil();
  segarkanOpsiCetak();
  if (hasil.ok) {
    toast("sukses", "asc.diterapkan", {}, { urungkan: true });
    tampilView(rencana.penempatanBaru.length ? "jadwal" : "alokasi");
  }
});

// --- Data: impor/ekspor/draf -------------------------------------------------
// EN: Data: import/export/drafts.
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
    <p>${lolosHtml(t(hasil.ada_galat ? "data.adaGalat" : "data.valid"))}
    ${lolosHtml(t("data.perbedaan", { jumlah: hasil.diff.length }))}</p>
    ${hasil.masalah?.length ? `<ul>${hasil.masalah.map((m) => `<li>[${lolosHtml(t(`tingkat.${m.tingkat}`))}] ${lolosHtml(pesanRust(m.pesan))}</li>`).join("")}</ul>` : ""}
    ${hasil.diff.length ? `<div class="diff-daftar">${hasil.diff.map((d) => d === "__diff_peramban__" ? lolosHtml(t("data.diffPeramban")) : lolosHtml(pesanRust(d))).join("<br>")}</div>` : `<p>${lolosHtml(t("data.tidakAdaPerbedaan"))}</p>`}
    <p>${lolosHtml(t("data.belumDiterapkan"))}</p>`;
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
        format, isi, dataJsonSekarang: JSON.stringify(dataAktif()),
      }));
    } else if (format === "json") {
      const dokumenBaru = dokumenDariTeks(isi);
      hasil = {
        nama_baru: dokumenBaru.nama || berkas.name.replace(/\.[^.]+$/, ""),
        data_baru: dokumenBaru.data,
        penempatan_baru: dokumenBaru.penempatan,
        parsial_baru: dokumenBaru.parsial,
        kunci_baru: dokumenBaru.kunci,
        diff: ["__diff_peramban__"], ada_galat: false, masalah: [],
      };
    } else {
      throw new Error("data.csvPerluTauri");
    }
    if (!hasil.nama_baru) hasil.nama_baru = berkas.name.replace(/\.[^.]+$/, "");
    keadaan.hasilImpor = hasil;
    keadaan.imporTertunda = hasil.ada_galat ? null : hasil;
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
  const tertunda = keadaan.imporTertunda;
  if (!tertunda) return;
  keadaan.dataDummy = false;
  keadaan.imporTertunda = null;
  keadaan.terpilihKunci = null;
  $("#tombol-terapkan").disabled = true;
  keadaan.sumber = { kunci: "data.sumberImpor", parameter: {} };
  // Impor adalah perintah ganti-data: dapat diurungkan.
  // EN: Import is a replace-data command: undoable.
  jalankanPerintah({
    jenis: "ganti-data",
    nama: tertunda.nama_baru || null,
    data: tertunda.data_baru,
    penempatan: tertunda.penempatan_baru || [],
    parsial: Boolean(tertunda.parsial_baru),
    kunci: tertunda.kunci_baru || [],
  });
  spanduk("info", "data.diterapkan");
  tampilView(penempatanAktif().length ? "jadwal" : "susun");
});
function namaBerkasDokumen() {
  const nama = (dokumen().nama || "").trim().replace(/[\\/:*?"<>|]+/g, "-");
  return nama ? `${nama}.json` : namaBerkas("725bells-dokumen.json", "725bells-document.json");
}
function unduhTeks(namaBerkas, isi, jenisMime) {
  const url = URL.createObjectURL(new Blob([isi], { type: jenisMime }));
  const a = document.createElement("a");
  a.href = url; a.download = namaBerkas; a.click();
  URL.revokeObjectURL(url);
}
async function ekspor(format) {
  try {
    let isi;
    let nama;
    if (format === "csv-penempatan") {
      // Dari proyeksi yang sama dengan grid/detail, di semua mode.
      // EN: From the same projection as grid/detail, in every mode.
      isi = csvPenempatan(proyeksiTampilan(dataAktif(), penempatanAktif()), { label: labelEkspor });
      nama = namaBerkas("725bells-penempatan.csv", "725bells-placements.csv");
    } else if (invoke) {
      isi = await invoke("ekspor_teks", { format, dataJson: dokumenKeTeks(dokumen()) });
      nama = format === "dokumen" ? namaBerkasDokumen() : `725bells-data.${format}`;
    } else if (format === "dokumen") {
      isi = dokumenKeTeks(dokumen());
      nama = namaBerkasDokumen();
    } else if (format === "json") {
      isi = JSON.stringify(dataAktif(), null, 2) + "\n";
      nama = "725bells-data.json";
    } else {
      throw new Error("data.eksporCsvPerluTauri");
    }
    unduhTeks(nama, isi, nama.endsWith(".csv") ? "text/csv" : "application/json");
    if (format === "dokumen") { dokumenTersimpanRef = dokumen(); renderNamaDokumen(); }
  } catch (e) {
    spanduk("bahaya", "data.eksporGagal", { galat: galatTampil(e) });
  }
}
$("#ekspor-csv-matriks").addEventListener("click", () => {
  unduhTeks(namaBerkas("725bells-matriks.csv", "725bells-matrix.csv"), csvMatriks(dataAktif(), penempatanAktif(), { label: labelEkspor }), "text/csv");
});
// --- Fase 4: print / share / ekspor multi-jalur ------------------------------
// EN: Phase 4 print/share/export: preview, print dialog, PDF download, copy summary, and share sheet all read the same print-page model from logic.mjs.
function opsiCetak() {
  const mode = $("#cetak-mode").value;
  const target = $("#cetak-target").value;
  const hariIds = [...document.querySelectorAll("#cetak-hari input:checked")].map((i) => i.value);
  const dok = dokumen();
  return {
    mode,
    targetIds: target ? [target] : [],
    hariIds: hariIds.length ? hariIds : undefined,
    kertas: $("#cetak-kertas").value,
    orientasi: $("#cetak-orientasi").value,
    hitamPutih: $("#cetak-hitam-putih").checked,
    judul: $("#cetak-kop").value.trim() || kopSekolah(dok.sekolah, t("cetak.judul")),
    judulDokumen: $("#cetak-kop").value.trim() || kopSekolah(dok.sekolah, t("cetak.judul")),
    subjudulDokumen: dokumen().nama || "",
    teksHari: t("matriks.hari"), teksAlokasiWaktu: t("matriks.alokasiWaktu"),
    teksJamKe: t("matriks.jam"), teksWaktu: t("matriks.waktu"),
    teksKelas: t("matriks.kelas"), teksApelPagi: t("matriks.apelPagi"),
    teksApelSiang: t("matriks.apelSiang"), teksIstirahat: t("matriks.istirahat"),
    isiSel: $("#cetak-isi-sel")?.value || "mapel",
    meta: `${t("cetak.revisiHash", { revisi: dok.revisi, hash: hashDokumenCache(dok).slice(0, 12) })} · ${new Date().toLocaleDateString(keadaan.bahasa === "en" ? "en-GB" : "id-ID")}`,
    parsial: dok.parsial,
    label: labelEkspor,
    teks: { parsial: t("cetak.parsial"), halaman: t("cetak.halamanKata"), jam: t("jadwal.jam") },
  };
}
function segarkanOpsiCetak() {
  const data = dataAktif();
  const mode = $("#cetak-mode").value;
  const target = $("#cetak-target");
  const nilaiLama = target.value;
  const daftar = mode === "guru" ? data.guru
    : mode === "kelompok" ? [...data.rombel, ...data.kelompok] : [];
  target.innerHTML = `<option value="">${lolosHtml(t("cetak.targetSemua"))}</option>` +
    daftar.map((d) => `<option value="${lolosHtml(d.id)}">${lolosHtml(namaTampil(d.nama))}</option>`).join("");
  target.disabled = mode === "semua";
  if (daftar.some((d) => d.id === nilaiLama)) target.value = nilaiLama;
  const wadahHari = $("#cetak-hari");
  const tercentang = new Set([...wadahHari.querySelectorAll("input:checked")].map((i) => i.value));
  wadahHari.innerHTML = hariTerurut(data).map((h) =>
    `<label><input type="checkbox" value="${lolosHtml(h.id)}"${!tercentang.size || tercentang.has(h.id) ? " checked" : ""}> ${lolosHtml(namaTampil(h.nama))}</label>`).join("");
  if (!$("#cetak-kop").value) $("#cetak-kop").placeholder = t("cetak.judul");
}
function htmlHalamanCetak() {
  const opsi = opsiCetak();
  const halaman = halamanCetak(dataAktif(), penempatanAktif(), opsi);
  return halaman.map((hal, i) => `
  <div class="cetak-halaman${opsi.hitamPutih ? "" : " berwarna"}">
    <h1>${lolosHtml(opsi.judul)}</h1>
    ${hal.judul && hal.judul !== opsi.judul ? `<h2>${lolosHtml(namaTampil(hal.judul))}</h2>` : ""}
    <p class="cetak-meta">${lolosHtml(opsi.meta)}</p>
    ${opsi.parsial ? `<p class="cetak-parsial">${lolosHtml(t("cetak.parsial"))}</p>` : ""}
    <table><thead><tr><th>${lolosHtml(t("jadwal.jam"))}</th>${hal.hari.map((h) =>
      `<th>${lolosHtml(namaTampil(h.nama))}</th>`).join("")}</tr></thead>
    <tbody>${hal.baris.map((b) => `<tr class="${b.jenis === "istirahat" ? "istirahat" : ""}">
      <td><strong>${b.jenis === "istirahat" ? "—" : b.urutan}</strong> ${lolosHtml(b.mulai)}–${lolosHtml(b.selesai)}</td>
      ${b.sel.map((sel) => `<td>${lolosHtml(sel)}</td>`).join("")}</tr>`).join("")}</tbody></table>
    <div class="cetak-kaki"><span>725Bells</span><span>${lolosHtml(t("cetak.halaman", { kini: i + 1, total: halaman.length }))}</span></div>
  </div>`).join("");
}
function renderAreaCetak() {
  $("#area-cetak").innerHTML = htmlHalamanCetak();
}
$("#cetak-mode").addEventListener("change", segarkanOpsiCetak);
$("#tombol-pratinjau-cetak").addEventListener("click", () => {
  const el = $("#pratinjau-cetak");
  el.innerHTML = htmlHalamanCetak();
  el.classList.remove("tersembunyi");
  el.scrollIntoView({ behavior: "smooth", block: "start" });
});
$("#tombol-cetak").addEventListener("click", () => {
  const opsi = opsiCetak();
  let gaya = document.querySelector("#gaya-halaman-cetak");
  if (!gaya) {
    gaya = document.createElement("style");
    gaya.id = "gaya-halaman-cetak";
    document.head.append(gaya);
  }
  gaya.textContent = `@media print { @page { size:${opsi.kertas} ${opsi.orientasi}; margin:12mm; } }`;
  renderAreaCetak();
  window.print();
});
function unduhByte(nama, byte, jenisMime) {
  const url = URL.createObjectURL(new Blob([byte], { type: jenisMime }));
  const a = document.createElement("a");
  a.href = url; a.download = nama; a.click();
  URL.revokeObjectURL(url);
}
const bytePdf = () => pdfJadwal(dataAktif(), penempatanAktif(), opsiCetak());
const byteXlsx = () => xlsxJadwal(dataAktif(), penempatanAktif(), {
  label: labelEkspor,
  judulDokumen: $("#cetak-kop").value.trim() || kopSekolah(dokumen().sekolah, t("cetak.judul")),
  subjudulDokumen: dokumen().nama || "",
  teksHari: t("matriks.hari"), teksAlokasiWaktu: t("matriks.alokasiWaktu"),
  teksJamKe: t("matriks.jam"), teksWaktu: t("matriks.waktu"),
  teksKelas: t("matriks.kelas"), teksApelPagi: t("matriks.apelPagi"),
  teksApelSiang: t("matriks.apelSiang"), teksIstirahat: t("matriks.istirahat"),
  isiSel: $("#cetak-isi-sel")?.value || "mapel",
  namaLembar: {
    matriksKelompok: t("data.lembarMatriksKelompok"),
    matriks: t("data.lembarMatriks"),
    perGuru: t("data.lembarPerGuru"),
    penempatan: t("data.lembarPenempatan"),
  },
});
$("#tombol-unduh-pdf").addEventListener("click", () => {
  unduhByte(namaBerkas("725bells-jadwal.pdf", "725bells-timetable.pdf"), bytePdf(), "application/pdf");
});
$("#ekspor-xlsx").addEventListener("click", () => {
  unduhByte(namaBerkas("725bells-jadwal.xlsx", "725bells-timetable.xlsx"), byteXlsx(),
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet");
});
$("#tombol-salin-ringkasan").addEventListener("click", async () => {
  const opsi = opsiCetak();
  const teks = ringkasanTeks(dataAktif(), penempatanAktif(), {
    ...opsi,
    teks: { parsial: t("cetak.parsial"), totalSesi: t("ringkasan.totalSesi") },
  });
  try {
    await navigator.clipboard.writeText(teks);
    toast("info", "data.ringkasanDisalin");
  } catch (e) {
    toast("bahaya", "data.salinGagal", { galat: galatTampil(e) });
  }
});
$("#tombol-bagikan").addEventListener("click", async () => {
  const format = $("#bagikan-format").value;
  const berkas = format === "xlsx"
    ? new File([byteXlsx()], namaBerkas("725bells-jadwal.xlsx", "725bells-timetable.xlsx"),
      { type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" })
    : format === "pdf"
      ? new File([bytePdf()], namaBerkas("725bells-jadwal.pdf", "725bells-timetable.pdf"), { type: "application/pdf" })
      : format === "csv-penempatan"
        ? new File([csvPenempatan(proyeksiTampilan(dataAktif(), penempatanAktif()), { label: labelEkspor })],
          namaBerkas("725bells-penempatan.csv", "725bells-placements.csv"), { type: "text/csv" })
        : new File([dokumenKeTeks(dokumen())],
          namaBerkas("725bells-dokumen.json", "725bells-document.json"), { type: "application/json" });
  try {
    if (navigator.canShare?.({ files: [berkas] })) {
      await navigator.share({ files: [berkas], title: "725Bells" });
    } else if (navigator.share) {
      const opsi = opsiCetak();
      await navigator.share({
        title: "725Bells",
        text: ringkasanTeks(dataAktif(), penempatanAktif(), {
          ...opsi, teks: { parsial: t("cetak.parsial"), totalSesi: t("ringkasan.totalSesi") },
        }),
      });
    } else {
      unduhByte(berkas.name, berkas, berkas.type);
      toast("info", "data.bagikanTidakAda");
    }
  } catch (e) {
    if (e?.name !== "AbortError") {
      toast("bahaya", "data.bagikanGagal", { galat: galatTampil(e) });
    }
  }
});
$("#ekspor-dokumen").addEventListener("click", () => ekspor("dokumen"));
$("#ekspor-json").addEventListener("click", () => ekspor("json"));
$("#ekspor-csv").addEventListener("click", () => ekspor("csv"));
$("#ekspor-csv-penempatan").addEventListener("click", () => ekspor("csv-penempatan"));

async function segarkanDaftarDraf() {
  const pilih = $("#daftar-draf");
  const nilaiLama = pilih.value;
  try {
    const nama = invoke
      ? JSON.parse(await invoke("daftar_draf")).draf
      : JSON.parse(localStorage.getItem("725bells-draf-nama") || "[]");
    pilih.innerHTML = nama.length
      ? nama.map((n) => `<option value="${lolosHtml(n)}">${lolosHtml(n)}</option>`).join("")
      : `<option value="">${lolosHtml(t("draf.belumAda"))}</option>`;
    if (nama.includes(nilaiLama)) pilih.value = nilaiLama;
  } catch {
    pilih.innerHTML = `<option value="">${lolosHtml(t("draf.tidakTerbaca"))}</option>`;
  }
}
function renderStatusDraf() {
  $("#status-draf").textContent = keadaan.statusDraf
    ? t(keadaan.statusDraf.kunci, keadaan.statusDraf.parameter)
    : "—";
}
$("#tombol-simpan-draf").addEventListener("click", async () => {
  const nama = $("#nama-draf").value.trim() || dokumen().nama || "";
  if (!nama) { spanduk("awas", "draf.isiNama"); return; }
  if ((dokumen().nama || "") !== nama) jalankanPerintah({ jenis: "ganti-nama", nama });
  try {
    const teksDokumen = dokumenKeTeks(dokumen());
    if (invoke) {
      await invoke("simpan_draf", { nama, dataJson: teksDokumen });
    } else {
      localStorage.setItem(`725bells-draf:${nama}`, teksDokumen);
      const daftar = JSON.parse(localStorage.getItem("725bells-draf-nama") || "[]");
      if (!daftar.includes(nama)) daftar.push(nama);
      localStorage.setItem("725bells-draf-nama", JSON.stringify(daftar));
    }
    keadaan.statusDraf = {
      kunci: "draf.tersimpanPenempatan",
      parameter: { nama, jumlah: penempatanAktif().length, revisi: dokumen().revisi },
    };
    dokumenTersimpanRef = dokumen();
    renderNamaDokumen();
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
    const dokumenBaru = invoke
      ? dokumenDariTeks(JSON.stringify(JSON.parse(await invoke("muat_draf", { nama })).dokumen))
      : dokumenDariTeks(localStorage.getItem(`725bells-draf:${nama}`));
    keadaan.dataDummy = false;
    keadaan.terpilihKunci = null;
    keadaan.sumber = { kunci: "draf.sumber", parameter: { nama } };
    // Muat draf adalah perintah ganti-data: penempatan ikut termuat
    // dan pemuatan dapat diurungkan.
    // EN: Loading a draft is a replace-data command: placements load with it and loading is undoable.
    jalankanPerintah({
      jenis: "ganti-data",
      nama: dokumenBaru.nama || nama,
      data: dokumenBaru.data,
      penempatan: dokumenBaru.penempatan,
      parsial: dokumenBaru.parsial,
      kunci: dokumenBaru.kunci,
    });
    dokumenTersimpanRef = dokumen();
    keadaan.statusDraf = {
      kunci: "draf.dimuatPenempatan",
      parameter: { nama, jumlah: dokumenBaru.penempatan.length, revisi: dokumenBaru.revisi },
    };
    renderStatusDraf();
    tampilView("jadwal");
  } catch (e) {
    keadaan.statusDraf = { kunci: "draf.gagalMuat", parameter: { galat: galatTampil(e) } };
    renderStatusDraf();
  }
});

$("#tombol-muat-autosave").addEventListener("click", async () => {
  try {
    const dokumenBaru = invoke
      ? dokumenDariTeks(JSON.stringify(JSON.parse(await invoke("muat_draf", { nama: "autosave" })).dokumen))
      : dokumenDariTeks(localStorage.getItem("725bells-draf:autosave"));
    keadaan.dataDummy = false;
    keadaan.terpilihKunci = null;
    keadaan.sumber = { kunci: "draf.sumber", parameter: { nama: "autosave" } };
    jalankanPerintah({
      jenis: "ganti-data",
      nama: dokumenBaru.nama || null,
      data: dokumenBaru.data,
      penempatan: dokumenBaru.penempatan,
      parsial: dokumenBaru.parsial,
      kunci: dokumenBaru.kunci,
    });
    dokumenTersimpanRef = dokumen();
    $("#tombol-muat-autosave").classList.add("tersembunyi");
    toast("sukses", "draf.autosaveDimuat", {}, { urungkan: true });
    tampilView("jadwal");
  } catch (e) {
    toast("bahaya", "draf.gagalMuat", { galat: galatTampil(e) });
  }
});
async function cekAutosave() {
  try {
    const ada = invoke
      ? JSON.parse(await invoke("daftar_draf")).draf.includes("autosave")
      : Boolean(localStorage.getItem("725bells-draf:autosave"));
    if (ada && !keadaan.autosaveAktif) {
      $("#tombol-muat-autosave").classList.remove("tersembunyi");
      keadaan.statusAutosave = { kunci: "draf.autosaveAda", parameter: {} };
      renderStatusAutosave();
    }
  } catch { /* autosave tidak terbaca: jangan karang / autosave unreadable: do not invent */ }
}

// --- Profil server -------------------------------------------------------------
// EN: Server profile: HTTPS only, no embedded URL credentials, warnings for local/private addresses, identity confirmation before any token is sent (Phase 6).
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
    ${hasil.galat.length ? `<p class="spanduk spanduk-bahaya">✗ ${lolosHtml(hasil.galat.map(pesanAlamat).join(" "))}</p>` : ""}
    ${hasil.peringatan.map((p) => `<p class="spanduk spanduk-awas">⚠ ${lolosHtml(pesanAlamat(p))}</p>`).join("")}
    ${hasil.diterima ? `<p class="spanduk spanduk-info">${lolosHtml(t("profil.alamatDiterima", { catatan: hasil.catatanKunci ? t(hasil.catatanKunci) : (keadaan.bahasa === "en" && hasil.catatan_en ? hasil.catatan_en : pesanRust(hasil.catatan)) }))}</p>` : ""}`;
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


// --- Fase 6: koneksi server, token memori, sinkron dokumen -------------------
// EN: Phase 6 server connection: token stays in memory, identity confirmation gates every call, conflicts stop for a human.
let revisiServerTerakhir = null;
function klienDariFormulir() {
  if (!keadaan.hasilAlamat?.diterima || !$("#centang-konfirmasi").checked) {
    throw new Error("profil.perluKonfirmasi");
  }
  return klienServer({
    alamat: $("#alamat-server").value.trim(),
    token: $("#token-server").value,
  });
}
function statusServer(pesan, parameter = {}) {
  $("#status-server").textContent = t(pesan, parameter);
}
$("#tombol-uji-koneksi").addEventListener("click", async () => {
  try {
    const versi = await klienDariFormulir().version();
    statusServer("profil.koneksiOk", {
      layanan: versi.service || "-", versi: versi.version || "-",
      lingkungan: versi.environment || "-",
    });
  } catch (e) {
    statusServer("profil.koneksiGagal", { galat: galatTampil(e) });
  }
});
$("#tombol-simpan-server").addEventListener("click", async () => {
  try {
    const klien = klienDariFormulir();
    const id = $("#id-dokumen-server").value.trim() || "jadwal-utama";
    const dok = dokumen();
    const konten = JSON.parse(dokumenKeTeks(dok));
    let hasil;
    try {
      const judulServer = dok.nama || id;
      hasil = revisiServerTerakhir == null
        ? await klien.buatDokumen(id, judulServer, konten)
        : await klien.simpanDokumen(id, judulServer, konten, revisiServerTerakhir);
    } catch (e) {
      if (e.status === 409 && revisiServerTerakhir == null) {
        const jauh = await klien.muatDokumen(id);
        const rencana = rencanaSinkronServer({
          dasar: null,
          lokal: { hash: hashDokumenCache(dok) },
          jauh: { hash: jauh.content_hash, revisi: jauh.revision },
        });
        if (rencana.aksi !== "sama") {
          statusServer("profil.konflikServer");
          return;
        }
        hasil = jauh;
      } else throw e;
    }
    revisiServerTerakhir = hasil.revision;
    dokumenTersimpanRef = dokumen();
    renderNamaDokumen();
    statusServer("profil.tersimpanServer", { revisi: hasil.revision });
  } catch (e) {
    if (e.status === 409) statusServer("profil.konflikServer");
    else statusServer("profil.koneksiGagal", { galat: galatTampil(e) });
  }
});
$("#tombol-muat-server").addEventListener("click", async () => {
  try {
    const klien = klienDariFormulir();
    const id = $("#id-dokumen-server").value.trim() || "jadwal-utama";
    const jauh = await klien.muatDokumen(id);
    if (!jauh || typeof jauh.content !== "object" || jauh.content === null || Array.isArray(jauh.content)) {
      throw new Error("profil.isiServerTidakSah");
    }
    let dokBaru;
    try {
      dokBaru = dokumenDariTeks(JSON.stringify(jauh.content));
    } catch {
      throw new Error("profil.isiServerTidakSah");
    }
    keadaan.dataDummy = false;
    jalankanPerintah({
      jenis: "ganti-data", nama: dokBaru.nama || jauh.title || id,
      data: dokBaru.data, penempatan: dokBaru.penempatan,
      parsial: dokBaru.parsial, kunci: dokBaru.kunci,
    });
    dokumenTersimpanRef = dokumen();
    revisiServerTerakhir = jauh.revision;
    segarkanOpsiCetak();
    statusServer("profil.termuaServer", { revisi: jauh.revision });
    tampilView(penempatanAktif().length ? "jadwal" : "susun");
  } catch (e) {
    statusServer("profil.koneksiGagal", { galat: galatTampil(e) });
  }
});


// --- Fase 7: cermin Sheets/Excel, OAuth PKCE berhenti di persetujuan akun -----
// EN: Phase 7 Sheets/Excel mirror: OAuth PKCE stops at the account owner's approval; inbound mirror is download, diff, human decision.
$("#tombol-hubung-sheets").addEventListener("click", () => {
  const clientId = $("#sheets-client-id").value.trim();
  if (!clientId) {
    $("#hasil-cermin").textContent = t("sheets.perluClientId");
    return;
  }
  const acak = new Uint8Array(32);
  crypto.getRandomValues(acak);
  const verifier = [...acak].map((b) => b.toString(16).padStart(2, "0")).join("");
  sessionStorage.setItem("725bells-pkce-verifier", verifier);
  const { challenge } = pasanganPkce(verifier);
  const url = urlOtorisasiSheets({
    clientId,
    redirectUri: location.origin + location.pathname,
    challenge,
    state: "725bells-sheets",
  });
  window.open(url, "_blank", "noopener");
});
$("#tombol-diff-cermin").addEventListener("click", async () => {
  const berkas = $("#berkas-cermin").files[0];
  if (!berkas) return;
  const jauh = uraiCsv(await berkas.text()).slice(1);
  const lokal = payloadCerminSheets(dataAktif(), penempatanAktif(), { label: labelEkspor }).values.slice(1);
  const hasil = diffCerminMatriks(lokal, lokal, jauh);
  $("#hasil-cermin").textContent =
    t("sheets.hasilDiff", {
      sama: hasil.sama, lokal: hasil.hanyaLokal.length,
      jauh: hasil.hanyaJauh.length, konflik: hasil.konflik.length,
    }) + " " + t(hasil.amanDiterapkan ? "sheets.aman" : "sheets.konflik");
});

// --- Muat awal -------------------------------------------------------------------
// EN: Initial load.
async function muatAwal() {
  terapkanBahasa(keadaan.bahasa, false);
  try {
    if (invoke) {
      const hasil = JSON.parse(await invoke("muat_dummy"));
      keadaan.mesin = buatMesinPerintah(buatDokumen(hasil.data, [], { nama: "Data dummy" }));
      dokumenTersimpanRef = dokumen();
      keadaan.dataDummy = true;
      keadaan.sumber = {
        kunci: "sumber.ringkasanDummy",
        parameter: { sumber: t("sumber.dummy"), alokasi: hasil.ringkasan.alokasi, unit: hasil.ringkasan.unit },
      };
      renderSumber(); renderAlokasi(); renderPanelFase2(); renderGrid(); segarkanTombolRiwayat(); segarkanOpsiCetak();
      segarkanStatusValidator();
      await segarkanDaftarDraf();
      await jalankanSolver({ terapkanLangsung: true });
      await cekAutosave();
    } else {
      keadaan.mesin = buatMesinPerintah(
        buatDokumen(structuredClone(window.DUMMY_725), structuredClone(window.HASIL_DEMO_725.penempatan), { nama: "Data dummy" }),
      );
      dokumenTersimpanRef = dokumen();
      keadaan.dataDummy = true;
      keadaan.sumber = { kunci: "sumber.modePeramban", parameter: {} };
      renderSumber(); renderAlokasi(); renderPanelFase2(); renderGrid(); segarkanTombolRiwayat(); segarkanOpsiCetak();
      segarkanStatusValidator();
      await segarkanDaftarDraf();
      await cekAutosave();
    }
  } catch (e) {
    spanduk("bahaya", "sumber.gagalMuat", { galat: galatTampil(e) });
  }
}
// Subtab ponsel Editor/Susun/Data: hanya segmentasi <=760px (CSS),
// DOM dan state form tidak dihancurkan; desktop semua panel tampil.
// EN: Phone subtabs for Editor/Build/Data: segmentation only at
// <=760px (CSS); DOM and form state survive; desktop shows all panels.
$$(".subtab").forEach((nav) => {
  const view = nav.closest(".view");
  nav.querySelectorAll("[data-subtab]").forEach((tombol) => {
    tombol.addEventListener("click", () => {
      view.dataset.subtabAktif = tombol.dataset.subtab;
      nav.querySelectorAll("[data-subtab]").forEach((b) =>
        b.setAttribute("aria-pressed", String(b === tombol)));
    });
  });
});
$$(".tabel-bungkus").forEach((el) => {
  el.tabIndex = 0;
  el.setAttribute("aria-label", t("tabel.geser"));
});
// Petunjuk: terbuka di desktop, terlipat di ponsel.
// EN: Hint: open on desktop, folded on phones.
const petunjukLipat = $("#petunjuk-lipat");
const mediaPonsel = matchMedia("(max-width: 760px)");
const sinkronPetunjuk = () => { if (petunjukLipat) petunjukLipat.open = !mediaPonsel.matches; };
mediaPonsel.addEventListener?.("change", sinkronPetunjuk);
sinkronPetunjuk();

muatAwal();
