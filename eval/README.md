# Measuring model-written programs

Phase 1 counted already-correct source. This experiment instead starts each cell with a fresh model context and charges the entire conversation, including failed attempts. A small source file, a synthetic test, or an agent's estimate of its own usage is **not a score**.

## Frozen inputs

The frozen v0 language is commit `5e314468b35cb3e51d96510554c45de4dddf127f`; the runner reads the spec directly from that commit, and checks the native compiler's image provenance. A later repaired language requires its own commit and a locked development decision. A release tag is independent of these checks.

Harbor-30 v1 privately commits to SHA-256 **aec7649908d902e3725a106f0fb22806cd8220c55343adaffc9e79fafcc3ead9** for its manifest. It includes 30 original, single-file tasks: 6 algorithm, 6 text/data, 6 exact-numeric, 8 small applications and 4 repairs/extensions of existing programs. The two distinct legacy programs are 170–230 source lines in each language and are split **by program family**. Of 390 fixtures, 30 are visible and 360 are hidden. The 20 development tasks and 10 confirmation tasks were assigned before any Thorn solutions or model trials. The private pack follows `tasks/ID/task.md`, `tests/N.in`, `tests/N.out`, with language-specific starter files where applicable. It includes no completed Thorn solution. Compiler, grammar, runtime and builtins are unchanged.

All expected outputs agreed across three separately implemented references (two Python and one JavaScript). Checks include streaming vs exhaustive or history-based algorithms; one maintenance reference exercises the existing Python starter plus the requested change. The same implementation author wrote the references: this is cross-implementation evidence, **not three independent reviewers**. Four visible maintenance outputs were accepted by three-way consensus; the other 26 visible outputs were also hand-calculated. All 10 maintenance starters passed all 260 applicable old-behavior checks in five languages (six native builds); for all 20 task/language pairs, multiple tests distinguish the unmodified program from the requested change. The shared original legacy behavior was rendered from a common definition, not independently invented five times.

Keep the private pack, transcript directories, weights, config, approval and checkpoints **outside the public repository**. Do not expose the graders, examples from the confirmation tasks, references or model answers in a public branch, model tools, shared training data or development review. After the final evaluation and release decision, the pack and publishable raw records can be released for reproduction. Until then, the public hash establishes exactly what will be disclosed; it does not allow an outsider to reproduce held-out results alone.

## Entry points (Python 3.11+, no third-party packages)

```sh
python eval/test_eval.py
python eval/run.py audit --corpus /private/harbor30
python eval/run.py plan --corpus /private/harbor30 --config /private/study.json
```

