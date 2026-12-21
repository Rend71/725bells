# 725Bells — A Scheduling Foundation

[Bahasa Indonesia](README.md) | **English**

**725Bells** is read as **“Seven to Five Bells”**: bells from seven in the
morning to five in the afternoon.

725Bells is open-source scheduling software written in Rust and built
**clean-room**. **725Bells** is the primary name for every use: schools,
offices, personal schedules, and anything else that needs a regular,
conflict-free timetable. School lesson scheduling is the first use case
built and tested: dynamic school days and periods, breaks, teachers,
subjects, class groups (rombel), participant groups (for example electives
or religion groups), rooms, separate allocations and combined parallel
allocations across class groups, lesson blocks, and hard and soft rules.
The core model is not locked to schools, so office and personal profiles
can be added on top of the same foundation.

725Bells is an open contribution to the community. Its generic core can be
reused by a private or internal system with its own data, theme, and
identity; those private parts are not part of this repository.

This project is **not** a product, copy, or affiliate of any scheduling
software brand. No other product's name is used as this project's name,
and this repository contains only generic dummy data — never any real
user's data.

## Status

Early foundation (version 0.1.0): data model, validation, a deterministic
solver (backtracking with heuristics, node/time limits, cancellation,
progress), an independent validator, tiered dummy generators and
benchmarks, JSON and CSV import/export with payload limits, dummy
examples, a safe Excel/Google Sheets synchronization design (types,
planner functions, and documentation only — no account is connected yet),
and a local Tauri app-shell prototype in `app/` (responsive light/dark
ID/EN schedule grid, master-data and allocation editor, cell locks,
autosave, print/export to CSV/Excel/JSON from a single projection,
on-device solver, offline drafts, dummy server-profile setup; no network
login and no platform release yet).

## Layout

```
crates/bells725-core/   model + validation + solver + validator + benchmark + JSON/CSV + synchronization
crates/bells725-cli/    the `725bells` binary
app/                  Tauri prototype (vanilla frontend + separate app crate)
contoh/               generic dummy data (JSON and CSV)
docs/                 architecture, synchronization, APK plan, Tauri prototype
```

The core and CLI have no external dependencies: only the Rust standard
library, so builds work offline and the license audit stays simple. Tauri
dependencies live only in the app crate `app/src-tauri`.

## Running

```sh
cargo test
cargo run -p bells725-cli -- demo
cargo run -p bells725-cli -- validasi contoh/dummy.json
cargo run -p bells725-cli -- solve contoh/dummy.json
cargo run --release -p bells725-cli -- benchmark --seed 725
cargo run -p bells725-cli -- konversi contoh/dummy.json contoh/dummy.csv
cargo run -p bells725-cli -- hash contoh/dummy.json
cd app/src-tauri && cargo run --release   # local Tauri prototype
node --test app/tests/logic.test.mjs      # UI logic tests
```

## Model in brief

- A **slot** is one period on one day; its kind is `belajar` (lesson) or
  `istirahat` (break). A lesson block never crosses a break.
- An **allocation** (`alokasi`) states the requirement for one subject:
  teacher, participants (class groups and/or participant groups), room
  candidates, total lesson hours (JP), and block size (`0` or `1` = no
  block; `2`, `3`, `4`, … = consecutive sessions of that length; leftover
  hours become a shorter final session).
- **Combined** mode (`gabungan`): all participants learn together in the
  same session (parallel across class groups). **Separate** mode
  (`terpisah`): each participant gets its own session and may sit at a
  different time.
- **Rules** (`aturan`) have strength `keras` (hard, mandatory) or `lunak`
  (soft; violations are reported with their weight): bans, day limits,
  period limits, preferences, not-same-day, sequencing, simultaneous
  start, distribution, and maximum lesson hours.
- **Room capacity** is enforced from the `jumlah_peserta` (participant
  count) of class/participant groups. **Dated exceptions**
  (`pengecualian`) declare holidays or teacher/participant/room
  unavailability on a concrete date.
- A result stopped by the node/time limit or by cancellation is always
  labeled partial, for diagnosis — never a finished schedule. Benchmarks
  and the independent validator: [docs/benchmark.en.md](docs/benchmark.en.md).

## Synchronization

Master data and the finished Excel file are two separate things. The
designed synchronization uses the data owner's OAuth account with the
narrowest possible scope; tokens never enter the repository, chat, or
logs; versions are identified by SHA-256 hash and ETag/revision;
conflicts are detected three-way and never silently overwritten; and
there is always a dry-run/diff and a secret-free audit log. Details:
[docs/sinkronisasi.en.md](docs/sinkronisasi.en.md).

## License

MIT — chosen because it is simple, permissive, and easy to audit, which
suits a foundation meant to be reused as widely as possible. Its drawback
compared with Apache-2.0 is the lack of an explicit patent grant; if that
need arises, dual MIT/Apache-2.0 licensing can be considered before the
first public release. See [LICENSE](LICENSE).
