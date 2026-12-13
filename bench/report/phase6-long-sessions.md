# Phase 6: long sessions in Thorn, Rust and Python

How many tokens does a model spend per finished piece of work when it keeps building one project
over a long, tool-using session, and what fills its context while it works? Claude Sonnet 5.5 and
Claude Haiku 5.5, running as Claude Code agents, built, debugged, extended and refactored the same
two projects in Thorn, Rust and Python. This report gives what was measured, then a short
interpretation. The protocol, tools and data are in [eval/phase6](../../eval/phase6/README.md).

## Results in brief

Measured:

- **160 of 161 milestones were accepted.** All 116 laps milestones and 44 of the 45 budget
  milestones passed every hidden case. The one miss was Haiku in Python, on budget's last
  milestone. That milestone said to name the file in limits-file
  errors; the agent kept the word `limits` as well, and passed 19 of 21 cases. Agents that learned
  Thorn only from `THORN.md` wrote, debugged and changed multi-file Thorn as reliably as Rust and
  Python. The comparison is therefore about cost.
- **Thorn cost more tokens per accepted milestone than Python with both models on both projects, and
  more than Rust in three of the four cases:**

  | Thorn against | laps, Sonnet | laps, Haiku | budget, Sonnet | budget, Haiku |
  |---|---|---|---|---|
  | Rust | 1.78× | 0.79× | 2.26× | 1.88× |
  | Python | 1.43× | 1.41× | 1.24× | 3.86× |

  Runs of the same cell differ by up to 3.6 times, and a cell has two to five runs. These ratios are
  therefore uncertain, and no significance test is claimed.
- **The reference re-sent with every call is part of the gap.** Every Thorn agent read the whole of
  `THORN.md` in its first or second call; two of the five Haiku agents went back to it once. From
  then on it was part of every call's input: 16–18% of Sonnet's Thorn tokens and 8–9% of Haiku's.
  Without those tokens, Sonnet's Thorn would have cost 1.49× Rust and 1.19× Python on laps, and
  1.87× and 1.02× on budget.
- **Most of the rest is more calls, many of them checks.** Every call re-sends the whole context.
  - On laps, Sonnet's Thorn sessions took 42 API calls, against 28 in Rust and 36 in Python. On
    budget they took 39, against 23 and 35.
  - Per run, 23–24 of their shell commands built, tested or ran the program. Rust sessions ran 9–15
    such commands, Python sessions 16–17.
- **Writing a program from scratch was where Thorn cost the most.** Budget starts from a
  hello-world project and a specification. Its first milestone cost Haiku 2.3M tokens in Thorn,
  against 0.7M in Rust and 0.3M in Python, and reasoning was 45% of its Thorn input. On laps, where agents changed existing code,
  Haiku's Thorn cost less than its Rust.
- **The short reference was enough, but saved little.** On laps with Sonnet, a 1,528-token
  reference replaced the 5,142-token one (o200k counts). Every milestone was still accepted, and the
  reference's tokens fell from 299k to 94k per run. Tokens per accepted milestone fell only 11%, to
  409k, because the extra calls remained.
- **Thorn's source was the smallest; the code in its sessions was not.** The final source was 27–42%
  smaller than Rust's and 5–32% smaller than Python's (o200k). The code agents read and wrote during
  a session is re-sent with every later call. It holds rewrites, edit scripts and tests as well as
  the final code, and in three of the four cases it was larger in Thorn than in Rust.
- **In dollars the gap is smaller.** 93–98% of all input was read from the prompt cache, which is
  billed at a tenth of the input price. By Claude Code's own estimate, Sonnet spent per accepted
  milestone:
  - on laps, $0.18 in Thorn, against $0.14 in Rust and $0.15 in Python;
  - on budget, $0.22 in Thorn, against $0.16 in Rust and $0.22 in Python.

**Setup.** The protocol, tools and data are in [eval/phase6](../../eval/phase6/README.md). It was
committed, with the SHA-256 of every hidden file, before each project's first trial, and every
hidden file still matched those hashes when grading finished.

