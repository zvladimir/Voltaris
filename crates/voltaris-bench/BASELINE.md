# Baseline (stage 1, 2026-10-18)

Medians from `cargo bench -p voltaris-bench -- --save-baseline stage1` on the development
machine (Linux, release profile, ngspice from the system). Synthetic projects from
`voltaris_bench::synthetic`: one bus, channels of six blocks, half of them clones in families
of eight, formulas, ranges, three scenarios, profiles and widgets.

Compare a later state with `cargo bench -p voltaris-bench -- --baseline stage1` (the saved
baseline lives in `target/criterion`; re-create it from this commit if it is gone).

## Size of what goes over IPC

| Blocks | `DocState` JSON, no result | with `.op` result |
|---:|---:|---:|
| 97 | 65 KB | 85 KB |
| 499 | 327 KB | 432 KB |
| 1999 | 1310 KB | 1720 KB |

Every edit, undo and calculation sends all of it.

## Work done for every edit (`state/*`)

| Step | 100 | 500 | 2000 |
|---|---:|---:|---:|
| `Project::clone` | 60 µs | 451 µs | 1.64 ms |
| `resolve` (formulas) | 139 µs | 757 µs | 3.00 ms |
| `model_hash` (RON + FNV) | 507 µs | 2.93 ms | **11.1 ms** |
| `with_scenario` | 86 µs | 461 µs | 2.98 ms |
| `suggested_horizon` | 0.1 µs | 0.6 µs | 2.6 µs |
| project → JSON | 110 µs | 589 µs | 2.34 ms |
| **`Session::state` equivalent** | 978 µs | 4.67 ms | **20.4 ms** |
| … + JSON | 1.12 ms | 5.55 ms | **22.5 ms** |
| netlist text | 504 µs | 2.61 ms | 11.0 ms |

`model_hash` alone is half of `Session::state`; the rest is three project clones, formulas and
serialization. None of it depends on whether the edit was a move or a parameter.

## Applying an edit (`edit/*`, `Project::apply_synced` only)

| Op | 100 | 500 | 2000 |
|---|---:|---:|---:|
| move a plain block | 40 µs | 266 µs | **1.86 ms** |
| move a cloned block (mirrored ×8) | 156 µs | 755 µs | 3.73 ms |
| drag 50 blocks (one batch) | 170 µs | 1.73 ms | 9.13 ms |
| set a parameter | 41 µs | 239 µs | **1.89 ms** |
| add a block to a cloned group | 170 µs | 687 µs | 3.73 ms |
| **set a parameter + state + JSON** | 1.27 ms | 6.08 ms | **25.0 ms** |

A single-field edit should take microseconds. It costs as much as a move because
`whole_of` → `covered()` walks every group × every block for every op, and lookups by id are
linear.

## Calculation (`simulation/*`)

| Step | 100 | 500 | 2000 |
|---|---:|---:|---:|
| `.op` (netlist + ngspice process + parse) | 12.0 ms | 37.9 ms | 275 ms |
| analysis (`analyze`) | 0.31 ms | 12.8 ms | **240 ms** |
| ngspice process on a 2-block scheme | 7.0 ms | | |

The analysis grows quadratically: `redundancy::check` rebuilds the wire graph and walks it once
per source and converter. At 2000 blocks it takes as long as ngspice. Starting a process costs
about 7 ms per calculation.

## What one edit costs at 2000 blocks

Edit roundtrip in the core 25 ms (UI thread waits; session locked), then 1.3 MB of JSON parsed
in the webview and the React tree refreshed; 250 ms later the automatic calculation: `.op`
275 ms + analysis 240 ms + another 22 ms state, and another 1.7 MB of JSON.

## Frontend

Not automated. With the app running (`cargo tauri dev`), in the devtools console:
`voltarisPerf.enable()`, then edit, undo, recalculate, and `voltarisPerf.report()` gives IPC
time, payload size, time to paint and render time per area (`ui/src/perf.ts`). Big schemes to
try: `cargo run -p voltaris-bench --example synthetic -- 2000 big.voltaris`.

