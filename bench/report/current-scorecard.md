# Thorn performance: the default 41 programs

Linux x86-64 AMD EPYC 9V74, GCC/G++ 14.2.0, rustc 1.92.0, December 16,
2026 UTC. The Thorn compiler from `16d2028a3c5f8da470f13dd520415a984649aaaf`
is byte-identical to the compiler used in the preceding 38-task holdout.
No change to the compiler, runtime, task inputs or algorithms. See the
[benchmark inventory](../README.md) for clean-checkout setup.
Scorecard source blob: `21e97c1756cef3069148a66b153bde17ad583e6b`. [Raw rounds](current-scorecard.json).

## All 41 together

Whole processes with stock release builds: default Thorn with GCC, C++17
G++ `-O2`, Rust 2021 `-C opt-level=3`. One warmup and 33 randomized
rounds per workload on CPU 8, seed 38831. **4,182/4,182 output checks
passed.** Build medians use three fresh executables with the runtime
already compiled; neither installation nor the first build is included.
The separately measured first Thorn build was 1041 ms.
Peak sampled background load was 0.33%.

| Baseline | Lower or tied runtime | Lower or tied peak RAM | Lower or tied primed build | Geomean time | Geomean RAM | Geomean build |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust | 38/41 | 32/41 | 15/41 | 0.738× | 0.706× | 1.112× |
| C++ | 36/41 | 31/41 | 41/41 | 0.599× | 0.645× | 0.464× |

Ratios are Thorn divided by the named baseline, with one equal weight per
workload. They are geometric means of ratios of per-program medians, not
a sum of milliseconds across programs. Lower is better. Runtime counts
are median comparisons. These are the repository's stock implementations
and stated toolchains, not a ranking of all possible programs.

Each cell below is **runtime ms / process peak RSS KiB / primed build ms**.

