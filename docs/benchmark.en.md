# Solver Benchmark

[Bahasa Indonesia](benchmark.md) | **English**

The benchmark suite proves the solver on deterministic generic dummy
data, before networking and a graphical interface are built. The same
seed and size always produce exactly the same data.

## Running

```sh
cargo run --release -p bells725-cli -- benchmark --seed 725
cargo run --release -p bells725-cli -- benchmark --seed 725 --ukuran besar
```

Available sizes: `kecil` (small), `menengah` (medium), `besar` (large),
`sangat_terkendala` (heavily constrained), and `mustahil` (impossible).
`--release` mode is recommended so recorded times represent the release
binary; debug mode is far slower.

## Cases

Every case uses five concretely dated days, eight lesson slots per day,
breaks that blocks may not cross, capacity-limited rooms, and hard/soft
rules. Medium and up add two parallel participant groups that start
simultaneously. The heavily constrained case uses fewer teachers, more
blocks and special-room requirements, dated exceptions for teachers and
rooms, and a morning period limit. The impossible case forces four class
groups to fight over one laboratory on the same day, so the solver must
prove `gagal` (failed) instead of hanging.

| Size | Class groups | Teachers | Allocations | Session units |
| --- | ---: | ---: | ---: | ---: |
| kecil | 3 | 6 | 12 | 31 |
| menengah | 6 | 12 | 32 | 85 |
| besar | 12 | 24 | 74 | 178 |
| sangat_terkendala | 8 | 12 | 50 | 139 |
| mustahil | 4 | 4 | 4 | 12 |

Unit counts can change if generator parameters change; the results table
below is a record of runs actually verified, not a promise.

## Status meanings and the validator

- `berhasil` (succeeded): every unit is placed and the independent
  validator declares the result valid and complete.
- `gagal` (failed): proven that no placement satisfies the hard rules
  within the model.
- `batas_node`, `batas_waktu`, `dibatalkan` (node limit, time limit,
  cancelled): the search was stopped and impossibility is **not proven**.
  The accompanying placements are partial, for diagnosis — not a
  finished schedule.

The independent validator (`bells725-core::pemeriksa`) re-expands the
expected units from the allocations, then checks completeness, placement
fields, blocks, teacher/participant/room conflicts, room capacity, dated
exceptions, hard rules, and recomputes the soft weight. It does not use
the solver's rejection functions, so a solver bug is not automatically
ratified.

Runtime is a report from the machine running the benchmark, not an
assertion. What binds is each case's node and time limit (see
`konfigurasi_benchmark`).

## Latest verified results

Official Phase 3 (performance) run, seed 725, `--release` binary,
local development machine. Status, nodes, backtracks, and weight
match the solver-proof run exactly; only the times changed
(besar 2,328.9 → 67.7 ms, sangat_terkendala 1,260.9 → 44.2 ms). Times will differ on other machines; status, nodes,
backtracks, and weight are deterministic.

| Size | Units | Total hours | Status | Nodes | Backtracks | Soft weight | Time | Validator |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: | --- |
| kecil | 31 | 33 | berhasil | 89 | 0 | 0 | 5.4 ms | valid+complete |
| menengah | 85 | 92 | berhasil | 505 | 0 | 4 | 21.8 ms | valid+complete |
| besar | 178 | 218 | berhasil | 1,616 | 0 | 6 | 67.7 ms | valid+complete |
| sangat_terkendala | 139 | 173 | berhasil | 2,121 | 0 | 18 | 44.2 ms | valid+complete |
| mustahil | 12 | 24 | gagal | 25 | 5 | 0 | 0.5 ms | valid-partial |

A harder heavily-constrained variant (special-room demand on
55-70% of allocations) used to hit the 30-second `batas_waktu`.
Since Phase 3 the solver runs three phases inside one user budget:
static exact search, deterministic seeded min-conflicts local
repair, then dynamic-MRV exact search that can still prove
`gagal`. Measured at seed 725: 65% succeeds in 736.7 ms (was a
30-second timeout), 70% is proven `gagal` in 33.1 ms via aggregate
room-capacity pruning. Cases that finish in the first phase return
exactly the old solver's result, soft weight included.

## Large-grid benchmark (Phase 1, updated in Phase 3)

Deterministic synthetic case from `buatKasusBesarSintetis` in
`app/ui/logic.mjs` (generic dummy data, not real data): 5 days, 10
lesson slots + breaks, shared teachers/rooms so real conflicts occur.
Run:

```sh
node app/tests/benchmark-grid.mjs
# DOM render: open app/tests/benchmark-grid.html via a static server
```

Measured 21 December 2026 on this development machine (Node 24, headless
Chromium shell; **not** a low-end Android device and not an Android WebView):

| Measure | 1,200 cards | 2,016 cards |
| --- | ---: | ---: |
| Build conflict index | 1.6 ms | 3.8 ms |
| Indexed conflict detection (642 / 2,355 conflicts) | 3.3 ms | 3.9 ms |
| View projection | 6.1 ms | 10.0 ms |
| Move preview ×100 | 1.4 ms | 1.9 ms |
| Move command + undo ×100 | 30.1 ms | 49.2 ms |
| Full document hash | 50.2 ms | 47.1 ms |
| DOM render (projection + 1,200 cards, browser) | 112.8 ms | — |
| Move + projection + re-render (browser) | 86.2 ms | — |
| Select card (browser) | 0.7 ms | — |

Phase 3 makes grid rendering incremental: card nodes are reused,
off-grid panels render on demand, and focus/FLIP defer one frame.
Measured in the real app under Chromium (busy development machine,
so absolute numbers are rough; the comparison is what binds):
select+release at 1,200 cards 992.2 → 2.7 ms, keyboard
Enter+Escape 2,522.5 → 5.7 ms, tap-to-move+undo
1,696.8 → 280.7 ms, loading a large draft 1,191.6 → 674.5 ms.
`content-visibility` was tested and not adopted: its win was
inconsistent and card heights shifted. Virtualization is not yet
proven necessary; its gate remains measurement on a low-end
Android device.