- **Projects.** `laps` is a 150-line command-line program in seven modules, written three times
  (Thorn, Rust, Python), that grows through four milestones: a feature, two user-reported bugs, a
  new input format with a new command, and a rename through output, commands, messages, input and
  code. `budget` starts from each toolchain's hello-world project and grows through three: build
  the first version from a written specification, add a command with a second file format, and let
  every command take several files. The milestone texts are the same for every language.
- **Agents.** Each run is one headless Claude Code session (2.1.335) in its own directory, with
  only file, search and shell tools: no web, no MCP servers, skills, user settings or auto-memory.
  The only instructions file it loads is the machine's global one, which says nothing about Thorn,
  Rust or Python. The milestones arrive one at a time in the same session, which keeps its whole
  context. Sonnet 5.5 and Haiku 5.5, both at high effort. A Thorn project also holds `THORN.md`:
  the full reference (the v1 spec with a project and standard-module appendix, 5,142 o200k tokens)
  or, in one cell, a 1,528-token short version.
- **Grading.** After each milestone the directory is copied and built as its README says, then run
  on hidden cases in fresh directories (suites of 14, 10, 17 and 18 cases for laps, and 34, 18 and
  21 for budget, regressions included). A milestone is accepted when every case passes. Python
  reference solutions produced the expected outputs; separate Thorn reference solutions pass every
  case. The agents never see the hidden cases or their results.
- **Accounting.** Claude Code records, for every API call, the input (uncached, written to the
  cache, read from the cache) and the output with its thinking. Those totals are exact. Each call
  re-sends the whole context, so the context grows from one call to the next by exactly the last
  output plus what arrived since. That growth is split among the pieces that arrived together (a
  tool result, a milestone message, a harness reminder) in proportion to their o200k counts, and
  each piece gets a category. Text that is a verbatim line of `THORN.md` counts as `reference`
  wherever it appears.

## Results: laps

Four milestones per run: a feature, two user-reported bugs, a new input format and command, and a
rename through the whole program.

| cell | runs | accepted milestones | hidden cases | tokens per accepted milestone | range over runs | mean tokens per run | output (thinking) per run | calls per run | minutes per run | cost per run |
|---|---|---|---|---|---|---|---|---|---|---|
| Sonnet, Thorn | 5 | 20/20 | 295/295 | **458k** | 360k–541k | 1,830k | 30k (6k) | 42 | 6.2 | $0.74 |
| Sonnet, Thorn, short reference | 5 | 20/20 | 295/295 | **409k** | 333k–534k | 1,637k | 29k (7k) | 43 | 5.7 | $0.68 |
| Sonnet, Rust | 5 | 20/20 | 295/295 | **257k** | 179k–414k | 1,030k | 26k (4k) | 28 | 3.2 | $0.57 |
| Sonnet, Python | 5 | 20/20 | 295/295 | **321k** | 218k–454k | 1,283k | 27k (4k) | 36 | 3.1 | $0.61 |
| Haiku, Thorn | 3 | 12/12 | 177/177 | **926k** | 665k–1,242k | 3,704k | 87k (50k) | 47 | 8.1 | $0.25 |
| Haiku, Rust | 3 | 12/12 | 177/177 | **1,171k** | 1,058k–1,318k | 4,684k | 86k (43k) | 58 | 10.1 | $0.29 |
| Haiku, Python | 3 | 12/12 | 177/177 | **655k** | 542k–828k | 2,620k | 74k (29k) | 46 | 5.0 | $0.15 |

- Sonnet, Thorn: 1.78× Rust, 1.43× Python
- Sonnet, Thorn, short reference: 1.59× Rust, 1.28× Python
- Haiku, Thorn: 0.79× Rust, 1.41× Python

The range is the lowest and highest run's tokens per accepted milestone. Minutes are wall time, with
up to four sessions running at once, and include waits for commands that hung (see Integrity). Cost
is Claude Code's estimate at list prices.

**Without the reference.** These are the same sessions with every token of `THORN.md` removed from
their input. This is the cost if the model had needed no reference and had worked the same way. It
is an accounting estimate, not a measurement: a model that does not know Thorn would not work the
same way without it.

