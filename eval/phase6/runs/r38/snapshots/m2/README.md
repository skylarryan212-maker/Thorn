# budget

`budget` reports on a personal budget kept in a text file.

`fixtures/budget.txt` is an example budget file.

## Usage

    budget summary FILE
    budget month FILE YYYY-MM
    budget check FILE LIMITS YYYY-MM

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

### `budget check FILE LIMITS YYYY-MM`

Compares the month's spending with limits. LIMITS is a text file with one limit per line,
`CATEGORY AMOUNT` (`fixtures/limits.txt` is an example):

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

- Fields are separated by one or more spaces and there must be exactly two (no note).
  Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- CATEGORY follows the rules of budget files. AMOUNT is 1 to 7 digits, a point and exactly two
  digits, with no sign, and is not zero. A category has at most one limit.

A category's spending in the month is the sum of its negative amounts in that month, without the
sign; income does not count. `check` prints a line for each category whose spending is over its
limit (strictly over; spending equal to the limit is fine), the largest excess first and equal
excesses by name. Categories without a limit are not checked, and a limit for a category with no
spending is never exceeded:

    $ budget check fixtures/budget.txt fixtures/limits.txt 2026-03
    food over by 54.20 (spent 254.20 of 200.00)

If no category is over its limit it prints `within limits`.

The arguments are checked first; then FILE is read and checked, then LIMITS, and the first error
is reported.

### Errors

Errors are printed on stderr, nothing is printed on stdout, and the exit status is 1. The
message has the prefix `error: `, except for the usage message:

- `line N: PROBLEM` for a file that breaks the rules, where N is the line number (the first
  line is 1) and PROBLEM is, checking in this order, `expected DATE AMOUNT CATEGORY` (fewer than
  three fields), `bad date`, `bad amount`, `bad category` or `out of date order`. Only the first
  bad line is reported.
- `limits line N: PROBLEM` for a limits file that breaks the rules, where PROBLEM is, in this
  order, `expected CATEGORY AMOUNT` (not exactly two fields), `bad category`, `bad amount` or
  `duplicate category`.
- `cannot read FILE` (or `cannot read LIMITS`), with the name as given, when a file cannot be
  read.
- `usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM`
  for an unknown command, a wrong number of arguments, or a month that is not `YYYY-MM` with a
  year from 2000 to 2099 and a month from 01 to 12.

## Code

A Python 3 package that uses only the standard library.

- `budget/parser.py`: parses and validates budget files (`parse_lines`, `load`, `Entry`,
  `BudgetError`). Amounts are kept as integer cents.
- `budget/limits.py`: parses limits files (`parse_limits`, `load_limits`) and computes the
  `check` report.
- `budget/report.py`: the `summary` and `month` reports and `format_amount`.
- `budget/cli.py`: argument handling, output and exit status (`run`, `main`).
- `budget/__main__.py`: entry point for `python -m budget`.
- `tests/test_budget.py`: unit tests for the budget file parser, formatting, `summary` and
  `month`.
- `tests/test_check.py`: unit tests for limits files and `check`.

## Build, run and test

From the project directory:

    python -m budget summary fixtures/budget.txt     # runs the program
    python -m budget month fixtures/budget.txt 2026-03
    python -m budget check fixtures/budget.txt fixtures/limits.txt 2026-03
    python -m unittest                               # runs the tests in tests/
