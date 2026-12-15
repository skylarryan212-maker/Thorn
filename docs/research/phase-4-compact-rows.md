# Trie: borrow character scans and store only the columns in use

The unchanged [Trie program](../../bench/tasks-phase4/37-trie) went from
**13.103 to 7.980 ms** on this Linux/GCC host, versus **9.038 ms** for
the repository's optimized Rust version. Its median peak RSS fell from
**9,728 to 4,480 KiB**. The tradeoff is about **49 ms more per primed
program build**. On this input it takes about ten runs per build to pay
that back. This is not a one-build, one-run speedup.

## What changed

Both programs still insert 60,000 words into a flat trie, count prefixes
and stop a query at its first missing child. They still answer all 200,000
queries. The large input has 76,037 non-root nodes. Insertions touch only
columns a–h, but the queries use a–z. Neither the compiler nor the program
is given that fact. No benchmark source, fixture, flag or rule changed.

Two independent costs showed up. In exploratory generated-C controls,
borrowing just the words took 11.673 ms, just the queries 10.777 ms, and
both 9.920 ms, versus 12.460 ms before. RSS remained 9,728 KiB. The large
zero-initialized child table was still there. The final compiler does both:

- [Borrow a line](../../compiler/src/codegen/line_window.rs) only when an
  existing immutable line window feeds a single character loop that needs
  only `ord` values. Check the whole function for other uses, including
  bindings and captures. Keep the input alive and clip the line at CR/LF
  before decoding. An ASCII flag must be affirmative to skip decoding.
  Otherwise the ordinary bounded UTF-8 path and diagnostics apply.
  [The scanner](../../compiler/src/codegen/ordinal_lines.c) may inspect
  16 bytes for LF only if they all fit and SSE2 is enabled on GCC/Clang;
  the ordinary newline finder handles the rest. Only a fully consumed
  positive-length window with nonnegative bounds can seed the next cursor.
- [Recognize private integer tables](../../compiler/src/codegen/narrow.rs)
  initialized and extended by zero rows of a single literal width (16–1024)
  with a strided read. The list cannot escape. Indexed compound updates
  are excluded. [Physical rows](../../compiler/src/codegen/row_table.c)
  begin empty; writes grow the stored prefix geometrically, up to the full
  width. Growth moves rows from the end, even after widening to 64 bits.
  The logical length and checked flat index never change. A row hint may
  avoid division only after proving that the **actual** index falls within
  that row; a stale hint, crossing or negative index uses the ordinary
  checked fallback. Only an in-range, unstored column reads as zero.

The new paths exclude library output, non-hosted programs, no-allocation
programs and breakpoint builds. They use no file, variable or task names.

## Measurements

Baseline `858f6188427d464893d6b24b52d0afdd2d575c2d`; implementation and
tests before this report: tree `45bd2ebf45a2349a8f7579d1ac0abab2d88e3d4a`.
Linux x86-64, AMD EPYC 9V74, GCC 14.2 or Clang 19, stock `thorn build`,
Rust 1.92.0 (`--edition 2021 -C opt-level=3`). Each trial included startup
and I/O, with a native parent timing fork through wait4. Builds used CPUs
5–8 and timed programs CPU 8. After one warm-up, balanced shuffled
rotations compared before, the identical before executable again, after
and Rust. Values below are medians on the official large input, in ms.

| Block | Rounds | Before | After | Rust | After faster than Rust |
|---|---:|---:|---:|---:|---:|
| GCC focus | 64 | 13.103 | 7.980 | 9.038 | 61/64 |
| GCC full suite | 12 | 12.788 | 7.609 | 8.647 | 12/12 |
| GCC seven-arm repeat | 49 | 12.454 | 7.633 | 8.544 | 48/49 |
| Clang focus | 48 | 12.942 | 8.288 | 9.201 | 43/48 |

Median paired after/Rust ratios were **0.8760** on GCC (95% interval
0.8636–0.8934) and **0.8900** on Clang (0.8829–0.9109) in the focus
runs. The two baseline arms gave 0.9874 (0.9731–1.0169) and 1.0212
(0.9974–1.0468). Intervals are descriptive paired bootstrap estimates
(3,000 resamples), not corrected for selection. Clang peak RSS was
9,856 → 4,608 KiB; Rust measured 10,380 KiB in both blocks.

With independent primed runtime caches and the executable cache cleared
before every build, GCC median build time rose from 221.94 to 271.36 ms
(12 rounds); Clang went from 278.40 to 327.09 ms (9 rounds).
With a fresh cache each time, six balanced GCC builds gave medians
1,142.88 → 1,134.79 ms; the duplicate baseline was 1,094.97 ms.
There is too much variation here to claim a cold build improvement.
These are builds of the program, not of the compiler itself.

## How much of this generalizes?