| cell | per accepted milestone | without the reference | reference share | calls per run | vs Rust | vs Python |
|---|---|---|---|---|---|---|
| Sonnet, Thorn | 458k | 383k | 16% | 42 | 1.78× → 1.49× | 1.43× → 1.19× |
| Sonnet, Thorn, short reference | 409k | 386k | 6% | 43 | 1.59× → 1.50× | 1.28× → 1.20× |
| Haiku, Thorn | 926k | 841k | 9% | 47 | 0.79× → 0.72× | 1.41× → 1.28× |

**Per milestone.** Mean tokens per run for each milestone, with the accepted count. The first
milestone includes reading the project and, in Thorn, the reference.

| cell | m1 | m2 | m3 | m4 |
|---|---|---|---|---|
| Sonnet, Thorn | 336k (5/5) | 252k (5/5) | 615k (5/5) | 628k (5/5) |
| Sonnet, Thorn, short reference | 347k (5/5) | 217k (5/5) | 511k (5/5) | 562k (5/5) |
| Sonnet, Rust | 157k (5/5) | 126k (5/5) | 307k (5/5) | 439k (5/5) |
| Sonnet, Python | 144k (5/5) | 155k (5/5) | 445k (5/5) | 539k (5/5) |
| Haiku, Thorn | 769k (3/3) | 527k (3/3) | 1,173k (3/3) | 1,235k (3/3) |
| Haiku, Rust | 666k (3/3) | 570k (3/3) | 1,690k (3/3) | 1,758k (3/3) |
| Haiku, Python | 450k (3/3) | 365k (3/3) | 921k (3/3) | 884k (3/3) |

## Results: budget

Three milestones per run, starting from each toolchain's hello-world project:

1. build the first version from a written specification;
2. add a command with a second input format;
3. make every command take several files, with errors that name their file.

| cell | runs | accepted milestones | hidden cases | tokens per accepted milestone | range over runs | mean tokens per run | output (thinking) per run | calls per run | minutes per run | cost per run |
|---|---|---|---|---|---|---|---|---|---|---|
| Sonnet, Thorn | 3 | 9/9 | 219/219 | **521k** | 366k–831k | 1,563k | 29k (5k) | 39 | 5.4 | $0.66 |
| Sonnet, Rust | 3 | 9/9 | 219/219 | **230k** | 85k–303k | 690k | 26k (2k) | 23 | 6.0 | $0.48 |
| Sonnet, Python | 3 | 9/9 | 219/219 | **422k** | 255k–545k | 1,265k | 34k (3k) | 35 | 6.1 | $0.67 |
| Haiku, Thorn | 2 | 6/6 | 146/146 | **1,897k** | 1,377k–2,417k | 5,691k | 96k (58k) | 67 | 8.9 | $0.31 |
| Haiku, Rust | 2 | 6/6 | 146/146 | **1,009k** | 926k–1,091k | 3,026k | 82k (36k) | 40 | 5.7 | $0.20 |
| Haiku, Python | 2 | 5/6 | 144/146 | **491k** | 421k–597k | 1,228k | 65k (23k) | 24 | 4.0 | $0.06 |

- Sonnet, Thorn: 2.26× Rust, 1.24× Python
- Haiku, Thorn: 1.88× Rust, 3.86× Python

r44's third milestone (19 of 21 cases) is the only one not accepted. The Sonnet Thorn range is wide
because of r36, which took 54 calls. Four of them repaired edits that a hung command applied late
(see Integrity). Several more went to `sed` edits of Thorn test lines that mangled their `\n`
escapes. Haiku's two Thorn runs took 57 and 77 calls.

**Without the reference:**

| cell | per accepted milestone | without the reference | reference share | calls per run | vs Rust | vs Python |
|---|---|---|---|---|---|---|
| Sonnet, Thorn | 521k | 429k | 18% | 39 | 2.26× → 1.87× | 1.24× → 1.02× |
| Haiku, Thorn | 1,897k | 1,737k | 8% | 67 | 1.88× → 1.72× | 3.86× → 3.54× |

**Per milestone:**

