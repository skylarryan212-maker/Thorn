# Phase 24: rehearse a release before promising compatibility

[Run the private kit](../../preview/RELEASE-REHEARSAL.md) and see
[#132](https://github.com/skylarryan212-maker/Thorn/issues/132).
This is a release-readiness candidate, not a stable release, a new
edition, a support policy in force or a recommendation to tag anything.

## What changes

Keep the Phase 13 archive shape and pin-aware installer. The new rehearsal
chooses exact, already merged compiler revisions, verifies their provenance
against the local Git history and builds in fresh directories. Each
candidate's reported version/source, target and SHA-256 are checked.
Builds are offline after setting up the pinned tools. Separate RC2 builds
must produce identical ZIP bytes on the same host/toolchain. The existing
preview and all normal Thorn and project defaults are unchanged.

| Role | Private version | Compiler source |
| --- | --- | --- |
| Original toolchain | `0.1.0-preview.2400` | `d17fa9cf337f5c0e1158770566e74cb3d0efcda7` |
| First candidate | `0.1.0-preview.2401` | `2c4799b95e61d29c1015cfc75e696c3a6b9f6b16` |
| Second candidate | `0.1.0-preview.2402` | `683108de5f33979c7d8c3fdccef4e3fb98529e14` |

The backwards-compatibility corpus uses the same older projects with
every compiler. Strategy checks the installed compiler, actual printed
output, tests, explicit dependency upgrade and exact offline lock
restore. On Linux the Paddock fixture inherits one committed database
across both upgrades, rejects an ordinary invalid batch each time,
keeps new writes during compiler rollback, and verifies an older backup
in a separate directory. The verifier probes the private Unix socket
and reads SQLite independently. This is not the TLS operator trial,
and it exercises an unchanged database schema, not a migration system.

The [release checklist](../../preview/RELEASE-REHEARSAL.md#review-gates-before-any-public-release)
keeps pin rollback, dependency rollback and data restore separate. It
includes proposed boundaries for stable versus experimental APIs,
deprecation and migration, private reporting, patch ownership and
the evidence an independent maintainer needs.

## What is not done

There are no installed external adopters or stable platform promises in
this receipt. The real two-project/two-candidate upgrade trials and
independent release approval remain open. [Preview operator #88][install],
[service operator #114][deploy], [other GPU family #126][gpu] and
[physical board #128][board] keep their actual evidence requirements.
Passing this rehearsal and reviewing its code cannot close those gates.
The published and independently checked [Phase 6 outcome][study] exists;
the broader evaluation [#12][sessions] and [#56][learnability] are open.
A favorable token result and a self-hosted replacement compiler are not
requirements for 1.0.

[install]: https://github.com/skylarryan212-maker/Thorn/issues/88
[deploy]: https://github.com/skylarryan212-maker/Thorn/issues/114
[gpu]: https://github.com/skylarryan212-maker/Thorn/issues/126
[board]: https://github.com/skylarryan212-maker/Thorn/issues/128
[study]: ../../bench/report/phase6-long-sessions.md
[sessions]: https://github.com/skylarryan212-maker/Thorn/issues/12
[learnability]: https://github.com/skylarryan212-maker/Thorn/issues/56
