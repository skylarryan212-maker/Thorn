# budget

`budget` reports on personal budgets kept in text files, one file per account. It can summarise
the entries of one or more files, total each category for one month, and check a month's spending
against per-category limits.

`fixtures/budget.txt` and `fixtures/extra.txt` are example budget files, and `fixtures/limits.txt`
is an example limits file.

## Usage

    budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...

Every command takes one or more budget files at the end of the command line, and works on the
entries of all of them together.

    $ python -m budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

    $ python -m budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    rent                    -950.00
    food                    -279.30
    fun                      -40.00
    transport                -23.00
    salary                  2500.00
    TOTAL                   1207.70

    $ python -m budget check fixtures/limits.txt 2026-03 fixtures/budget.txt fixtures/extra.txt
    food over by 79.30 (spent 279.30 of 200.00)

- `summary FILE...` prints the number of entries, the total income, the total spending (as a
  positive amount) and the balance (income minus spending).
- `month YYYY-MM FILE...` prints the total of each category that has entries in that month, lowest
  total first and equal totals by name, then the month's total as `TOTAL`. A month without
  entries prints only `TOTAL 0.00`.
- `check LIMITS YYYY-MM FILE...` compares the month's spending in each category with its limit in
  the limits file. It prints a line for each category over its limit, largest excess first and
  equal excesses by name, or `within limits` if none is over. Categories without a limit are not
  checked.

Amounts are printed with at least one digit before the point, exactly two after it, and a `-`
when negative. Each `month` line is the category name left-aligned in 20 characters, a space,
and the amount right-aligned in 10.

## Several budget files

- Each file must be in date order by itself. The entries of different files may interleave, so
  a file can hold one account's March while another holds the same month's cinema tickets.
- The commands work on all the entries together. A file named twice is counted twice.
- The arguments are checked first. Then the files are read and checked in the order they are
  named (for `check`, the limits file first), and the first error is reported.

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
- Entries must be in date order within the file. An entry may share a date with the one above it.
- The file may use Unix or Windows line endings, and may start with a UTF-8 byte order mark.

## The limits file

Each limit is on its own line:

    CATEGORY AMOUNT

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

- Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- `CATEGORY` follows the same rules as in the budget file.
- `AMOUNT` is 1 to 7 digits, a point and exactly two digits, with no sign. It is not zero.
- A category has at most one limit.
- A category's spending in a month is the sum of its negative amounts in that month, without the
  sign. Income does not count.

## Errors

Errors go to stderr with nothing on stdout, and the exit status is 1. The messages are:

- `error: PATH line N: PROBLEM`, for a budget file, where `PATH` is the file as given on the
  command line, `N` is the line number (the first line is 1) and `PROBLEM` is the first rule the
  line breaks, checked in this order: `expected DATE AMOUNT CATEGORY` (fewer than three fields),
  `bad date`, `bad amount`, `bad category`, `out of date order`.
- `error: PATH line N: PROBLEM`, for the limits file, with `PROBLEM` checked in this order:
  `expected CATEGORY AMOUNT` (not exactly two fields), `bad category`, `bad amount`,
  `duplicate category`.
- `error: cannot read PATH`, with the file as given, when a file cannot be read.
- `usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...`,
  for an unknown command, too few arguments, or a month that is not `YYYY-MM` with a year from
  2000 to 2099 and a month from 01 to 12. The month is checked before any file is read.

The arguments are checked first. Then the files are read and checked in the order they are named,
and the first error is reported. Each file is checked completely before anything is printed, so a
bad line anywhere means no output.

## Code

- `budget/parser.py`: reads and checks budget files (`read_budget`, `parse_lines`) and limits
  files (`read_limits`, `parse_limits`), and parses the month argument (`parse_month`). Amounts
  are kept as whole cents.
- `budget/report.py`: builds the lines printed by `summary`, `month` and `check`.
- `budget/cli.py`: the command line (`main`), argument handling, usage and error messages.
- `budget/__main__.py`: lets the package run as `python -m budget`.
- `tests/`: unit tests for the parser, the report and the command line.

## Build, run and test

A Python 3 package that uses only the standard library. From the project directory:

    python -m budget summary fixtures/budget.txt fixtures/extra.txt
    python -m budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    python -m budget check fixtures/limits.txt 2026-03 fixtures/budget.txt fixtures/extra.txt
    python -m unittest         # runs the tests in tests/
