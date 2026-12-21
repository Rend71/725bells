# Architecture

[Bahasa Indonesia](arsitektur.md) | **English**

## Principles

- **Clean-room**: built from generic school-scheduling needs, not from
  another product's code, file formats, or interface. No affiliation
  with any brand; no other product's name is used.
- **No external dependencies**: only the Rust standard library. Offline
  builds, a simple license audit, a small attack surface. JSON, CSV,
  and SHA-256 are implemented by hand and tested (SHA-256 against the
  standard FIPS 180-4 test vectors).
- **Deterministic**: same data → same result. Every ordering has a
  fixed tie-breaking key; there is no randomness.
- **Honest about failure**: status `gagal` (failed) means proven
  impossible within the model; `batas_node` (node limit) means the
  search was stopped and impossibility is not proven. The most frequent
  rejection reasons at the deepest level are always reported.

## Crates

| Crate | Contents |
| --- | --- |
| `bells725-core` | model, validation, solver, independent validator, dummy generator/benchmark, JSON/CSV, dummy examples, synchronization planner |
| `bells725-cli` | the `725bells` binary (demo, validasi, solve, benchmark, konversi, hash, diff, sinkron-rencana) |

The core knows nothing about files, networks, or interfaces; the CLI and
the future app (see `docs/apk.en.md`) are thin shells over it.

## Sterile client and server profiles

Public 725Bells builds are sterile for Android (APK), Windows (EXE/MSI),
and Linux: no server address, credentials, logo, organization name,
signature theme, or user data is embedded. The user chooses local/
offline mode or creates their own connection profile during setup by
entering the address of a service they manage, then signs in with their
account.

A private or internal system using 725Bells provides its own service/API
in front of its database. The public client never accesses a raw
database directly. Connections use TLS, authentication, role-based
authorization, auditing, and tokens stored in the platform's secure
storage. Theme and identity after sign-in may come from the user's
server configuration; that theme is not part of the public build.
Profiles can be changed or deleted without modifying the app.

Profile setup must be safe: HTTPS only, the identity endpoint and API
version verified before credentials are sent, the service name and
configuration fingerprint shown for the user to confirm, warnings for
local/private addresses, and TLS errors that cannot be bypassed. A
server-provided theme is only validated tokens and assets, never free
CSS or JavaScript. Sessions use short-lived access tokens and rotating
refresh tokens revocable per device; role authorization is always
enforced by the server.

The first reference backend designed is a thin API on Cloudflare Workers
with D1 for relational data, R2 for exports/backups, KV only for
configuration that may change late, Queues for background work, and
Pages/Static Assets for web/downloads. This is not a lock-in: the API,
schema, and JSON/CSV/SQL exports must stay portable to Postgres or a
VPS. The free Workers tier is for prototypes only; production login
with proper password hashing is not designed around free CPU limits.
The main solver keeps running on-device.

## Model

- **Day/Slot** (`hari`/`slot`): days and periods are fully dynamic. A
  slot's kind is `belajar` (lesson) or `istirahat` (break); `urutan` is
  its position within the day, breaks included. A day may carry a
  concrete `tanggal` date `YYYY-MM-DD` when it represents one real week;
  no date means a repeating pattern.
- **Teacher, Subject, Class Group, Room** (`guru`, `mapel`, `rombel`,
  `ruang`): the basic entities. Class and participant groups may carry
  `jumlah_peserta` (participant count); a room may carry `kapasitas`
  (capacity). Capacity is a hard rule: participants exceeding capacity
  may not be placed there, and an unknown participant count may not be
  assumed to fit a capacity-limited room.
- **Dated exceptions** (`pengecualian`): hard unavailability on one
  concrete date — a holiday (no subject), or a specific teacher/
  participant/room/subject/allocation, all day or only in named slots.
  An exception only affects a day whose date matches exactly.
- **Participant groups** (`kelompok`): generic participants with a
  free-text `jenis` (kind: electives, religion, options, …) and a list
  of origin class groups. Participant conflict semantics:
  - class group vs. class group: only the same id;
  - class group vs. participant group: when the class group is among
    the group's origins;
  - participant group vs. participant group: same id, or different
    kinds sharing an origin class group. Groups **of the same kind are
    a partition** of disjoint students, so they can run in parallel
    (e.g. two religion groups from the same class group). If two
    same-kind groups do share students, give them different kinds so
    they count as conflicting.
