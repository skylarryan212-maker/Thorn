# budget

`budget` reports on a personal budget kept in plain text files. It prints a
summary of the entries, the totals for one month by category, or whether a
month's spending is over its category limits. Each command reads one or more
budget files and works on their entries together, so one file per account
works.

`fixtures/budget.txt` and `fixtures/extra.txt` are example budget files, and
`fixtures/limits.txt` is an example limits file.

## Usage

    budget summary FILE...
    budget month YYYY-MM FILE...
    budget check LIMITS YYYY-MM FILE...

Every command takes at least one budget file, at the end of the command line.
The files are read in the order given.

`summary` prints the number of entries, the total income, the total spending
(as a positive amount) and the balance (income minus spending):

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

`month` prints the total of each category that has entries in that month, the
lowest total first and equal totals by name, then the month's total as `TOTAL`.
Each line is the name left-aligned in 20 characters, a space, and the amount
right-aligned in 10:

    $ budget month 2026-03 fixtures/budget.txt
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

With more than one file, the month covers the entries of all of them:

    $ budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    rent                    -950.00
    food                    -279.30
    fun                      -40.00
    transport                -23.00
    salary                  2500.00
    TOTAL                   1207.70

A month without entries prints only the `TOTAL` line, with `0.00`.

`check` compares a month's spending with limits. `LIMITS` is a limits file (see
below). For each category with a limit whose spending in the month is over the
limit, it prints a line with the excess; categories without a limit are not
checked. The largest excess comes first and equal excesses are ordered by name:

    $ budget check fixtures/limits.txt 2026-03 fixtures/budget.txt
    food over by 54.20 (spent 254.20 of 200.00)

If no category is over its limit, it prints `within limits`.

Amounts are printed with at least one digit before the point, exactly two
after it, and a `-` when negative. Negative amounts in the file are spending,
positive amounts are income.

## The budget file

Each line is an entry:

    DATE AMOUNT CATEGORY [NOTE]

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces (tabs are not separators).
  Anything after the category is a note, which is ignored.
- Empty lines, lines of only spaces, and lines whose first field starts with
  `#` are ignored.
- `DATE` is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- `AMOUNT` is an optional `+` or `-`, then 1 to 7 digits, a point and exactly
  two digits. It may not be zero.
- `CATEGORY` is 1 to 20 characters, each a lowercase ASCII letter (`a`-`z`), a
  digit or `-`.
- Entries must be in date order within each file. An entry may share a date
  with the entry above it. Different files may interleave in date: only the
  order within one file is checked.

Lines may end with `\n` or `\r\n`. A UTF-8 byte order mark at the start of a
file is ignored.

## The limits file

Each line is a limit: `CATEGORY AMOUNT`, the most that may be spent in a month
in that category.

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

- Empty lines, lines of only spaces, and lines whose first field starts with
  `#` are ignored, as in budget files.
- `CATEGORY` follows the rules for budget files.
- `AMOUNT` is 1 to 7 digits, a point and exactly two digits, with no sign. It
  may not be zero.
- A category may have at most one limit.

A month's spending in a category is the sum of its negative amounts in that
month, across all the budget files, without the sign. Income does not count
toward spending.

## Errors

Errors go to stderr, nothing goes to stdout, and the exit status is 1. Each
message starts with `error: `.

- A bad line in a budget file is reported as `PATH line N: PROBLEM`, where
  `PATH` is the file as given on the command line and `N` is the line number
  (the first line of the file is 1). `PROBLEM` is one of:
  - `expected DATE AMOUNT CATEGORY` (fewer than three fields)
  - `bad date`
  - `bad amount`
  - `bad category`
  - `out of date order`

  The first bad line is the one reported.
- A bad line in the limits file is reported the same way, as
  `PATH line N: PROBLEM`, with `PROBLEM` one of:
  - `expected CATEGORY AMOUNT` (not exactly two fields)
  - `bad category`
  - `bad amount`
  - `duplicate category`
- `cannot read PATH`, with `PATH` as given, when a file cannot be read.
- The usage message, for an unknown command, a wrong number of arguments (no
  budget file, for example), or a month that is not `YYYY-MM` with a year from
  2000 to 2099 and a month from 01 to 12:

        usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...

The arguments are checked before any file is read. Then the files are read and
checked in the order they are named on the command line, and the first error is
reported. For `check`, that means the limits file first, then the budget files.

## Code

    src/main.rs     reads the arguments, prints the output or the error
    src/lib.rs      the library crate, exports the modules below
    src/cli.rs      picks the command, checks arguments, reads the files
    src/parse.rs    the budget file format: dates, amounts, categories, line checks
    src/limits.rs   the limits file format and its line checks
    src/report.rs   the summary, month and check reports and amount formatting
    tests/cli.rs    runs the built binary and checks output and exit status

The program uses only the Rust standard library.

## Build, run and test

A Cargo project that uses only the standard library. From the project directory:

    cargo run -- summary fixtures/budget.txt fixtures/extra.txt
    cargo run -- month 2026-03 fixtures/budget.txt fixtures/extra.txt
    cargo run -- check fixtures/limits.txt 2026-03 fixtures/budget.txt fixtures/extra.txt
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)

`cargo test` runs the unit tests in `src/` and the integration tests in
`tests/cli.rs`. The integration tests write their small budget files under
`target/` and delete them after each check.
