# budget

`budget` reports on a personal budget kept in a text file.

`fixtures/budget.txt` is an example budget file.

## Usage

    budget summary FILE
    budget month FILE YYYY-MM

Run it from the project directory as `python -m budget ...`.

### Budget file

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note:

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces (tabs are not separators). Anything after the
  category is a note and is ignored. Empty lines, lines of spaces and lines whose first field
  starts with `#` are ignored.
- DATE is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- AMOUNT is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits, and is not
  zero. Negative amounts are spending, positive amounts income.
- CATEGORY is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries are in date order: an entry dated before the entry above it is an error. Entries may
  share a date.

The file must be UTF-8 text.

### `budget summary FILE`

Prints the number of entries, the total income, the total spending (as a positive amount) and
the balance (income minus spending):

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

### `budget month FILE YYYY-MM`

Prints the total of each category that has entries in that month, lowest total first and equal
totals by name, then the month's total as `TOTAL`. Each line is the name left-aligned in 20
characters, a space, and the amount right-aligned in 10:

    $ budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

A month without entries prints only the `TOTAL` line, with `0.00`. The whole file is validated,
not just the requested month. Amounts have at least one digit before the point, exactly two
after it, and a `-` when negative.

### Errors

Errors are printed on stderr, nothing is printed on stdout, and the exit status is 1. The
message has the prefix `error: `, except for the usage message:

- `line N: PROBLEM` for a file that breaks the rules, where N is the line number (the first
  line is 1) and PROBLEM is, checking in this order, `expected DATE AMOUNT CATEGORY` (fewer than
  three fields), `bad date`, `bad amount`, `bad category` or `out of date order`. Only the first
  bad line is reported.
- `cannot read FILE`, with FILE as given, when the file cannot be read.
- `usage: budget summary FILE | budget month FILE YYYY-MM` for an unknown command, a wrong
  number of arguments, or a month that is not `YYYY-MM` with a year from 2000 to 2099 and a
  month from 01 to 12.

## Code

A Python 3 package that uses only the standard library.

- `budget/parser.py`: parses and validates budget files (`parse_lines`, `load`, `Entry`,
  `BudgetError`). Amounts are kept as integer cents.
- `budget/report.py`: the `summary` and `month` reports and `format_amount`.
- `budget/cli.py`: argument handling, output and exit status (`run`, `main`).
- `budget/__main__.py`: entry point for `python -m budget`.
- `tests/test_budget.py`: unit tests for the parser, formatting and command line.

## Build, run and test

From the project directory:

    python -m budget summary fixtures/budget.txt     # runs the program
    python -m budget month fixtures/budget.txt 2026-03
    python -m unittest                               # runs the tests in tests/
