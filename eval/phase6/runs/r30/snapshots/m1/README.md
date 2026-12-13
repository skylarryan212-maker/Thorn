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

- `budget summary FILE` prints the number of entries, the total `income`, the total `spending` (as a
  positive amount) and the `balance` (income minus spending).
- `budget month FILE YYYY-MM` prints the total of each category that has entries in that month,
  lowest total first and equal totals by name, then the month's total as `TOTAL`. Each line is the
  name left-aligned in 20 characters, a space, and the amount right-aligned in 10. A month without
  entries prints only the `TOTAL` line with `0.00`. The month needs a year from 2000 to 2099 and a
  month from 01 to 12.

Amounts are printed with at least one digit before the point, two after it, and a `-` when negative.

## Budget file format

Each line is an entry `DATE AMOUNT CATEGORY [NOTE]`:

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces; the note after the category is ignored. Empty lines,
  lines of spaces and lines whose first field starts with `#` are ignored.
- DATE is `YYYY-MM-DD`, a date that exists, with a year from 2000 to 2099.
- AMOUNT is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits, and is not
  zero. Negative amounts are spending, positive amounts income.
- CATEGORY is 1 to 20 characters: lowercase letters, digits or `-`.
- Entries are in date order (the same date may repeat); a date before the line above is an error.

## Errors

Errors go to stderr (nothing on stdout) and the exit status is 1. The message is one of:

- `line N: PROBLEM` for the first bad line of the file (N counts from 1), where PROBLEM, checked in
  this order, is `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`,
  `bad amount`, `bad category` or `out of date order`;
- `cannot read FILE`, with FILE as given;
- `usage: budget summary FILE | budget month FILE YYYY-MM` for an unknown command, a wrong number
  of arguments or a bad month.

Thorn reports a failure of the top-level program as `FILE:LINE: error: MESSAGE`, so each message is
preceded by `src/main.th:2: error: `.

## Code

- `src/main.th` passes `args` to `ledger.run` and prints the lines, or stops with the error.
- `src/ledger.th` holds everything else: `parse` (file text to `[Entry]` or `line N: ...`),
  `summary`, `month`, `money` (cents to text), `load` (reads a file) and `run` (the command line).
  Amounts are kept as integer cents.
- `tests/budget.th` checks every rule of the format, the order of the checks, the formatting, the
  reports on the fixture, and the usage and read errors.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- summary fixtures/budget.txt
    thorn run -- month fixtures/budget.txt 2026-03
    thorn test                 # runs each test in tests/
    thorn build                # writes target/budget (target\budget.exe on Windows)
