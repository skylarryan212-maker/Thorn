# Phase 6: long, tool-using sessions

This is the protocol of the Phase 6 study ([#12](https://github.com/skylarryan212-maker/Thorn/issues/12),
[#56](https://github.com/skylarryan212-maker/Thorn/issues/56)). It was committed, with the SHA-256 of
every private file in [manifest.sha256](manifest.sha256), before the first trial ran. The private files
(starter projects, milestone texts, reference solutions and hidden tests) are published here once
grading is locked; their hashes must match. Changes after the first trial are listed under
[Deviations](#deviations) with their reason.

> **After the study:** [Independent public-evidence review](../../bench/report/phase6-long-sessions.md#independent-review-of-the-public-evidence).
> Run `python verify.py` here to check manifests, usage totals and grades without executing
> submissions or contacting a model. The original protocol below describes the intended setup,
> not proof of isolation or exact category attribution. The transcripts are not published.
> Regrading executes submitted code; use a disposable environment. Do not run `drive.py`
> on a personal machine: the original harness bypasses permissions and can incur charges.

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

- **Agent.** A headless Claude Code session (`claude -p`, Claude Code 2.1.335) started in the run
  directory by [drive.py](drive.py): Claude Sonnet 5.5 or Claude Haiku 5.5 at high effort, with the
  built-in tools Read, Write, Edit, Bash, Glob and Grep only. It has no web access, no MCP servers, no
  skills, no user settings and no auto-memory (`--strict-mcp-config`, `--disable-slash-commands`,
  `--setting-sources project,local`, `--settings '{"autoMemoryEnabled":false}'`), and permissions are
  bypassed. The harness and tools are the same for every language. The only instructions file it
  loads is the machine's global user file, which says nothing about Thorn, Rust or Python; only the
  run directory holds Thorn material. Calibration sessions put the context before the first prompt at
  about 8,000 tokens for Sonnet and 8,820 for Haiku: system prompt, tool definitions and that file.
- **One session per run.** The first message holds the session rules and milestone 1
  (`trial.py brief RUN 1`). When the agent replies, its directory is copied and graded, and the next
  milestone resumes the same session (`--resume`), which keeps its whole context. The agent never sees
  the hidden tests or their results.
- **Directory.** Each run starts from a fresh copy of the starter in `%TEMP%/p6/rNN`, the same path
  length for every run. The agent is told to work only there, with absolute paths.
- **Stopping.** The agent is told to reply `STUCK` once a milestone has taken about 60 tool calls. A
  milestone that reaches 120 turns is stopped (`--max-turns 120`), as is one still running after 75
  minutes. Either way its snapshot is graded as it is and the session continues with the next
  milestone.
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

**More runs if they are cheap.** Fixed while the pilot was running and before its results were
read: if the three pilot runs average at most 1.5 million tokens each, every Sonnet cell gets 5 runs
and every Haiku cell 3, instead of the counts above. Cost is the only input to this rule. Applied:
the pilot averaged 1,373,400 tokens per run, needed no change, and counts as the first run of its
three cells. A second
project, written from scratch, will be added as its own section, with its hashes, before its runs.

**Pilot.** The first S-th, S-rs and S-py runs go first. If they show no problem with the materials or
the procedure, they count as the first runs of their cells. If anything changes after them, the change
is listed below and the pilot is reported separately, not pooled.

## Second project: budget

Added, with the SHA-256 of its private files in [manifest-budget.sha256](manifest-budget.sha256),
after the laps pilot and before any budget run. `budget` starts as the hello-world project each
toolchain makes (as `thorn new` does: a greeting module, a main program and one test), with a README
and an example budget file. Three milestones, in the same words for every language:

1. **Build:** the whole first version from a written specification: reading and validating a budget
   file (dates, amounts in cents, categories, date order), two commands and their errors.
2. **Extend:** a command that checks a month's spending against a second file of limits.
3. **Change across the program:** every command takes several files, the argument order changes,
   and errors name their file.

The hidden suites have 34, 18 and 21 cases. They were produced by Python reference solutions and
checked against separate Thorn reference solutions, which pass them all; the starters pass none.
Cells: Sonnet with Thorn (full reference), Rust and Python, three runs each; Haiku with the same
three languages, two runs each. Everything else follows the rules above.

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

Each session's transcript records, for every API call, the input (uncached, cache writes, cache
reads), the output and its thinking subset, as reported by the API.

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

- `trial.py audit` flags tool calls that name a path outside the run directory (file tools, searches
  given a path, and absolute paths in shell commands), shell commands that name the home directory or
  use `..`, and advisor use. A run that read another run's directory, the Thorn repository or the
  hidden tests is excluded and repeated; other flags are reported with the run.
- `tmp_audit.py` lists the `/tmp` names each run used, with the time of first and last use, and any
  two runs that used the same name at overlapping times.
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

- **2026-12-13, before any trial: sessions instead of subagents.** The first version of this
  protocol ran each trial as a Claude Code subagent of the coordinating session. Calibration probes
  showed that a subagent receives the coordinating session's cached project instructions, which
  then included this repository's AGENTS.md: 57,645 characters about Thorn, sent to every agent in
  every language. That cache cannot be cleared from inside the session. Trials therefore run as
  separate headless sessions, as described above. No trial had started.
- **2026-12-13, during the laps runs: a run-specific `TEMP` for r10 and r11.** Agents write helper
  files to `/tmp`, which Git Bash shares among all sessions, so concurrent runs could in principle use
  each other's files. Setting `TEMP` per run was tried and dropped within minutes because Git Bash
  maps `/tmp` once for every process; r10 and r11 started in that window. Nothing the agent saw
  changed. Instead, `tmp_audit.py` checks every transcript for two runs using the same `/tmp` name at
  overlapping times; it found none.
- **2026-12-13, during the pilot, before its results were read: the audit's search rule.** The first
  version flagged every Glob or Grep call without a path and promised to flag shell commands that do
  not start in the run directory. Glob and Grep without a path search the session's directory, which
  is the run's, so they are no longer flagged. The shell rule was never written into the audit;
  `tmp_audit.py` checks it on every transcript instead. One of the 1,251 shell commands in all runs
  did not begin with `cd` into the run directory (r22, a process listing).
- **2026-12-13, during the budget runs: stopping hung shell commands.** On this machine `python` is
  the Microsoft Store alias, and `python -` with an empty heredoc does not return. Some agents
  began a shell command with one, apparently as a probe. Claude Code moves a command to the
  background after two minutes and the agent carries on. The rest of that command (usually `sed` or
  `perl` edits) waits for it, though, and the session does not end a milestone while it runs. In
  laps, one such probe (r22) ended by itself after 13 minutes.
  - Two probes (r31 and r34, after the agents had replied `DONE` to milestone 1) were stopped by
    hand.
  - From then on, `watch_probe.ps1` stopped any `python -` that had run for three minutes inside a
    trial session.
  - In r38 a shell waited on a `cat` reading an input that never closed; it was stopped by hand,
    after the agent's last reply. From then on, the watcher also stopped any shell a session had
    kept for eight minutes.

  Every stop is in `runs/watch.log`. The agent sees a failed background command, as it would if the
  command had failed by itself.
- **2026-12-13, during the budget runs: the grader builds a copy.** `grade.py` now copies a snapshot
  before building it, so the published snapshots stay free of build output. Every snapshot of every
  run was graded again with the final version, with the same result as when it was taken.
- **Not a change, but recorded:** some agents also wrote scratch files beside their run directory or
  listed the parent directory, against the session rules. The audit lists each case with its run;
  none read another run's files, the repository or the hidden tests, so no run was excluded.
