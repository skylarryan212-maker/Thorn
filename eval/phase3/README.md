# Phase 3 learnability pilot

A small check, not a study: can a model that reads only the spec write correct programs that need the
v1 features, and does the larger v1 spec pay for itself against v0 on such tasks? The Phase 2
harness ([eval/README.md](../README.md)) targets paid APIs and sealed corpora; this pilot uses Claude
subagents, as the owner suggested, and keeps the same rules for evidence where they apply.

## Protocol, fixed before any trial

- **Tasks.** Seven original tasks in `tasks/`, each needing at least one v1 feature: results and `&`
  (01 ledger), dispatch and errors (02 RPN), 32-bit wrapping arithmetic (03 checksums), byte parsing,
  32-bit masks and errors (04 IPv4), function values (05 events), modules (06 statistics), a parser
  with a shared cursor and errors through recursion (07 expressions). Test 1 is the example shown in
  `task.md`; test 2 is hidden from the model. The tasks were committed before any Thorn solution or
  model trial (see the git history of this folder).
- **Expected outputs** come from `ref.py`. A Thorn v1 reference, `ref.th`, written after the freeze,
  must produce the same bytes on every test. Both are by the same author: two implementations, not two
  reviewers.
- **Cells.** Spec v0 (`main:spec/thorn.md`, compiled without a flag) or spec v1 (this branch, compiled
  with `--v1`), crossed with Claude Haiku 5.5 and Claude Sonnet 5.5: 7 × 2 × 2 = 28 cells, one sample
  each. Each trial is a fresh Claude Code subagent told not to use tools; its prompt is a fixed
  preamble, the spec and the task (`prompt.py` builds them).
- **Grading.** The answer is compiled with this branch's compiler in the cell's mode and run on both
  tests with a 10-second limit; standard output must match, ignoring trailing whitespace as
  `bench/run.py` does. Answers are screened for `read` and `write` before they run.
- **One repair.** A failing answer gets one more turn with the compiler's diagnostic, the runtime
  error, or the first wrong line on the example (never hidden output). The model replies with the
  whole program again.
- **Measures.** Passing on the first try and after the repair; tokens of the final answer and of the
  prompt, with the seven pinned tokenizers ([bench/tokens/registry.py](../../bench/tokens/registry.py));
  native usage only where the subagent harness reports it.

## Limits

Seven tasks and one sample per cell cannot separate small differences. Subagents run inside Claude
Code with its own system prompt, and their native token counts are not all visible. The same author
wrote the language, the tasks and the references, so the tasks may suit Thorn's builtins; they were
written to need the v1 features, not to favour either spec.
