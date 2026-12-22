# Changelog

[Bahasa Indonesia](CHANGELOG.md) | **English**

## Unreleased — phone + aSc import (22 December 2026)

- School menu equivalent to aSc School: identity (name, semester,
  school year, timetable header) and period setup (active days,
  periods per day may differ, minutes per period, start time,
  morning/closing assembly, breaks after which period, fixed
  activity such as Friday Kewiraan). Stored in the document; grid,
  solver, print/Excel/PDF follow. The collapse button moved beside
  the 725Bells logo; collapsed, the sidebar is a slim rail and the
  button stays visible.

- The timetable table follows the data dynamically: periods per
  day are not fixed (e.g. 10), days may differ, and X/XI/XII may
  have different period counts on the same day; groups finishing
  earlier show empty teal cells. Excel/PDF/print cell-content
  option: Subject name, Teacher/supervisor code, or Both; the
  teacher code is entered in the teacher editor (empty = name
  initials, never blank).
- Card-to-table conversion into a group matrix like the finished
  Excel example: JADWAL PELAJARAN header, KELAS X/XI/XII bands,
  ALOKASI WAKTU (day/period/time) columns then groups,
  assembly/break rows, merged blocks, subject colours, teal
  empty cells. Excel first sheet "Group Matrix"; PDF print mode
  "Group timetable table", two days per landscape page. Times
  follow document slots.
- The name of the document/file being edited is shown and
  editable in the page header (web + app), stored in the
  document/draft/server, shown with revision/hash and an unsaved
  marker. Default name comes from the draft/import/server
  document ID; document export uses it as the file name.
- Per-allocation block scheme in the editor, with icons: Must,
  If possible (the solver only splits the block when no other
  timetable exists and reports it as a soft violation), Split
  even (balanced sessions, e.g. 7 periods block 3 = 3+2+2), and
  Auto (solver free), plus a block-size number box. Legacy bare
  block numbers read as Must; old JSON/CSV stay valid.
- The ID/EN language control moved from the page header to the
  sidebar footer (phone/collapsed menu: compact top corner) as a
  semi on-off ID⇄EN switch; the choice is stored.

- Dates removed from day-column headers in the grid, print, and
  PDF (just Monday, Tuesday, etc.); exception dates stay in data.
- Collapse/expand button for the sidebar menu on wide screens
  (Ctrl+\\), remembered for the session, so the timetable uses
  the full width.
- Touch scrolling over the timetable is no longer locked:
  tap-to-move is the main phone pattern, touch dragging starts only
  from the ≥44px card handle (`touch-action:none` on the handle
  only), touch press-and-hold is removed, desktop mouse/pen is
  unchanged. Compact header with status-bar safe area, Editor/Build/
  Data subtabs on phones, compact card detail stuck above the nav,
  tables with min-width + sticky first column, phone benchmark as
  cards.
- aSc import without XML: Excel Contracts (Teachers/Subjects/
  Classes/Classrooms/Lessons/Contracts sheets), pasted/file TSV-CSV
  long format and grids, text-layer print PDFs in table form, and
  aSc 2012 XML for a licence/online version. Dry-run diff + human
  confirmation; imported cards are locked by default. `.roz` files
  are detected and honestly refused with Excel/PDF guidance, never
  guessed.
- Simulation bug fixes: bulk import rejects ghost references,
  `null`/`[]` documents are rejected with a code (not a silent empty
  timetable), allocations without participants or with ghost
  references are impossible in feasibility checks, the
  `entitas.aturan` i18n key exists, server-load errors are human.

## Unreleased — Android debug build versioning

- Every Android CI build gets a distinguishable versionName
  `0.1.0-debug.<date>.<short commit>` and a versionCode rising
  monotonically with the run number, so Android treats it as an
  update. The APK file name carries that version;
  `725bells-debug.apk` stays the latest alias. The build version
  shows in the sidebar footer and the Profile tab.

## Unreleased — Phase 7: Excel/Google Sheets mirror

- Sheets mirror payload from the same projection matrix;
  three-way mirror diff with conflicts stopping for a human.
- OAuth PKCE S256 with drive.file scope, user-owned client ID,
  stopping at Google's account approval screen. Without a
  client ID and the account owner's approval there is no live
  Sheets connection.
- Downloaded matrix CSV diff dry-run in the Data tab; applying
  is never automatic.

## Unreleased — Phase 6: backend and server sync