The official Rust source splits ASCII whitespace and iterates bytes, while
Thorn uses line windows and character ordinals. The official fixture is
ASCII with one entry per line after the header. In a separate 39-round
control block all 13 variants matched all three official outputs exactly.
Thorn took 7.627 ms (Clang 7.776, forced portable scanner 8.301), vs
Rust 8.594 ms (native CPU 8.613) and C++ 20.215 ms. Keeping Rust's flat
26-wide vectors and narrowing its counts to 32 bits took 8.460 ms, using
line splitting instead 11.238 ms, and using a byte LF split 8.169 ms.
The GCC candidate beat each of these flat Rust controls in 39/39 rounds.
The seven-arm repeat also compared equivalent line and character iteration:
Rust `lines()` plus `chars()` took 11.452 ms, the flat byte LF version
8.077 ms, and explicitly packed Rust with whitespace splitting 6.736 ms.
Thorn won 47/49, 45/49 and **0/49** respectively against these controls.

**A manually optimized Rust layout can still win.** Explicitly growing
the physical row width in the Rust source took 6.757 ms with whitespace
splitting, 6.374 ms with LF byte splitting and 9.366 ms with `lines()`.
That is not the source used in the scorecard. This change lets ordinary
Thorn source benefit without writing a custom container.

Four further same-size randomized controls varied the alphabet and query
mix (15 rounds each). All improved vs the previous compiler.
Rust led on **three of four**; the a–i paired interval spanned a tie.
Full-width workloads do not get the memory saving.

| Alphabet | Before ms | After ms | Rust ms |
|---|---:|---:|---:|
| a–z | 18.104 | 15.700 | 13.188 |
| s–z | 13.998 | 10.857 | 9.523 |
| a–i | 13.624 | 9.408 | 9.678 |
| a–c | 9.069 | 6.034 | 5.306 |

## Regression checks

- All 2,280 full-suite comparisons passed, allowing trailing whitespace
  (38 programs × 4 labels × two small cases, a large warm-up and 12 timed
  runs). The other 37 emitted programs were unchanged in both v0 and v1,
  as were their GCC loadable images (`objcopy -R .note.gnu.build-id -O binary`).
  On those 37 the after/before geometric means of per-program medians
  were 1.00007 for time, 1.00001 for RSS and 0.99020 for primed builds.
  Rechecked the seven non-Trie build ratios above 1.03 with 12 extra
  builds and 16 timings per program. Primed build geometric ratio 1.00153;
  JSON's paired build estimate remained 1.0306 (0.9691–1.0996), but the
  identical baseline repeat was 1.0361 (0.9501–1.0975). No other material
  regression confirmed; small effects cannot be ruled out.
- The 12-round screen went from 25 to 26 of 38 faster than Rust by
  separate runtime medians, 24 to 25 by the median of paired ratios, and
  22 to 23 by requiring the paired interval to lie entirely below 1
  (4,000 resamples). No claim of 26 repeatable wins: four after/Rust
  intervals straddled 1. In 24 additional rounds on unchanged programs,
  Spiral won 24/24 against Rust, N-body 24/24 and Stack Machine 22/24.
- Format, strict Clippy and 209 workspace tests passed, as did GCC golden
  runs with address + undefined behavior sanitizers and with undefined
  behavior sanitization alone, each including float cast overflow.
- Both language modes matched the old compiler for 286 cases each across
  ordinary, forced portable, debug allocator and sanitized builds: 2,288
  exact comparisons of stdout, stderr and exit status. Cases included
  widths 16, 19, 31 and 1,024, 64-bit expansion, negative and stale row
  guesses, out-of-range accesses, overflow, CRLF, NUL, Unicode, malformed
  bytes and short-circuiting. An independent array or prefix-count
  oracle also checked 142 successful inputs in each mode.
- The experimental compiler reproduced identical C and executable hashes
  across three bootstrap stages. Stage 2 passed the five new fixtures and
  all three Trie inputs in both modes. This was targeted Linux verification,
  not a new full bootstrap, Windows or macOS run.

## Reproduce

Use the [same setup](phase-4-private-stacks.md#reproduce-with-the-repository-scorecard)
with the baseline above and this change in two separate directories. The
large input SHA-256 is `c35f60234ddde71079ee7c639a6d91c4797625e30125996926a5ecfbef0ab46f`.

```sh
compare -t 37 --rounds 64 --build-rounds 12 --seed 188142 --json focus.json
compare --rounds 12 --build-rounds 3 --seed 188105 --json suite.json
THORN_CC=clang compare -t 37 --rounds 48 --build-rounds 9 --seed 188142 --json clang.json
```

Those commands independently check the effect, not the exact schedule.
For the paired protocol use the linked cyclic rotations. For the controls
copy `sol.rs` outside the suite; leave all counts and early exits intact.
For 32-bit counts use `Vec<u32>` and widen the query result back to
`u64`. For lines split the first row separately into n and q, then read
one row per entry via `lines()` or split bytes on LF. For the manual layout
start with pitch zero, grow it on a new insertion column to the next power
of two capped at 26, relocate existing keys from the back and zero the
new tail in each row. Return zero for unrepresented query columns.
