
## Code

- `src/main.th`: the entry point; prints the output, or stops with the error (status 1).
- `src/cli.th`: command-line arguments and the commands.
- `src/parse.th`: reading and validating lap files.
- `src/stats.th`: each car's results.
- `src/report.th`: the output of each command.
- `src/timefmt.th`: time formatting.
- `src/model.th`: data types.
- `tests/*.th`: the tests. Each test is a program that panics when a check fails.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- table fixtures/laps.csv
    thorn test
    thorn build                # writes target/laps (target\laps.exe on Windows)
