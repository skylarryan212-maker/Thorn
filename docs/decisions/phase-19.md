# Phase 19: compiler facts and checked rename plans

[Try the Strategy maintenance fixture](../../examples/strategy) · [#57: query prototype](https://github.com/skylarryan212-maker/Thorn/issues/57) · [#58: rename prototype](https://github.com/skylarryan212-maker/Thorn/issues/58)

## Decision

Expose one opt-in `thorn query` command, not a second type checker or an alternative editor protocol. The compiler already resolves imports, instantiates functions and knows which declaration a call uses. Queries retain just enough of that work to identify source tokens and report the checked signature or type. They capture final successful specialization passes, not tentative resolutions from inference. An ordinary check or build does not collect this index. No change to Thorn syntax, default diagnostics, C emission, packages, or the editor server.

The tool uses one selected v1 project's on-disk sources, its top-level test entry points and its locally verified source dependency graph. It uses the same roots as the ordinary compiler for each application, test, source library or C-exporting library. In an application or test, an uncalled typed function is not promoted to a checked root: it might change inferred types elsewhere. The CLI never runs project code, locates or invokes a C compiler, refreshes pins, downloads dependencies, consults Git, or applies edits. Do not infer runtime behavior from a passing query.

## Protocol

All successful queries return one JSON object with `version:1`, project name/version, `scope:"project-disk"` and a SHA-256 `snapshot`. The fingerprint includes file and module identities, exact source bytes, manifest, verified lock and packaged language inputs. It is a revision identifier, not a permission token or a signature. Paths are project-relative with slashes; library wrappers are identified as virtual locations. Raw UTF-8 byte ranges are zero-based and half-open, while line and code-point column are one-based. Offsets into CRLF files refer to actual disk bytes, not normalized compiler text.

| Command | Result |
| --- | --- |
| `thorn query snapshot` | Identity, checked roots, generic/indirect coverage and ordinary structured parser/type diagnostics. |
| `thorn query deps` | Verified pinned versions, SHA-256, paths and direct/transitive flags. Does not repair a missing pin or run a checker. |
| `thorn query symbols [PREFIX]` | Declaration IDs, names, kinds, locations and observed types/signatures, optionally filtered by short or qualified name. |
| `thorn query inspect FILE BYTE` | The symbol or reference covering the byte. `exact:false` or an empty binding list means use ordinary source inspection, not a guessed target. |
| `thorn query refs SNAPSHOT SYMBOL` | Known textual references by location. See `complete`, `unresolved` and `truncated` before drawing a conclusion. More than one definition can be possible at a generic method site. |
| `thorn query rename SNAPSHOT SYMBOL NEW_NAME` | A fully checked plan of `at`, `old` and `new` edits, or a refusal with no edits. Never writes. |

A symbol ID is `file@byte` and only has meaning with its snapshot. Exact references identify the same token across names such as `crew.estimate` and `stint.estimate`. An indirect call can identify the local being called; that does not identify every runtime destination. Coverage counts observed indirect calls, not unique dynamic targets. Some non-function bindings, including captures and enum uses, are still partial. Empty `types` means no inferred type/signature was observed for that declaration. The same source can have different checked signatures. Diagnostics can make global coverage partial even where an individual binding is known. Editor buffers aren't included; save or inspect them in the editor before relying on the plan.

Queries cap top-level result lists at 24 and list at most eight types per result, with total counts. A reference site lists at most eight possible definitions, with `definitionCount` and `definitionsTruncated` to mark omissions independently of the site list's `truncated`. `refs` always includes the queried definition in each returned site's list even if it sorts past the cap. Duplicate diagnostics at the same location are only shown once. This prototype reads at most 256 sources and 32 test entry points into its index, with a 256 KiB file limit and 2 MiB snapshot limit. Package loading uses the existing local verifier. The reader doesn't resolve signed registry workspaces. There is no interactive background index, cache, cross-project search or LSP integration.

## Rename scope and validation

This pilot renames **named functions in an application-owned source**, not locals, type/field names, imports, dependencies, library exports or native projects. The name must not already occur as an identifier in the snapshot, be reserved, or change module visibility. Disjoint shadowed bindings stay untouched. Comments and literal string text aren't identifiers; expressions inside strings are.

No plan is returned for any parse/type failure, an unobserved declaration, a possibly relevant unchecked identifier, ambiguous binding, an edit in a pinned dependency or more than 64 edits. A deliberate restriction: when the tool can't establish an old spelling is unrelated, it refuses rather than searching and replacing. This includes references in uninstantiated code. It can't certify callers outside the selected project.

The tool applies the proposal **to copied inputs** and rechecks the same application and test roots. The edited tokens must still resolve to the renamed declaration, and other observed bindings must agree at their shifted positions. Package ownership comes from the resolved module graph, not the directory spelling: a pinned package under src/ stays read-only. The tool also checks the snapshot again before returning. Before you apply a plan in an editor, check its expected bytes again. This is not transactional editing, a runtime equivalence proof or protection from unsaved buffers. No automatic Git activity.

## Offline evidence and remaining gate

- The Strategy replay queries two pinned packages, resolves four references to the selected function (including aliasing, a receiver method and an interpolation), and returns five edits across three files. The opted-in run leaves all files unchanged, respects UTF-8/CRLF byte offsets and leaves a same-spelled `estimate` parameter alone.
- The compiler regression exercises a stale snapshot; distinct parser errors with normalized paths; unchecked functions; generic method sites with two and ten possible definitions; a function-typed call; stale vendored bytes; a collision, a read-only dependency and a truncated response. Application and test type errors agree with ordinary checks, source library roots remain checked, and C library checks enforce their actual export rules. These checks run with an intentionally unavailable C compiler.
- The replay then applies the plan in a disposable copy and compares it with independently specified ordinary text edits in another Thorn copy and an equivalent three-package Rust workspace. Baseline, rename and reserve-policy changes match exact expected output in all three arms (nine successful runs, with tests before each). The two Thorn trees match byte-for-byte immediately after the rename. No provider or model is invoked.
- Windows x64 used Rust 1.92.0, Python 3.13 and Zig 0.17.1 for native builds. Strict Clippy and formatting passed. An ordinary compiler A/B produced identical generated C for 162 runnable golden programs (118 v0 and 44 v1). No speed or RAM claim follows from this check.

This lands the **opt-in tooling slice**, not the Phase 19 model trial. The first independent Phase 6 baseline is [#91](https://github.com/skylarryan212-maker/Thorn/pull/91); broader [#12](https://github.com/skylarryan212-maker/Thorn/issues/12) and [#56](https://github.com/skylarryan212-maker/Thorn/issues/56) remain open. The matched source and acceptance script are the control, not a measurement of agent behavior. Before recommending a default, compare with and without queries in pinned multi-turn sessions. Measure accepted milestones, native cumulative tokens, tool calls, retries and elapsed time. Coordinate that trial with [#93](https://github.com/skylarryan212-maker/Thorn/issues/93); do not count compact JSON or fewer manual steps as token savings.
