# Phase 6: long, tool-using sessions

This is the protocol of the Phase 6 study ([#12](https://github.com/skylarryan212-maker/Thorn/issues/12),
[#56](https://github.com/skylarryan212-maker/Thorn/issues/56)). It was committed, with the SHA-256 of
every private file in [manifest.sha256](manifest.sha256), before the first trial ran. The private files
(starter projects, milestone texts, reference solutions and hidden tests) are published here once
grading is locked; their hashes must match. Changes after the first trial are listed under
[Deviations](#deviations) with their reason.

## Question

When a model builds on, debugs, extends and refactors a multi-file project over one long session,
how many tokens does it spend per accepted milestone in Thorn, compared with the same project in Rust
and in Python? And what fills its context: the language reference, code it reads, code it writes,
build and test output, failures, or its own reasoning?

## The project and its milestones

`laps` is a command-line program that summarizes lap times from a CSV file: about 150 lines in seven
modules plus tests, written three times (Python 3 with the standard library and `unittest`; Rust with
the standard library and `cargo test`; a Thorn v1 project with `thorn test`). The three starters give
identical output on every checked case and carry the same two planted bugs. Each README is the same
text with a language-specific section on building and testing; the Thorn project also holds
`THORN.md`, the language reference.

Four milestones arrive one at a time, in the same words for every language:

1. **Feature:** a median lap time in two commands, and a `--min-laps N` option.
2. **Debug:** two user-reported symptoms whose causes are the planted bugs.
3. **Extend:** an optional tyre column in the input, a new command and two changed outputs.
4. **Refactor:** rename "car" to "driver" in output, commands, messages, input headers and code,
   keeping `car` as an alias.

## Sessions

- **Agent.** A Claude Code subagent with file, search and shell tools and no web access:
  `sonnet-executor` (Claude Sonnet 5.5, high effort) or `haiku-executor` (Claude Haiku 5.5, high
  effort). The harness, tools and Claude Code version are the same for every language. The agent's
  instructions contain no Thorn material; only the trial directory does.
- **One session per run.** The first message holds the session rules and milestone 1
  (`trial.py brief RUN 1`). When the agent replies, its directory is copied and graded, and the next
  milestone goes to the same agent, which keeps its whole context. The agent never sees the hidden
  tests or their results.
- **Directory.** Each run starts from a fresh copy of the starter in `%TEMP%/p6/rNN`, the same path
  length for every run. The agent is told to work only there, with absolute paths.
- **Stopping.** The agent is told to reply `STUCK` once a milestone has taken about 60 tool calls. A
  milestone that reaches 120 tool calls is stopped. Either way its snapshot is graded as it is and
  the session continues with the next milestone.
- **Order.** Runs start in waves with one run of each language for the same model, so machine load
  and time of day fall on every language alike. At most four sessions run at once.

## Cells

| cell | model | language | reference | runs |
|---|---|---|---|---|
| S-th | Sonnet 5.5 | Thorn | full: the spec and a project and standard-module appendix (`THORN.md`, 5,142 o200k tokens) | 3 |
| S-rs | Sonnet 5.5 | Rust | none | 3 |
| S-py | Sonnet 5.5 | Python | none | 3 |
| S-tq | Sonnet 5.5 | Thorn | quick: a 1,528-token summary of the same, also named `THORN.md` | 3 |
| H-th | Haiku 5.5 | Thorn | full | 2 |
| H-rs | Haiku 5.5 | Rust | none | 2 |
| H-py | Haiku 5.5 | Python | none | 2 |

**Pilot.** The first S-th, S-rs and S-py runs go first. If they show no problem with the materials or
the procedure, they count as the first runs of their cells. If anything changes after them, the change
is listed below and the pilot is reported separately, not pooled.

## Grading

A milestone is **accepted** when the snapshot taken after it passes every case of its hidden suite:
14, 10, 17 and 18 cases, including regressions of earlier milestones. `grade.py` builds a snapshot as
its README says (`thorn build`, `cargo build --release`, nothing for Python) and runs each case in an
empty directory holding only its input files. A case passes when the exit status matches and stdout
matches after normalizing line endings and trailing whitespace; an error case must also print nothing
on stdout and its message on stderr. The hidden suites were produced by the Python reference
solutions and checked against separate Thorn reference solutions, which pass them all; the untouched
starters pass 2 of the 14 milestone-1 cases.

## Measurements

Each subagent transcript records, for every API call, the input (uncached, cache writes, cache reads),
the output and its thinking subset, as reported by the API.

- **Primary:** cumulative native tokens per accepted milestone: the sum over every call of the
  session of input plus output tokens, divided by the accepted milestones. For a cell, the totals of
  its runs are divided, not the runs' ratios averaged.
- **Secondary:** tokens per milestone (the cost curve), accepted milestones and hidden cases passed,
  API calls, tool calls by tool, wall time, output and thinking tokens, the uncached, cache-write and
  cache-read split, the billed cost at list prices, and the size of the final source.
- **Context composition** (`analyze.py`): Claude Code sends every earlier block again, thinking
  included, so the context grows from one call to the next by the previous call's output plus what
  arrived since. Those totals are exact. When several pieces arrive together (tool results, a
  milestone message, harness reminders), the growth is split among them in proportion to their o200k
  token counts. Each piece gets one category: `harness`, `brief`, `reference` (reading `THORN.md`),
  `source_read` (project files, searches), `source_written` (file writes and edits), `commands`,
  `build_test_ok`, `build_test_fail` (builds, tests and runs that failed), `tool_other`, `reasoning`,
  `text`, and `compacted` (whatever survives a compaction). Re-read cost is each category's share of
  every later call's input.

## Integrity

- `trial.py audit` flags tool calls that name paths outside the run directory, searches without a
  path, shell commands that do not start in the directory, and advisor use. A run that read another
  run's directory, the Thorn repository or the hidden tests is excluded and repeated; other flags are
  reported with the run.
- A run that ends early because of an API or harness failure is reported and repeated under a new
  run number.
- Raw transcripts contain the local Claude Code configuration and are not published. Per-call usage,
  tool names and the composition by category are.

## Analysis

Per cell: the primary measure, its spread over runs, and the Thorn/Rust and Thorn/Python ratios of
totals. With two or three runs per cell no significance test is claimed. The report also shows where
the tokens went: the reference's share of input, re-reading of written code, failure output, and
reasoning carried in context.

## Versions

Thorn compiler at `09adb7f`, Claude Code 2.1.335, rustc and cargo 1.92.0, CPython 3.13.14, Windows 11
with Zig 0.17.1 as Thorn's C compiler.

## Deviations

None yet.
