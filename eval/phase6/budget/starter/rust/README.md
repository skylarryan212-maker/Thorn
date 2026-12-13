# budget

`budget` will report on a personal budget kept in a text file. The project is new: for now the
program only prints a greeting.

`fixtures/budget.txt` is an example budget file.

## Build, run and test

A Cargo project that uses only the standard library. From the project directory:

    cargo run -- Vega          # runs the program
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)
