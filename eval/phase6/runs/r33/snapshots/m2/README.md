# budget

`budget` reports on a personal budget kept in a text file.

    budget summary FILE            entry count, income, spending and balance
    budget month FILE YYYY-MM      per-category totals for one month
    budget check FILE LIMITS YYYY-MM   categories over their monthly limit

`fixtures/budget.txt` is an example budget file and `fixtures/limits.txt` an example limits file.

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

### check

`budget check FILE LIMITS YYYY-MM` compares a month's spending with limits. LIMITS is a text file
with one limit per line, `CATEGORY AMOUNT`:

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

Empty lines, lines of spaces and lines whose first field starts with `#` are ignored. CATEGORY
follows the rules of budget files. AMOUNT is 1 to 7 digits, a point and exactly two digits, with
no sign, and is not zero. A category has at most one limit. A limits file that breaks these rules
is reported as `limits line N: PROBLEM`, with PROBLEM checked in this order:
`expected CATEGORY AMOUNT` (not exactly two fields), `bad category`, `bad amount`,
`duplicate category`.

A category's spending in the month is the sum of its negative amounts in that month, without the
sign; income does not count. `check` prints a line for each category whose spending is over its
limit (spending equal to the limit is within it), the largest excess first and equal excesses by
name. Categories without a limit are not checked. If nothing is over, it prints `within limits`.

    $ budget check fixtures/budget.txt fixtures/limits.txt 2026-03
    food over by 54.20 (spent 254.20 of 200.00)

The arguments are checked first; then FILE and LIMITS are read and checked in that order and the
first error is reported. An unreadable limits file is `cannot read LIMITS` (as given).

## Errors

Errors go to stderr, nothing goes to stdout, and the exit status is 1. The messages are the file
errors above, `cannot read FILE` (FILE as given, also for an unreadable limits file), and, for an unknown command, a wrong number of
arguments or a bad month:

    usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM

Thorn's only way to report an error on stderr is the top-level `?`, which prefixes the message
with `FILE:LINE: error: ` (here `src/main.th:LINE: error: `), so the message follows that prefix.

## Code

- `src/main.th` – command line: checks the arguments, loads the files, prints the report, and
  passes any error up with `?`.
- `src/ledger.th` – the library: `parse(text)` turns a budget text into a list of `Entry(date,
  cents,cat)` or a `line N: PROBLEM` error; validators `ok_date`, `ok_month`, `cents`, `ok_cat`;
  `money(cents)` formatting; `parse_limits(text)` turns a limits text into `Limit(cat,cents)`
  values or a `limits line N: PROBLEM` error; `summary(entries)`, `month(entries,month)` and
  `check(entries,limits,month)` return the output lines. Amounts are integer cents, so there is no rounding.
- `tests/ledger.th` – tests of the validators, every file error and its precedence, formatting
  the limits file errors and all three reports, on the fixtures and on small inputs.
- `tests/cli.th` – runs the built program and checks exit statuses for good runs, unreadable
  files, bad files and every kind of usage error.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- summary fixtures/budget.txt     # runs the program
    thorn run -- month fixtures/budget.txt 2026-03
    thorn test                 # builds the program, then runs each test in tests/
    thorn build                # writes target/budget (target\budget.exe on Windows)
