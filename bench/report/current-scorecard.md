# Thorn performance: the default 41 programs

Linux x86-64 AMD EPYC 9V74, GCC/G++ 14.2.0, rustc 1.92.0, December 16,
2026 UTC. The compiler now recognizes [indexed decimal rows and private
bucket appends](../../docs/research/phase-4-cycle-audit.md). The runner,
all 41 programs and their inputs are unchanged. The earlier
[39/41 result vs Rust](https://github.com/skylarryan212-maker/Thorn/blob/8bc338803d91e32d18b53cadda9f82f40f524862/bench/report/current-scorecard.md)
is a separate run. [Inventory and setup](../README.md) · [Raw rounds](current-scorecard.json).

## All 41 together

Whole processes with stock release builds: default Thorn with GCC, C++17
G++ `-O2`, Rust 2021 `-C opt-level=3`. One warmup and 33 randomized
rounds per workload on CPU 8, seed 40873. **5,576/5,576 output checks
passed**, including both Thorn builds. Build medians use three fresh
executables with the runtime already compiled, not installation or the
first build. The first program build with empty Thorn caches took
1,074 ms. Peak sampled background load was 0.33%.

| Baseline | Lower or tied runtime | Lower or tied peak RAM | Lower or tied primed build | Geomean time | Geomean RAM | Geomean build |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust | 40/41 | 33/41 | 14/41 | 0.714× | 0.699× | 1.114× |
| C++ | 38/41 | 31/41 | 41/41 | 0.579× | 0.639× | 0.454× |

Ratios are Thorn divided by the named baseline, with one equal weight per
workload. They are geometric means of ratios of per-program medians, not
a sum of milliseconds across programs. Lower is better. Runtime counts
compare medians. Versus stock Rust, 39 wins are clear in the paired
screen below. Message Index still takes longer. The Roman numerals test was too close to call.
This compares the repository implementations and stated toolchains,
not languages in general. Alternative representations can change the result.

Each cell is **runtime ms / peak process RSS KiB / primed build ms**.

| Workload | Thorn | Rust | C++ |
| --- | ---: | ---: | ---: |
| 01-fizzbuzz | 2.08 / 512 / 63.38 | 2.25 / 1,420 / 176.89 | 3.28 / 2,632 / 376.82 |
| 02-primes | 9.24 / 5,376 / 126.71 | 19.83 / 5,768 / 158.13 | 22.19 / 2,176 / 347.06 |
| 03-reverse-words | 5.80 / 768 / 97.50 | 8.10 / 1,804 / 157.78 | 15.77 / 2,660 / 430.17 |
| 04-collatz | 8.69 / 4,480 / 75.05 | 10.28 / 4,744 / 133.89 | 8.59 / 5,504 / 381.50 |
| 05-palindromes | 2.61 / 768 / 119.56 | 5.27 / 1,548 / 142.64 | 7.07 / 1,792 / 307.56 |
| 06-rle | 3.98 / 768 / 178.86 | 7.66 / 1,932 / 140.34 | 5.47 / 2,176 / 331.24 |
| 07-anagrams | 6.31 / 4,208 / 199.95 | 6.54 / 3,172 / 264.49 | 12.14 / 3,840 / 963.16 |
| 08-brackets | 5.15 / 768 / 181.56 | 6.53 / 1,676 / 133.07 | 7.12 / 1,920 / 319.31 |
| 09-caesar | 1.79 / 1,280 / 180.91 | 7.83 / 1,552 / 159.23 | 6.70 / 2,652 / 317.74 |
| 10-base-convert | 4.03 / 768 / 115.23 | 4.44 / 1,164 / 183.80 | 5.70 / 1,920 / 335.62 |
| 11-spiral | 2.88 / 3,072 / 183.53 | 4.19 / 4,496 / 186.37 | 9.39 / 3,512 / 424.59 |
| 12-roman | 2.88 / 664 / 142.51 | 2.96 / 1,164 / 148.50 | 3.80 / 1,920 / 284.82 |
| 13-word-freq | 36.84 / 23,740 / 176.42 | 45.45 / 10,896 / 229.66 | 53.46 / 17,136 / 713.31 |
| 14-csv-report | 28.66 / 696 / 320.75 | 38.05 / 5,412 / 304.34 | 62.61 / 1,664 / 700.00 |
| 15-log-analyzer | 13.03 / 704 / 256.30 | 17.45 / 8,220 / 264.07 | 14.33 / 1,536 / 912.86 |
| 16-bank | 16.23 / 768 / 275.76 | 25.88 / 2,840 / 255.17 | 41.53 / 3,680 / 598.59 |
| 17-grades | 9.56 / 1,408 / 327.21 | 11.71 / 2,740 / 286.17 | 25.16 / 2,176 / 998.38 |
| 18-expr-eval | 7.00 / 768 / 402.62 | 7.46 / 1,168 / 226.12 | 7.44 / 2,176 / 519.80 |
| 19-life | 3.52 / 768 / 304.52 | 11.84 / 1,040 / 212.53 | 5.23 / 1,792 / 475.18 |
| 20-shortest-path | 108.33 / 13,804 / 369.93 | 131.99 / 8,848 / 154.99 | 173.17 / 8,352 / 534.14 |
| 21-text-wrap | 9.65 / 5,600 / 162.16 | 10.83 / 7,184 / 203.56 | 14.53 / 3,680 / 417.37 |
| 22-nbody | 8.65 / 780 / 269.62 | 9.97 / 1,056 / 196.76 | 15.35 / 1,664 / 429.07 |
| 23-vm | 66.64 / 792 / 331.79 | 71.46 / 1,048 / 289.10 | 107.69 / 1,664 / 1059.48 |
| 24-json | 40.48 / 8,960 / 361.00 | 44.75 / 9,248 / 289.99 | 48.31 / 17,136 / 881.80 |
| 25-edit-distance | 34.24 / 1,024 / 274.19 | 51.36 / 1,296 / 162.75 | 77.11 / 1,792 / 420.73 |
| 26-kmeans | 25.00 / 5,504 / 281.70 | 34.24 / 5,796 / 199.07 | 53.48 / 6,512 / 400.90 |
| 27-orders | 41.94 / 7,680 / 504.99 | 43.21 / 7,220 / 522.83 | 59.14 / 9,452 / 1371.17 |
| 28-mst | 38.14 / 28,044 / 189.24 | 42.44 / 19,348 / 186.11 | 88.06 / 20,076 / 441.24 |
| 29-nqueens | 72.32 / 856 / 100.01 | 74.93 / 1,036 / 136.72 | 77.14 / 1,536 / 293.40 |
| 30-maze | 32.62 / 23,568 / 266.75 | 50.50 / 25,232 / 180.27 | 52.45 / 28,272 / 447.33 |
| 31-bigint | 59.25 / 876 / 281.80 | 75.82 / 1,044 / 236.51 | 75.71 / 1,792 / 520.34 |
| 32-lru | 68.61 / 16,896 / 350.45 | 85.16 / 17,044 / 233.24 | 90.18 / 18,032 / 555.17 |
| 33-topo | 52.62 / 14,920 / 289.67 | 59.30 / 15,036 / 209.59 | 83.31 / 17,260 / 651.65 |
| 34-matmul | 14.98 / 6,000 / 284.24 | 33.86 / 5,776 / 172.56 | 48.76 / 5,376 / 404.00 |
| 35-kmp | 25.70 / 2,560 / 239.33 | 107.43 / 1,932 / 152.39 | 91.04 / 2,656 / 351.18 |
| 36-knapsack | 24.55 / 1,408 / 174.51 | 51.35 / 1,676 / 147.06 | 24.48 / 2,304 / 308.18 |
| 37-trie | 8.25 / 4,480 / 280.61 | 9.52 / 10,380 / 155.74 | 21.97 / 16,500 / 413.44 |
| 38-primality | 51.95 / 4,480 / 182.45 | 54.08 / 4,748 / 141.09 | 68.05 / 1,664 / 267.72 |
| 39-message-index | 54.60 / 14,540 / 309.38 | 47.79 / 11,284 / 240.89 | 42.02 / 9,452 / 614.98 |
| 40-cycle-audit | 23.84 / 15,376 / 408.27 | 34.19 / 16,144 / 230.50 | 44.10 / 13,424 / 528.92 |
| 41-stereo-meter | 8.24 / 976 / 199.69 | 10.13 / 3,724 / 163.79 | 15.37 / 5,548 / 379.43 |

## The three newest programs

| Task | Paired Thorn / Rust | Paired Thorn / C++ |
| --- | ---: | ---: |
| 39-message-index | 1.128 [1.119, 1.154] | 1.273 [1.246, 1.318] |
| 40-cycle-audit | 0.685 [0.675, 0.713] | 0.528 [0.521, 0.545] |
| 41-stereo-meter | 0.820 [0.814, 0.830] | 0.538 [0.534, 0.550] |

For each pair, divide times within a round, then take the median and
order statistics 11 and 23 of the 33 ratios. An interval entirely below
1 is a clear win in that comparison, not a simultaneous confidence band
across the suite. Peak RSS is the child high-water mark, not compiler or
system RAM. The `/bin/true` floor was 448 KiB. Stereo Meter streams its
input in both Thorn versions; repository Rust and C++ keep it in memory.
See the [frozen workload notes](../../docs/research/phase-4-expansion.md).

## What changed in this run

Cycle Audit went from 47.19 to 23.84 ms; peak RSS fell from 30,848 to
15,376 KiB and the primed build rose from 369.93 to 408.27 ms. It was
the only program with a change in generated C. The stock Rust comparison
moved from 39/41 to 40/41 within this run. All rows, including losses,
remain in the score. Shifts on other programs are not new compiler wins.

For the paired comparison, build the previous revision
`8bc338803d91e32d18b53cadda9f82f40f524862` in a separate checkout
called `before`, then run the prepared scorecard from this checkout:

```sh
nice -n 10 target/release/scorecard --pin 8 --rounds 33 --build-rounds 3 \
  --seed 40873 --max-busy 5 --thorn base=../before/target/release/thorn \
  --thorn th=target/release/thorn --json scorecard.json --md scorecard.md
```

The raw report uses `base` for that earlier compiler, `th` for the current
one (code and tests tree `475edd598cb4b512abcfc3f95d568f3decec79e3`),
`rs` for Rust and `cpp` for C++. Only compiler paths were made relative.
Scorecard source blob: `21e97c1756cef3069148a66b153bde17ad583e6b`.