| Workload | Thorn | Rust | C++ |
| --- | ---: | ---: | ---: |
| 01-fizzbuzz | 1.93 / 572 / 67.28 | 2.15 / 1,420 / 175.44 | 2.91 / 2,628 / 365.96 |
| 02-primes | 8.51 / 5,376 / 122.50 | 19.12 / 5,768 / 142.18 | 20.83 / 2,176 / 318.49 |
| 03-reverse-words | 5.41 / 768 / 92.95 | 7.15 / 1,804 / 147.81 | 15.07 / 2,660 / 383.93 |
| 04-collatz | 8.16 / 4,480 / 72.51 | 9.55 / 4,744 / 126.89 | 7.99 / 5,504 / 289.06 |
| 05-palindromes | 2.37 / 768 / 115.99 | 4.96 / 1,548 / 137.53 | 6.47 / 1,792 / 264.20 |
| 06-rle | 3.69 / 768 / 161.05 | 7.05 / 1,932 / 136.25 | 5.01 / 2,176 / 287.40 |
| 07-anagrams | 5.62 / 4,204 / 180.53 | 5.86 / 3,168 / 239.66 | 10.97 / 3,840 / 937.27 |
| 08-brackets | 4.72 / 768 / 169.06 | 6.10 / 1,676 / 117.65 | 6.67 / 1,920 / 311.06 |
| 09-caesar | 1.58 / 1,280 / 173.73 | 7.24 / 1,552 / 131.69 | 6.51 / 2,652 / 278.26 |
| 10-base-convert | 3.77 / 768 / 108.16 | 4.30 / 1,164 / 170.22 | 5.23 / 1,920 / 284.21 |
| 11-spiral | 2.43 / 3,072 / 186.68 | 3.49 / 4,496 / 166.42 | 8.94 / 3,516 / 345.62 |
| 12-roman | 2.87 / 648 / 139.67 | 2.89 / 1,164 / 144.56 | 3.68 / 1,920 / 277.44 |
| 13-word-freq | 37.95 / 23,736 / 162.39 | 48.07 / 10,892 / 226.72 | 57.43 / 17,136 / 562.83 |
| 14-csv-report | 26.53 / 672 / 316.29 | 35.72 / 5,412 / 277.68 | 62.67 / 1,664 / 674.56 |
| 15-log-analyzer | 11.21 / 680 / 235.08 | 15.28 / 8,092 / 248.89 | 12.40 / 1,536 / 852.07 |
| 16-bank | 14.69 / 768 / 234.55 | 23.87 / 2,840 / 226.70 | 39.78 / 3,680 / 570.67 |
| 17-grades | 9.54 / 1,408 / 281.98 | 12.08 / 2,740 / 247.23 | 24.79 / 2,176 / 919.79 |
| 18-expr-eval | 6.53 / 768 / 412.87 | 6.83 / 1,168 / 186.71 | 6.85 / 2,176 / 463.83 |
| 19-life | 3.24 / 768 / 324.08 | 11.14 / 1,040 / 202.66 | 4.82 / 1,792 / 417.38 |
| 20-shortest-path | 95.53 / 13,804 / 373.46 | 111.28 / 8,848 / 162.08 | 136.81 / 8,352 / 510.84 |
| 21-text-wrap | 8.90 / 5,596 / 168.11 | 9.73 / 7,184 / 189.68 | 13.70 / 3,680 / 380.11 |
| 22-nbody | 8.34 / 748 / 253.01 | 8.86 / 1,056 / 176.92 | 14.67 / 1,664 / 334.42 |
| 23-vm | 62.34 / 752 / 299.90 | 87.11 / 1,048 / 227.64 | 96.14 / 1,664 / 845.82 |
| 24-json | 35.09 / 8,960 / 358.04 | 40.06 / 9,248 / 252.54 | 41.39 / 17,132 / 837.06 |
| 25-edit-distance | 30.16 / 1,024 / 229.40 | 47.10 / 1,296 / 170.78 | 71.08 / 1,792 / 366.60 |
| 26-kmeans | 24.50 / 5,504 / 277.64 | 34.01 / 5,796 / 192.04 | 52.31 / 6,512 / 420.01 |
| 27-orders | 38.49 / 7,680 / 426.57 | 39.25 / 7,224 / 521.97 | 55.89 / 9,452 / 1435.50 |
| 28-mst | 34.47 / 28,044 / 188.97 | 39.18 / 19,348 / 190.96 | 82.21 / 20,076 / 459.54 |
| 29-nqueens | 67.86 / 808 / 104.93 | 71.31 / 1,036 / 147.33 | 71.16 / 1,536 / 315.25 |
| 30-maze | 31.88 / 23,568 / 228.64 | 47.34 / 25,232 / 190.93 | 50.26 / 28,268 / 405.99 |
| 31-bigint | 56.49 / 824 / 302.37 | 69.53 / 1,044 / 229.39 | 69.99 / 1,792 / 477.41 |
| 32-lru | 63.44 / 16,896 / 343.36 | 79.26 / 17,044 / 243.94 | 83.89 / 18,028 / 533.44 |
| 33-topo | 55.58 / 14,924 / 280.71 | 59.83 / 15,036 / 213.82 | 84.26 / 17,264 / 696.24 |
| 34-matmul | 14.52 / 6,000 / 293.57 | 31.70 / 5,776 / 177.87 | 48.19 / 5,376 / 375.64 |
| 35-kmp | 25.30 / 2,560 / 211.36 | 93.34 / 1,932 / 136.80 | 89.27 / 2,660 / 355.20 |
| 36-knapsack | 23.42 / 1,408 / 182.09 | 49.39 / 1,676 / 149.00 | 23.17 / 2,304 / 280.10 |
| 37-trie | 7.78 / 4,480 / 271.96 | 9.01 / 10,380 / 148.13 | 20.65 / 16,496 / 372.35 |
| 38-primality | 51.14 / 4,480 / 126.68 | 52.53 / 4,744 / 136.19 | 65.26 / 1,664 / 256.51 |
| 39-message-index | 50.63 / 14,540 / 298.26 | 45.06 / 11,284 / 218.32 | 39.68 / 9,452 / 595.57 |
| 40-cycle-audit | 48.18 / 30,844 / 327.59 | 32.73 / 16,144 / 210.13 | 41.88 / 13,420 / 532.13 |
| 41-stereo-meter | 18.74 / 908 / 152.85 | 10.12 / 3,724 / 146.35 | 15.19 / 5,552 / 336.60 |

## Largest new gaps

All three new tasks took longer than both stock baselines. The median of
the 33 paired wall-time ratios is shown with order statistics 11 and 23.
These intervals describe each comparison separately, not a simultaneous
confidence band across 41 programs.

| Task | Paired Thorn / Rust | Paired Thorn / C++ |
| --- | ---: | ---: |
| 39-message-index | 1.124 [1.106, 1.136] | 1.283 [1.268, 1.314] |
| 40-cycle-audit | 1.469 [1.417, 1.569] | 1.137 [1.106, 1.211] |
| 41-stereo-meter | 1.843 [1.829, 1.864] | 1.234 [1.222, 1.245] |

Peak RSS is the child high-water mark, not compiler or system RAM. The
`/bin/true` floor was 572 KiB. Stereo Meter's lower memory follows
from line streaming in Thorn; Rust and C++ keep the input in memory.
See the [frozen workload notes](../../docs/research/phase-4-expansion.md).

## Continuity check, not the headline

All 191 SHA-256 checks matched the preceding 38-program holdout: the
compiler plus 190 original inputs, outputs and solution files. The larger
run uses the same timing method, builds, CPU and seed. Its additional
builds change RNG consumption and therefore the interleaving, so medians
need not repeat.

| Original 38 only | Prior median runtime wins/ties | New-run median runtime wins/ties | Prior geomean time | New-run geomean time |
| --- | ---: | ---: | ---: | ---: |
| vs Rust | 38/38 | 38/38 | 0.703× | 0.700× |
| vs C++ | 37/38 | 36/38 | 0.570× | 0.567× |
