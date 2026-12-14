# Strategy: maintain a pinned, multi-package project

Strategy estimates fuel for three race stints. The application owns the report, **pitfuel 1.1.0** supplies fuel consumed and reserve, and its dependency **trackscale 0.3.0** clamps negative readings. All sources are local and the two dependency pins are checked against `thorn.lock`. No service or model is needed.

From this directory, with the project's normal C toolchain and `thorn` on PATH:

```sh
thorn deps
thorn test
thorn run
```

The sample reports Vega at 7,300 mL, Aster at 470 mL and North at 350 mL. This is a small maintenance fixture, not a simulator or real fuel recommendation.

## Inspect before changing the API

```sh
thorn query deps
thorn query symbols burn.estimate
thorn query inspect src/report.th BYTE
thorn query refs SNAPSHOT SYMBOL
thorn query rename SNAPSHOT SYMBOL forecast_burn
```

Copy the full `snapshot` and `id` values from `symbols` into the last two commands. `inspect` takes a zero-based byte offset; use the `start` value returned by a reference so it stays correct after edits. This example's `estimate` is used as a receiver method, a named function value and in two tests. A parameter in `adjust.th` happens to have the same spelling and is not renamed.

`rename` returns an in-memory checked plan with byte ranges, old text and new text. It does **not** apply the plan. Confirm that the snapshot and expected bytes still match, then edit and run the same tests you normally would. [Query protocol and limits](../../docs/decisions/phase-19.md).

## Replay the comparison

From the repository root, using the built CLI (add `.exe` on Windows), Python 3 and the normal C toolchain:

```sh
cargo +1.92.0 build --locked
python examples/strategy/replay.py --thorn target/debug/thorn
```

The replay creates disposable copies. One Thorn copy uses the validated plan. A second Thorn copy and the Rust reference use ordinary text edits, with no query tool. All three run matching tests and compare complete output before renaming, after renaming and after adding a 200 mL minimum reserve. Both Thorn source trees must match byte-for-byte after the rename. The Rust control is its own offline Cargo workspace with the same three package roles. Its dependencies are local.

Use `--query-only` for the regressions without a C toolchain, model, GUI or network. In addition to the healthy project, it checks stale source, broken tests, an uninstantiated generic, conflicting method bindings, stale vendored data, query limits and a dynamic call. This is an automated maintenance comparison. It does not measure an agent's token use, retries or time.
