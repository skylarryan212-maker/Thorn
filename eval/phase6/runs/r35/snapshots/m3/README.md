# budget

`budget` reports on a personal budget kept in a text file.

    budget summary FILE...
    budget month YYYY-MM FILE...
    budget check LIMITS YYYY-MM FILE...

Every command takes one or more budget files (for example one per account) at the end of the
command line, and works on the entries of all the files together. Each file must be in date order
by itself; the entries of different files may interleave.

`fixtures/budget.txt` and `fixtures/extra.txt` are example budget files.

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

`budget summary FILE...` prints the number of entries, the total income, the total spending (as a
positive amount) and the balance (income minus spending):

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

`budget month YYYY-MM FILE...` prints the total of each category that has entries in that month,
lowest total first and equal totals by name, then the month's total as `TOTAL`. Each line is the
name left-aligned in 20 characters, a space, and the amount right-aligned in 10:

    $ budget month 2026-03 fixtures/budget.txt
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

With a second file, `fixtures/extra.txt`, the March report covers both files:

    $ budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    rent                    -950.00
    food                    -279.30
    fun                      -40.00
    transport                -23.00
    salary                  2500.00
    TOTAL                   1207.70

A month without entries prints only the `TOTAL` line, with `0.00`. Amounts are printed with at
least one digit before the point, exactly two after it, and a `-` when negative.

`budget check LIMITS YYYY-MM FILE...` compares a month's spending with limits. A category's spending
in a month is the sum of its negative amounts in that month, without the sign; income does not
count. It prints a line for each category whose spending is over its limit, the largest excess
first and equal excesses by name; categories without a limit are not checked:

    $ budget check fixtures/limits.txt 2026-03 fixtures/budget.txt
    food over by 54.20 (spent 254.20 of 200.00)

If no category is over its limit it prints `within limits`.

### Limits file

LIMITS has one limit per line, `CATEGORY AMOUNT`:

    # monthly limits
    food 200.00
    transport 30.00

Empty lines, lines of spaces and lines whose first field starts with `#` are ignored. CATEGORY
follows the rules of budget files. AMOUNT is 1 to 7 digits, a point and exactly two digits, with no
sign, and is not zero. A category has at most one limit. `fixtures/limits.txt` is an example.

## Errors

Errors are printed on stderr (prefixed `error: `), nothing is printed on stdout, and the exit
status is 1.

- `PATH line N: PROBLEM` for a bad line of a file, with PATH the file as given on the command
  line, for budget files and the limits file alike (the first line is 1; only the first bad line is
  reported). For a budget file PROBLEM, checked in this order, is `expected DATE AMOUNT CATEGORY`
  (fewer than three fields), `bad date`, `bad amount`, `bad category` or `out of date order`
  (checked within each file, not across files). For the limits file it is `expected CATEGORY
  AMOUNT` (not exactly two fields), `bad category`, `bad amount` or `duplicate category`.
- `cannot read FILE`, with FILE as given, when a file cannot be read.
- The usage message (printed without the prefix)

      usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...

  for an unknown command, a wrong number of arguments (including no budget file), or a month that
  is not `YYYY-MM` with a year from 2000 to 2099 and a month from 01 to 12.

The arguments are checked first; then the files are read and checked in the order they are named
(for `check`, the limits file comes first), and the first error is reported.

## Code

A Python 3 package that uses only the standard library. Amounts are handled as integer cents.

- `budget/parse.py`: parsing and validation of budget files (`parse_lines`, `read_budget`,
  `BudgetError`).
- `budget/report.py`: the summary and month reports and amount formatting.
- `budget/limits.py`: limits files and the check report.
- `budget/cli.py`: argument handling, reading all the files, and error reporting.
- `budget/__main__.py`: entry point for `python -m budget`.
- `tests/test_budget.py`: unit and command-line tests.

## Build, run and test

From the project directory:

    python -m budget summary fixtures/budget.txt fixtures/extra.txt   # runs the program
    python -m budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    python -m budget check fixtures/limits.txt 2026-03 fixtures/budget.txt fixtures/extra.txt
    python -m unittest                               # runs the tests in tests/