| cell | m1 | m2 | m3 |
|---|---|---|---|
| Sonnet, Thorn | 519k (3/3) | 441k (3/3) | 604k (3/3) |
| Sonnet, Rust | 205k (3/3) | 114k (3/3) | 371k (3/3) |
| Sonnet, Python | 235k (3/3) | 306k (3/3) | 724k (3/3) |
| Haiku, Thorn | 2,273k (2/2) | 1,606k (2/2) | 1,812k (2/2) |
| Haiku, Rust | 662k (2/2) | 1,108k (2/2) | 1,256k (2/2) |
| Haiku, Python | 324k (2/2) | 455k (2/2) | 448k (1/2) |

**Input by category, per run** (share of all input):

| cell | harness | brief | reference | source_read | source_written | commands | build_test_ok | build_test_fail | tool_other | reasoning | text |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Sonnet, Thorn | 353k (23%) | 68k (4%) | 276k (18%) | 96k (6%) | 350k (23%) | 110k (7%) | 27k (2%) | 105k (7%) | 6k (0%) | 136k (9%) | 7k (0%) |
| Sonnet, Rust | 185k (28%) | 41k (6%) | 0k (0%) | 53k (8%) | 260k (39%) | 29k (4%) | 13k (2%) | 41k (6%) | 10k (2%) | 31k (5%) | 3k (0%) |
| Sonnet, Python | 300k (24%) | 66k (5%) | 0k (0%) | 122k (10%) | 507k (41%) | 52k (4%) | 6k (0%) | 96k (8%) | 11k (1%) | 67k (5%) | 5k (0%) |
| Haiku, Thorn | 693k (12%) | 111k (2%) | 479k (9%) | 327k (6%) | 767k (14%) | 313k (6%) | 50k (1%) | 189k (3%) | 52k (1%) | 2,520k (45%) | 94k (2%) |
| Haiku, Rust | 471k (16%) | 72k (2%) | 0k (0%) | 318k (11%) | 725k (25%) | 201k (7%) | 15k (1%) | 155k (5%) | 59k (2%) | 884k (30%) | 43k (1%) |
| Haiku, Python | 223k (19%) | 42k (4%) | 0k (0%) | 68k (6%) | 382k (33%) | 76k (7%) | 5k (0%) | 8k (1%) | 38k (3%) | 309k (27%) | 12k (1%) |

**Tool calls per run, and the final source size** (o200k tokens):

| cell | Bash | Read | Edit | Write | Grep | other | final source |
|---|---|---|---|---|---|---|---|
| Sonnet, Thorn | 35.3 | 1.0 | 3.3 | 0.3 | 0.0 | 0.3 | 6k |
| Sonnet, Rust | 18.0 | 1.0 | 1.7 | 0.0 | 0.0 | 0.0 | 8k |
| Sonnet, Python | 28.3 | 1.0 | 7.7 | 1.0 | 0.0 | 0.0 | 7k |
| Haiku, Thorn | 35.5 | 10.0 | 17.0 | 13.5 | 2.5 | 0.0 | 7k |
| Haiku, Rust | 19.5 | 15.5 | 26.5 | 17.0 | 1.5 | 0.0 | 13k |
| Haiku, Python | 13.5 | 3.0 | 22.5 | 16.5 | 0.0 | 0.0 | 11k |

## What fills the context

Every call sends the whole conversation again: system prompt, tool definitions, every message, every
tool result and every earlier reply, its reasoning included. So a piece of text costs its size once
for each call that comes after it. The tables split each run's input by what the text was.

**Input by category, laps, per run** (share of all input):

