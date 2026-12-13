# A reusable telemetry decoder

The library owns the adapter. The two hosts need only its public header and a
matching static archive for their platform. Neither includes Thorn's private C
header, the decoder or a generated C file.

- [report.c](consumers/report.c) turns a packet into JSON for a pipeline.
- [pace.cpp](consumers/pace.cpp) reads a stream of packets and prints a new
  time whenever the best improves. The C++ object owns its C resources; no C++
  type crosses the boundary.

## Build and run

Use a native compiler that includes Phase 14. Run these commands in this
directory. If using a [pinned preview](../../preview/README.md), substitute
`python -I /path/to/thornup.py exec` for `thorn` after installing and pinning
that candidate. The older Phase 13 candidate alone lacks this artifact type.

```text
thorn check
thorn build
thorn test
```

Only after a **successful** build, take both `target/telemetry_v1.h` and
`target/telemetry_v1.a`. The following commands make separate native programs.
Use the same toolchain and architecture throughout.

**Linux (GCC) or macOS (Apple Clang)**

```sh
cc -std=c11 -Itarget consumers/report.c target/telemetry_v1.a -lm -o target/report
c++ -std=c++17 -Itarget consumers/pace.cpp target/telemetry_v1.a -lm -o target/pace
target/report L1:011701011CC3011170
printf 'L1:011CC3\nL1:011701\nL1:011170\n' | target/pace
```

**Windows x64 (PowerShell, with Zig 0.17.1)**

Set `$env:THORN_CC = 'python -m ziglang cc'` **before** the Thorn build.
The display uses no C++ standard library and needs only C linkage at the end.

```powershell
python -m ziglang cc -std=c11 -Itarget consumers/report.c target/telemetry_v1.a -o target/report.exe
python -m ziglang cc -std=c++17 -fno-exceptions -fno-rtti -Itarget -c consumers/pace.cpp -o target/pace.o
python -m ziglang cc target/pace.o target/telemetry_v1.a -o target/pace.exe
.\target\report.exe L1:011701011CC3011170
'L1:011CC3','L1:011701','L1:011170' | .\target\pace.exe
```

Expected report, then display lines:

```text
{"laps":3,"best_ms":70000,"mean_ms":71441}
1:12.899
1:11.425
1:10.000
```

## What goes in and out

The independent [C wire decoder](native/lapdecode.h) reads ASCII `L1:` followed
by 1–256 unsigned 24-bit lap times, each as **six hexadecimal digits** with no
separator. Lowercase and uppercase are legal. The [private adapter](native/bridge.c)
borrows the packet, calls that decoder and returns counted decimal text with a
producer release function. Thorn checks the returned text before copying it,
releases it, and [checks the times](src/lib.th) against the inclusive range
10,000–1,200,000 ms. The public API is deliberately smaller than the decoder:

| Thorn export | C operation on a `th_telemetry_v1_handle` | Successful result |
| --- | --- | --- |
| `report(packet:str):str!str` | `th_telemetry_v1_call_report(h, &out)` | Owned JSON bytes. Integer mean rounds down. |
| `fastest(packet:str):int!str` | `th_telemetry_v1_call_fastest(h, &ms, &out)` | Milliseconds in an `int64_t`. `out` stays empty. |

A truncated packet such as `L1:1234` fails in C with `invalid L1 packet`.
A complete `L1:000001` passes C but fails Thorn's lap-range check. Both
operations return `TH_TELEMETRY_V1_ERROR` with owned error text. Handle
creation checks the UTF-8 envelope, **not** the packet grammar. It copies
once; each operation decodes that snapshot anew. See [ownership, status
codes, version rules and limits](../../docs/projects.md#native-library-v1).

To run the two hosts, lifecycle loops and independent reference checks from
a checkout, run `cargo test --locked --test native_library` at the repo root.
