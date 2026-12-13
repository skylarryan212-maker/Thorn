# Phase 15: signed releases and reproducible workspaces

Candidate for [#90](https://github.com/skylarryan212-maker/Thorn/issues/90).
[Try it](../../examples/workspaces) · [Command reference and recovery](../projects.md#release-workspaces)

## Decision

Keep ordinary project locks and Phase 8 source packages compatible.
A separate `thorn workspace` command handles versioned dependencies; it
does not teach ordinary builds to fetch, trust or relock anything. Use a
small release directory instead of requiring a registry, service account,
dependency hook or new Cargo dependency. Staging a release **does not upload
it**. Use explicit local files or a direct HTTPS base via the same bounded
curl transport as Phase 8 (no redirects, 60 seconds per request).

- A publisher signs a complete name-specific index with Ed25519 through
  [OpenSSL 3](https://docs.openssl.org/3.5/man1/openssl-pkeyutl/). The
  consumer pins the public key separately for each name; the DER wrapper
  follows [RFC 8410](https://www.rfc-editor.org/rfc/rfc8410.html#section-10.1).
  Every locked read, even offline, verifies both this signature and SHA-256
  digests. Keys in downloaded data are never used to decide whom to trust.
- Resolve all members as one graph, exactly one version of each name, with
  exact or [caret-style](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#caret-requirements)
  requirements. Visit owners and dependencies in lexical order, trying
  newest numeric version first. Backtrack on incompatible constraints and
  reject cycles. A published dependency cannot be silently replaced by an
  editable member. A bad signature or unavailable publisher fails the
  operation rather than causing a version downgrade.
- Persist verified objects and complete lock snapshots by digest. The
  current lock is replaced last, in the same directory. Offline restore of
  an older version uses `rollback` and a saved lock with its object set;
  `restore` can download missing objects by exact identity. No implicit
  repair of changed files. Only the member projects are built and tested.
  Source dependencies are compiled as modules, not executed as installers.
- For Phase 14, a release can carry its own private C adapter. Keep it
  disabled until explicitly approved by package name on that build/test.
  Copy only the already verified native sources to a fresh private directory,
  pass the same checked bridge declarations as an ordinary native project,
  and allow only that package to import its bridge. Review sources with
  `inspect`. This consumes library sources through `pkg.NAME`, not a binary
  ABI; the original `library-v1` static build is still the C/C++ host path.

## Format and limits

The v1 index consists of an LF-terminated `thorn-releases-v1 NAME PUBLIC_KEY`
header, ascending `VERSION SOURCE_DIGEST [DEP@REQUIREMENT ...]` lines, then
`ed25519 SIGNATURE`. The signature covers all prior bytes including the LF.
Version records carry the dependency constraints so resolution can be done
without downloading or executing every candidate. Check them again against
the manifest in the selected digest-verified source image. Digest, public
key and signature fields are lowercase hex. A lock pins the full signed
index snapshot as well as the release digest, so a newer catalogue can
change the lock ID even if its chosen version is unchanged.

Release images use the Phase 8 record encoding (u64 big-endian byte count
followed by UTF-8; normalized LF). Records: `thorn-release-v1`, manifest,
then unique sorted pairs of key and text. Keys are `src/DOTTED_MODULE`
or, for a library with a bridge, `native/bridge.abi`, `native/bridge.c`
and portable flat `.h` headers excluding `thorn.h`. A package cannot
supply arbitrary paths, modes, build flags or executable hooks. Other
project files, including tests, are not distributed; handle licenses and
notices separately.

- At most 32 total members and configured publishers, 128 versions per
  index, 1 MiB per signed index, 4,096 resolution states. A graph exceeding
  the search cap needs narrower requirements. No prereleases or automatic
  key rotation. An explicitly trusted signer can still publish bad code.
- Up to 8 MiB per source image, 64 MiB total selected images, 1,024 modules
  and 64 native files per image. One private native bridge per workspace.
  These are format/processing limits, not a process-memory guarantee.
- Verify the workspace, signer pins and tools through a trusted source.
  Reject a changed or omitted locked version under the same key during an
  update. No independent freshness guarantee, revocation service, transparency
  log, process isolation or assurance of the safety of signed code.
  Do not approve native code without review. Do not execute untrusted apps
  or tests. The local fixture keys do not sign a public release.

## Evidence and limits

Linux x86-64, Rust 1.92.0, GCC 14.2, Python 3.12, curl 8.14.1 and
OpenSSL 3.5.10. The clean Phase 14 base `5f50e5e` passed 165 workspace tests
with one optional browser test ignored. With the candidate, 168 passed,
one ignored; the optional browser test was explicitly rerun with Zig 0.17.1
and Node 24.24.0 and passed. Formatting and strict Clippy passed.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
THORN_CC=gcc cargo test --locked --workspace
cargo test --locked --test projects browser::run_the_generated_browser_command -- --ignored --exact
THORN_CC='gcc -DTHORN_DEBUG_ALLOC' cargo test --locked --test release_workspaces
THORN_CC='gcc -fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all -fno-pie -no-pie' \
    ASAN_OPTIONS=detect_leaks=0 cargo test --locked --test release_workspaces
```

The [end-to-end replay](../../examples/workspaces/verify.py) passed with
GCC, the runtime debug allocator and ASan/UBSan. LeakSanitizer was disabled
under the traced runner. The Linux integration test calls a real CLI in
temporary local Git repos with two disposable signing keys. It independently
verifies the staged signature with OpenSSL, serves temporary assets over
loopback TLS, resolves direct, editable and transitive dependencies, and
tests changed input, conflicts, malformed metadata, an unavailable source,
wrong signer, no verifier, denied native code, private bridge visibility
and no arbitrary build hooks. It verifies a clean restore from one old lock
after newer releases exist, then exercises a new decoder and repeats the
build with no live publisher, no existing targets and a fresh compiler
cache. For old and new decoders, both app outputs agreed with the expected
packet results after rollback and redo. This is **behavioral parity**, not
a claim of bit-identical native binaries.

As a separate clean-checkout test, `python3 preview/package.py
0.1.0-preview.15 OUT` built a local candidate from the exact committed
code, not uncommitted sources. Installing that ZIP with the Phase 13
launcher and its locally verified SHA-256 and pointing
`python3 examples/workspaces/verify.py --thorn BIN` at the installed
compiler passed the same two-repository replay. The ID was a disposable
local label, not a public preview or a substitute for the human trial.

This workflow targets the default Rust-built CLI on Linux for now. The
portable Rust tests and ordinary native compiler CI remain in place for
Windows and macOS. The signed HTTPS exercise is Linux-only: no Windows
OpenSSL installation, macOS signing workflow, public service, external
publisher, key custody process, real-world uptime, new self-hosted commands
or speed claims were tested. The outside Phase 13 trial remains separate.

## Independent review

A separate OpenAI reviewer checked [PR #92](https://github.com/skylarryan212-maker/Thorn/pull/92)
at `3a67e9a` against `5f50e5e` in a fresh clone. Two changes followed:

1. An exact relay requirement was blamed for a conflict between its
   telemetry 2.x dependency and a second member's telemetry 1.x constraint.
   The resolver now skips versions already ruled out, names the conflicting
   requirements and distinguishes an exhausted search from a conflict.
2. An update could replace a working lock with two native adapters, which
   no build could use. The snapshot now rejects that combination before
   switching locks. The regression test adds a second adapter through a
   transitive update, then rebuilds both apps with the unchanged old lock.

On the corrected Linux code, formatting, strict Clippy and 168 workspace
tests passed, plus the separately enabled browser test. The expanded
loopback replay passed with GCC, the debug allocator and ASan/UBSan
without leak detection. Separate local CLI fixtures hit the 4,096-state
limit, solved a compatible graph, read the pre-PR bridge lock with an empty
PATH and ran the original bridge example without changing its lock.
The native matrix checks ordinary Windows and macOS builds, not the
Linux-only signed HTTPS replay.