- Document-service client in logic.mjs: health/version, list/
  load/create/save documents with base_revision, 409 conflicts
  stop for a human. The server profile is user-configured with
  no embedded address or credentials; the token lives only in
  session memory.
- Profile UI: token, document ID, connection test, save/load,
  gated by address check and identity confirmation.
- Three-way sync plan (same/upload/download/conflict) tested
  without a network. The existing dev service answers
  health/version; the worker CORS deploy awaits approval, so
  cross-origin browser calls to it are not live-verified yet.

## Unreleased — Phase 5: packaging

- GitHub Actions CI: Linux/Windows/macOS CLI, Tauri Linux
  deb/AppImage and Windows MSI/NSIS bundles, Android debug APK.
  Artifacts are unsigned.
- Local Linux package proven: `scripts/package-linux.sh` builds
  the release CLI + static UI + SHA256SUMS.
- This development machine has no GTK/Android SDK/Windows, so
  local bundles beyond the Linux CLI are not proven here.
  Details: docs/packaging.en.md.

## Unreleased — Phase 4: multi-path print/share/export

- Pure print-page model in logic.mjs: all, per participant group,
  or per teacher, with day selection and single-target picking.
  HTML preview, print dialog, and downloadable PDF draw exactly
  the same pages.
- Print: free title header, revision/hash meta, partial warning,
  page-number footer, ink-saving black-and-white (default) or
  colour, A4/F4 paper, landscape/portrait.
- Downloadable PDF without a library (built-in Helvetica, ruled
  table) as a backup path to the print dialog.
- Share: platform share sheet for JSON/XLSX/PDF/CSV files, copy
  text summary, download fallback when no share sheet exists. No
  server, no data leaves silently.
- Styled three-sheet XLSX export (Matrix, By Teacher, Placements):
  bold header, borders, wrap, freeze pane, column widths,
  landscape fit-to-page print setup, page-number footer. Verified
  by opening and converting it in LibreOffice.
- Matrix/placement CSV and document JSON still come from the same
  projection; document hash round-trip is unchanged.

## Unreleased — Phase 3: solver and render performance

- Solver: indexed hot path with incremental counters, aggregate
  room-capacity pruning, then three phases inside one user budget
  (static exact, deterministic seeded min-conflicts local repair,
  dynamic-MRV exact). Seed-725 benchmark with identical
  status/nodes/backtracks/weight: besar 7,804.3 → 68.6 ms,
  sangat_terkendala 4,579.3 → 46.2 ms. The hard 65% variant that
  used to hit the 30-second timeout now succeeds in 736.7 ms; 70%
  is proven impossible in 33.1 ms.
- Incremental grid rendering: card nodes are reused, off-grid
  panels render on demand, focus/FLIP defer one frame.
  Select+release at 1,200 cards 992.2 → 2.7 ms, keyboard
  2,522.5 → 5.7 ms, tap-to-move+undo 1,696.8 → 280.7 ms
  (Chromium, busy machine). `content-visibility` was tested and
  not adopted; virtualization is not yet proven necessary.
- Bug fix: after loading a draft or importing, clicking a card
  always failed with "card not found" because the cell-lock list
  was read as the selected card key. Tap-to-move works after load
  again.
- APK, Windows, and low-end Android devices remain unverified.

## Unreleased — Phase 2: master-data and allocation editor, cell locks, print/export

- CRUD editor for teachers/subjects/class groups/participant groups/
  rooms/allocations in the Editor tab: separate vs. combined parallel
  allocations, numeric blocks with a live session pattern, deleting a
  referenced entity is refused with a reason, and cards that no longer
  fit the new data drop out counted and reported. Every edit is a
  `sunting-data` command on the same command engine (shared undo/redo
  with move/swap/solver/import).
- Bulk CSV/JSON import per data kind: dry-run diff of
  added/changed/unchanged/error per row, applied only on human
  confirmation; error rows block applying.
- Teacher × participant load matrix and participant load against slot
  capacity; necessary-condition feasibility checks (slot capacity vs.
  lesson hours, teachers impossible to schedule after hard bans/limits,
  full/too-small rooms, blocks that do not fit) in
  `bells725-core::kelayakan` with a UI mirror using the same codes;
  unplaced list in the Schedule tab.
- Cell locks: the canonical document moves to schema v2 carrying a list
  of unit locks (v1 still readable); the solver narrows a locked unit's
  candidates to exactly its position and refuses foreign locks with a
  reason; manual move/drag/keyboard/dialog respect locks; locks travel
  with drafts/exports/imports.
