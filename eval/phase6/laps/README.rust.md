
## Code

- `src/main.rs`: the entry point; prints the output, or the error and exits with status 1.
- `src/cli.rs`: command-line arguments and the commands.
- `src/parse.rs`: reading and validating lap files.
- `src/stats.rs`: each car's results.
- `src/report.rs`: the output of each command.
- `src/timefmt.rs`: time formatting.
- `src/model.rs`: data types and the error type.
- `src/lib.rs`: declares the modules.
- `tests/laps.rs`: the tests.

## Build, run and test

Rust (2021 edition), standard library only. From the project directory:

    cargo run -- table fixtures/laps.csv
    cargo test
    cargo build --release      # writes target/release/laps
