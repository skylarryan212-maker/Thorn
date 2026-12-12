# Lowering and JSON performance review

Tracking [#38](https://github.com/skylarryan212-maker/Thorn/issues/38).
These changes target existing programs. They don't change the language,
benchmark solutions, default build profile, or choice of C backend.

## What to look at in review

| Area | Fast path | Boundary |
| --- | --- | --- |
| [JSON](../../compiler/std/json.th) | Collect a requested object's or array's immediate children while validating. Consume consecutive compact integer elements without recursive calls. | Revalidate even user-constructed values, preserve numeric spelling and key order, reject duplicate decoded names and trailing data. Whitespace, mixed data and other number forms resume ordinary parsing at the first unconsumed element. |
| [Line windows](../../compiler/src/codegen/line_window.rs) and [fixed fields](../../compiler/src/codegen/split_prefix.rs) | Hold the original input, materialize a header as needed, then reuse an unshared row. Borrow fixed fields for integer reads, literal comparisons and two-field balance updates. | Input acquisition remains eager for named line lists. Rebound or escaping lists keep ordinary storage. Hold the source before reusing destinations. Keep index checks and checked signed arithmetic at their use sites. |
| [Numeric columns](../../compiler/src/codegen/numeric_columns.rs) and streamed words | Parse monotonically indexed numeric fields from the retained split source; avoid constructing a fresh string for simple uses inside the existing stdin stream loop. | Preserve conversion order and original checks. A non-decimal token uses the standard parser. Do not turn named inputs into a new streaming mode. |
| [Character scans](../../compiler/src/codegen/ascii_scan.rs) and joins | Avoid repeated ASCII lookups and per-character strings for ordinal-only loops. Join a held list slice without materializing another list. | Character positions, not UTF-8 byte offsets, remain observable. Use normal lowering on unsupported scans, aliases and escapes. |
| [Private lists](../../compiler/src/codegen/narrow.rs), [integer maps](../../compiler/src/codegen/int_index.rs) and assignment | Widen compact tables when necessary, specialize nonescaping queues/stacks and point-only accumulators, and end hidden tuple snapshots after unpacking. | A visible alias still owns its value. Maps with removal, observed order, recovery or a call that can see the map stay generic. Zero is a real key. |
| [Bounded rows](../../compiler/src/codegen/bounded.rs), arithmetic and sorting | Prove integer intervals before specialized row evaluation, share repeated divisor work, and stably sort compact signed integer pairs/triples using byte passes. | Keep checked loop fallback, unique destination and distinct source guards. Keep signed floor semantics. No pre-loop zero division. Wide keys, small lists, custom keys and floating-point orders keep the ordinary sort. |
| [Decimal rows](../../compiler/src/codegen/decimal.rs) | Format a bounded, padded signed row directly. | Top-level print only, plain integer locals or literals; at most 512 bytes, including signs and UTF-8 text. Other formats retain the ordinary formatter. |

### Changes made in review

The diagnostic comparisons below used the initial 6fbf923 baseline,
the unfiltered candidate, and the narrowed version, with one warmup
and nine shuffled repeats. The integrated results follow separately.

* Excluded **all** integer maps with removal. The smaller table was tempting,
  but it made a moving eviction window consistently slower. With 440,000
  iterations and a window of 65,533 entries, the median went from 20.39 ms
  to 24.15 ms in the trial and back to 20.09 ms after narrowing (GCC).
  Clang gave 20.23, 24.84 and 19.79 ms. These are diagnostic controls, not
  extra votes on the scorecard.
* Removed speculative delimiter lookahead from the borrowed-word reader.
  Kept the inline decimal conversion and out-of-line fallback. A stream of
  1.9 million short flags took 16.68 ms originally, 13.98 ms with lookahead and 11.47 ms
  without on GCC. Long words did not reliably improve.
* Added ordinary CLI output cases alongside selection tests for signed
  balances, decimal padding at the scratch limit, and bounded rows with
  shared storage, including negative results. Also added growth through
  48,003 signed point-map entries, reset and both integer endpoints.
* The existing finite-domain ASCII projection takes priority when it can
  prove the entire line traversal. Only then try the general line window.

**Not included:** alternative stream layouts for named input, projected
record storage and list-fill/reuse variants with holdout regressions,
unreliable read-only loop prechecks, dead-helper trimming, or hand-edited
generated-C experiments. In particular, the row-offset/Viterbi probe was
a diagnostic, not a compiler implementation. No change to the scorecard
or to the frozen input corpus is needed.

## Measured effect

Linux x86-64, AMD EPYC 9V74, GCC/G++ 14.2, Rust 1.92.0. **Before** is
[ff34310](https://github.com/skylarryan212-maker/Thorn/commit/ff34310cc73a8be0c3bac88b118ed93434f2e645)
after #76, not a pre-Phase 7 baseline. **Reviewed** is this change, with
Git subtree `9b3882c33f2f442e2ba9c7cce4481ed1cada9350` under `compiler/`.
The benchmark sources, fixtures and scorecard are unchanged.

| Reviewed divided by | Run time | Program peak RSS | Build time¹ | No higher on both run time and RSS |
| --- | ---: | ---: | ---: | ---: |
| Before | 0.921 | 0.805 | 0.995 | 22/38 |
| C++ | 0.760 | 0.655 | 0.434 | 20/38 (before: 15) |
| Rust | 0.940 | 0.719 | 1.087 | 17/38 (before: 17) |

Lower ratios are better. These are geometric means of ratios of **medians
within each task**, not total elapsed time. The strongest evidence is
before vs reviewed: the same Thorn applications rebuilt with two compilers.
Other languages use the existing solutions; this does not isolate a
language from its algorithms, libraries or toolchain.

* Run time fell on 22 of 38 programs. Trie took 31.64 → 15.31 ms and MST
  91.22 → 48.24 ms. LRU used 95.50 → 18.69 MiB and K-means 25.88 → 5.38 MiB.
  Anagrams was the only RSS increase, one 4 KiB page at the median.
* The largest relative slowdowns were Roman (2.79 → 2.98 ms) and Brackets
  (6.03 → 6.38 ms). In 31 extra shuffled large-input repeats their respective
  time ratios were 0.996 and 1.005 on GCC, 1.055 and 0.971 on Clang 19.1.7.
  Word Frequency also varied; 62 alternating pairs gave median paired
  ratios of 0.996 on GCC and 1.003 on Clang. Treat small differences as
  unresolved, not proof that every case improved.
* ¹ The scorecard rebuilds the program, **not** the runtime. In a separate
  check with a new cache for each compiler in each of seven alternating
  blocks, first-build FizzBuzz took 869 → 901 ms (slower in 6/7).
  KMP, built after the runtime, took 170 → 193 ms (slower in 7/7).
  The overall build result is approximately flat, not a uniform win.
* Costly gaps remain. The VM takes 2.10× the Rust time; Shortest Path
  takes 1.84× the C++ time. The benchmark called JSON uses its own parser,
  not the standard-library code exercised by Pitwall.

### Pitwall service

| Workers | Requests/s before → reviewed | p99 ms before → reviewed | Server peak KiB before → reviewed |
| ---: | ---: | ---: | ---: |
| 1 | 1,880 → 4,630 | 6.67 → 2.60 | 1,260 → 1,212 |
| 4 | 3,279 → 4,006 | 7.60 → 6.08 | 2,308 → 2,128 |

Medians across four blocks of alternating binary order (AB, BA, AB, BA).
Each block runs each binary with four workers and then one, with a fresh
server for each setting. All 64,000 measured POST responses and 640 warmups
matched the expected stint statistics. Server peaks use Linux `VmHWM`.
This is a closed-loop test with the Python client and server **sharing four
logical CPUs**. The single-worker result can exceed four workers here.
Do not infer a scaling curve, a production limit or a Rust comparison from it.

## Reproduce

From the reviewed checkout, with an adjacent checkout of `ff34310` in
`../before` and CPUs 0–3 available (adjust affinity if necessary):

```sh
export THORN_CC=gcc CXX=g++
(cd ../before && cargo build --locked --release -p thorn)
cargo build --locked --release -p thorn -p thorn-scorecard
python3 bench/prepare_large.py
target/release/gen-inputs
taskset -c 0-3 target/release/scorecard --pin 3 --rounds 9 --build-rounds 3 \
  --seed 79391 --max-busy 0 --thorn before=../before/target/release/thorn \
  --thorn reviewed=target/release/thorn --md ../results.md --json ../results.json

python3 examples/pitwall_pool/tools/verify.py --thorn target/release/thorn --repeat 2
for dir in ../before .; do
  (cd "$dir/examples/pitwall_pool" && ../../target/release/thorn build)
done
block=0
for order in "../before ." ". ../before" "../before ." ". ../before"; do
  block=$((block+1))
  for dir in $order; do
    label=before
    if [ "$dir" = . ]; then label=reviewed; fi
    taskset -c 0-3 python3 examples/pitwall_pool/tools/measure.py \
      --binary "$dir/examples/pitwall_pool/target/pitwall_pool" \
      --out "../pit-$label-$block.json" --clients 8 --requests 500 \
      --laps 1024 --warmup 40 --rounds 1
  done
done
```

The [scorecard](../../bench/scorecard/src/main.rs) randomized build and
run order. Across four variants of 38 programs, one warmup per binary
and nine timed whole-process runs per binary on the large input passed the standard
output check (1,520 outputs; trailing whitespace ignored). Build time is
the median of three builds with the executable cache empty. Runtime RSS
is per-process `wait4`, not compiler memory; the floor was 488 KiB.
The shared machine had no idle prerequisite. For the extra build check,
pin to CPU 3 and set `THORN_CACHE` to a fresh temporary directory for
each side of each block. Run `thorn build <sol.th> -o <output>` on
01, 20, 26, 27, 28, 32, 34, 35 and 37 in that order, checking each
executable against input 1. Only 01 pays for runtime compilation.

<details>
<summary>All 38 medians: run time (ms), peak RSS (MiB), build time (ms)</summary>

| task | before ms | before MiB | before build ms | reviewed ms | reviewed MiB | reviewed build ms | C++ ms | C++ MiB | C++ build ms | Rust ms | Rust MiB | Rust build ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 01-fizzbuzz | 2.05 | 0.50 | 58 | 2.00 | 0.50 | 62 | 3.42 | 2.56 | 277 | 2.20 | 1.39 | 236 |
| 02-primes | 9.40 | 5.25 | 116 | 9.31 | 5.25 | 124 | 22.22 | 2.12 | 295 | 19.91 | 5.63 | 140 |
| 03-reverse-words | 5.54 | 0.75 | 104 | 5.78 | 0.75 | 103 | 16.29 | 2.59 | 378 | 7.75 | 1.76 | 159 |
| 04-collatz | 8.15 | 4.38 | 75 | 7.98 | 4.38 | 73 | 8.09 | 5.38 | 334 | 9.46 | 4.63 | 140 |
| 05-palindromes | 2.55 | 0.75 | 135 | 2.61 | 0.75 | 134 | 6.95 | 1.75 | 331 | 5.40 | 1.51 | 145 |
| 06-rle | 4.08 | 0.75 | 190 | 3.92 | 0.75 | 227 | 5.69 | 2.12 | 312 | 7.74 | 1.89 | 141 |
| 07-anagrams | 6.17 | 4.10 | 204 | 6.32 | 4.11 | 200 | 11.86 | 3.75 | 981 | 6.68 | 3.09 | 308 |
| 08-brackets | 6.03 | 0.75 | 191 | 6.38 | 0.75 | 183 | 6.81 | 1.88 | 303 | 6.39 | 1.64 | 118 |
| 09-caesar | 1.52 | 1.25 | 198 | 1.53 | 1.25 | 192 | 6.09 | 2.59 | 297 | 7.09 | 1.52 | 179 |
| 10-base-convert | 3.96 | 0.75 | 122 | 3.68 | 0.75 | 121 | 5.24 | 1.88 | 319 | 4.04 | 1.14 | 178 |
| 11-spiral | 5.87 | 8.74 | 198 | 5.96 | 8.74 | 188 | 8.85 | 3.43 | 429 | 3.38 | 4.39 | 184 |
| 12-roman | 2.79 | 0.62 | 145 | 2.98 | 0.62 | 157 | 3.85 | 1.88 | 322 | 2.87 | 1.14 | 161 |
| 13-word-freq | 36.20 | 23.18 | 171 | 37.49 | 23.18 | 181 | 56.27 | 16.73 | 666 | 46.37 | 10.63 | 230 |
| 14-csv-report | 33.46 | 0.62 | 401 | 29.76 | 0.62 | 466 | 64.81 | 1.62 | 788 | 39.32 | 5.29 | 353 |
| 15-log-analyzer | 13.17 | 0.62 | 262 | 12.99 | 0.62 | 274 | 14.39 | 1.50 | 913 | 18.38 | 7.90 | 265 |
| 16-bank | 16.08 | 0.75 | 275 | 15.37 | 0.75 | 235 | 40.22 | 3.59 | 601 | 25.45 | 2.77 | 233 |
| 17-grades | 9.67 | 1.38 | 286 | 9.85 | 1.38 | 309 | 25.54 | 2.12 | 1001 | 13.01 | 2.68 | 300 |
| 18-expr-eval | 9.85 | 0.75 | 401 | 9.91 | 0.75 | 388 | 7.95 | 2.12 | 567 | 7.94 | 1.14 | 191 |
| 19-life | 3.41 | 0.75 | 407 | 3.36 | 0.75 | 315 | 5.01 | 1.62 | 453 | 11.57 | 1.02 | 216 |
| 20-shortest-path | 263.77 | 13.23 | 371 | 267.60 | 13.23 | 332 | 145.29 | 8.15 | 645 | 132.81 | 8.64 | 168 |
| 21-text-wrap | 9.65 | 5.46 | 205 | 8.73 | 5.46 | 182 | 13.47 | 3.59 | 399 | 9.80 | 6.89 | 197 |
| 22-nbody | 14.83 | 0.62 | 271 | 14.41 | 0.62 | 230 | 14.53 | 1.62 | 356 | 8.70 | 1.03 | 186 |
| 23-vm | 160.44 | 0.62 | 307 | 138.32 | 0.62 | 306 | 94.27 | 1.62 | 1085 | 66.01 | 1.02 | 253 |
| 24-json | 70.42 | 8.75 | 392 | 70.58 | 8.75 | 372 | 41.35 | 16.73 | 939 | 39.74 | 9.03 | 267 |
| 25-edit-distance | 63.30 | 1.25 | 232 | 63.57 | 1.00 | 273 | 73.52 | 1.62 | 477 | 51.02 | 1.27 | 184 |
| 26-kmeans | 53.96 | 25.88 | 250 | 44.23 | 5.38 | 247 | 51.71 | 6.23 | 390 | 33.49 | 5.66 | 174 |
| 27-ordeRust | 44.62 | 22.38 | 439 | 40.12 | 7.50 | 491 | 57.03 | 9.23 | 1646 | 40.42 | 7.04 | 525 |
| 28-mst | 91.22 | 29.25 | 188 | 48.24 | 27.38 | 206 | 86.86 | 19.60 | 502 | 42.16 | 18.89 | 207 |
| 29-nqueens | 78.19 | 0.64 | 113 | 79.34 | 0.64 | 105 | 74.30 | 1.50 | 335 | 74.20 | 0.89 | 128 |
| 30-maze | 63.04 | 28.01 | 223 | 62.19 | 23.01 | 199 | 49.14 | 27.60 | 574 | 47.62 | 24.64 | 175 |
| 31-bigint | 100.12 | 0.64 | 285 | 101.19 | 0.64 | 292 | 71.38 | 1.62 | 544 | 71.91 | 1.02 | 234 |
| 32-lru | 163.65 | 95.50 | 330 | 106.76 | 18.69 | 332 | 95.87 | 17.60 | 609 | 89.09 | 16.52 | 235 |
| 33-topo | 97.25 | 16.18 | 354 | 92.44 | 16.18 | 362 | 93.33 | 16.85 | 1044 | 68.02 | 14.68 | 224 |
| 34-matmul | 33.24 | 5.85 | 265 | 33.11 | 5.85 | 316 | 50.32 | 5.25 | 460 | 34.21 | 5.64 | 173 |
| 35-kmp | 181.64 | 2.50 | 192 | 134.09 | 2.50 | 215 | 102.55 | 2.59 | 391 | 102.06 | 1.89 | 153 |
| 36-knapsack | 24.39 | 1.38 | 203 | 25.05 | 1.38 | 190 | 24.93 | 2.25 | 335 | 52.29 | 1.64 | 196 |
| 37-trie | 31.64 | 37.45 | 304 | 15.31 | 9.50 | 250 | 22.71 | 16.11 | 384 | 9.90 | 10.14 | 141 |
| 38-primality | 81.43 | 34.88 | 147 | 54.35 | 4.38 | 136 | 68.94 | 1.62 | 280 | 56.35 | 4.63 | 141 |

</details>
