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
- `budget check FILE LIMITS YYYY-MM` compares the month's spending with limits (see below).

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

## Spending limits

    $ budget check fixtures/budget.txt fixtures/limits.txt 2026-03
    food over by 54.20 (spent 254.20 of 200.00)

A category's spending in a month is the sum of its negative amounts in that month, without the sign;
income does not count. `check` prints a line `CATEGORY over by EXCESS (spent SPENT of LIMIT)` for each
category whose spending is over its limit (equal to the limit is fine), the largest excess first and
equal excesses by name. If no category is over, it prints `within limits`. Categories without a limit
are not checked.

LIMITS (`fixtures/limits.txt` is an example) has one limit per line, `CATEGORY AMOUNT`:

    # monthly limits
    food 200.00
    transport 30.00

Empty lines, lines of spaces and lines whose first field starts with `#` are ignored. CATEGORY follows
the rules of budget files; AMOUNT is 1 to 7 digits, a point and exactly two digits, with no sign, and
is not zero. A category has at most one limit.

## Errors

Errors go to stderr (nothing on stdout) and the exit status is 1. The message is one of:

- `line N: PROBLEM` for the first bad line of the file (N counts from 1), where PROBLEM, checked in
  this order, is `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`,
  `bad amount`, `bad category` or `out of date order`;
- `limits line N: PROBLEM` for the first bad line of a limits file, where PROBLEM, checked in this
  order, is `expected CATEGORY AMOUNT` (not exactly two fields), `bad category`, `bad amount` or
  `duplicate category`;
- `cannot read FILE` (or `cannot read LIMITS`), with the name as given;
- `usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM` for an
  unknown command, a wrong number of arguments or a bad month.

The arguments are checked first; then FILE and LIMITS are read and checked in the order they are
named, and the first error is reported.

Thorn reports a failure of the top-level program as `FILE:LINE: error: MESSAGE`, so each message is
preceded by `src/main.th:2: error: `.

## Code

- `src/main.th` passes `args` to `ledger.run` and prints the lines, or stops with the error.
- `src/ledger.th` holds everything else: `parse` (file text to `[Entry]` or `line N: ...`),
  `parse_limits`, `summary`, `month`, `check`, `money` (cents to text), `load` and `load_limits`
  (read a file) and `run` (the command line).
  Amounts are kept as integer cents.
- `tests/budget.th` checks every rule of both file formats, the order of the checks, the formatting, the
  reports on the fixture, and the usage and read errors.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- summary fixtures/budget.txt
    thorn run -- month fixtures/budget.txt 2026-03
    thorn test                 # runs each test in tests/
    thorn build                # writes target/budget (target\budget.exe on Windows)
