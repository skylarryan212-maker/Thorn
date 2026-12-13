# budget

`budget` reports on a personal budget kept in a text file.

    budget summary FILE
    budget month FILE YYYY-MM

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
- CATEGORY is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries are in date order: an entry dated before the entry above it is an error. Entries may
  share a date.

The file is read as UTF-8.

## Commands

`budget summary FILE` prints the number of entries, the total income, the total spending (as a
positive amount) and the balance (income minus spending):

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

`budget month FILE YYYY-MM` prints the total of each category that has entries in that month,
lowest total first and equal totals by name, then the month's total as `TOTAL`. Each line is the
name left-aligned in 20 characters, a space, and the amount right-aligned in 10:

    $ budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

A month without entries prints only the `TOTAL` line, with `0.00`. Amounts are printed with at
least one digit before the point, exactly two after it, and a `-` when negative.

## Errors

Errors are printed on stderr (prefixed `error: `), nothing is printed on stdout, and the exit
status is 1.

- `line N: PROBLEM` for a bad line of the file (the first line is 1; only the first bad line is
  reported). PROBLEM, checked in this order, is `expected DATE AMOUNT CATEGORY` (fewer than three
  fields), `bad date`, `bad amount`, `bad category` or `out of date order`.
- `cannot read FILE`, with FILE as given, when the file cannot be read.
- The usage message `usage: budget summary FILE | budget month FILE YYYY-MM` (printed without the
  prefix) for an unknown command, a wrong number of arguments, or a month that is not `YYYY-MM`
  with a year from 2000 to 2099 and a month from 01 to 12.

## Code

A Python 3 package that uses only the standard library. Amounts are handled as integer cents.

- `budget/parse.py`: parsing and validation of budget files (`parse_lines`, `read_budget`,
  `BudgetError`).
- `budget/report.py`: the summary and month reports and amount formatting.
- `budget/cli.py`: argument handling and error reporting.
- `budget/__main__.py`: entry point for `python -m budget`.
- `tests/test_budget.py`: unit and command-line tests.

## Build, run and test

From the project directory:

    python -m budget summary fixtures/budget.txt     # runs the program
    python -m budget month fixtures/budget.txt 2026-03
    python -m unittest                               # runs the tests in tests/
