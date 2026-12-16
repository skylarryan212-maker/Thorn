# Phase 4: first separate expansion baseline

The original scorecard has 38 programs. After work on those programs, we
wanted to know how well that performance carried over to unfamiliar work.
These [three new tasks](../../bench/tasks-extended/README.md) are an opt-in
development suite, **not** an extension of the original score or a change to
any compiler, runtime, original program or language setting.

The result was **three runtime losses to both Rust and C++**. Each solution
performed the specified algorithm and passed all fixtures. The inputs are
deterministic synthetic batches, not production traces. These particular
programs don't establish a language-wide ranking.

## Measurements

Compiler base `009793ffa7ab5d6fbb0b956a57dd36db9a91c3a7`, Linux x86-64,
AMD EPYC 9V74, GCC/G++ 14.2, rustc 1.92.0. Each cell is the median
**wall ms / peak process RSS in KiB / build ms with runtime primed**.
Lower is better. [Raw scorecard](../../bench/report/phase4-expansion-scorecard.json)
with only the compiler path made relative.

| Workload | Thorn | Rust | C++ |
|---|---:|---:|---:|
| 39 Message index | 52.14 / 14,540 / 301.83 | 46.71 / 11,344 / 269.91 | 39.85 / 9,456 / 647.74 |
| 40 Cycle audit | 46.94 / 30,848 / 328.55 | 34.02 / 16,332 / 248.44 | 42.71 / 13,420 / 758.38 |
| 41 Stereo meter | 18.79 / 640 / 159.61 | 10.21 / 3,912 / 161.82 | 15.38 / 5,552 / 446.18 |

One warmup then 33 interleaved rounds per task on CPU 8; all 306
executions matched the expected outputs. Median paired runtime ratio
and its central order-statistic interval (11th and 23rd of 33, about
96.5% coverage for independent continuous pairs), per comparison:

| Task | Thorn / Rust | Thorn / C++ |
|---|---:|---:|
| 39 | 1.107 [1.096, 1.122] | 1.271 [1.251, 1.310] |
| 40 | 1.413 [1.333, 1.443] | 1.119 [1.075, 1.167] |
| 41 | 1.836 [1.810, 1.854] | 1.219 [1.208, 1.238] |

The scorecard instead takes ratios **of** medians. Their geometric
means here are 1.415× Rust wall time, 0.734× RSS and 1.134× build time;
1.206× C++ wall time, 0.741× RSS and 0.416× build time. The apparent
memory advantage comes **only** from the audio case. The measured
`/bin/true` floor was 460 KiB. Builds were unpinned, in randomized
order, three per executable. Don't read a reliable lead into 160 vs 162 ms.
The separate first Thorn build of 39, including the runtime, took 1,234 ms.
Machine busy readings were 0–0.23% before and 0–0.78% after timing.

## Work and limitations

Specs, generator, input hashes, language conventions, acceptance criteria
and timing protocol were fixed before the first run. Expected files come
from exact agreement of Python, Rust and C++, not from the compiler being
tested. All three and Thorn (default and v1) also agree on nine additional
controls, including missing words, combining marks, empty messages,
disconnected cycles, deep paths, negative rounding and block boundaries.
Only default Thorn was timed. No separately tuned variants were measured.

- **Message index:** 58,644 accepted and 1,356 rejected records, 467,135
  terms, 4,096 keys, 440,866 postings and 256 intersections. All suppress
  duplicate IDs on insertion. Rust and C++ borrow keys from the input;
  Thorn replaces ideographic spaces before splitting, then looks up and
  appends by key. The Python oracle uses sets, not ordered postings.
- **Cycle audit:** 65,536 vertices, 264,273 directed edges. Forward DFS,
  reverse flood and edge classification visit each edge three times in
  total. All find 3,552 components, 3,113 cyclic, 134,496 crossing edges.
  Thorn uses nested lists and checked integers; Rust uses native-size
  indices, C++ uses 32-bit IDs. Python uses iterative Tarjan instead.
  Partition checksums are a guard, not a proof against every collision.
- **Stereo meter:** 240,017 frames, 8,160,578 products in two 17-tap
  filters, 235 block summaries. All use the same ring traversal,
  floor division, saturation and per-block arithmetic. The Python
  oracle convolves padded slices. Thorn's generated C uses
  `rt_stdin_next_line`; Rust and C++ hold the input as usual in the
  scorecard. This I/O difference matters for RSS. The result isn't a
  comparison against streaming Rust/C++ or a real-time audio deadline.

## Reproduce

From the repository root on an idle Linux host, choose an available CPU
(8 here). Use the release build, G++ C++17 `-O2`, Rust 2021 opt-level 3
and Thorn's normal GCC release settings. Python 3 needs no extra packages.

```sh
export THORN_CC=gcc CXX=g++
cargo build --locked --release -p thorn -p thorn-scorecard
python3 -B bench/tasks-extended/fixtures.py --prepare
python3 -B bench/tasks-extended/verify.py
nice -n 10 target/release/scorecard --suite expansion --pin 8 \
  --seed 3941 --rounds 33 --build-rounds 3 --max-busy 5 \
  --json expansion.json --md expansion.md
```

The generator checks all nine hashes and creates only missing large inputs.
The verifier builds the three native solutions and v1, then checks exact
output with the Python reference (line-ending normalization only). The
scorecard repeats its usual trailing-whitespace-insensitive output check on
every invocation. Omitting `--suite` still selects only the original two
suites. Mixing `expansion` with either of them is an error.
