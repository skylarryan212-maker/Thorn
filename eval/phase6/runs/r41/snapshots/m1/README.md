# budget

`budget` reports on a personal budget kept in a text file. It can summarise the whole file and
total each category for one month.

`fixtures/budget.txt` is an example budget file.

## Usage

    $ python -m budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

    $ python -m budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

- `summary FILE` prints the number of entries, the total income, the total spending (as a
  positive amount) and the balance (income minus spending).
- `month FILE YYYY-MM` prints the total of each category that has entries in that month, lowest
  total first and equal totals by name, then the month's total as `TOTAL`. A month without
  entries prints only `TOTAL 0.00`.

Amounts are printed with at least one digit before the point, exactly two after it, and a `-`
when negative. Each `month` line is the category name left-aligned in 20 characters, a space,
and the amount right-aligned in 10.

## The budget file

Each entry is on its own line:

    DATE AMOUNT CATEGORY [NOTE]

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces. Anything after the category is a note; budget
  ignores it.
- Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- `DATE` is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- `AMOUNT` is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits. It is not
  zero. Negative amounts are spending, positive amounts income.
- `CATEGORY` is 1 to 20 characters, each a lowercase letter (`a`-`z`), a digit or `-`.
- Entries must be in date order. An entry may share a date with the one above it.
- The file may use Unix or Windows line endings, and may start with a UTF-8 byte order mark.

## Errors

Errors go to stderr with nothing on stdout, and the exit status is 1. The messages are:

- `error: line N: PROBLEM`, where `N` is the line number (the first line is 1) and `PROBLEM` is
  the first rule the line breaks, checked in this order: `expected DATE AMOUNT CATEGORY` (fewer
  than three fields), `bad date`, `bad amount`, `bad category`, `out of date order`.
- `error: cannot read FILE`, with `FILE` as given, when the file cannot be read.
- `usage: budget summary FILE | budget month FILE YYYY-MM`, for an unknown command, a wrong
  number of arguments, or a month that is not `YYYY-MM` with a year from 2000 to 2099 and a month
  from 01 to 12.

The whole file is checked before anything is printed, so a bad line anywhere means no output.

## Code

- `budget/parser.py`: reads and checks the budget file (`read_budget`, `parse_lines`), and
  parses the month argument (`parse_month`). Amounts are kept as whole cents.
- `budget/report.py`: builds the lines printed by `summary` and `month`.
- `budget/cli.py`: the command line (`main`), usage and error handling.
- `budget/__main__.py`: lets the package run as `python -m budget`.
- `tests/`: unit tests for the parser, the report and the command line.

## Build, run and test

A Python 3 package that uses only the standard library. From the project directory:

    python -m budget summary fixtures/budget.txt
    python -m budget month fixtures/budget.txt 2026-03
    python -m unittest         # runs the tests in tests/
