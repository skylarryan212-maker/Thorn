# budget

`budget` will report on a personal budget kept in a text file. The project is new: for now the
program only prints a greeting.

`fixtures/budget.txt` is an example budget file.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- Vega          # runs the program
    thorn test                 # runs each test in tests/
    thorn build                # writes target/budget (target\budget.exe on Windows)
