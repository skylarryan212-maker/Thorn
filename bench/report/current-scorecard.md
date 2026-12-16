# Thorn performance: the default 41 programs

Linux x86-64 AMD EPYC 9V74, GCC/G++ 14.2.0, rustc 1.92.0, December 16,
2026 UTC. The compiler now [borrows split words for guarded map appends](../../docs/research/phase-4-message-index.md).
The runner, all 41 programs and their inputs are unchanged.
[Previous scorecard](https://github.com/skylarryan212-maker/Thorn/blob/2c9aa7bdac64af24f79ce1de4c12db214b25fc0a/bench/report/current-scorecard.md)
· [Inventory and setup](../README.md) · [Raw rounds](current-scorecard.json).

## All 41 together

Whole processes with stock release builds: default Thorn with GCC, C++17
G++ `-O2`, Rust 2021 `-C opt-level=3`. One warmup and 33 randomized
rounds per workload on CPU 8, seed 39873. **5,576/5,576 output checks
passed**, including both Thorn builds. Build medians use three fresh
executables with the runtime already compiled. With empty Thorn caches
the first program build took 933 ms. Peak sampled background load was
0.78%.

| Baseline | Lower or tied runtime | Lower or tied peak RAM | Lower or tied primed build | Geomean time | Geomean RAM | Geomean build |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust | 41/41 | 33/41 | 19/41 | 0.707× | 0.696× | 1.049× |
| C++ | 40/41 | 31/41 | 41/41 | 0.571× | 0.636× | 0.454× |

Counts compare per-program medians. Ratios divide Thorn by the named
baseline (lower is better), then take the geometric mean with equal
weight per program. Against stock Rust, **38 of 41** runtime differences
clearly favor Thorn in the paired screen below.
Too close to call in this run: 07-anagrams, 12-roman, 18-expr-eval.
All three favored Thorn in both larger [repeats](../../docs/research/phase-4-message-index.md#rechecks-and-scope); those repeats do not replace the original medians.
These results compare the repository programs under the stated flags,
not languages in general or the fastest possible implementations.

Each cell is **runtime ms / peak process RSS KiB / primed build ms**.

| Workload | Thorn | Rust | C++ |
| --- | ---: | ---: | ---: |
| 01-fizzbuzz | 1.97 / 544 / 65.63 | 2.14 / 1,420 / 173.34 | 3.00 / 2,632 / 296.08 |
| 02-primes | 8.48 / 5,376 / 117.64 | 19.24 / 5,768 / 182.51 | 21.07 / 2,176 / 321.72 |
| 03-reverse-words | 5.55 / 768 / 100.68 | 7.67 / 1,804 / 155.52 | 15.52 / 2,656 / 445.07 |
| 04-collatz | 8.13 / 4,480 / 67.22 | 9.40 / 4,744 / 147.42 | 8.07 / 5,504 / 289.08 |
| 05-palindromes | 2.45 / 768 / 118.91 | 5.07 / 1,548 / 148.91 | 6.67 / 1,792 / 274.42 |
| 06-rle | 3.86 / 768 / 187.45 | 7.26 / 1,932 / 149.64 | 5.28 / 2,176 / 368.49 |
| 07-anagrams | 6.06 / 4,208 / 192.13 | 6.41 / 3,168 / 308.32 | 11.91 / 3,840 / 1055.08 |
| 08-brackets | 4.81 / 768 / 195.38 | 6.06 / 1,676 / 128.27 | 6.56 / 1,920 / 337.85 |
| 09-caesar | 1.66 / 1,280 / 175.74 | 7.74 / 1,552 / 202.34 | 6.45 / 2,656 / 297.00 |
| 10-base-convert | 3.85 / 768 / 128.49 | 4.28 / 1,164 / 177.96 | 5.26 / 1,920 / 328.35 |
| 11-spiral | 2.45 / 3,072 / 205.98 | 3.52 / 4,496 / 214.96 | 9.16 / 3,512 / 411.56 |
| 12-roman | 2.95 / 660 / 141.34 | 2.98 / 1,164 / 164.74 | 3.91 / 1,920 / 266.09 |
| 13-word-freq | 37.69 / 23,740 / 164.62 | 47.84 / 10,896 / 242.66 | 57.78 / 17,136 / 618.59 |
| 14-csv-report | 29.01 / 640 / 296.16 | 38.41 / 5,412 / 296.96 | 63.15 / 1,664 / 671.05 |
| 15-log-analyzer | 12.25 / 640 / 267.59 | 16.46 / 8,220 / 307.83 | 13.71 / 1,536 / 920.05 |
| 16-bank | 15.66 / 768 / 232.90 | 25.18 / 2,840 / 242.15 | 40.79 / 3,684 / 566.09 |
| 17-grades | 9.76 / 1,408 / 299.77 | 11.98 / 2,740 / 378.27 | 25.70 / 2,176 / 1045.65 |
| 18-expr-eval | 7.74 / 768 / 399.62 | 8.50 / 1,168 / 211.75 | 8.51 / 2,176 / 545.82 |
| 19-life | 3.95 / 768 / 319.33 | 13.35 / 1,040 / 208.53 | 6.00 / 1,792 / 423.39 |
| 20-shortest-path | 95.37 / 13,808 / 368.36 | 118.60 / 8,848 / 160.86 | 144.63 / 8,352 / 516.23 |
| 21-text-wrap | 9.35 / 5,600 / 164.06 | 10.31 / 7,184 / 208.67 | 14.23 / 3,680 / 423.17 |
| 22-nbody | 8.33 / 776 / 262.53 | 9.35 / 1,056 / 180.20 | 14.73 / 1,664 / 381.92 |
| 23-vm | 67.19 / 788 / 331.36 | 69.21 / 1,048 / 242.44 | 101.35 / 1,664 / 859.40 |
| 24-json | 38.03 / 8,960 / 398.16 | 43.67 / 9,248 / 294.37 | 44.25 / 17,136 / 977.12 |
| 25-edit-distance | 31.60 / 1,024 / 234.89 | 50.84 / 1,296 / 176.27 | 76.14 / 1,792 / 456.72 |
| 26-kmeans | 26.22 / 5,504 / 268.76 | 33.93 / 5,796 / 176.67 | 53.82 / 6,512 / 404.84 |
| 27-orders | 41.38 / 7,680 / 585.26 | 42.78 / 7,224 / 520.06 | 59.73 / 9,452 / 1540.39 |
| 28-mst | 36.36 / 28,040 / 193.91 | 39.92 / 19,348 / 207.83 | 85.40 / 20,080 / 465.57 |
| 29-nqueens | 69.13 / 852 / 99.84 | 72.30 / 1,036 / 137.93 | 72.88 / 1,536 / 318.19 |
| 30-maze | 31.96 / 23,568 / 233.69 | 48.32 / 25,232 / 220.70 | 50.91 / 28,272 / 428.09 |
| 31-bigint | 57.83 / 872 / 293.46 | 71.62 / 1,044 / 237.38 | 72.58 / 1,792 / 507.68 |
| 32-lru | 74.46 / 16,896 / 357.51 | 87.74 / 17,044 / 264.24 | 94.08 / 18,032 / 570.39 |
| 33-topo | 53.27 / 14,924 / 309.77 | 63.53 / 15,040 / 238.28 | 87.79 / 17,264 / 794.93 |
| 34-matmul | 15.96 / 6,000 / 307.65 | 35.88 / 5,776 / 198.20 | 52.33 / 5,376 / 391.57 |
| 35-kmp | 26.57 / 2,560 / 232.06 | 100.58 / 1,932 / 161.60 | 94.37 / 2,660 / 369.76 |
| 36-knapsack | 24.23 / 1,408 / 196.34 | 51.43 / 1,676 / 188.01 | 24.65 / 2,432 / 325.96 |
| 37-trie | 8.06 / 4,480 / 277.35 | 9.31 / 10,380 / 163.02 | 21.12 / 16,500 / 389.42 |
| 38-primality | 51.45 / 4,480 / 143.29 | 53.35 / 4,748 / 181.78 | 65.94 / 1,664 / 474.74 |
| 39-message-index | 38.28 / 14,668 / 323.63 | 47.00 / 11,284 / 248.07 | 42.03 / 9,456 / 557.92 |
| 40-cycle-audit | 24.00 / 15,380 / 446.56 | 35.48 / 16,144 / 252.38 | 45.37 / 13,420 / 541.91 |
| 41-stereo-meter | 8.61 / 972 / 198.76 | 10.52 / 3,724 / 160.42 | 15.83 / 5,552 / 381.11 |

## The three newest programs and close calls against Rust

| Task | Paired Thorn / Rust | Paired Thorn / C++ |
| --- | ---: | ---: |
| 07-anagrams | 0.974 [0.929, 1.010] | 0.511 [0.494, 0.534] |
| 12-roman | 0.982 [0.951, 1.023] | 0.765 [0.749, 0.778] |
| 18-expr-eval | 0.953 [0.863, 1.011] | 0.913 [0.851, 0.952] |
| 39-message-index | 0.804 [0.780, 0.825] | 0.913 [0.880, 0.946] |
| 40-cycle-audit | 0.672 [0.659, 0.715] | 0.523 [0.511, 0.553] |
| 41-stereo-meter | 0.827 [0.799, 0.841] | 0.542 [0.532, 0.551] |

Each entry is the median paired runtime ratio with the 11th and 23rd
ordered ratios in brackets. An interval entirely below 1 is a clear win
for that comparison, not a simultaneous confidence band across all 41.
Peak RSS is the process high-water mark, not compiler or system RAM.
The `/bin/true` floor was 540 KiB.
[Frozen workload notes](../../docs/research/phase-4-expansion.md).

## What changed in this run

Message Index went from **53.09 to 38.28 ms**. Peak RSS went from 14,540 to
14,668 KiB and the primed build from 338.06 to 323.63 ms. It was the only
program with a change in generated C. The previous and new compilers
recorded 40/41 and 41/41 runtime medians at or below Rust respectively
in this run. Shifts elsewhere are not new compiler wins.

Build the previous revision `2c9aa7bdac64af24f79ce1de4c12db214b25fc0a` in a
separate checkout called `before`, then run from this prepared checkout:

```sh
nice -n 10 target/release/scorecard --pin 8 --rounds 33 --build-rounds 3 \
  --seed 39873 --max-busy 5 --thorn base=../before/target/release/thorn \
  --thorn th=target/release/thorn --json scorecard.json --md scorecard.md
```

In the raw report `base` is the previous compiler, `th` the new compiler
(code and tests tree `392e84526673a37c9a9a3c3c0656d91b7eb3c9e5`), `rs` Rust and
`cpp` C++. Only compiler paths were made relative. Scorecard source
blob: `21e97c1756cef3069148a66b153bde17ad583e6b`.
