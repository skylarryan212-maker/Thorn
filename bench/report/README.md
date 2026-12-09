# Phase 1 evidence

1. [Source tokens](tokens.md) and [machine-readable counts](tokens.json). Python 3.13.14, python-minifier 2.11.3; the generated control passed all 66 fixtures. The table is generated from the final corrected Jelly code. No model was scored on generating an unseen Thorn program.
2. [Execution times](timings.md) and [raw randomized rounds](timings-linux.json). The instrument and measured programs came from commit `9f7963a`; subsequent edits concerned the untimed Jelly control, tests, documentation and license metadata. All timed implementations used the same otherwise idle VM, with GCC 14.2.0 as Thorn's C compiler. All five languages also passed all 66 correctness fixtures there (330 checks). The token results are not being used to infer speed.
3. [Jelly correctness](../tasks/JELLY_NOTES.md) and [all 66 Windows outcomes](jelly-windows.json). Large timeouts are stated explicitly; these descriptive durations are not mixed into the Linux performance comparison.

The decision to use a different machine for timing was intentional: the Windows computer was running unrelated jobs. The Linux results do not establish a Windows speedup, nor do they measure the effect of any single optimization versus an older version of Thorn.