- **Allocation** (`alokasi`): one subject's requirement — teacher (may
  be more than one), participants, room candidates (empty = no special
  room needed), `total_jp` (total lesson hours), `blok` (block), `mode`,
  optional `grup_paralel`.
  - `blok` 0/1 = no block; 2/3/4/… = consecutive sessions of that
    length; leftover hours become a shorter final session (5 hours,
    block 2 → 2+2+1). A block never crosses a break, because a session
    must occupy consecutive positions that are all lessons.
  - `mode: gabungan` (combined) = all participants together in the same
    session (parallel across class/participant groups).
  - `mode: terpisah` (separate) = each participant gets its own
    session, possibly at a different time; the same teacher still
    cannot conflict with themselves.
- **Rules** (`aturan`): strength `keras` (hard; rejects candidates) or
  `lunak` (soft; violations are weighted and reported). Kinds:
  `larangan` (ban), `batas_hari` (day limit), `batas_jam` (period limit,
  a range of slot positions), `preferensi` (preferred day and/or start
  slot), `tidak_hari_sama` (not same day), `berurutan` (session i of
  `sesudah` immediately follows session i of `sebelum`),
  `mulai_bersamaan` (session i of all allocations starts in the same
  slot), `distribusi` (max lesson hours of one allocation per day per
  participant), and `maks_jp` (max lesson hours of a subject per
  day/week). Subjects are written `guru:ID`, `peserta:ID`, `ruang:ID`,
  `mapel:ID`, or `alokasi:ID`.

## Solver

1. Structural validation; errors stop the solver with reasons.
2. Allocations expand into session units (separate mode per participant).
3. Units are ordered: those bound by `mulai_bersamaan`/`berurutan`
   first, then fewest static candidates, longest session, then id — all
   deterministic.
4. Backtracking with forward checking: after a unit is placed, every
   remaining unit must still have an unrejected candidate.
5. Candidates are ordered by added soft-violation weight, the
   allocation's spread of hours on that day, then time and room
   position.
6. Teacher, participant, and room conflicts are always hard, whatever
   the rules say. Room capacity and dated exceptions are hard too.
7. The search can be stopped by a node limit, a wall-clock time limit,
   a cooperative cancellation token from the caller, or a progress
   callback returning `false`. Statuses are honest: `batas_node`,
   `batas_waktu` (time limit), or `dibatalkan` (cancelled) mean
   impossibility is not proven, and the accompanying placements are
   labeled partial/diagnostic, not a finished schedule. The progress
   callback receives nodes, backtracks, depth, deepest placement, total
   units, and elapsed time.

Known limitations: exact search can explode on large, heavily
constrained data (node/time limits keep the status honest, not the
speed); soft optimization is greedy per candidate, not globally
optimal. A reasonable upgrade path: deterministic local-improvement
heuristics (min-conflicts / seeded simulated annealing) on top of an
initial placement, without changing the model. CP-SAT is used first as
a desktop/server comparator, not embedded straight into the phone app.

Solver proof uses tiered deterministic dummy generators — small, medium,
large, heavily constrained, and impossible — plus an independent
validator that checks results from scratch. How to run it and the latest
verified results are in [benchmark.en.md](benchmark.en.md).

## Data formats

- **JSON** schema version 1: an object with `hari`, `slot`, `guru`,
  `mapel`, `rombel`, `kelompok`, `ruang`, `alokasi`, `aturan`,
  `pengecualian`. The `tanggal` field on days and `jumlah_peserta` on
  class/participant groups are optional v1 additions; old files without
  them remain readable. Full example: `contoh/dummy.json`.
- **Sectioned CSV** in one file: sections `#hari`, `#slot`, …
  `#aturan`, `#pengecualian`; lists inside a cell are separated by `|`,
  rule parameters as `key=value;…`. Old column headers without
  `tanggal`/`jumlah_peserta` are still accepted. Example:
  `contoh/dummy.csv`. Placements are exported as flat CSV, one row per
  session, ready to open in a spreadsheet app.
- Both round-trip tested: JSON → model → JSON and CSV → model → CSV
  produce exactly the same model.
- Parsers bound the payload: 10 MiB file size, JSON depth, value count,
  text/cell length, CSV rows and columns. Duplicate JSON keys, CSV
  sections, and rule parameters are rejected; JSON numbers follow a
  strict grammar and must be finite; an optional field of the wrong type
  is an error, not silently empty. Deterministic random-mutation tests
  ensure broken input never panics the parser.

## Data safety

The repository contains only generic dummy data. `.gitignore` covers
secrets, credentials, real data, and spreadsheet exports.
Synchronization with external services is designed separately in
`docs/sinkronisasi.en.md` and connects no account yet.
