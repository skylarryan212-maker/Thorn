
## Projects and the thorn tool

A project is a directory with a `thorn.toml` manifest. Project files are Thorn v1.

```toml
[package]
name = "app"
version = "0.1.0"
edition = "v1"
```

- The program starts at `src/main.th`. `use NAME` loads `src/NAME.th`, `use a.b` loads `src/a/b.th`,
  and `use std.NAME` loads a standard module (below).
- `args` is the program's command-line arguments, a `[str]` without the program name.
- `?` on an error in top-level code prints `FILE:LINE: error: MESSAGE` on stderr and exits with
  status 1. `exit(n)` exits with status `n`; a panic exits with status 101.

Commands, run from anywhere in the project:

| command | does |
|---|---|
| `thorn check` | checks the whole program without running it; `--diagnostic-format=json` prints one JSON report |
| `thorn run -- ARGS` | builds and runs the program with `ARGS` |
| `thorn build` | builds the executable `target/NAME` (`target\NAME.exe` on Windows) |
| `thorn test` | builds the program, then runs every `tests/*.th` as a separate program, in filename order |
| `thorn fmt` | formats `src/` and `tests/` in the canonical style; `--check` only reports |

A test file is a program that can `use` the project's modules. It runs in the project directory and
passes when it exits normally: `panic("reason")`, an error passed up by top-level `?` or any other
nonzero exit fails it. A suite without test files fails.

## Standard modules

Import by name: `use std.json`, or `use std.unicode as utf`. Errors are `T!str` results.

| module | functions |
|---|---|
| `std.collections` | `chunks(xs,n)`, `distinct(xs)` and `intersection(a,b)` preserve order; `indexed`, `partition`, `binary_search` (first index or -1 in sorted input) |
| `std.strings` | `cut(text,sep)` returns `(before,after,found)`; `without_prefix`, `without_suffix`, `pad_left`, `pad_right`, `collapse` |
| `std.unicode` | `bytes(s)` counts encoded bytes; `encode`, `decode`, `points`, `from_points`, `scalar`, `width` |
| `std.files` | `text(path)?`, `lines(path)?`, `save(path,text)?`: whole-file text I/O; `save` overwrites |
| `std.path` | `join`, `name`, `parent`, `extension`, `clean`, `absolute`: lexical slash paths, including `C:/folder` |
| `std.json` | `quote(s)` gives a JSON string literal; `parse(s)?`, `fields(v)?`, `elements(v)?`, `text(v)?`, `array`, `object`; `Value.kind`, `Value.raw` |
| `std.process` | `status(program,argv)?` returns the exit code; `check(program,argv)?` also fails on a nonzero status |
| `std.time` | `unix_ms()?`, `monotonic_ms()?`, `sleep_ms(ms)?` |
| `std.math` | `clamp`, `lerp`, `degrees`, `radians`, `hypot`, `gcd`, `mean` (rejects empty input) |
| `std.http` | `get(host,port,target)?`, `post(host,port,target,kind,body)?`, `listen(port)?`, `serve_one(handler)?`, `stop()` |
| `std.tasks` | `map(inputs,workers,queue,timeout_ms,work)?` on text messages; `worker`, `cancelled`, `wait`, `cancel`, `drain` |
