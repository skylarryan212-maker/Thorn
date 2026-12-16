# Thorn performance: the default 41 programs

Linux x86-64 AMD EPYC 9V74, GCC/G++ 14.2.0, rustc 1.92.0, December 16,
2026 UTC. The compiler now recognizes [streamed decimal rows and circular
integer products](../../docs/research/phase-4-stereo-meter.md). The runner,
all 41 programs and their inputs are unchanged. The earlier
[38/41 result vs Rust](https://github.com/skylarryan212-maker/Thorn/blob/a69964ceea3dabdbeed7951e719955a6ef929c0a/bench/report/current-scorecard.md)
is a separate run. [Inventory and setup](../README.md) · [Raw rounds](current-scorecard.json).

## All 41 together

Whole processes with stock release builds: default Thorn with GCC, C++17
G++ `-O2`, Rust 2021 `-C opt-level=3`. One warmup and 33 randomized
rounds per workload on CPU 8, seed 38831. **5,576/5,576 output checks
passed**, including both Thorn builds. Build medians use three fresh
executables with the runtime already compiled, not installation or the
first build. The first build of the new compiler's first program took
1,085 ms. Peak sampled background load was 0.33%.

| Baseline | Lower or tied runtime | Lower or tied peak RAM | Lower or tied primed build | Geomean time | Geomean RAM | Geomean build |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust | 39/41 | 32/41 | 15/41 | 0.722× | 0.715× | 1.087× |
| C++ | 38/41 | 31/41 | 41/41 | 0.590× | 0.654× | 0.453× |

Ratios are Thorn divided by the named baseline, with one equal weight per
workload. They are geometric means of ratios of per-program medians, not
a sum of milliseconds across programs. Lower is better. Runtime counts
compare medians. Versus stock Rust, 38 wins are clear in the paired
screen below, Roman numerals is close, and Message Index and Cycle Audit
still take longer. A hand-tuned Rust control still beats Thorn on Stereo
Meter. This is a comparison of the repository implementations and stated
toolchains, not a ranking of languages.

Each cell is **runtime ms / peak process RSS KiB / primed build ms**.

| Workload | Thorn | Rust | C++ |
| --- | ---: | ---: | ---: |
| 01-fizzbuzz | 2.05 / 556 / 65.01 | 2.18 / 1,420 / 170.64 | 3.09 / 2,632 / 424.11 |
| 02-primes | 8.72 / 5,376 / 116.02 | 19.76 / 5,768 / 158.31 | 21.36 / 2,176 / 285.23 |
| 03-reverse-words | 5.80 / 768 / 102.07 | 7.55 / 1,804 / 159.07 | 15.65 / 2,656 / 443.76 |
| 04-collatz | 8.95 / 4,480 / 78.01 | 10.45 / 4,744 / 143.33 | 9.08 / 5,504 / 332.44 |
| 05-palindromes | 2.50 / 768 / 126.39 | 5.16 / 1,548 / 162.27 | 6.89 / 1,792 / 290.18 |
| 06-rle | 3.91 / 768 / 181.38 | 7.34 / 1,932 / 171.46 | 5.22 / 2,176 / 301.61 |
| 07-anagrams | 5.93 / 4,204 / 204.70 | 6.28 / 3,168 / 352.92 | 11.76 / 3,840 / 1001.57 |
| 08-brackets | 4.99 / 768 / 180.34 | 6.39 / 1,676 / 135.89 | 6.94 / 1,920 / 331.43 |
| 09-caesar | 1.63 / 1,280 / 183.67 | 7.45 / 1,552 / 149.02 | 6.31 / 2,656 / 278.73 |
| 10-base-convert | 3.87 / 768 / 113.76 | 4.41 / 1,164 / 185.80 | 5.30 / 1,920 / 352.61 |
| 11-spiral | 2.40 / 3,072 / 193.70 | 3.57 / 4,496 / 204.30 | 9.01 / 3,516 / 392.53 |
| 12-roman | 2.93 / 688 / 144.51 | 2.94 / 1,164 / 150.04 | 3.93 / 1,920 / 282.48 |
| 13-word-freq | 36.74 / 23,740 / 159.00 | 46.40 / 10,896 / 228.72 | 53.90 / 17,136 / 599.81 |
| 14-csv-report | 27.44 / 720 / 339.03 | 37.75 / 5,412 / 279.30 | 63.20 / 1,664 / 680.53 |
| 15-log-analyzer | 11.41 / 728 / 252.17 | 15.40 / 8,216 / 259.77 | 12.69 / 1,536 / 889.80 |
| 16-bank | 14.92 / 768 / 254.56 | 25.05 / 2,840 / 238.48 | 39.85 / 3,684 / 576.34 |
| 17-grades | 9.32 / 1,408 / 295.09 | 11.69 / 2,740 / 263.88 | 24.84 / 2,176 / 873.87 |
| 18-expr-eval | 6.86 / 768 / 401.67 | 7.16 / 1,168 / 181.65 | 7.18 / 2,176 / 506.29 |
| 19-life | 3.23 / 768 / 320.69 | 11.37 / 1,040 / 207.49 | 4.70 / 1,792 / 397.55 |
| 20-shortest-path | 88.46 / 13,804 / 391.83 | 103.91 / 8,848 / 167.13 | 131.13 / 8,348 / 556.82 |
| 21-text-wrap | 8.98 / 5,596 / 173.68 | 9.50 / 7,184 / 170.24 | 13.41 / 3,676 / 420.23 |
| 22-nbody | 8.29 / 800 / 265.40 | 9.32 / 1,056 / 196.16 | 14.28 / 1,664 / 350.78 |
| 23-vm | 63.67 / 808 / 318.65 | 89.15 / 1,048 / 241.38 | 98.38 / 1,664 / 945.22 |
| 24-json | 36.23 / 8,960 / 440.87 | 40.49 / 9,248 / 367.76 | 41.84 / 17,136 / 1037.04 |
| 25-edit-distance | 30.44 / 1,024 / 233.17 | 47.73 / 1,296 / 214.51 | 72.39 / 1,792 / 431.95 |
| 26-kmeans | 25.70 / 5,504 / 332.20 | 33.65 / 5,796 / 179.39 | 51.35 / 6,512 / 431.69 |
| 27-orders | 39.90 / 7,680 / 453.07 | 42.51 / 7,220 / 479.46 | 57.79 / 9,452 / 1436.39 |
| 28-mst | 36.99 / 28,040 / 192.74 | 41.33 / 19,348 / 195.67 | 84.98 / 20,080 / 486.80 |
| 29-nqueens | 68.96 / 876 / 103.23 | 72.92 / 1,036 / 136.89 | 71.97 / 1,536 / 301.87 |
| 30-maze | 32.48 / 23,568 / 217.32 | 48.24 / 25,232 / 168.36 | 50.47 / 28,272 / 491.68 |
| 31-bigint | 56.48 / 892 / 322.13 | 70.05 / 1,044 / 234.80 | 70.39 / 1,792 / 560.19 |
| 32-lru | 66.25 / 16,896 / 362.49 | 83.23 / 17,044 / 259.43 | 86.90 / 18,028 / 575.58 |
| 33-topo | 49.03 / 14,924 / 294.80 | 53.76 / 15,040 / 247.00 | 75.23 / 17,264 / 820.32 |
| 34-matmul | 14.38 / 6,000 / 286.11 | 31.86 / 5,776 / 191.27 | 48.22 / 5,376 / 410.89 |
| 35-kmp | 25.50 / 2,560 / 229.23 | 93.26 / 1,932 / 153.32 | 90.38 / 2,660 / 366.37 |
| 36-knapsack | 25.72 / 1,408 / 179.57 | 54.81 / 1,676 / 152.13 | 25.42 / 2,304 / 282.76 |
| 37-trie | 8.61 / 4,480 / 281.93 | 9.99 / 10,380 / 185.36 | 22.95 / 16,496 / 449.24 |
| 38-primality | 52.98 / 4,480 / 138.37 | 54.12 / 4,744 / 141.92 | 68.22 / 1,664 / 279.43 |
| 39-message-index | 51.89 / 14,540 / 306.77 | 47.23 / 11,284 / 254.35 | 40.76 / 9,456 / 553.96 |
| 40-cycle-audit | 47.17 / 30,848 / 378.41 | 34.26 / 16,144 / 232.30 | 42.90 / 13,424 / 643.76 |
| 41-stereo-meter | 8.54 / 988 / 199.95 | 10.35 / 3,724 / 154.88 | 15.56 / 5,552 / 414.79 |

## The three newest programs

| Task | Paired Thorn / Rust | Paired Thorn / C++ |
| --- | ---: | ---: |
| 39-message-index | 1.105 [1.090, 1.121] | 1.275 [1.260, 1.301] |
| 40-cycle-audit | 1.402 [1.358, 1.473] | 1.100 [1.057, 1.145] |
| 41-stereo-meter | 0.820 [0.807, 0.834] | 0.546 [0.540, 0.560] |

For each pair, divide times within a round, then take the median and
order statistics 11 and 23 of the 33 ratios. An interval entirely below
1 is a clear win in that comparison, not a simultaneous confidence band
across the suite. Peak RSS is the child high-water mark, not compiler or
system RAM. The `/bin/true` floor was 552 KiB. Stereo Meter streams its
input in both Thorn versions; repository Rust and C++ keep it in memory.
See the [frozen workload notes](../../docs/research/phase-4-expansion.md).

## What changed in this run

Stereo Meter went from 19.03 to 8.54 ms; peak RSS stayed at 988 KiB and
the primed build rose from 166.58 to 199.95 ms. It was the only program
with a change in generated C. Other shifts in median counts on close
programs are not new compiler wins. The stock Rust comparison moved
from 38/41 to 39/41 within this run. All rows, including the two losses,
remain in the score.

For the paired comparison, build the previous revision
`a69964ceea3dabdbeed7951e719955a6ef929c0a` in a separate checkout
called `before`, then run the prepared scorecard from this checkout:

```sh
nice -n 10 target/release/scorecard --pin 8 --rounds 33 --build-rounds 3 \
  --seed 38831 --max-busy 5 --thorn base=../before/target/release/thorn \
  --thorn th=target/release/thorn --json scorecard.json --md scorecard.md
```

The raw report uses `base` for that earlier compiler, `th` for the current
one (code and tests tree `155b8cc21e4ebd992cebb8c4bb0d83f14d584829`),
`rs` for Rust and `cpp` for C++. Only compiler paths were made relative.
Scorecard source blob: `21e97c1756cef3069148a66b153bde17ad583e6b`.