## Stage 2 results (same machine)

The `edit/*` numbers of stage 1 above include dropping the edited project inside the measured
routine (about as long as cloning it); the benchmark now hands the project back. Re-measured
honestly, the stage 2 edits cost:

| Op at 2000 blocks | stage 1 (with drop) | stage 2 |
|---|---:|---:|
| move a plain block | 1.86 ms | 164 µs |
| move a cloned block (×8) | 3.73 ms | 162 µs |
| drag 50 blocks | 9.13 ms | 200 µs |
| set a parameter | 1.89 ms | 51 µs |
| add a block to a cloned group | 3.73 ms | 101 µs |

End to end in the core (apply + state + JSON):

| Edit | 100 | 500 | 2000 |
|---|---:|---:|---:|
| model edit (`set_param_roundtrip`), stage 1 | 1.27 ms | 6.08 ms | 25.0 ms |
| model edit, stage 2 | 354 µs | 1.67 ms | **7.1 ms** |
| layout edit (`move_roundtrip`), stage 2 | 207 µs | 950 µs | **4.0 ms** |

| Other | stage 1 | stage 2 |
|---|---:|---:|
| `model_hash`, 2000 blocks | 11.1 ms | 2.1 ms |
| analysis, 2000 blocks | 240 ms | 0.86 ms |
| analysis, 500 blocks | 12.8 ms | 0.21 ms |
| `.op` again for a model already calculated (undo, scenario back) | 275 ms | cache hit |

What is left per edit at 2000 blocks is mostly cloning the project and writing 1.3 MB of JSON
(about 4 ms): stage 4 sends only what changed. `.op` itself (ngspice, about 7 ms of it starting
the process) is stage 6.

## Targets for stage 2 (as set after stage 1)

- edit roundtrip at 2000 blocks: 25 ms → < 5 ms (cache derived data per revision, hash without
  RON, no group scan for ops that do not touch groups, binary search by id);
- analysis linear in the size of the scheme (dominators instead of one walk per block);
- no calculation when the model hash matches a cached result (undo, scenario switch).

## Stage 3 (baseline `stage3`, release profile with `codegen-units = 1`, `lto = "fat"`)

Stage 3 moved code between modules and crates without changing algorithms. With the default
release profile that alone cost the edits 25-40 % (head to head with stage 2: `set_param` at
2000 blocks 42 → 59 µs): code split differently over codegen units stopped being inlined. Built
with one codegen unit and fat LTO, both stages measure the same (`set_param` about 40 µs), so
the workspace now builds releases that way. Baselines before `stage3` were built without LTO;
compare later stages with `stage3`.

| At 2000 blocks | `stage3` |
|---|---:|
| set a parameter | 41 µs |
| move a plain block | 122 µs |
| drag 50 blocks | 160 µs |
| model edit end to end (`set_param_roundtrip`) | 6.8 ms |
| layout edit end to end (`move_roundtrip`) | 3.4 ms |
| `.op` | 248 ms |
| analysis | 0.67 ms |

## Stage 4 (against `stage3`)

Commands answer with a `DocUpdate`: the whole state on opening, otherwise only what changed. The
end-to-end benchmarks now run the real `voltaris_core::Core` (`edit_roundtrips`).

| At 2000 blocks | `stage3` | stage 4 |
|---|---:|---:|
| answer to a move | 1.3 MB | 520 bytes |
| answer to a parameter edit | 1.3 MB | 816 bytes |
| answer to a calculation | 1.7 MB | 452 KB (the result itself) |
| layout edit end to end (`move_roundtrip`) | 3.44 ms | **0.19 ms** |
| model edit end to end (`set_param_roundtrip`) | 6.78 ms | **3.15 ms** |

What is left of a model edit is formulas (`resolve_values`) and the model hash, once per revision.

