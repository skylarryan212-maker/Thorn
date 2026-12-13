# budget

`budget` reports on a personal budget kept in plain text files: one entry per line, with the date,
the amount (negative for spending, positive for income), and a category. Users keep one file per
account, and every report covers all the files named on the command line. It can also compare a
month's spending with limits kept in a separate text file.

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

`fixtures/budget.txt` and `fixtures/extra.txt` are example budget files, and `fixtures/limits.txt`
an example limits file.

## Usage

    budget summary FILE...
    budget month YYYY-MM FILE...
    budget check LIMITS YYYY-MM FILE...

Every command takes one or more budget files at the end of the command line.

`summary` prints the number of entries, the total income, the total spending (as a positive
amount) and the balance (income minus spending):

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

`month` prints the total of each category that has entries in that month, the lowest total first
and equal totals by name, then the month's total as `TOTAL`:

    $ budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    rent                    -950.00
    food                    -279.30
    fun                      -40.00
    transport                -23.00
    salary                  2500.00
    TOTAL                   1207.70

A month without entries prints only the `TOTAL` line, with `0.00`.

`check` compares a month's spending with the limits in LIMITS. A category's spending in the month
is the sum of its negative amounts, without the sign; income does not count. It prints a line for
each category over its limit, the largest excess first and equal excesses by name:

    $ budget check fixtures/limits.txt 2026-03 fixtures/budget.txt
    food over by 54.20 (spent 254.20 of 200.00)

A category exactly at its limit is within it. If no category is over, `check` prints
`within limits`. Categories without a limit are not checked. `check` exits with status 0 whether or
not a limit is exceeded; only errors give status 1.

## Several budget files

The commands work on the entries of all the files together. Each file must be in date order by
itself; the entries of different files may interleave. For example, with `fixtures/extra.txt`
alongside `fixtures/budget.txt`, the March report above covers both files.

## The budget file

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note:

- Fields are separated by one or more spaces. Anything after the category is a note, which
  `budget` ignores.
- Empty lines, lines of spaces, and lines whose first field starts with `#` are ignored.
- `DATE` is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- `AMOUNT` is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits, and is not
  zero.
- `CATEGORY` is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries are in date order within a file. Entries may share a date.

Amounts are kept as whole cents, so the totals are exact.

## The limits file

Each line is a limit `CATEGORY AMOUNT`:

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

- Empty lines, lines of spaces, and lines whose first field starts with `#` are ignored, as in
  budget files.
- `CATEGORY` follows the rules of budget files.
- `AMOUNT` is 1 to 7 digits, a point and exactly two digits, with no sign, and is not zero.
- A category has at most one limit.

## Errors

Errors go to standard error, nothing goes to standard output, and the exit status is 1. An error in
a file names the file as given on the command line, then the line number (the first line of the
file is 1) and the problem, checking each line in this order.

For a budget file:

- `PATH line N: expected DATE AMOUNT CATEGORY` (fewer than three fields)
- `PATH line N: bad date`
- `PATH line N: bad amount`
- `PATH line N: bad category`
- `PATH line N: out of date order`

For a limits file, the same form, with the same problems except the first, which is:

- `PATH line N: expected CATEGORY AMOUNT` (not exactly two fields)
- `PATH line N: bad category`
- `PATH line N: bad amount`
- `PATH line N: duplicate category`

The arguments are checked first. Then the files are read and checked in the order they are named,
and the first error is reported. For `check` the limits file is named first, so it is read first.
Other errors are `cannot read FILE` (or `cannot read LIMITS`), with the file as given, and the usage
message:

    usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...

The usage message is printed for an unknown command, a wrong number of arguments (no files at all
included), or a month that is not `YYYY-MM` with a year from 2000 to 2099 and a month from 01 to 12.

The Thorn reference has no builtin that writes to standard error. Errors are therefore raised as a
failed top-level `?`, which writes the message to standard error and exits with status 1. The
runtime puts the source location in front of the message, for example:

    C:/.../src/main.th:2: error: fixtures/extra.txt line 3: bad date

The text after `error: ` is the message above.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the `thorn`
tool. From the project directory:

    thorn run -- month 2026-03 fixtures/budget.txt fixtures/extra.txt   # runs the program
    thorn build                # writes target/budget (target\budget.exe on Windows)
    thorn test                 # runs each test in tests/

Run `thorn build` before `thorn test`. The exit-status test runs the program in `target/`, and
`thorn test` does not rebuild it.

## Layout

- `src/ledger.th`: the parsers for the budget and limits files, the summary, month and check
  reports, and the argument handling (`run`).
- `src/main.th`: prints the report for the command-line arguments, or fails with the error.
- `fixtures/`: the example budget files, `budget.txt` and `extra.txt`, and `limits.txt`.
- `tests/parse.th`: the rules for each budget line, the error messages and their order.
- `tests/limits.th`: the rules for each limits line, and the check report: ordering, what counts as
  spending, and money formatting.
- `tests/report.th`: the summary and month output over one and several files, including ties, zero
  totals and money formatting.
- `tests/cli.th`: the usage messages, unreadable files, bad lines in the files, and the order in
  which the files are read and checked.
- `tests/exit.th`: runs the built program and checks the exit statuses (0 and 1). The program's
  output appears in the test log.