| cell | harness | brief | reference | source_read | source_written | commands | build_test_ok | build_test_fail | tool_other | reasoning | text |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Sonnet, Thorn | 380k (21%) | 70k (4%) | 299k (17%) | 277k (15%) | 397k (22%) | 65k (4%) | 31k (2%) | 125k (7%) | 5k (0%) | 136k (8%) | 14k (1%) |
| Sonnet, Thorn, short reference | 370k (23%) | 70k (4%) | 94k (6%) | 289k (18%) | 375k (23%) | 76k (5%) | 30k (2%) | 127k (8%) | 5k (0%) | 154k (10%) | 17k (1%) |
| Sonnet, Rust | 225k (22%) | 49k (5%) | 0k (0%) | 181k (18%) | 304k (30%) | 28k (3%) | 46k (5%) | 98k (10%) | 0k (0%) | 63k (6%) | 8k (1%) |
| Sonnet, Python | 299k (24%) | 64k (5%) | 0k (0%) | 270k (22%) | 374k (30%) | 54k (4%) | 14k (1%) | 91k (7%) | 7k (1%) | 75k (6%) | 9k (1%) |
| Haiku, Thorn | 476k (13%) | 75k (2%) | 339k (9%) | 462k (13%) | 388k (11%) | 269k (7%) | 29k (1%) | 78k (2%) | 64k (2%) | 1,370k (38%) | 66k (2%) |
| Haiku, Rust | 683k (15%) | 98k (2%) | 0k (0%) | 797k (17%) | 748k (16%) | 361k (8%) | 92k (2%) | 230k (5%) | 76k (2%) | 1,381k (30%) | 131k (3%) |
| Haiku, Python | 456k (18%) | 73k (3%) | 0k (0%) | 385k (15%) | 517k (20%) | 208k (8%) | 45k (2%) | 95k (4%) | 52k (2%) | 658k (26%) | 57k (2%) |

What the categories hold, with figures from both projects:

- **Harness:** the system prompt, tool definitions and Claude Code's reminders, about 8,000 tokens
  re-sent with every call. It was 12–28% of input, and it grows with the number of calls.
- **Code written** (`source_written`): file writes and edits, which stay in the context as part of
  the agent's own replies. With the harness, it was the largest category for Sonnet.
- **Code read** (`source_read`): files the agent printed or searched.
- **Reference:** `THORN.md`, wherever its lines appear in tool output. It was 9–18% of input in the
  Thorn cells, and 6% with the short reference.
- **Reasoning:** thinking blocks stay in the context and are re-sent. For Haiku they were the largest
  category, 26–45% of all input.
- **Failures** (`build_test_fail`): output of builds, tests and runs that failed. This includes the
  runs in which agents checked that a new test fails without the fix.

**The context at the end of the session**, laps, each piece counted once:

| cell | context at end | harness | brief | reference | source_read | source_written | commands | build_test_ok | build_test_fail | tool_other | reasoning | text |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Sonnet, Thorn | 73k | 11k | 3k | 8k | 14k | 19k | 4k | 2k | 5k | 0k | 6k | 1k |
| Sonnet, Thorn, short reference | 66k | 11k | 3k | 2k | 14k | 17k | 4k | 2k | 5k | 0k | 7k | 1k |
| Sonnet, Rust | 58k | 8k | 3k | 0k | 12k | 19k | 2k | 2k | 7k | 0k | 4k | 1k |
| Sonnet, Python | 60k | 9k | 3k | 0k | 15k | 19k | 3k | 1k | 5k | 0k | 4k | 1k |
| Haiku, Thorn | 139k | 14k | 3k | 7k | 19k | 23k | 12k | 1k | 4k | 3k | 50k | 3k |
| Haiku, Rust | 148k | 17k | 3k | 0k | 29k | 25k | 12k | 3k | 7k | 3k | 43k | 5k |
| Haiku, Python | 119k | 12k | 3k | 0k | 22k | 34k | 8k | 2k | 4k | 2k | 29k | 3k |

**Output by category, laps, per run.** Output was 2–5% of all tokens.

| cell | source_written | reasoning | commands | text | output per run |
|---|---|---|---|---|---|
| Sonnet, Thorn | 19k (64%) | 6k (21%) | 4k (12%) | 1k (3%) | 30k |
| Sonnet, Thorn, short reference | 17k (59%) | 7k (23%) | 4k (15%) | 1k (3%) | 29k |
| Sonnet, Rust | 19k (74%) | 4k (16%) | 2k (8%) | 1k (2%) | 26k |
| Sonnet, Python | 19k (71%) | 4k (16%) | 3k (11%) | 1k (2%) | 27k |
| Haiku, Thorn | 23k (26%) | 50k (57%) | 12k (13%) | 3k (3%) | 87k |
| Haiku, Rust | 25k (29%) | 43k (51%) | 12k (15%) | 5k (6%) | 86k |
| Haiku, Python | 34k (46%) | 29k (39%) | 8k (11%) | 3k (4%) | 74k |

