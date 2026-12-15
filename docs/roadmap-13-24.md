# Thorn roadmap proposal: Phases 13–24
December 15, 2026 · Phase 13 outside trial pending; 14–16 merged; Phase 17 operator trial pending; 18 installed preview; 19–20 opt-in tooling; 21 measured; 22 emulator candidate with hardware pending; 23 desktop candidate; 24 private rehearsal with release gates open

## What the next twelve phases are for

The first twelve phases proved a wide range of capabilities, often through one intentionally narrow example. The next twelve make those capabilities usable and supportable by people who didn't write the compiler. The gap is mostly libraries, tooling, interfaces and operational reliability, not a need to redesign Thorn's syntax or replace its C backend.

**Baseline:** [Thorn main at the Phase 12 merge](https://github.com/skylarryan212-maker/Thorn/tree/b4eaae7538a97ae9152fa1b75b372445331adfc4), [roadmap](https://github.com/skylarryan212-maker/Thorn/blob/b4eaae7538a97ae9152fa1b75b372445331adfc4/docs/roadmap.md), [project docs](https://github.com/skylarryan212-maker/Thorn/blob/b4eaae7538a97ae9152fa1b75b372445331adfc4/docs/projects.md), and [62-idea catalogue](https://github.com/skylarryan212-maker/Thorn/blob/b4eaae7538a97ae9152fa1b75b372445331adfc4/docs/idea-catalogue.md). Phase 6 is still open; see the [Phase 7 service review](decisions/phase-17.md#phase-7-review) for #69. Keep Phase 4 performance work (#38) running independently.

## What mature ecosystems do that Thorn doesn't yet

| Reference ecosystem | What it makes practical | Thorn gap and where to close it |
| --- | --- | --- |
| [Rust / Cargo](https://doc.rust-lang.org/stable/cargo/reference/publishing.html), [Rust editions](https://doc.rust-lang.org/edition-guide/editions/) | Versioned libraries, package publication, migration and a compatibility model. | Thorn has project commands, packages pinned to source and an experimental v1. It needs easy installation, reusable public library contracts, dependency operations and a stable compatibility promise. 13–15, 24. |
| [Go modules](https://go.dev/ref/mod), [Go net/http](https://pkg.go.dev/net/http), [Go diagnostics](https://go.dev/doc/diagnostics) | An integrated path from dependencies to deployable services and profiling. | Thorn has a bounded local service and a documented proxy example. It needs a supported deployment recipe, streaming and operational visibility before people can rely on it for a service. 15, 17, 20. |
| [Python standard library](https://docs.python.org/3/library/), [SQLite](https://docs.python.org/3/library/sqlite3.html), [PyPA packaging flow](https://packaging.python.org/en/latest/flow/) | Get data work done quickly using common libraries, and distribute ready-to-install extensions. | Thorn's standard library exists but has much narrower coverage. Prioritize streams, persistence and portable distribution ahead of trying to recreate all of Python's libraries. 13–16. |
| [TypeScript project references](https://www.typescriptlang.org/docs/handbook/project-references.html), [Node streams](https://nodejs.org/api/stream.html), [browser host APIs](https://developer.mozilla.org/en-US/docs/WebAssembly/Guides/Concepts) | Work across larger projects, use async streams, and access the browser's real UI and platform APIs. | Thorn currently has JSON diagnostics and an LSP, plus a narrow Wasm host for a lap viewer. Add actionable editor capabilities and small typed bindings to actual UI/API behavior. Keep HTML/CSS and the host ecosystem. 17–20. |
| [C++ ecosystem via CMake](https://cmake.org/cmake/help/latest/guide/user-interaction/), [Rust platform tiers](https://doc.rust-lang.org/rustc/platform-support.html), [Embedded Rust](https://doc.rust-lang.org/stable/embedded-book/) | Integrate into existing native builds and document which physical environments actually work. | Thorn has a typed C bridge and a scalar RISC-V emulator example. Add a durable ABI, support levels, and one tested physical target before widening the matrix. 14, 22, 24. |
| [Rayon](https://docs.rs/rayon/latest/rayon/), [Khronos compute and synchronization](https://docs.vulkan.org/guide/latest/compute_shaders.html) | Reusable data parallelism, explicit device resources, and synchronization. | Thorn has safe isolated worker batches and one OpenCL workload. It needs reusable typed buffers, practical parallel algorithms and measured transfer costs. 21. |

These are comparisons to ecosystems, not claims that a compiler alone supplies their libraries. AI-first tooling is Thorn's chance to be distinct, not a reason to copy every feature.

## Proposed phases

### 13. Install, build, and debug Thorn on a clean machine
- **Status:** [Candidate and limits](decisions/phase-13.md), [test instructions](../preview/README.md). Track the outside installation trial in [#88](https://github.com/skylarryan212-maker/Thorn/issues/88) under [#85](https://github.com/skylarryan212-maker/Thorn/issues/85).
- **Unlock:** A first-time developer can install a versioned preview on Windows, macOS or Linux, open a project, run a test, and debug it. Ship verified artifacts, a toolchain check, a starter template and Thorn-source stepping for the supported development profile. Use existing debug adapters where practical ([DAP](https://microsoft.github.io/debug-adapter-protocol/overview)); don't promise useful stepping in optimized builds yet.
- **Flagship:** A working telemetry CLI release that someone outside the compiler team installs, builds, debugs and updates from public instructions.
- **Done when:** Clean-machine runs on all stated OS/architecture pairs demonstrate install, workspace-local version pin, diagnose a missing native tool, run, breakpoint/stack trace, upgrade and rollback. Document native jobs separately from cross-builds. No language-stability promise yet.
- **Depends on:** Phases 5 and 8. Use #67's dev build if verified; keep release behavior unchanged.

### 14. Reusable libraries and safe native integration
- **Status:** [Native static library reviewed](decisions/phase-14.md#independent-review) and merged in [#89](https://github.com/skylarryan212-maker/Thorn/pull/89). [Build both independent consumers](../examples/telemetry).
- **Unlock:** Library authors can expose clear typed APIs and reuse native libraries without every application maintaining a custom bridge. Document package-facing types, errors, and change rules. Start with a narrow C-compatible ABI in both directions: owned/borrowed buffers, opaque handles and explicit release rules. Add a language feature only if concrete libraries expose a real gap.
- **Flagship:** A Thorn telemetry library called from a C or C++ host that in turn uses a native decoder through Thorn's checked wrapper.
- **Done when:** Two unrelated consumers compile from the generated header or published API. Test invalid input, foreign-call failure, and repeated create/use/free on the support matrix. No C++ ABI compatibility, arbitrary callbacks, or general memory-safety guarantee across foreign code.
- **Depends on:** Phase 5 C bridge and the repeatable toolchain from 13.

### 15. Share and maintain dependencies between projects
- **Status:** [Signed release workspace](decisions/phase-15.md) merged in [#92](https://github.com/skylarryan212-maker/Thorn/pull/92) after [independent review](decisions/phase-15.md#independent-review). [Replay the two-repository workflow](../examples/workspaces).
- **Unlock:** Developers can publish, discover, pin, update and roll back libraries without hand-copying archives. Extend Phase 8's hash-pinned sources into multi-package workspaces, version resolution, a deterministic offline path and publisher provenance. Start with a small release-backed index; don't launch a public registry before there is a maintainer and abuse policy.
- **Flagship:** Two independent repos publish and consume versioned releases of the Phase 14 library.
- **Done when:** Clean online and offline builds agree; conflict, tampered archive and unavailable publisher tests fail clearly; upgrade and rollback preserve the old lock; no arbitrary dependency build scripts run by default. Provenance verifies origin, not code safety ([npm's distinction](https://docs.npmjs.com/generating-provenance-statements/)).
- **Depends on:** 13–14 and Phase 8 distribution.

### 16. Build reliable data applications
- **Status:** [Streaming and SQLite](decisions/phase-16.md) merged in [#105](https://github.com/skylarryan212-maker/Thorn/pull/105) after [review](decisions/phase-16.md#independent-review) and the native matrix. [Replay imports, queries and recovery](../examples/catalogue).
- **Unlock:** Programs can read large files incrementally, validate data and persist it without depending on one-off glue. Prioritize byte/text streams, CSV/JSON reader and writer APIs, explicit Unicode behavior, and a SQLite package with transactions and schema migrations. Grow other libraries from actual use.
- **Flagship:** An offline race telemetry catalogue that imports a large log, indexes it, and answers queries after restart.
- **Done when:** Verify identical results to an independent reference, bounded peak memory as inputs grow, clean handling of truncated input, transaction rollback on interrupted import, and migration plus downgrade/restore instructions. Test the same fixture on all supported desktops.
- **Depends on:** 14–15. **Parallel option:** Develop the data API before the package index is finalized.

### 17. Deploy and operate a web service
- **Status:** [Paddock candidate](../examples/paddock) under [#106](https://github.com/skylarryan212-maker/Thorn/issues/106). [Evidence and limits](decisions/phase-17.md). A real independent operator must still deploy and roll back. Automated runs do not count.
- **Unlock:** Ship a long-running Thorn backend with request streaming, backpressure, cancellation, metrics and predictable upgrades. Extend Phase 7 rather than rewrite it. Use an established TLS proxy and external identity provider; package the deployment and document its threat and trust boundaries.
- **Flagship:** Deploy a multi-user telemetry API backed by Phase 16 storage. It survives traffic bursts, client disconnects, storage outages, shutdown and restart.
- **Done when:** Resolve or document #69's concurrency review findings. An independent operator deploys and rolls back; sustained load verifies bounded queues, p95/p99, RAM and recovery; permissions and data isolation have automated tests. Report runtime versus an equivalent Go or Rust service without weakening the peer.
- **Depends on:** 14–16 and Phase 7. A bounded async I/O library can come before async syntax. No homegrown TLS or authentication.

### 18. Build interactive apps people can install and use
- **Status:** [Install Relay](../examples/relay) under [#120](https://github.com/skylarryan212-maker/Thorn/issues/120). [Evidence and limits](decisions/phase-18.md) cover the Windows offline dashboard, Chromium and a local Paddock stop/restart. The Phase 17 human trial ([#114](https://github.com/skylarryan212-maker/Thorn/issues/114)) remains separate.
- **Unlock:** Move past the narrow Phase 8 file viewer. Use typed browser bindings for events, async data, workers and limited storage; use one documented desktop toolkit path with app packaging. Keep UI design in HTML/CSS or toolkit markup, and allow Thorn to own business rules and validated state.
- **Flagship:** A telemetry dashboard with editable settings, shared Thorn logic, live API data and an offline desktop mode.
- **Done when:** Automated end-to-end tests cover the supported browsers and desktop OSs, keyboard access, bad input, lost connection and upgrade without losing saved data. Test actual installed apps and state limitations; no mobile-store or universal GUI-framework promise.
- **Depends on:** 13, 15–17 and Phase 8. Desktop implementation can proceed while the service is being hardened.

### 19. Let agents understand and safely edit real projects
- **Status:** [Compiler-backed read-only queries and checked rename previews](decisions/phase-19.md) have a matched offline replay in [Strategy](../examples/strategy). They are opt-in. The model comparison, any default recommendation and broader rename support remain open under #57/#58 and #93.
- **Unlock:** Agents can query exact symbols, types, references, dependency versions and incomplete knowledge, then preview and validate a rename against the same source snapshot. Expose one CLI/query engine with editor adapters as needed; avoid inventing separate semantics per adapter.
- **Flagship:** Maintain an existing multi-package Thorn app over many turns with and without the tools, and compare against a matched Rust or TypeScript workflow.
- **Done when:** Versioned outputs, stale snapshots, cross-package aliases and parser errors all have fixtures. Measure correctness, native cumulative tokens, runtime and tool calls across pinned models and repeated tasks. Adopt a default only if tools help or improve reliability without unjustified extra cost; a negative result may narrow the phase, not turn the experiment alone into a shipped milestone.
- **Depends on:** Published interfaces in 14–15 and independent Phase 6 baseline (#12/#56). Start with #57, then #58; preserve a language-only control, no automatic commits.

### 20. Fast edit, check, build and test at project scale
- **Status:** [Opt-in edit session, native development profile and measured limits](decisions/phase-20.md) under [#124](https://github.com/skylarryan212-maker/Thorn/issues/124). Keep full checking, C emission and the default build. Compiler facts, native objects and source-linked profiler data do not share a cache.
- **Unlock:** After a small edit, Thorn can reuse proven-valid work; developers can see where compilation and their application spend time. Add measured front-end/index reuse first and separately evaluate native reuse, debug builds and source-linked profiling. Keep a clean full build and suite as the reference.
- **Flagship:** Modify a leaf function, then a public API in a multi-package service; rebuild the same application reliably without recompiling unaffected pieces on eligible edits.
- **Done when:** Cold, no-op, leaf and API edits have paired time and peak-RAM results across three real projects and documented toolchains. Exact clean-vs-warm behavior after invalid edits, flag/target changes and dependency changes; record misses and regressions. Require a measurable warm-edit improvement where enabled and disable any path without safe invalidation.
- **Depends on:** 14–16 and known snapshot boundaries from 19. Starts from #24, #38 and #67. No forced LLVM move or mixed old/new caches.

### 21. Reusable multicore and GPU numerical computing
- **Status:** [Implemented and measured on an RTX 4070](decisions/phase-21.md) with a CPU-only path. [#126](https://github.com/skylarryan212-maker/Thorn/issues/126) retains qualification on a second physical hardware family before any broader GPU support claim.
- **Unlock:** Use typed reusable buffers for data-parallel kernels across CPU workers and an explicit accelerator path. Offer practical operators such as parallel maps/reductions with documented order, precision and cancellation. Expand the Phase 10 demonstration into a kernel interface with explicit transfers, ownership and synchronization.
- **Flagship:** One numerical pipeline works on serial CPU, multicore CPU and a supported GPU without being rewritten per device.
- **Done when:** Reference outputs agree within specified precision; report 1/2/4-worker scaling, transfer-inclusive and cold/warm GPU times, break-even sizes and host/device memory with fair Rust/C++ controls. Verify failure and CPU fallback and test a second available hardware family before broadening support claims.
- **Depends on:** Phases 7, 9 and 10, and the buffer/interop interface in 14. No automatic GPU offload or general kernel compiler required.

### 22. Supported firmware on a physical board
- **Status:** [Icicle emulator candidate and catalogue replay](decisions/phase-22.md). Track the actual board, approved boot path and independent physical trial in [#128](https://github.com/skylarryan212-maker/Thorn/issues/128). Not physically qualified.
- **Unlock:** Compile, flash and debug a small real embedded program, instead of only invoking a scalar entry point in an emulator. Publish one board's startup, memory map, timer and UART or sensor support, plus a small safe hardware interface around audited native boundaries.
- **Flagship:** A physical board samples and filters sensor data and streams readings to the Phase 16 tool.
- **Done when:** An independent operator reproduces a clean build/flash; compare physical and emulator outputs on the same recordings; verify reset, idle/overload, literal flash/RAM limits and observed stack; document board versions and hardware measurements. Any timing bound needs its own evidence.
- **Depends on:** Phase 12 and stable binary interfaces in 14. No general OS, driver ecosystem or second ISA as a finish gate.

### 23. Resource limits, failure handling and diagnosable systems
- **Status:** [Desktop collector candidate and replay evidence](decisions/phase-23.md) under [#130](https://github.com/skylarryan212-maker/Thorn/issues/130); physical Phase 22 qualification is separately open.
- **Unlock:** An app can declare a meaningful resource policy, fail in a predictable way and replay or diagnose the failure. Start with explicit bounded storage for one pipeline, checked external boundaries, structured traces and deterministic scheduler/input replay in the supported scope. Escalate to more general invariants only where a checker can enforce them.
- **Flagship:** A constrained telemetry collector runs through a memory cap, deadline cancellation, corrupt records, and restart, with clear, reproducible reports.
- **Done when:** Opt-in contracts demonstrably enforce the specified limits; normal, exhausted and cancelled outputs match their stated outcomes. Pinned property/differential tests retain minimized ordinary counterexamples and replay in CI. Measure instrumentation overhead and preserve normal builds. No arbitrary-program proof, full OS replay or hard real-time claim.
- **Depends on:** 16–17, phases 7 and 9, plus actual firmware evidence from 22 where relevant. Earlier phases still need normal robustness checks. See [Go's replayable test corpus model](https://go.dev/doc/security/fuzz/).

### 24. A stable Thorn 1.0 and a maintainable ecosystem
- **Status:** [Private release rehearsal and candidate boundaries](decisions/phase-24.md) under [#132](https://github.com/skylarryan212-maker/Thorn/issues/132). No stable release or support expansion. Independent maintainers' upgrade trials, release approval and applicable platform/operator qualifications remain open.
- **Unlock:** Users can choose Thorn for the supported types of project without betting on breaking upgrades. Publish the stable language edition, standard-library/API compatibility policy, deprecation and migration path, support tiers, artifact verification, and release process. Keep experimental targets and the opt-in self-hosted compiler outside the guarantee unless they earn it.
- **Flagship:** Independent maintainers upgrade two real projects, one service and one native or end-user app, through two successive release candidates using only the documented workflow.
- **Done when:** Declared platform matrix, backwards-compatibility corpus, reproducible releases, dependency rollback, documentation, security reporting/patch ownership and an independent release review all pass. Track outside adopters' experience across releases. A 1.0 label does not imply Rust's breadth, speed everywhere, or a universal hardware target.
- **Depends on:** The stable portions of 13–23 and a published Phase 6 outcome. No requirement for a positive token claim, compiler rewrite or public registry.

## Cross-cutting gates and sequencing

- **Every phase:** A capability that users can exercise; one end-to-end flagship; a clean-checkout test plus failure paths; independent review; a stated support envelope. Record exact versions, what didn't pass, and what wasn't tested. An issue or benchmark alone is not a completed phase.
- **Separate the claims:** Correctness and compatibility are prerequisites. Report run time, memory, build time or AI tokens only for the actual measured workload, with matched controls. Favor measurable user benefits over feature counts. Avoid changing syntax just to shrink a code sample.
- **Parallel work:** Phase 6 and performance can continue independently of Phase 13. After 14, 15/16 groundwork can overlap; 18 and 19 can proceed once their respective dependencies exist. 21 and 22 share interfaces but don't depend on each other's hardware. Preserve the roadmap's milestones as capability labels, not rigid start dates.
- **Use the catalogue:** #57/#58 and catalogue IDs 1–3, 5–6, 9, 38–39 feed Phase 19; IDs 4, 17, 41–43 feed 19/20 only when evidence supports them; IDs 11–19, 44–45, 48–50 and 59 feed 23 with narrow scopes; IDs 21–36, 51–53 and 61 stay mostly under continuous performance (#38), with practical 20/21 deliverables. Reproducibility (#62 in the catalogue) spans 13, 15 and 24. General proof, automatic algorithm search/offload, new backends, and full compiler replacement stay research, not mandatory.
- **Next:** Get independent testers through the Phase 13 release trial and Phase 17 service trial. The Phase 15 signed HTTPS replay currently targets Linux only. In parallel, keep Phase 6 and performance work separate. Claim and scope implementation separately; listing a phase does not assign it.