`edit/move_*` and `drag_50` (applying the op only) measure 12-20 % slower than `stage3` head to
head, `set_param` the same. The code they run did not change in stage 4 (`op.rs`, `group.rs`,
`project.rs`, the generator); keeping a core alive during them made no difference either. With
whole-program LTO the binary now holds more code (patches, updates), which moves the machine code
of the unchanged functions; without a profiler on this machine it is not narrowed down further.
In absolute terms it is about 25 µs on a 2000-block move, whose whole command went from 3.4 ms to
0.19 ms.

## Stage 6: the calculation (against `stage3`)

The plan was a persistent ngspice (shared library) instead of one process per calculation. Measured
first: starting the process is about 7 ms; at 2000 blocks ngspice itself takes about 200 ms, and
`rusage all` shows where: parsing ~70 ms, **matrix load ~145 ms**, factor and solve under 1 ms,
6 Newton iterations. Matrix load is dominated by `.nodeset`: ngspice zeroes the row of every
nodeset node by walking all nodes (`ZeroNoncurRow` in `cktload.c`), on every iteration while the
nodesets hold, so the cost grows with nodesets × nodes. Without nodesets the analysis takes 28 ms,
but they cannot go: without them Newton lands on a collapsed operating point (test
`a_heavy_load_settles_on_the_working_operating_point`), and running once without them to check
did not work either (on varied schemes it usually collapses, so the check only adds a run).

What helps is fewer nodes. The netlist now has no element that only measures:

- a load's current was a second copy of its expression; it is computed from the voltage in Rust
  (a 0 V source measures it only when a profile drives it in a transient run);
- a constant efficiency is a number in the converter's input expression, not a node;
- the hot-swap knee reads its linear current from one node instead of repeating it five times.

| `.op` | `stage3` | stage 6 |
|---|---:|---:|
| 100 blocks | 9.9 ms | 9.8 ms (mostly starting the process) |
| 500 blocks | 34.6 ms | **26.2 ms** |
| 2000 blocks | 248 ms | **162 ms** |

Writing the converter's output current out of node voltages too would make 2000 blocks 2.2×
faster, but that variant moves the multichannel example onto a collapsed operating point in three
scenarios (the golden files caught it): where a scheme has several operating points, the one
Newton finds depends on the netlist. Compared on 400 random schemes (`random_schemes`,
`op_report`), the current netlist and the one before stage 6 agree on 377; in 16 the new one finds
the working point where the old one reported loads without supply (for example 28 V sources and
1 A of loads, old: bus at 2.5 V and 35 A), in 2 it converges where the old one did not, in 2 the
old one had fewer problems, and in 3 the new one does not converge where the old one returned a
collapsed point. Choosing the working operating point reliably is open (documentation,
Open-Questions, item 26). The golden values of both examples are unchanged (largest difference
3.6e-7, relative).

## Choosing the working operating point (branch `feature/operating-point`)

The working operating point is the one a scheme reaches as its loads' demand rises from zero.
A clean result of the plain `.op` (every load supplied, no current limit at work, no net below half
its initial guess) is taken as it is; anything else is settled by a `dc` sweep of the demand
(power and current of every load times `k`, 1/20 to 1, written with `write` as an ASCII rawfile:
`wrdata` took 1.5 s for the 1667 vectors of 2000 blocks). A sudden drop on the sweep means the
supplies cannot give the full demand (`DemandBeyondSupply`).

On the 400 random schemes, against the calculation before stage 6: 283 the same, 47 the same with
the shortfall now reported, 58 the working point instead of a collapsed one, 9 a result where
there was none, 1 hopelessly overloaded scheme with one more load without supply, none that no
longer converges. The hybrid gives exactly the same results as running the sweep every time.

| `.op` | `stage3` | stage 6 | with the choice |
|---|---:|---:|---:|
| 100 blocks | 9.9 ms | 9.8 ms | 9.3 ms |
| 500 blocks | 34.6 ms | 26.2 ms | 23.8 ms |
| 2000 blocks | 248 ms | 162 ms | 157 ms |

(The synthetic projects are clean, so they take the plain path; the sweep alone costs about
1.4-1.7× a plain `.op`.)