## How the agents worked

- **Sonnet worked almost entirely in the shell.** It read files with `cat`, edited them with `sed`,
  `perl` and small Python scripts written through heredocs, and rarely used the file tools. Haiku
  used the Read, Edit and Write tools for 52–76% of its tool calls.
- **Every Thorn agent read the whole reference at the start.** It printed `THORN.md`, usually with
  the sources, in its first or second call. No Sonnet agent read it again; two of the five Haiku
  agents went back to it once.
- **Thorn sessions checked more often.** Sonnet ran a build, the tests or the program in 23–24 shell
  commands per Thorn run, against 9–15 in Rust and 16–17 in Python. With the full reference it also
  ran `thorn fmt` in 8–14 commands per run.
- **Agents checked their own fixes.** In laps' debugging milestone, about half of the agents (15 of
  29), in every language, said they put the bugs back to confirm that their new tests failed without
  the fix, then restored it.

**Tool calls per run, and the final source size** (laps; o200k tokens of `.th`, `.rs` and `.py`
files):

| cell | Bash | Read | Edit | Write | Grep | other | final source |
|---|---|---|---|---|---|---|---|
| Sonnet, Thorn | 38.4 | 0.0 | 2.4 | 1.4 | 0.0 | 0.0 | 6k |
| Sonnet, Thorn, short reference | 38.8 | 0.6 | 3.4 | 0.8 | 0.0 | 0.2 | 6k |
| Sonnet, Rust | 23.8 | 0.0 | 0.6 | 0.0 | 0.0 | 0.0 | 9k |
| Sonnet, Python | 30.4 | 0.2 | 5.2 | 0.0 | 0.0 | 0.0 | 7k |
| Haiku, Thorn | 23.3 | 14.3 | 23.3 | 19.3 | 0.7 | 0.0 | 6k |
| Haiku, Rust | 26.3 | 12.3 | 32.3 | 9.3 | 0.3 | 0.0 | 9k |
| Haiku, Python | 21.0 | 9.7 | 21.0 | 12.7 | 2.0 | 0.0 | 8k |

## Integrity

- Every private file matched the SHA-256 committed before its project's first trial: 139 laps files
  and 86 budget files.
- Every snapshot was graded again with the final grader, and all 161 grades matched.
- No agent read another run's files, the Thorn repository or the hidden tests. The audit's other
  flags were minor rule breaks or false alarms:
  - four agents listed the parent directory, which shows the other runs' directory names (r10, r19,
    r28, r32);
  - four wrote scratch files beside their own directory (r10, r19, r28, r32);
  - three read the output file of their own background command, which Claude Code keeps outside the
    directory (r22, r31, r36);
  - one listed `~/.cargo/bin`, where `thorn` is installed (r33);
  - four used `..` inside their own directory (r23, r26, r30, r36).
- Agents also wrote helper files to `/tmp`, which every session shares through Git Bash. No two runs
  used the same `/tmp` name at overlapping times, and every run wrote each such file before it used
  it.
- 1,250 of the 1,251 shell commands began with `cd` into the run directory, as the rules asked. The
  exception listed the machine's processes (r22).
