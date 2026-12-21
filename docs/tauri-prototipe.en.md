# 725Bells Tauri Prototype

[Bahasa Indonesia](tauri-prototipe.md) | **English**

Status: a cross-platform app-shell prototype proving Tauri as the
725Bells interface over `bells725-core`. Phase 0+1 (canonical document,
one-command interaction) and Phase 2 (master-data + allocation editor,
cell locks, autosave, multi-path print/export) are done on the
development machine. Not a final app: no network login, spreadsheet
synchronization, or signed release yet.

Public builds stay sterile: no embedded server address, organization
identity, signature logo/palette, user data, or credentials. All data in
the prototype is generic dummy data from `bells725-core::contoh`.

## Layout

```
app/ui/            vanilla HTML/CSS/JS frontend (no npm dependencies)
  index.html       five-view frame: Jadwal, Alokasi, Susun, Data, Profil
                   (Schedule, Allocations, Arrange, Data, Profile)
  styles.css       Institutional light/dark tokens (docs/palet.en.md)
  app.js           UI state + Tauri command calls
  logic.mjs        pure logic: canonical document + hash, conflict index,
                   move preview, command engine, shared projection
  i18n.mjs         local ID/EN dictionary + Rust message mapping (no library)
  dummy-data.js    dummy data + demo result for fallback browser mode
app/src-tauri/     app crate (separate workspace from the core)
  src/main.rs      Tauri command wrappers + solver cancellation state
  src/layanan.rs   Tauri-free service logic, unit-tested
  tauri.conf.json  window, CSP, Linux bundle
  capabilities/    minimal permissions (progress events only)
app/tests/         UI logic tests (node --test) + large synthetic grid
                   benchmark (benchmark-grid.mjs/.html)
```

The app crate deliberately sits in a separate workspace: `bells725-core`
and the CLI stay at zero external dependencies and build offline. Tauri
dependencies live only in `app/src-tauri`, pinned by the app's
`Cargo.lock`. UI ↔ Rust exchange is JSON text in the same core schema as
the example/CLI files, so no new serialization dependency appears.

## Running

Linux prerequisites (Ubuntu 24.04): stable Rust, Node for frontend
tests, and the WebKitGTK system libraries:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
  libayatana-appindicator3-dev libxdo-dev libssl-dev build-essential pkg-config
```

```sh
# Desktop app (embedded frontend, no dev server)
cd app/src-tauri && cargo run --release

