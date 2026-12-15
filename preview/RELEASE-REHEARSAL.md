# Rehearse a Thorn release without publishing it

**Private candidates, not Thorn 1.0.** This procedure exercises artifacts,
two compiler upgrades and recovery. It does not create a tag, upload a ZIP,
sign a binary, deploy a service publicly, or establish stable support.
Track [Phase 24 #132](https://github.com/skylarryan212-maker/Thorn/issues/132).

## Build and check the local candidates

Use a trusted clean checkout with the history of the three pinned revisions.
This is the maintainer path. Install Python 3.12+, Rust/Cargo 1.92.0 and the
usual native linker and C tools for your host. Set `THORN_CC` if needed.
Use a short output path on Linux, where Unix socket path lengths are limited.

~~~sh
python -u preview/release_rehearsal.py
# Or retain the ZIPs, synthetic databases and receipt in a new private directory:
python -u preview/release_rehearsal.py --out ../private-thorn-trial
~~~

The program packages three already reviewed commit IDs, builds RC2 twice
in separate fresh directories, and fails if the second ZIP differs by even
one byte. The version, target, source revision, ZIP hash and compiler hash
are recorded in `receipt.json`. These checks use the same host/toolchain,
not independent builders or different SDK versions. Only the opt-in build
uses source-path remapping and a deterministic Windows linker flag. Nothing
changes in the default compiler, normal packaging or project execution.

The IDs `0.1.0-preview.2400`, `.2401` and `.2402` identify the baseline
and two successive private candidates for this rehearsal. Do not reuse
an identifier for different bits on the same target when giving them to
testers. Keep an earlier verified installation instead of overwriting it.

## Candidate compatibility envelope

| Test host | C build tool | What the rehearsal checks |
| --- | --- | --- |
| Linux x86-64, glibc | GCC | Native Strategy and Paddock through both toolchain upgrades; Paddock on a private Unix socket, SQLite schema 1, no TLS/proxy deployment trial |
| Windows x64 | Zig 0.17.1 C driver | Native Strategy and local path-package lock rollback |
| macOS Apple silicon | Apple Clang | Native Strategy and local path-package lock rollback |

Each job requires verified preview archives, separate project pins and
exact sample outputs. See the run receipt for the OS, tools and observed
results. A row is a test target, not a minimum supported OS version,
installer signing/notarization claim or universal support guarantee.
No Intel macOS, musl, Windows ARM, mobile, second GPU, physical board,
public service or experimental self-hosted compiler support is established.

The compatibility corpus keeps the original Strategy project and lock:
both dependency releases are local fixtures, and a build refuses changed
requirements before the requested relock. The original manifest and lock
are restored without consulting a publisher. Paddock's ordinary API and
existing database continue to work across both upgrades. Compiler rollback
keeps new committed laps; a separate restored snapshot contains only the
earlier laps. This is not evidence for arbitrary source, foreign ABI, or
database schema changes.

## Give an independent tester the inputs, not the result

An operator uses a clean, unprivileged account or disposable machine. No
Rust or compiler checkout is needed for installation. Provide the
[preview launcher](thornup.py), the three matching ZIPs, a clean copy of
each real project's old sources and verification fixtures, and the
reviewed expected outputs. Independently authenticate the launcher and
the intended version, target, source commit and archive SHA-256. A hash
from the same untrusted download cannot authenticate the publisher.

Use the [preview installer instructions](README.md#install-and-run) with a
new private `THORN_HOME`. Here `thornup …` means
`python -I /path/to/thornup.py …`. Install the baseline, then from each project:

1. Pin the baseline and record `thornup exec version`, `check`, `build`,
   `test` and the project's representative output. Save a consistent copy
   of its state and retain its exact dependency inputs.
2. Install RC1 by its independently authenticated digest. Check that
   installing it alone did not change the project's pin; then pin RC1 and
   run the same checks. Repeat for RC2. Stop on a mismatch and record what
   the instructions made unclear. Successful installation is not sufficient.
3. Re-select RC1 with `thornup rollback` and rerun the checks. To jump back
   two versions, explicitly `pin` the earlier version; `rollback` switches
   to the previous pin, not an arbitrary older release. Restore separately
   any dependency update and test that old state is still readable.
4. Record the three observed version/source/platform identities, chosen
   dependency and data recovery path, results, and any instructions that
   required help. Redact local paths, logs, project secrets and data before
   sharing results through the agreed maintainer channel.

For the service keep the data state and compiler artifacts separate, and
follow the [Paddock operator guide](../examples/paddock/README.md).
Automation, a repository example and this rehearsal cannot stand in for
two independent maintainers upgrading their real projects (a service and
a native/end-user app) through both candidates.

## Deprecate, migrate, and roll back deliberately

**Draft policy for review, not a current compatibility promise.** A stable
edition should keep its documented language semantics and supported
standard-library APIs between compatible releases. Identify which APIs,
targets and formats are in that scope; label experimental tools as such.
Do not call generated C, internal caches, undocumented library behavior or
arbitrary native layouts stable. A proposed incompatible change needs a
named replacement, a warning with an example, a tested migration path and
its explicit compatibility boundary; remove it only after the published
transition window and independent review. The candidate introduces no
deprecations and sets no removal date or support lifetime.

- **Toolchain:** Pin the earlier verified compiler, rebuild, rerun tests
  and check compatibility. It never changes source or data.
- **Dependencies:** Restore the matching manifest, exact lock and trusted
  vendored sources as one unit. Verify them offline and rebuild. For a
  signed workspace preserve its historical lock and signed assets; use
  [workspace rollback](../docs/projects.md#release-workspaces) instead of
  choosing whatever version is newest. This rehearsal uses the local
  package lock, not a signed registry.
- **Data:** Drain writes before backup and inspect schema compatibility
  before restarting. For compatible schemas leave committed changes in
  place; toolchain rollback is not a data restore. If restoring an older
  snapshot is required, validate it in a separate directory and reconcile
  writes made since it was taken. Do not overwrite good data merely because
  a binary changed.

## Review gates before any public release

- Name the release owner and a backup; verify immutable artifact identities,
  the exact proposed support matrix, a compatibility corpus and reproducible
  builds on every promised target. Review the claims, migration/restore
  instructions, and report evidence independently before approval.
- Resolve applicable outside-trial and hardware gates. Keep [#88][install],
  [#114][deploy], [#126][gpu] and [#128][board] open until their actual
  evidence exists. No emulator, fixture, second run by the same worker or
  sample GPU result qualifies a different real target.
- The [published Phase 6 study][study] satisfies the need for a published
  outcome, not the outstanding broader evidence [#12][sessions] /
  [#56][learnability]. A positive token result is not a release prerequisite.
- Review [private security reporting](../SECURITY.md). Before shipping, the
  release owner and backup must agree who acknowledges reports, verifies
  affected versions, keeps patch work private, obtains independent review,
  verifies the corrected builds and coordinates disclosure. Keep protection
  and update decisions explicit; the prototype has no real signing keys or
  automatic update channel. No response-time promise is implied.
- Obtain explicit owner approval for a real release after review and the
  independent upgrade reports. This workflow stops before any publication.

[install]: https://github.com/skylarryan212-maker/Thorn/issues/88
[deploy]: https://github.com/skylarryan212-maker/Thorn/issues/114
[gpu]: https://github.com/skylarryan212-maker/Thorn/issues/126
[board]: https://github.com/skylarryan212-maker/Thorn/issues/128
[study]: ../bench/report/phase6-long-sessions.md
[sessions]: https://github.com/skylarryan212-maker/Thorn/issues/12
[learnability]: https://github.com/skylarryan212-maker/Thorn/issues/56