- **Hung commands.**
  - *Cause.* On this machine `python` is the Microsoft Store alias, and `python -` with an empty
    heredoc did not return. Four agents began a shell command with one, apparently as a probe (r22,
    r31, r34, r36). In r38 a `cat` with no file waited for input, and the `python -` after it hung
    in turn. The other 251 commands that fed Python a script on stdin ran normally.
  - *Effect.* Claude Code moved each such command to the background after two minutes and the agent
    carried on. The rest of the command waited, though, and a session does not end while a
    background command runs.
  - *r22.* The first hang, in laps (Haiku, Rust), ended by itself after 13 minutes, and the milestone
    waited for it.
  - *Stops.* In the budget runs, five such processes were stopped, three by hand and two by a watcher
    (see the protocol's deviations).
    - In r36 the edits queued behind the probe ran in the middle of the milestone and broke a file
      the agent had already changed another way; it spent four calls repairing it.
    - In r31 and r34 they ran after the agent had finished.
    - In r38 nothing was left to run.

    Every one of those snapshots passed.
- No session was compacted.
- Runs r10 and r11 had a temporary directory of their own (`TEMP`). It came from an attempted fix,
  dropped because Git Bash ignores `TEMP` for `/tmp`. Nothing the agent saw changed.

## Limits of this evidence

- **Two small projects, two models, one harness.** The projects are a few hundred lines; larger
  codebases put more of the context into source code, where Thorn is smaller. Claude Sonnet 5.5
  and Haiku 5.5 in Claude Code 2.1.335 are the only agents. Other models, other harnesses and
  prompt-caching policies are unmeasured.
- **Few runs.** Five runs per Sonnet cell, three per Haiku cell (laps); three and two (budget).
  Runs of the same cell differ by up to 3.6 times, so the ratios have wide uncertainty; no
  significance test is claimed.
- **Category splits use a proxy.** Totals per call are exact; the split among pieces that arrived
  together uses o200k counts, and the categories come from what each tool call did.
- **Concurrency.** Up to four sessions ran at once on one Windows machine, so wall times include
  contention. The sessions shared Git Bash's `/tmp`, which some agents used for helper scripts; an
  audit of every transcript found no two runs whose use of the same name overlapped in time.
- **Not isolated.** The agents ran with permissions bypassed, directly on that machine, each in its
  own directory; issue #12 asked for isolated environments. The audit found no run that read
  another's files, the repository or the hidden tests, but containers would have ruled it out.
- **Three languages.** JavaScript and C++, also named in #12, were not run.
- **Not reviewed yet.** The independent review checkpoint for these results is requested in
  [#91](https://github.com/skylarryan212-maker/Thorn/pull/91).

## Reproduce

```sh
cd eval/phase6
sha256sum -c manifest.sha256 manifest-budget.sha256   # the files hashed before the trials
python laps/make_hidden.py                     # the hidden suites, from the Python references
python budget/make_hidden.py
python grade.py thorn laps/ref/thorn/m1 laps/hidden/m1.json
python grade.py rust runs/r02/snapshots/m4 laps/hidden/m4.json
python grade.py python runs/r32/snapshots/m3 budget/hidden/m3.json --program budget
python regrade.py                              # every snapshot, against its recorded grade
python tables.py results/laps.json --project laps     # this report's tables
python tables.py results/budget.json --project budget
```

A new run: `python trial.py prepare RUN PROJECT LANGUAGE MODEL [--ref quick]`, then
`python drive.py RUN` with `P6_CLAUDE` set to a signed-in Claude Code executable. `summarize.py`
writes the results files from the session transcripts, which stay on the machine that ran them.

## Interpretation

These points go beyond the measurements.

- **A long session multiplies a fixed reference.** Read once, the reference is then part of every
  later call's input. At 40 calls, a 7,600-token read (in Claude's count) cost about 300k tokens.
- **The reference can shrink without hurting correctness, but it is not the main lever.** The short
  reference kept every laps milestone accepted at 30% of the size, yet saved only 11%.
- **The calls are the larger lever.** Thorn sessions ran more builds, tests and format checks.
  Several explanations fit, and none was measured here:
  - Thorn's diagnostics;
  - the agents' uncertainty in a language they met minutes earlier;
  - the reference's advice.

  Faster feedback, such as the read-only compiler queries of
  [#57](https://github.com/skylarryan212-maker/Thorn/issues/57), is a candidate.
- **Density pays only if the code that passes through a session shrinks.** It did with Haiku on laps,
  where Thorn beat Rust. Elsewhere, the code written, rewritten and re-read in Thorn was not smaller.
  Thorn's smaller source should count most on larger projects, where sessions read much more
  existing code; they are unmeasured.
- **A model that already knows Thorn would change the picture most.** It would need no reference,
  and probably fewer checks. Fine-tuning, or a reference read only in the parts a task needs, are the
  obvious experiments.
