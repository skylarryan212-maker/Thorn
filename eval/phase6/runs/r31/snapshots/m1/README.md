# budget

`budget` reports on a personal budget kept in a text file.

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

    $ budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

`fixtures/budget.txt` is an example budget file.

## Commands

- `budget summary FILE` prints the number of entries, the total income, the total spending (as a
  positive amount) and the balance (income minus spending).
- `budget month FILE YYYY-MM` prints the total of each category with entries in that month, lowest
  total first and equal totals by name, then the month's total as `TOTAL`. Each line is the name
  left-aligned in 20 characters, a space, and the amount right-aligned in 10. A month without
  entries prints only `TOTAL` with `0.00`. The year must be 2000-2099 and the month 01-12.

Amounts are printed with at least one digit before the point, exactly two after, and a `-` when
negative.

## Budget file format

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note, which is ignored:

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces. Empty lines, lines of spaces and lines whose first
  field starts with `#` are ignored.
- DATE is `YYYY-MM-DD`, a date that exists, with a year from 2000 to 2099.
- AMOUNT is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits, and is not zero.
  Negative is spending, positive is income.
- CATEGORY is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries are in date order (entries may share a date).

## Errors

Errors go to stderr as `error: MESSAGE`, nothing is printed on stdout, and the exit status is 1.

- `line N: PROBLEM` for the first bad line (N counts from 1). PROBLEM is, checked in this order,
  `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`, `bad amount`,
  `bad category` or `out of date order`.
- `cannot read FILE`, with FILE as given.
- `usage: budget summary FILE | budget month FILE YYYY-MM` for an unknown command, a wrong number
  of arguments or an invalid month.

## Code

- `src/main.rs`: command line wrapper; reads the file, prints output or the error.
- `src/lib.rs`: `run` (argument dispatch, usage) and month validation.
- `src/entry.rs`: `Entry` and the parser/validators (`parse_budget`). Amounts are kept in cents.
- `src/report.rs`: `summary_report`, `month_report` and `format_cents`.
- `tests/budget.rs`: unit-level tests of the library; `tests/cli.rs`: tests of the binary.

## Build, run and test

A Cargo project that uses only the standard library. From the project directory:

    cargo run -- summary fixtures/budget.txt
    cargo run -- month fixtures/budget.txt 2026-03
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)