- Debounced autosave of the canonical document draft after user
  commands (the initial dummy load does not overwrite an older
  autosave; an autosave is offered for loading, never loaded silently).
- Multi-path print/share/export from the same projection: HTML matrix
  printing (the print dialog is the PDF path), matrix CSV, Excel .xlsx
  SpreadsheetML without libraries, placement CSV, document JSON, and
  the platform share sheet with a file-download fallback. Cell-by-cell
  equivalence tests CSV↔XLSX↔matrix and export→parse-back; the XLSX was
  also read by LibreOffice and compared cell by cell with no
  differences. A real device's share sheet, APK, Windows, and a low-end Android device
  are not yet verified.

## Unreleased — Phase 0+1: document foundation and one-command interaction

- Schema-versioned canonical document in `bells725-core::dokumen`:
  master data + placements + revision + partial label + validator
  status + SHA-256 content hash over a canonical serialization that is
  byte-identical with the UI (shared test vectors). Stable unit keys of
  allocation+participant+session replace array indices. Drafts, exports,
  and JSON imports carry solver placements and manual moves; old plain
  data files remain readable.
- One view projection for grid/detail/tooltip/placement CSV export;
  teacher/participant/room conflict bucket index per slot.
- One command engine for Pointer Events dragging (380 ms touch
  press-and-hold), tap-to-move, full keyboard, the "Move to…" dialog,
  explicit swap, applying solver results, and applying imports — with
  command undo/redo. Custom ghost, snap along the block, three-state
  conflict preview with pattern + reasoned text label, hover/focus/peek
  tooltip, toast with Undo, transform/opacity animation +
  reduced-motion, phone-reachable theme.
- Named-phase solver progress without fake percentages; solver results
  as an Apply/Discard preview. Synthetic grid benchmark of 1,200/2,016
  cards measured on the development machine (docs/benchmark.en.md);
  APK, Windows, and a low-end Android device not yet verified.

## Unreleased — local Tauri prototype

- Tauri 2 app shell in `app/`: vanilla frontend with no npm
  dependencies, separate app crate so the core stays at zero
  dependencies.
- Responsive five-day light/dark schedule grid for desktop/tablet/
  phone, parallel card lanes, blocks as a unit, tap-to-move and
  drag-and-drop, undo, conflict marking with icon + text label.
- Solver and benchmark run on-device through Tauri commands (worker
  thread, progress, time limit, cancellation, independent validator).
- Offline local drafts, JSON/CSV import with dry-run diff and human
  confirmation, explicit export.
- Safe dummy server-profile setup: HTTPS only, warnings for
  local/private addresses, identity confirmation screen before any
  credentials; no network connection or login yet.

## Unreleased — solver proof stage

- Room capacity enforced as a hard rule from class/participant group
  sizes; an unknown count is not assumed to fit.
- Days can carry a concrete date, and dated exceptions declare
  holidays/subject unavailability on that date. Optional additions to
  the JSON/CSV v1 schema; old files remain readable.
- Solver: time limit, cooperative cancellation token, progress
  callback, `batas_waktu`/`dibatalkan` statuses, partial results
  labeled as diagnosis.
- Independent validator for solver results and a deterministic dummy
  generator/benchmark (small, medium, large, heavily constrained,
  impossible) via the CLI `benchmark` command.
- JSON/CSV parsers: payload/depth/length limits, duplicate and
  non-finite number rejection, deterministic random-mutation tests.

## 0.1.0 — clean-room foundation

- Model: dynamic days/slots (lesson/break), teachers, subjects, class
  groups, generic typed participant groups (same-kind partitions are
  disjoint), rooms, separate vs. combined parallel allocations across
  class groups, blocks of 0/2/3/4/… that never cross a break.
- Hard/soft rules: bans, day limits, period limits, preferences,
  not-same-day, sequencing, simultaneous start, distribution, maximum
  lesson hours.
- Deterministic backtracking solver + forward checking, soft-violation
  reporting and honest failure reasons, explicit node limit.
- JSON schema v1 and sectioned CSV import/export (hand-written
  parser/serializer, round-trip tested), flat placement CSV export,
  dummy examples.
- Three-way synchronization planner (hand-written SHA-256, ETag/
  revision, conflicts never overwritten, dry-run/diff, secret-free
  audit); no account/network/credential connection yet.
- `725bells` CLI: demo, contoh-json/csv, validasi, solve, konversi,
  hash, diff, sinkron-rencana.
- No external dependencies; MIT license.