# Tests
cargo test                      # at the root: core + CLI
cd app/src-tauri && cargo test  # app services
node --test app/tests/logic.test.mjs app/tests/i18n.test.mjs
```

Fallback browser mode (no Tauri), for judging the display only:

```sh
cd app/ui && python3 -m http.server 8931 --bind 127.0.0.1
# open http://127.0.0.1:8931/index.html  (add ?tema=gelap for dark mode)
```

In browser mode, the grid shows the embedded dummy demo result and the
solver/benchmark/CSV import are honestly declared unavailable; there is
no claim that the solver runs in the browser.

## Tauri commands

| Command | Function |
| --- | --- |
| `info_aplikasi` | name/version, no-network prototype marker |
| `muat_dummy` | generic dummy data + count summary |
| `selesaikan` | solver on a worker thread; `progres-solver` events; result + independent validator verdict |
| `batalkan_solver` | cooperative cancellation of the running solver token |
| `benchmark` | small/medium/large/impossible dummy cases at a given seed |
| `validasi_teks` | validate JSON/CSV without changing state |
| `impor_dry_run` | parse + validate + diff; applies nothing |
| `ekspor_teks` | explicit canonical-document/JSON/CSV export |
| `validasi_dokumen` | independent validator verdict on the document's placements |
| `simpan_draf`/`muat_draf`/`daftar_draf` | local canonical-document drafts (data + placements + revision) |
| `periksa_alamat_server` | HTTPS address shape validation + configuration fingerprint, no connection |

## Evidence gates

- **Dense grid**: five days, parallel lanes per day so side-by-side
  cards (e.g. two religion groups) do not overlap, blocks spanning rows
  and moving as a unit, breaks as separators.
- **ID/EN language**: an ID | EN switcher in the top bar, visible on
  desktop and phone; the choice is stored locally, the document `lang`
  attribute changes, and all interface text switches instantly without
  reloading or losing the card selection/filter/draft on screen. The
  dictionary is local and light (`app/ui/i18n.mjs`), with no i18n
  library and no network translation API. Built-in dummy-data labels
  are translated too; user data content is not auto-translated. Solver,
  validator, import, draft, and address messages from Rust are
  pattern-mapped in the frontend; unknown foreign text is left as-is.
- **Layered buttons**: primary buttons use a very soft same-color
  gradient, an inset top highlight, an inset bottom bevel, a tight
  contact shadow, and a very thin halo in their own color. Secondary
  buttons are calmer; the language switcher and selected tab use the
  same layering. Hover lifts 1 px, active presses down 1–2 px with the
  shadow collapsing, keyboard focus is clear, and
  `prefers-reduced-motion` disables motion. Pure CSS with no
  images/libraries, on controls only, not grid cards. Material
  inspiration was studied from Kyle Monti's writing on four-shadow
  buttons, Pure CSS on tactile buttons, and Sean Geng on candy/hardware
  buttons; the 725Bells CSS is written from scratch and held to an
  institutional feel, not hardware skeuomorphism.
- **Canonical document (Phase 0)**: schedule state is a
  schema-versioned document holding master data **and** placements,
  revision, partial label, validator status, and a SHA-256 content hash
  over a canonical serialization that is byte-identical between Rust
  (`bells725-core::dokumen`) and the UI (shared test vectors over the
  dummy). Card identity is a stable allocation+participant+session unit
  key, not an array index. Drafts, document exports, and document JSON
  imports carry placements; old plain-data drafts remain readable and
  are migrated. One view projection (`proyeksiTampilan`) feeds the grid,
  detail panel, tooltip, and placement CSV export. A per-slot
  teacher/participant/room conflict bucket index replaces the O(n²)
  pair scan.
- **One-command interaction (Phase 1)**: Pointer Events dragging
  (mouse/touch/pen on one path; 380 ms touch press-and-hold so
  scrolling stays free, 4 px mouse threshold, Esc/`pointercancel`
  cancels cleanly), permanent tap-to-move, full keyboard (roving
  tabindex, arrows, Enter pick up/drop, Esc, Ctrl+Z/Ctrl+Shift+Z/
  Ctrl+Y), and a "Move to…" day+period dialog all produce the same
  commands (`pindah`/`tukar`/`terapkan-penempatan`/`ganti-data`) with
  command undo/redo. A custom ghost follows the pointer, the snap
  preview spans the whole block, and a status chip distinguishes three
  preview states — clean, soft conflict allowed with explicit
  confirmation and a written reason, hard-invalid refused with a
  reason — using hatch patterns + text labels, not color alone.
  Occupied slots can be targeted; swapping positions is only ever
  offered explicitly, never silently. Tooltips on delayed hover
  (450 ms, 80 ms warm), keyboard focus with `aria-describedby`, and
  phone press-and-hold peek; the same information is in the detail
  panel. Toasts carry an Undo button. Animation is transform/opacity
  only, 120–280 ms, and `prefers-reduced-motion` disables it. The theme
  button is reachable from a phone.
- **On-device solver**: the Tauri command calls `bells725-core` on a
  worker thread, with named-phase progress (Preparing/Searching/
  Validating/Done/Partial) showing nodes/backtracks/depth/deepest/
  time/limit and a Stop button — no fake percentages; the bar shows
  search depth, not percent complete. Results arrive as an Apply
  result/Discard result preview and do not silently overwrite the draft
  (honest exception: on an empty grid at first load, the result is
  applied as an undoable command). Partial results are labeled
  diagnosis, not a finished schedule.
- **Offline**: dummy data, solver, benchmark, import/export, and local
  document drafts work without a network; solver placements and manual
  moves are saved and loaded too. Draft names are strictly filtered,
  writes are atomic, and the document hash is verified on load.
- **Safe profile setup (dummy)**: local mode vs. a user-entered HTTPS
  server address; non-HTTPS schemes, credentials embedded in the URL,
  query/fragments, and invalid ports are refused; local/private
  addresses are warned about; the confirmation screen shows the
  normalized address + configuration fingerprint before any credentials.
  The prototype opens no connection and login is inactive: service
  identity/API version are not yet verified.
- **Explicit import/export**: per-entity dry-run diff, applied only on
  human confirmation; validation errors refuse the import. No OAuth/
  network spreadsheet in the prototype.
- **Master-data + allocation editor (Phase 2)**: the Editor tab holds
  CRUD for teachers/subjects/class groups/participant groups/rooms/
  allocations (separate vs. combined parallel mode, numeric blocks with
  a live session pattern), bulk CSV/JSON import per data kind with a
  per-row added/changed/unchanged/error dry-run diff, a teacher ×
  participant load matrix, participant load against slot capacity, and
  necessary-condition feasibility checks (`bells725-core::kelayakan`,
  UI mirror with the same codes). Deleting a referenced entity is
  refused with a reason; cards dropped because data changed are counted,
  reported, and enter the unplaced list. Every edit passes through the
  same command engine as move/swap/solver/import, so undo/redo and
  autosave do not fork. Autosave is debounced after user commands; the
  initial dummy load does not overwrite an older autosave, and an
  autosave is offered, not loaded silently.
- **Cell locks (Phase 2)**: canonical document schema v2 carries a list
  of unit locks (v1 readable and migrated). The solver narrows a locked
  unit's candidates to exactly its position and refuses foreign locks
  with a written reason; drag, tap-to-move, keyboard, and the dialog
  refuse to move a locked card. Locks travel with drafts, exports, and
  imports.
- **Multi-path print/share/export (Phase 2)**: one matrix from the same
  projection feeds HTML printing (the print dialog is the PDF path),
  matrix CSV, Excel .xlsx SpreadsheetML without libraries, placement
  CSV, and document JSON; the Share button uses the platform share
  sheet when present and falls back to file download when not.
  Cell-by-cell CSV↔XLSX↔matrix equivalence and export→parse-back tests
  run in the logic tests; the XLSX was also read by LibreOffice and
  compared with no cell differences. Standalone PDF outside the print
  dialog and a real device's share sheet are not yet verified.

## Dependency safety

The app's only direct dependencies are `tauri` 2.x and `tauri-build` 2.x
(MIT/Apache-2.0) from crates.io, pinned by `Cargo.lock`. The frontend
uses no npm packages at all. CSP restricts sources to `'self'` and Tauri
IPC; capability permission is progress events only. Tokens will later be
stored in the platform's secure storage (Keychain/Keystore/Credential
Manager), never as plain text in drafts/repository/logs.

Prototype dependency audit: the app `Cargo.lock` holds 379 packages (all
platforms); 377 downloaded crates had their license fields checked and
all are permissive (mostly MIT/Apache-2.0; five file-level MPL-2.0
crates from Tauri's CSS ecosystem; no pure GPL). Versions verified at
build time: Tauri 2.13.1, tauri-build 2.8.1, Wry 0.58.2, system
WebKitGTK 2.52.6, GTK 3.24.41, Rust 1.100.1, Node 24.22.1. Linux release
binary 7.8 MB and `.deb` bundle 2.56 MiB (embedded frontend, no dev
server).

## Not yet verified

- Android APK and Windows EXE/MSI are not yet verified: this stage's
  development machine has no Android SDK/NDK, Android/Windows Rust
  targets, or mingw, so smoke builds of both were not run and are not
  fabricated. What is proven is the frontend in a headless browser and
  unit-tested Rust service logic; the full Tauri crate also does not
  compile on this machine because system `gdk-3.0` is absent (services
  are tested through a standalone test crate over `bells725-core`).
- Low-end device WebViews and the Poco X6 are not yet tested: the
  1,200-card grid is measured on the development machine (see
  `docs/benchmark.en.md`), still rendered in full without
  virtualization, and touch dragging in an Android WebView is not yet
  proven. Tap-to-move and keyboard are the tested fallback paths.
- The Plus Jakarta Sans font is not yet bundled (OFL license; bundling
  follows for full offline use); the system font stack is used for now.
- Platform secure token storage is design/abstraction only; no keyring
  plugin is installed yet.
- Service identity, API version, login, and synchronization are the
  next reference-backend work.

## Next steps

1. Measure the 1,000+ card grid on a Poco X6 / low-end device;
   virtualize only if the numbers prove it (Phase 3 is
   measurement-gated).
2. Debug APK smoke test and Windows build on a machine with the
   toolchain; bundle the font and multi-size icons; the same
   touch/offline/token gates.
3. Reference backend + real profile setup (verify service identity
   before credentials), tokens in platform secure storage.
4. Official XML import; synchronization follows
   `docs/sinkronisasi.en.md`.
5. Deterministic standalone PDF and a real device's share sheet after
   platform smoke builds (Phase 4 continued).
