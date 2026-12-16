# Borrowing split words during guarded map appends

Phase 4 [#38](https://github.com/skylarryan212-maker/Thorn/issues/38). Baseline:
[#156](https://github.com/skylarryan212-maker/Thorn/pull/156),
`2c9aa7bdac64af24f79ce1de4c12db214b25fc0a`. Code and tests tree:
`392e84526673a37c9a9a3c3c0656d91b7eb3c9e5`.

**[Message Index](../../bench/tasks-extended/39-message-index) fell
from 53.09 to 38.28 ms (27.9% less elapsed time)** in the Linux/GCC
[full run](../../bench/report/current-scorecard.md). Stock Rust took
47.00 ms; stock G++ took 42.03 ms. Thorn still used more memory and
built more slowly than Rust on this program. No benchmark source, flag,
input, language rule or runner changed.

## Where the time went

All three programs read the whole file, reject records that do not have
exactly one bar and a valid tag (`I`, `W` or `E`), and maintain a list of increasing
document IDs per word. A repeated word is counted every time but adds
its document only once. Each query intersects two lists with two cursors.
A word here is a sequence of exact UTF-8 bytes, **not** a normalized
word or a grapheme. Case, combining marks and emoji remain significant.
The input contract allows space, tab and U+3000 as separators in records.
Thorn's source replaces U+3000 before its ordinary whitespace split;
the ordinary split also recognizes other ASCII whitespace outside that
contract. Rust validates UTF-8 on input, uses borrowed string slices and
a randomized hash table. C++ uses string views, 32-bit IDs and no separate
UTF-8 validation. Thorn and Rust use 64-bit IDs here. These are not
identical low-level operations.

On the large fixture, **58,644 of 60,000** records were accepted. An
independent count rejected 813 by bar count first and 543 by tag.
There were 467,135 word occurrences, 4,096 distinct keys, 440,866
postings, 26,269 repeated same-document occurrences and 256 queries.
The longest list had 9,010 IDs. Instrumented builds of both Thorn
versions, Rust, C++ and the five non-native controls below agreed with a
separate Python oracle on all three fixtures. It checked:

- Every accepted record number and every token in order. SHA-256 of the
  large trace (LF-terminated `+ID` and `>word` records):
  `c1d1b733b281b542238220d0fa95bf246e7806b10ee47637e27ac06461966bba`.
- Every posting in order, with key rows sorted for comparison across
  languages. SHA-256 of the large table (tab-separated key and decimal
  IDs, LF between rows, no trailing LF):
  `2aad05f2a5be042cec19427aeed5a0c4e3a8779648da1c127b7550798f4ccc0e`.
  Thorn's unsorted insertion order was checked separately.
- All output bytes, using set intersections as an independent check.
  Large output SHA-256:
  `a26606a07a27d6df08d258bf8d42df35374326c7f364ded15ed0993f1b8846dd`.

In a separate 25-round diagnostic on CPU 8, the old GCC program spent
44.75 ms ingesting records and building the index, against about 6.1 ms
reading and forming lines and 3.4 ms answering queries. Stock Rust
spent 33.55 ms in the ingestion loop, 10.33 ms reading and validating
input, and 3.39 ms on queries. These are separately timed segments, not
a breakdown of the scorecard medians. Private generated-C experiments
on that input took 55.02 ms in the control, 51.65 with just one lookup
on hits, 41.21 also borrowing words, and 37.95 also scanning replacement
boundaries without building the intermediate string. None of those
experimental binaries entered the scorecard.

## What changed

The [compiler](../../compiler/src/codegen/word_entry.rs) recognizes
a guarded append of an integer literal or local to a list in a local
string-keyed map. The loop word can occur only as the exact key of
the membership test, optional read-only condition and first append.
The guard first tests for absence. The word cannot escape, be rebound,
be captured or be observed elsewhere. Unsupported cases keep ordinary
lowering; no special word, delimiter, record format or count is assumed.
This uses the existing private-string gate. It stays off for C exports,
RV64IM, breakpoints, the separate word-list layout, worker built-ins
and programs with no-allocation functions.

1. Hold the split source for the whole loop. When an immediately
   preceding replacement changes a nonempty literal to one ASCII
   whitespace byte, find successive non-overlapping matches as hard
   boundaries for the normal whitespace scanner. Test the match before
   skipping whitespace, even for patterns beginning with a space.
   Otherwise evaluate the original split operand unchanged.
2. Run preceding statements before probing. Hash each nonempty span
   with the normal hash, skip deleted buckets and compare length and all
   bytes. On a hit, evaluate the original checked condition on that
   entry. A missing key still short-circuits the condition; a present
   empty list still traps if indexed out of range.
3. Reuse the slot only on a hit in an unshared map. A miss or a shared
   write materializes the key and calls the normal insertion path,
   including copy-on-write and resizing. The ordinary list push handles
   shared lists. Do not reuse the slot after writing. Loop counters,
   early exits and query arithmetic retain their checks.

With this input, the old generated loop did a membership test for
467,135 occurrences, a map read for 463,039 hits, and a slot lookup
for 440,866 pushes. The new loop does one span probe per occurrence
plus the ordinary lookup for 4,096 insertions. These count source-level
lookups, not individual collision steps or machine instructions.

## Timings and controls

Linux x86-64 AMD EPYC 9V74, GCC/G++ 14.2.0, Clang 19.1.7 and
rustc 1.92.0. One warmup, fresh processes, randomized order per round
with file-backed stdin. Medians in ms. Paired ratios divide Thorn by
the named reference within a round. Brackets use a nonparametric
95% interval for the paired median (11th–23rd ordered values for 33 rounds;
20th–36th for 55). These are individual comparisons, not a simultaneous
confidence claim. The scorecard initializes its generator with `seed | 1`,
so 39874 and 39875 produce the same shuffle schedule for the two
focused runs. The full run and the two rechecks use different task sets.

| CPU, compiler, seed | Rounds | Before | After | Rust | C++ | After / Rust | Wins vs Rust | Wins vs C++ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8, GCC, 39873 | 33 | 53.09 | 38.28 | 47.00 | 42.03 | 0.804 [0.780, 0.825] | 32 | 30 |
| 7, GCC, 39874 | 55 | 54.18 | 38.93 | 47.90 | 41.86 | 0.807 [0.786, 0.818] | 51 | 46 |
| 6, Clang, 39875 | 55 | 53.76 | 38.50 | 46.74 | 47.39 | 0.814 [0.796, 0.831] | 54 | 53 |

The stock C++ column uses G++ for the GCC rows and Clang++ for Clang.
To reproduce either focused stock comparison, use the
[full command](../../bench/report/current-scorecard.md#what-changed-in-this-run)
with `--task 39`, `--rounds 55`, `--build-rounds 7` and the listed CPU
and seed. Set `THORN_CC=clang CXX=clang++` for Clang. The private controls
change the randomized order, so this does not replay the exact sequence.
The full run used the stock suite only. Focused runs also included
private controls with identical fixture answers, excluded from the
official totals:

- Rust **input** locks stdin, reads to a byte vector and validates it
  with `String::from_utf8`. **Scanner** also uses a safe byte loop to
  find the delimiters, slicing UTF-8 text only at scalar boundaries.
  **Hash** additionally replaces the randomized default hasher with
  a deterministic FNV-style byte mix. It is a comparison point, not a
  general recommendation for untrusted keys.
- G++ **buffer** reads in 64 KiB blocks rather than via stream
  iterators. **Wide** also uses 64-bit posting IDs.
- Native controls keep the repository programs, adding `-march=native`
  to GCC/Clang and G++ or `-C target-cpu=native` to Rust.

| CPU | Rust input | Rust scanner | Rust hash | G++ buffer | G++ wide | Thorn native | Rust native | G++ native |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 7 | 48.18 | 45.80 | 41.36 | 37.60 | 40.02 | 38.71 | 48.81 | 41.77 |
| 6 | 47.28 | 46.14 | 40.20 | 37.42 | 40.09 | 38.65 | 48.32 | 40.93 |

Both builds beat the three Rust controls in these runs, including
the version with the cheaper hash. **Buffered G++ with 32-bit IDs
was faster than Thorn** on both cores. With the 64-bit list it was
slower. Merely changing input handling or element width can flip
the ranking; this does not establish a general language advantage.

## Costs

| CPU | Thorn RSS before → after (KiB) | Primed build before → after (ms) | Rust RSS / build | C++ RSS / build |
| --- | ---: | ---: | ---: | ---: |
| 8 | 14,540 → 14,668 | 338.06 → 323.63 | 11,284 / 248.07 | 9,456 / 557.92 |
| 7 | 14,540 → 14,664 | 319.55 → 313.16 | 11,284 / 263.53 | 9,456 / 618.11 |
| 6 | 14,680 → 14,808 | 412.82 → 374.85 | 11,284 / 237.96 | 9,456 / 624.87 |

The full run used three primed builds, the focused runs seven. On CPU 8,
the process high-water mark increased **128 KiB (0.9%)**. This is not a
memory win. A separate instrumented build with Thorn's debug allocator
counted 781,791 → 164,393 allocation events through index construction
(including growing blocks), but identical maximum live payload of
16,053,205 bytes. Both ordinary instrumented builds drew 128 small-block
chunks. Live payload and process RSS measure different things.
GNU `size` text bytes fell from 27,155 to 25,348 with GCC and from
26,886 to 24,947 with Clang.

Do not assume builds got faster. In 14 more paired GCC builds with
the runtime primed (CPU 7, seed 39880), medians were 391.32 → 395.18 ms
and the paired ratio was 1.014× [0.989, 1.050]. Eight pairs starting
with empty compiler caches on CPU 6 (seed 39877) took 1,279.9 → 1,311.7 ms
for GCC and 1,251.5 → 1,289.4 ms for Clang. Paired median ratios were
1.003× and 1.039×. These include runtime compilation, not toolchain
installation or an OS cache flush. Both checks reversed order every
other pair. Another 16 cold Clang pairs (CPU 7, seed 39882)
took 1,243.6 → 1,188.5 ms,
paired median 0.960× [0.877, 1.085]. This did not establish
a consistent cold-build effect.

## Other inputs

These private distribution checks use the unchanged source and are
not extra scorecard entries. CPU 7, same host, randomized whole-process
wall time in ms with a Python timer, one warmup, seed 39876. Every
output was checked. Tiny process timings include launch costs.

| Input | Rounds | GCC before | GCC after | Clang before | Clang after | Stock Rust | Stock G++ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First example | 101 | 0.657 | 0.633 | 0.694 | 0.693 | 0.832 | 1.300 |
| Second fixture | 101 | 0.678 | 0.662 | 0.735 | 0.716 | 0.843 | 1.275 |
| 80k repeated-word rows | 19 | 18.638 | 10.537 | 17.950 | 10.522 | 12.328 | 10.522 |
| 100k distinct keys | 21 | 21.702 | 18.880 | 21.726 | 18.588 | 23.532 | 23.764 |
| 32k mixed-script rows | 19 | 21.242 | 11.575 | 21.085 | 11.407 | 15.976 | 15.784 |
| 90k mostly rejected or empty rows | 21 | 8.073 | 7.634 | 8.051 | 8.022 | 4.099 | 6.332 |
| 6k two-long-key rows | 19 | 8.667 | 7.324 | 8.400 | 7.267 | 11.704 | 19.216 |
| 40k single-byte-key rows | 19 | 11.364 | 9.681 | 11.453 | 9.446 | 13.164 | 9.982 |
| 999 queries, 16k dense rows | 19 | 18.332 | 17.932 | 21.972 | 21.796 | 10.970 | 9.859 |

The largest gains came on repeated terms and mixed scripts. Even with
one insertion per distinct key, the optimized GCC program took about
13% less time. The first example was effectively tied (51/101 faster
runs with either compiler). When most records contained no words, or
when queries dominated, both reference programs remained much faster.
This change only helps index construction; it does not speed up
intersections.

## Rechecks and scope

Thorn recorded **lower median times on all 41 programs against stock
Rust, with 38 clear on the full run**. Three paired intervals overlapped 1. Here are
the two longer timing repeats of those three on CPU 7
(101 rounds, seed 39878, 41st–61st ordered ratios) and CPU 8 (121,
39879, 50th–72nd). The original [raw report](../../bench/report/current-scorecard.json)
and medians are not replaced by the repeats.

| CPU | Program | Thorn ms | Rust ms | Paired Thorn / Rust | Wins |
| --- | --- | ---: | ---: | ---: | ---: |
| 7 | 07-anagrams | 5.893 | 6.188 | 0.945 [0.935, 0.957] | 82/101 |
| 7 | 12-roman | 2.953 | 3.035 | 0.983 [0.965, 0.994] | 67/101 |
| 7 | 18-expr-eval | 6.825 | 7.175 | 0.947 [0.935, 0.966] | 87/101 |
| 8 | 07-anagrams | 5.597 | 5.906 | 0.951 [0.948, 0.956] | 106/121 |
| 8 | 12-roman | 2.897 | 2.983 | 0.972 [0.967, 0.985] | 90/121 |
| 8 | 18-expr-eval | 6.742 | 7.126 | 0.943 [0.937, 0.952] | 102/121 |

Both larger runs favored Thorn on all three. Roman is the narrowest:
about 2–3% in the longer paired comparisons. It is not a new win
attributable to this patch.

- The other 40 programs had full-run geometric means of 0.9998×
  elapsed time, 1.0000× RSS and 0.9983× primed build time relative
  to the previous compiler. Generated C in both language modes and
  loaded GCC and Clang images were unchanged for those 40. All 492
  official fixture runs (41 × 3 × 2 compilers × 2 C toolchains)
  matched expected output after standard whitespace normalization,
  and the 246 before/after pairs also matched byte-for-byte.
- We retested any non-target increase above 3% in either the ratio
  of medians or the median of paired ratios. Only Stack Machine and
  K-means flagged on time, none on memory. In 101 CPU 7 rounds their
  paired time ratios were 0.998× and 1.005×. Cycle Audit and Stereo
  Meter also repeated at 0.994× and 0.997×, respectively, versus
  the previous compiler.
- The same screen flagged 18 other programs on primed builds. We ran
  14 more pairs each on CPU 7 (seed 39880), reversing order every
  other pair. Ratios of medians ranged from 0.955× to 1.017× and
  paired medians from 0.970× to 1.013×. None repeated above 3%.
- [Compiler tests](../../compiler/tests/word_entry.rs) cover proof and
  fallback. [Run tests](../../tests/run/word_entry.th) cover shared
  maps and lists, deleted keys, iteration order, early exits,
  overlapping replacement and a changed input variable. Panic tests
  retain the [empty-list error](../../tests/panic/word_entry_empty.th)
  and [error order](../../tests/panic/word_entry_overflow.th).
- An independent set-based oracle checked 206 more batches (2,416
  executable comparisons overall, including selected CRLF and missing
  final newline cases). Eight malformed or out-of-contract inputs
  preserved earlier Thorn output, exit status and diagnostics; this
  does **not** add UTF-8 validation. Another 609 inputs across 17
  generic loops matched the previous implementation under GCC,
  Clang v1 and GCC with ASan + UBSan. The independent reviewer also
  checked 96 new batches, 180 inputs across 14 delimiter variants,
  88 nested copy-on-write cases, 11 diagnostic cases, 6 early returns
  or receiver cases and 23 fallback checks.
- Formatting, strict Clippy, 240 workspace tests, 17 Python harness
  tests and the source token report (66 fixture runs) passed. Initial
  parallel golden tests under ASan + UBSan logged signal exits on
  Edit Distance and shared string append. Separate UBSan also logged
  one on shared string append. Neither produced a sanitizer diagnostic;
  both programs emitted identical C before and after. **Both complete
  780-case suites passed with the original sanitizer flags and one
  worker.**
- Three-stage bootstrap: the first run reproduced the stage outputs,
  but GCC was killed rebuilding the edited compiler control. After
  releasing temporary build caches, the full isolated rerun passed,
  including the edited-compiler, browser and golden checks. The
  independent stage-2 compiler accepted 716 valid programs and
  rejected 645 invalid ones with 645 exact structured diagnostics and
  zero fixture failures. These results cover Linux only.