Copy `enrollment.example.json` outside the repository. Its placeholders intentionally fail validation. Enroll one pinned frontier Responses snapshot and **two distinct open-weight code models**, not replicas of one model. Record exact provider ID, sampling settings (including reasoning effort where relevant), model and tokenizer revisions, content manifest and engine image hashes, chat template and dedicated serving command. Make a private attestation `<model-id>.json` for each vLLM instance with the identical `model`, `revision`, `tokenizer_revision`, `weight_manifest_sha256`, `engine_sha256`, `sampling` plus `serving_command`, `hardware`, and `template_sha256`. Hash the actual served shards/config/tokenizer files, not the model name. Keep credentials out. Check these records against the actual servers: an API echo of a model alias does not prove what weights it serves. Dedicated vLLM servers must expose the same pinned, rendered chat template through [the chat-tokenization endpoint](https://docs.vllm.ai/en/v0.34.0/api/vllm/entrypoints/serve/tokenize/protocol/) and [native cache details](https://docs.vllm.ai/en/stable/serving/online_serving/openai_compatible_server/); reject template/count mismatches. The run coordinator uses loopback endpoints (separate trusted SSH tunnels are possible); candidates cannot use them.

Use the actual dated price source for input, cached input and output for the selected frontier snapshot, and verify input-count calls are free before putting zero in the quote. A 3-attempt, 3-repeat development design enrolls 20 × 5 × 3 = 300 trials per model: **300–900 generation calls per model**. Ten confirmation tasks add 150–450 per model, per frozen language variant. The all-uncached maximum in USD for one frontier split is
`max_calls * (max_input * input_rate + max_output * output_rate) / 1e6`.
This is a conservative ceiling, not a prediction. The default limits are 32,768 input and 8,192 output tokens per request. A second before/after confirmation variant is a separate run, quote, and total. Keep a provider-side budget limit as a backstop. No paid model call belongs in CI.

## Isolated judge

On a dedicated **disposable Linux/amd64 VM** with Docker, no host secrets in images, a supported default seccomp policy and no socket mounted in containers:

```sh
export THORN_DISPOSABLE_JUDGE=1
python eval/build_judge.py --output /private/verified-judge.json
```

The builder selects only compiler sources from the exact language commit plus the reviewed grading entry point; it never sends the working tree to Docker. The three base image digests (Rust 1.92, Node 24, Python 3.13) are pinned. Record the resulting image ID from the preflight in the run config; content-addressed inputs need not produce a bit-identical image across Docker builders. No task pack or API key in build context or image. Preflight actually checks a vetted standalone program in **all five languages** before scoring. Every compile/run pair gets a new container, no network or host mounts, an unprivileged user, dropped capabilities, a read-only root, limited temp storage, memory, CPU, file sizes, PIDs, output and wall time. It sees only source and one stdin. The host compares the private expected bytes; no session, sibling fixtures or compile cache is reused. This is not a claim that containers are VM boundaries: do not run unknown submissions on a personal desktop or beside sensitive services. Local model servers should be separate from the disposable judge. The orchestration process is trusted, unlike submissions.

## Conduct

```sh
# Only after the approved quote, locked enrollments, private pack and disposable judge are ready:
python eval/run.py run --config /private/study.json --corpus /private/harbor30 \
  --out /private/transcripts/dev --attestations /private/attestations --approved-ceiling APPROVED_USD
python eval/report.py /private/transcripts/dev --out /private/dev-summary
```

The config, SHA, model IDs, image, tools and randomized trial order are pinned in the header. Each trial gets only its problem, one visible example, its own language's original starter if applicable, and the full v0 ref **only for Thorn**. No browsing, other solvers, references, custom tools or external packages. Ask for one complete standalone source per attempt. Expose only bounded visible diagnostics and allow up to the same budget for all languages. Stop at first **visible** pass, then grade hidden privately, or stop at the cap. A program that fails hidden grading gets no feedback or extra generation; without that rule a hidden oracle would subsidize repairs. Earlier visible-failed attempts cannot have been fully correct. We do not grant baseline-specific patches or shorter diffs for maintenance. This is a test of full-program generation/repair, not the cost of editing a buffer in a tool-enabled IDE.

Request/response transcripts, provider response IDs, returned model, full input/instruction history, native usage and sampler are durably recorded before the next attempt. Separate private wire logs include the request bodies and returned visible responses/usage; authentication headers and hidden reasoning are never recorded. Tokenize ID lists may be omitted, but the raw response has a canonical digest. A failed/missing count, response identity mismatch, transport failure, ambiguous charge, malformed runner response or incomplete cell **blocks** the scored run. Never replace these with zeros or quietly call again. A completed cell in an identical pinned run can be skipped on explicit resume; interrupted cells require manual reconciliation. A model's syntax/type/wrong-output/runtime error or documented resource timeout *is* a measured failure. Error categories from diagnostics are heuristics; preserve originals for review. Compare output as in Phase 1 (UTF-8, line-ending normalization and trailing whitespace tolerance).

## Accounting, uncertainty and confirmation

- Input and output are the provider's actual per-invocation counters. Cached input is a subset of input, and reasoning is a subset of output; neither is added again. Null is unknown, not zero. A full source tokenizer or a token number printed by the model is not a substitute.
- For every Thorn request also use the **same server's native count endpoint** on its actual rendered conversation with and without the teaching reference. Report the marginal difference including framing/boundaries. Require the full native count to match the response's input count. Generic cache statistics do not say which text was cached. With input I, cached C and spec marginal S, uncached spec is bounded by max(0,S−C) and min(S,I−C); report the bounds rather than assigning every hit to the spec. “No discount” uses total logical tokens. These accounting bounds are not an experimentally randomized cache-latency effect.
- Headline cost = all enrolled generation input and output (failed trials included) divided by number of correct tasks. Report input, output, and conditioned-on-success costs to first correct separately, along with pass@1, pass within budget, attempts, and failure classes. Never present a group with zero successes as zero-cost. All five language cells for the same task/model/repetition must exist; missing/abandoned trials are not silently dropped.
- Use 2,000 paired bootstrap draws, sampling whole task families within category, then repetitions inside each task. Keep repetitions and language pairs aligned. Show per-model and per-category intervals, including Thorn-to-each-baseline cost ratios. One maintenance family in a split cannot estimate between-family uncertainty. No interval when there are too few independent families or >5% undefined draws. The intervals describe this small corpus, not all software. Don't pool models to hide a regression.
- Develop fixes only from dev results. Freeze the decision memo, proposed code/spec, cost and a before/after confirmation design **before** using confirmation. Supply the memo digest in each confirmation config and `--dev-decision FILE`. Use the same held-out pack, settings, order and budgets. Where a before/after causal comparison is desired, obtain fresh matched arms, do not substitute different dev tasks as the “before.” Never tune on confirmation and reuse it as held out.
- An optional `codex exec --json` diagnostic is a different agent system. Even if its turn-completed event has `input_tokens`, `cached_input_tokens` and `output_tokens`, a turn may contain multiple requests, tool output, app instructions or retries. The local app-server schema separately exposes last and total breakdowns by thread/turn. These counters do **not** certify the same prompt/call as this study. A Dot's self-estimate, aggregate subscription usage and tokenizing the final file are not interchangeable with native response usage.
- Give the independent reviewer the frozen protocols, source, private raw records, reproduction commands and cost assumptions before offering conclusions. No "phase complete" or performance claim until measured results, independent review and a clean confirmation retest actually exist.
