# budget

`budget` reports on a personal budget kept in a text file.

    budget summary FILE            entry count, income, spending and balance
    budget month FILE YYYY-MM      per-category totals for one month

`fixtures/budget.txt` is an example budget file.

## Budget file

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note:

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces. Anything after the category is a note and is ignored.
  Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- DATE is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- AMOUNT is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits, and is not zero.
  Negative amounts are spending, positive amounts income.
- CATEGORY is 1 to 20 characters: lowercase letters, digits or `-`.
- Entries are in date order (an entry dated before the one above it is an error); entries may
  share a date.

The first bad line is reported as `line N: PROBLEM` (N counts from 1). The checks run in this order:
`expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`, `bad amount`,
`bad category`, `out of date order`.

## Commands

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

`month` lists each category with entries in that month, lowest total first and equal totals by
name, then `TOTAL`. Each line is the name left-aligned in 20 characters, a space, and the amount
right-aligned in 10. A month without entries prints only `TOTAL` with `0.00`. Amounts have at
least one digit before the point, two after it, and a `-` when negative. The month must be
`YYYY-MM` with a year from 2000 to 2099 and a month from 01 to 12.

## Errors

Errors go to stderr, nothing goes to stdout, and the exit status is 1. The messages are the file
errors above, `cannot read FILE` (FILE as given), and, for an unknown command, a wrong number of
arguments or a bad month:

    usage: budget summary FILE | budget month FILE YYYY-MM

Thorn's only way to report an error on stderr is the top-level `?`, which prefixes the message
with `FILE:LINE: error: ` (here `src/main.th:17: error: `), so the message follows that prefix.

## Code

- `src/main.th` – command line: checks the arguments, loads the file, prints the report, and
  passes any error up with `?`.
- `src/ledger.th` – the library: `parse(text)` turns a budget text into a list of `Entry(date,
  cents,cat)` or a `line N: PROBLEM` error; validators `ok_date`, `ok_month`, `cents`, `ok_cat`;
  `money(cents)` formatting; `summary(entries)` and `month(entries,month)` return the output
  lines. Amounts are integer cents, so there is no rounding.
- `tests/ledger.th` – tests of the validators, every file error and its precedence, formatting
  and both reports, on the fixture and on small inputs.
- `tests/cli.th` – runs the built program and checks exit statuses for good runs, unreadable
  files, bad files and every kind of usage error.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- summary fixtures/budget.txt     # runs the program
    thorn run -- month fixtures/budget.txt 2026-03
    thorn test                 # builds the program, then runs each test in tests/
    thorn build                # writes target/budget (target\budget.exe on Windows)
