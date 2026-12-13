# budget

`budget` reports on a personal budget kept in a plain text file. It checks the file, then prints
either a summary of the whole file or the totals for one month.

`fixtures/budget.txt` is an example budget file, and `fixtures/limits.txt` an example limits file.

## The budget file

Each line is an entry:

    DATE AMOUNT CATEGORY [NOTE]

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces. Anything after the category is a note, which
  `budget` ignores.
- Empty lines, lines of spaces, and lines whose first field starts with `#` are ignored.
- `DATE` is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- `AMOUNT` is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits. It may not be
  zero. Negative amounts are spending, positive amounts are income.
- `CATEGORY` is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries must be in date order. An entry dated before the entry above it is an error. Entries may
  share a date.

## The limits file

A limits file gives a monthly spending limit for some categories, one per line:

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

- Empty lines, lines of spaces, and lines whose first field starts with `#` are ignored.
- Each line is exactly two fields, `CATEGORY AMOUNT`, separated by one or more spaces.
- `CATEGORY` follows the same rules as in a budget file.
- `AMOUNT` has no sign: 1 to 7 digits, a point and exactly two digits. It may not be zero.
- A category has at most one limit.

## Commands

    python -m budget summary FILE
    python -m budget month FILE YYYY-MM
    python -m budget check FILE LIMITS YYYY-MM

`summary` prints the number of entries, the total income, the total spending (as a positive
amount) and the balance (income minus spending):

    $ python -m budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

`month` prints the total of each category that has entries in that month, lowest total first and
equal totals by name, then the month's total as `TOTAL`. Each line is the name left-aligned in 20
characters, a space, and the amount right-aligned in 10:

    $ python -m budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

A month without entries prints only the `TOTAL` line, with `0.00`. Amounts always have at least
one digit before the point, exactly two after it, and a `-` when negative.

`check` compares a month's spending with the limits in LIMITS. A category's spending in the month
is the sum of its negative amounts, without the sign; income does not count. Categories without a
limit are not checked. `check` prints a line for each category whose spending is over its limit,
the largest excess first and equal excesses by name:

    $ python -m budget check fixtures/budget.txt fixtures/limits.txt 2026-03
    food over by 54.20 (spent 254.20 of 200.00)

If no category is over its limit, it prints `within limits`. Spending exactly at the limit is not
over it.

The arguments are checked first. Then FILE and LIMITS are read and checked in that order, and the
first error is reported.

## Errors

Errors go to stderr, nothing goes to stdout, and the exit status is 1.

- A bad budget line is reported as `error: line N: PROBLEM`, where `N` is the line's number (the
  first line is 1). The first bad line is the one reported. `PROBLEM` is one of:
  - `expected DATE AMOUNT CATEGORY`: fewer than three fields
  - `bad date`
  - `bad amount`
  - `bad category`
  - `out of date order`
- A bad limits line is reported as `error: limits line N: PROBLEM`, with `N` the line's number. The
  first bad line is the one reported. `PROBLEM` is one of:
  - `expected CATEGORY AMOUNT`: not exactly two fields
  - `bad category`
  - `bad amount`
  - `duplicate category`
- `error: cannot read FILE`: the budget file cannot be read.
- `error: cannot read LIMITS`: the limits file cannot be read.
- The usage message, for an unknown command, a wrong number of arguments, or a month that is not
  `YYYY-MM` with a year from 2000 to 2099 and a month from 01 to 12:

      usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM

## Code

- `budget/ledger.py`: reads and checks budget files. `parse_text` returns the entries, or raises
  `BudgetError` for the first bad line.
- `budget/limits.py`: reads and checks limits files. `parse_limits_text` returns the limits, or
  raises `BudgetError` for the first bad line.
- `budget/report.py`: formats the lines printed by `summary`, `month` and `check`.
- `budget/cli.py`: parses the command line and runs a command. `main` returns the exit status.
- `budget/__main__.py`: entry point for `python -m budget`.
- `tests/`: unit tests for the parser, the reports and the command line, including runs of the
  real program.

Amounts are kept as whole cents, so totals are exact. The file is read as UTF-8; a leading byte
order mark is ignored.

## Build, run and test

A Python 3 package that uses only the standard library. From the project directory:

    python -m budget summary fixtures/budget.txt   # runs the program
    python -m budget month fixtures/budget.txt 2026-03
    python -m budget check fixtures/budget.txt fixtures/limits.txt 2026-03
    python -m unittest                              # runs the tests in tests/
