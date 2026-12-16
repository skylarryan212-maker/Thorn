# Benchmark inventory

## Default performance scorecard: 41 programs

[The current 41-task results](report/current-scorecard.md) include every task,
including losses. The runner compares whole, single-threaded processes on the
same large inputs: elapsed time, peak child RSS, and a fresh executable build
with the Thorn runtime already compiled. There is no cross-hardware or
cross-workload performance guarantee.

| Tasks | Fixtures and solutions | Diagnostic group |
| --- | --- | --- |
| 01–22 | [Original programs](tasks/) | `phase1` |
| 23–38 | [Larger Phase 4 programs](tasks-phase4/) | `phase4` |
| 39–41 | [Message Index, Cycle Audit and Stereo Meter](tasks-extended/README.md) | `expansion` |

Run from the repository root on an idle Linux host. Use Python 3.12+, Rust
1.92.0, GCC/G++ (or select and disclose another compatible toolchain), and
choose an available CPU for `--pin`. The timed scorecard requires Unix; the
normal correctness suite also runs on Windows and macOS.

```sh
export THORN_CC=gcc CXX=g++
cargo build --locked --release -p thorn -p thorn-scorecard
python3 -B bench/prepare_large.py
cargo run --locked --release -p thorn-scorecard --bin gen-inputs
target/release/scorecard --list
nice -n 10 target/release/scorecard --pin 8 --rounds 33 --build-rounds 3 \
  --seed 38831 --max-busy 5 --json scorecard.json --md scorecard.md
```

The Python command restores the frozen Phase 1 reference outputs, verifies
their inputs and hashes, and generates the three new large inputs. It accepts
`--archive PATH` or `--from-worktree PATH` for offline Phase 1 preparation.
The Rust command generates large inputs for tasks 23–38; their outputs are
already in Git. These two commands prepare a fresh checkout. Missing or
unregistered workloads and missing selected large fixtures fail instead of
silently reducing the score. The runner checks output at warmup and every round.
For an extra exact reference check of the three newest programs in Thorn
(default and v1), Rust, C++ and Python, run
`python3 -B bench/tasks-extended/verify.py` after preparing them.

With no task filters, the report has all 41. Use `--task 39` or repeat
`--suite NAME` only for diagnosis or historical reproduction; those reports are
labeled **subset**. The original 38 can be reproduced with
`--suite phase1 --suite phase4`. The five-language `bench/measure.py --phase1`
and source-token reports use only the frozen Phase 1 corpus.
Without `--phase1`, the timing helper directs you to the full scorecard. `bench/run.py check -l th --large`
checks all 41 when prepared; add `--phase1` for the old multilingual corpus.
Use the Rust scorecard for the current speed report.

## Separate application and system measurements

These are real workloads with different execution boundaries. Use their own
tests and comparators. They are not extra wins, losses or denominators in the
41-program scorecard.

| Workload | Where to run or read it | Why it stays separate |
| --- | --- | --- |
| Laps analytics | [Application comparison](../examples/compare/README.md) | Whole CLI on larger racing data with a separate Rust/Python/Node profile. |
| Pitwall server and worker scaling | [Serial application trial](../examples/compare/README.md#measured-results), [bounded worker throughput harness](../examples/pitwall_pool/tools/measure.py), [worker evidence](../docs/decisions/phase-7.md), [later optimization](https://github.com/skylarryan212-maker/Thorn/pull/123) | One application family: batch size, connections, client concurrency, workers, startup, req/s and tail latency matter. Don't count serial and worker profiles as different scorecard programs. |
| Paddock telemetry service | [Private service comparison](../docs/decisions/phase-17.md#paired-service-results) and [harness](../examples/paddock/README.md) | HTTP/TLS transport, transactional SQLite, proxy, concurrent clients and durable state. |
| Catalogue and collector ingestion | [Catalogue import measurements](../examples/catalogue/README.md), [collector replay and tracing](../docs/decisions/phase-23.md) | Streaming file I/O and transactions: compare identical inputs, durability and trace settings. |
| Heat grids and batched workers/OpenCL | [Heat grid harness and batch instructions](../examples/heat_grid/README.md), [paired worker/device results](../docs/decisions/phase-21.md) | Same family across serial, worker-count and physical GPU profiles. Separate initialization, transfers, warm runs and host/device memory. |
| Preallocated audio and simulation | [No-allocation examples](../examples/realtime/README.md) | Tick/block measurements and allocation contracts, not real device deadline guarantees or the standalone Stereo Meter scorecard. |
| Self-hosted compiler | [Bootstrap verification and measurement](../bootstrap/README.md), [compiler checks](../docs/decisions/phase-11.md) | Compiler stages and matched source checks, not the runtime of programs it builds. The scanner micro-test isn't an application benchmark. |
| Lap viewer startup | [Desktop/Wasm measurements](../docs/decisions/phase-8.md#clean-build-evidence) | Installed sample ready-time; excludes browser launch and uses different host boundaries. |
| Repeated developer edits | [Dev build measurements](../docs/decisions/phase-20.md) | Cold/no-op/leaf/public edits, project caches and opt-in dev builds. Not the scorecard's fresh-executable primed build profile. |

The nine [language feature pairs](features/README.md) are separate v0/v1
micro-controls run by `bench/compare.py`; the [Phase 3 report](report/phase3-runtime.md)
records their scope. They are not applications or scorecard wins.

[Embedded emulator boot/replay](../docs/decisions/phase-22.md) is functional
evidence, not physical-board speed. Compiler micro-tests, tokenizer counts,
agent token sessions, fuzzing and acceptance suites are not runtime workloads.
