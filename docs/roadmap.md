# Thorn capability roadmap: Phases 7–24

Phases 1–6 and their status live in [AGENTS.md](../AGENTS.md#status). Phase 6's first long-session study has an independent check of its public evidence, not a final verdict: [report](../bench/report/phase6-long-sessions.md), [phase tracker #56](https://github.com/skylarryan212-maker/Thorn/issues/56), [long-session study #12](https://github.com/skylarryan212-maker/Thorn/issues/12). The [idea catalogue](idea-catalogue.md) is the routing index for all 62 proposals. Neither this roadmap nor that catalogue starts implementation or claims a result.

## How a phase earns its number

A phase delivers a capability people can use, an end-to-end flagship, evidence from a clean checkout, and an explicit scope and review decision. A code port, experiment, or benchmark alone is not a phase. Define the supported targets before implementation. Preserve existing checked semantics unless a separately reviewed language decision changes them. Review high-impact designs and record the actual build, run, and failure-path evidence.

The sequence below is proposed, not a release schedule. Later milestones can move when evidence, dependencies, or contributor interest justify it. Compiler performance continues under [#38](https://github.com/skylarryan212-maker/Thorn/issues/38), and does not acquire a new phase number for each optimization.

## Phase 7: Concurrent services

**Unlock:** Write safe multicore and networked services in Thorn, not just synchronous loopback demos.

**Implementation:** [Worker scopes](tasks.md) and [concurrent Pitwall](../examples/pitwall_pool) with a same-host nginx deployment. [Scope and measurements](decisions/phase-7.md); [concurrency review and native CI](decisions/phase-17.md#phase-7-review). This work is independent of the Phase 6 study.

- Define task ownership, data sharing, cancellation, shutdown, and bounded queues. Start with explicit concurrency; keep sequential programs predictable.
- Develop a supported service deployment path. Use an established external TLS terminator or library rather than inventing a cryptographic stack.
- **Flagship and done when:** Run a concurrent Pitwall-style service end to end. Demonstrate multiple clients, backpressure, cancellation and graceful shutdown, and useful diagnostics for failure cases. Publish throughput, tail latency and peak memory under a stated load. Document the deployment limits rather than making a blanket production-readiness claim.

**Depends on:** Phase 5 projects and native interfaces. Phase 6 findings can inform tooling; no experimental editing feature is a runtime prerequisite.

## Phase 8: User-facing applications and distribution

**Unlock:** Build and share apps with an actual UI, with documented dependency and deployment workflows.

**Implementation:** [Pitwall lap viewer](../examples/lap_viewer), [package transfers and browser builds](projects.md#sharing-source-packages), [measured results and limits](decisions/phase-8.md). [Independent review and follow-up checks](decisions/phase-8.md#independent-review).

- Start with a native desktop app through a supported GUI toolkit. Then add a browser target, for example WebAssembly plus a narrow browser API bridge, without assuming desktop and browser share all APIs.
- Support fetching versioned source packages with integrity checking, explicit lock updates, and an offline/vendor path. A hosted public registry is a separate service decision, not a condition for the compiler to build a shareable app. Keep native dependency execution outside the default path.
- **Flagship and done when:** Build and distribute a lap viewer with shared Thorn logic in the supported desktop and browser targets. A second person can install pinned dependencies, build both targets, and run them from clean instructions. Report artifact size, startup latency, portability, and what the toolkit still handles.

**Depends on:** Phase 5 projects, package locking and C interop; reuses Phase 7 where a service is needed. A desktop prototype can begin earlier without claiming the phase is complete.

## Phase 9: Predictable real-time and numerical software

**Unlock:** Run meaningful simulation and audio workloads with a testable hot-path allocation contract.

**Implementation:** [Checked numerical kernels](decisions/phase-9.md) and
[fixed-step simulation and paced audio](../examples/realtime).

- Use typed contiguous buffers and suitable math/SIMD support; investigate explicit ownership and layout controls only where profiling justifies them.
- Define a scoped no-allocation guarantee and what external calls it covers. Measure allocation counts and over-budget behavior; don't promise hard deadlines on ordinary desktop OSes.
- **Flagship and done when:** Run a fixed-step simulation and a real-time audio processing example. Verify physics outputs against a reference and document tolerance where floating-point results differ. Report latency distribution, memory use and allocation counts in the marked hot regions.

**Depends on:** Phase 5 project support and measured compiler foundations. Concurrency is useful, but the hot path itself must be independently verifiable.

## Phase 10: Explicit accelerated compute

**Unlock:** Run a meaningful Thorn workload on a GPU through a supported backend, with an explicit CPU fallback.

**Implementation:** [Heat grid](../examples/heat_grid), [buffer contract and hardware measurements](decisions/phase-10.md).

- Specify buffer layout, ownership, transfers, synchronization, and numeric semantics. Start with explicit dispatch and a narrow kernel API. Automatic offload stays research.
- **Flagship and done when:** Run a particle or grid workload through both paths. Publish output agreement, device and host memory, end-to-end time including transfers, break-even size, and the behavior when the accelerator is unavailable.

**Depends on:** A stable numerical buffer model from Phase 9. Prototype backends can precede the final language design.

## Phase 11: Self-hosting and bootstrap

**Unlock:** Build and maintain Thorn's compiler in Thorn, with a reproducible bootstrap procedure.

[Experimental implementation](../bootstrap/README.md) on Linux x86-64 with GCC:
[stage identities, parity checks and compiler costs](decisions/phase-11.md).
The regular optimizing compiler remains the default.

- Port and benchmark the lexer as the first issue, then parser, diagnostics and checker/codegen pieces. Evaluate a hybrid compiler only if a port exposes an actual gap. The existing Rust compiler remains the bootstrap seed; this does not require abandoning C output or replacing the system linker.
- **Flagship and done when:** Starting from the pinned seed, a Thorn-built compiler builds the next compiler and the resulting compiler passes the same language, diagnostic and project suites on supported platforms. Verify repeat-build identity where the toolchain allows it and explain remaining differences.

**Depends on:** Enough project, test, diagnostic and performance support for compiler-scale work. The lexer pilot can start much earlier; neither GPU nor a GUI is a technical prerequisite.

## Phase 12: Constrained and freestanding targets

**Unlock:** Build useful Thorn programs that do not assume a desktop OS or a general-purpose heap.

[The RV64IM sensor example](../examples/sensor) runs on an emulated board:
[contract, measurements and scope](decisions/phase-12.md). This target is
in the default compiler; it does not extend the experimental bootstrap CLI.

- Define a supported bare-metal target and explicit memory and platform boundaries. Introduce low-level or unsafe primitives only after reviewing and documenting their contracts.
- **Flagship and done when:** Run a freestanding program in a repeatable emulator or on a supported board. Report binary size, peak stack and heap use, and verified behavior when resources are exhausted. OS components and inline assembly are possible extensions, not prerequisites for this first freestanding milestone.

**Depends on:** Clear resource contracts and a portable toolchain. Record hardware claims per target.

## Phases 13–24: From working examples to supported software

The [detailed plan](roadmap-13-24.md) compares Thorn with established language ecosystems. Each planned phase has a new user-facing capability, end-to-end flagship, testable exit criteria and dependencies. Phase 13 has a [candidate](decisions/phase-13.md) under [#85](https://github.com/skylarryan212-maker/Thorn/issues/85); it still needs [an outside trial](https://github.com/skylarryan212-maker/Thorn/issues/88). The [Phase 14 library](decisions/phase-14.md) merged in [#89](https://github.com/skylarryan212-maker/Thorn/pull/89). The [Phase 15 release workspace](decisions/phase-15.md) merged in [#92](https://github.com/skylarryan212-maker/Thorn/pull/92). The [Phase 16 data workflow](decisions/phase-16.md) merged in [#105](https://github.com/skylarryan212-maker/Thorn/pull/105). The [Phase 17 API](decisions/phase-17.md) requires an independent human deployment and rollback under [#106](https://github.com/skylarryan212-maker/Thorn/issues/106). The [Phase 18 dashboard](decisions/phase-18.md) uses the local preview without satisfying that operator trial ([#114](https://github.com/skylarryan212-maker/Thorn/issues/114)). Phase 6 and ongoing compiler performance work remain separate.

| Phase | Planned capability |
| --- | --- |
| 13 | [Install, build, and debug Thorn on a clean machine](roadmap-13-24.md#13-install-build-and-debug-thorn-on-a-clean-machine) |
| 14 | [Reusable libraries and safe native integration](roadmap-13-24.md#14-reusable-libraries-and-safe-native-integration) |
| 15 | [Share and maintain dependencies between projects](roadmap-13-24.md#15-share-and-maintain-dependencies-between-projects) |
| 16 | [Build reliable data applications](roadmap-13-24.md#16-build-reliable-data-applications) |
| 17 | [Deploy and operate a web service](roadmap-13-24.md#17-deploy-and-operate-a-web-service) |
| 18 | [Build interactive apps people can install and use](roadmap-13-24.md#18-build-interactive-apps-people-can-install-and-use) |
| 19 | [Let agents understand and safely edit real projects](roadmap-13-24.md#19-let-agents-understand-and-safely-edit-real-projects); [query preview](decisions/phase-19.md) |
| 20 | [Fast edit, check, build and test at project scale](roadmap-13-24.md#20-fast-edit-check-build-and-test-at-project-scale); [optional edit loop and build trade-offs](decisions/phase-20.md) |
| 21 | [Reusable multicore and GPU numerical computing](roadmap-13-24.md#21-reusable-multicore-and-gpu-numerical-computing) |
| 22 | [Supported firmware on a physical board](roadmap-13-24.md#22-supported-firmware-on-a-physical-board) |
| 23 | [Resource limits, failure handling and diagnosable systems](roadmap-13-24.md#23-resource-limits-failure-handling-and-diagnosable-systems) |
| 24 | [A stable Thorn 1.0 and a maintainable ecosystem](roadmap-13-24.md#24-a-stable-thorn-10-and-a-maintainable-ecosystem) |

## Outside the phase gates

Roadmap gates are not promises of blanket Rust or JavaScript parity. [Bounded research](https://github.com/skylarryan212-maker/Thorn/issues/61) holds ideas such as general optimization search, automatic algorithm replacement, broader proof systems, and a direct native backend. A good experiment can change the roadmap later, but does not become a requirement just because it is listed.
